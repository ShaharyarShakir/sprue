//! NixOS backend: generate a flake, build the installer ISO, install-test it.
mod test;

use crate::backend::{Backend, BuildDirs, ToolCheck};
use crate::config::{Config, Distro};
use crate::events::JobContext;
use crate::install_test::run_install_test;
use crate::record::BuildRecord;
use crate::runner::{run, step_error};
use crate::vm::Firmware;
use crate::{Error, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const BUILDER_FLAKE: &str = include_str!("files/flake.nix");
const INSTALLER: &str = include_str!("files/installer.nix");
const INSTALL_SH: &str = include_str!("files/install.sh");
const TARGET_FLAKE: &str = include_str!("files/target-flake.nix");
const TARGET: &str = include_str!("files/target.nix");

pub struct NixosBackend;

fn nix() -> Command {
    let mut c = Command::new("nix");
    c.args(["--extra-experimental-features", "nix-command flakes"]);
    c
}

fn flake_ref(dir: &Path, attr: &str) -> String {
    // `path:` so an enclosing git repo does not change what nix sees.
    format!("path:{}#{attr}", dir.display())
}

fn version_of(tool: &str) -> Option<String> {
    let out = Command::new(tool).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    out.status
        .success()
        .then(|| text.lines().next().unwrap_or_default().to_string())
}

pub(crate) fn check_supported(cfg: &Config) -> Result<()> {
    if cfg.distro != Distro::Nixos {
        return Err(Error::Invalid("this backend builds nixos only".into()));
    }
    if cfg.desktop != "hyprland" {
        return Err(Error::Invalid(format!(
            "desktop '{}' unsupported (only hyprland)",
            cfg.desktop
        )));
    }
    if cfg.install.mode != crate::config::InstallMode::Online {
        return Err(Error::Invalid(
            "offline install is not supported yet".into(),
        ));
    }
    Ok(())
}

/// Write the generated sources. Lock files already there are kept.
fn generate(cfg: &Config, work: &Path) -> Result<()> {
    check_supported(cfg)?;
    let flake = work.join("flake");
    let target = flake.join("target");
    let write = |path: PathBuf, text: &str| {
        std::fs::write(&path, text).map_err(|source| Error::Io { path, source })
    };
    std::fs::create_dir_all(&target).map_err(|source| Error::Io {
        path: target.clone(),
        source,
    })?;
    write(flake.join("flake.nix"), BUILDER_FLAKE)?;
    write(flake.join("installer.nix"), INSTALLER)?;
    write(flake.join("install.sh"), INSTALL_SH)?;
    write(target.join("flake.nix"), TARGET_FLAKE)?;
    write(target.join("target.nix"), TARGET)?;
    let json = serde_json::to_string_pretty(cfg).expect("config serializes");
    write(target.join("sprue.json"), &json)
}

fn nixpkgs_rev(lock: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(lock).ok()?).ok()?;
    Some(v["nodes"]["nixpkgs"]["locked"]["rev"].as_str()?.to_string())
}

impl Backend for NixosBackend {
    fn name(&self) -> &'static str {
        "nixos"
    }

    fn check_requirements(&self) -> Vec<ToolCheck> {
        let tool = |name: &str, hint: &str| {
            let version = version_of(name);
            ToolCheck {
                name: name.into(),
                found: version.is_some(),
                version,
                hint: hint.into(),
            }
        };
        let plain = |name: &str, found: bool, hint: &str| ToolCheck {
            name: name.into(),
            found,
            version: None,
            hint: hint.into(),
        };
        vec![
            tool("nix", "install Nix with flakes"),
            tool("qemu-system-x86_64", "run inside `nix develop`"),
            tool("qemu-img", "run inside `nix develop`"),
            plain(
                "ovmf",
                Firmware::from_env().is_some(),
                "run inside `nix develop` (sets SPRUE_OVMF_CODE/VARS)",
            ),
            plain(
                "/dev/kvm",
                Path::new("/dev/kvm").exists(),
                "enable virtualisation and KVM",
            ),
        ]
    }

    fn prepare(&self, cfg: &Config, dirs: &BuildDirs, ctx: &JobContext) -> Result<()> {
        ctx.stage("generate");
        generate(cfg, &dirs.work)?;
        let flake = dirs.work.join("flake");

        ctx.stage("lock");
        let mut c = nix();
        c.args(["flake", "lock"])
            .arg(format!("path:{}", flake.display()));
        run("lock", c, dirs, ctx)?;
        let lock = flake.join("flake.lock");
        std::fs::copy(&lock, flake.join("target/flake.lock"))
            .map_err(|source| Error::Io { path: lock, source })?;

        // Bad package names fail here, not halfway through an install.
        ctx.stage("check system");
        let attr = format!(
            "nixosConfigurations.{}.config.system.build.toplevel.drvPath",
            cfg.hostname
        );
        let mut c = nix();
        c.args(["eval", "--raw"])
            .arg(flake_ref(&flake.join("target"), &attr));
        run("check system", c, dirs, ctx)?;
        Ok(())
    }

    fn build(&self, cfg: &Config, dirs: &BuildDirs, ctx: &JobContext) -> Result<BuildRecord> {
        ctx.stage("build iso");
        let flake = dirs.work.join("flake");
        let out = dirs.work.join("result");
        let mut c = nix();
        c.args(["build", "--print-build-logs", "--out-link"])
            .arg(&out)
            .arg(flake_ref(
                &flake,
                "nixosConfigurations.installer.config.system.build.images.iso-installer",
            ));
        run("build iso", c, dirs, ctx)?;

        ctx.stage("record");
        let iso = std::fs::read_dir(out.join("iso"))
            .ok()
            .and_then(|d| {
                d.filter_map(|e| e.ok().map(|e| e.path()))
                    .find(|p| p.extension().is_some_and(|x| x == "iso"))
            })
            .ok_or_else(|| step_error("record", "no ISO in the build output", dirs))?;
        let mut versions = BTreeMap::new();
        for t in ["nix", "qemu-system-x86_64"] {
            if let Some(v) = version_of(t) {
                versions.insert(t.to_string(), v);
            }
        }
        if let Some(rev) = nixpkgs_rev(&flake.join("flake.lock")) {
            versions.insert("nixpkgs".into(), rev);
        }
        let record = BuildRecord::new(cfg.hash(), &iso, &dirs.log_file, versions)?;
        let path = dirs.work.join("record.json");
        let json = serde_json::to_string_pretty(&record).expect("record serializes");
        std::fs::write(&path, json).map_err(|source| Error::Io { path, source })?;
        Ok(record)
    }

    fn test(&self, cfg: &Config, iso: &Path, dirs: &BuildDirs, ctx: &JobContext) -> Result<()> {
        run_install_test(&cfg.name, iso, dirs, ctx, test::install, test::CHECKS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Config {
        Config::parse(include_str!("../../../../images/embedded.toml")).unwrap()
    }

    #[test]
    fn generates_files_with_config_as_data() {
        let dir = std::env::temp_dir().join(format!("sprue_gen_{}", std::process::id()));
        let mut cfg = example();
        cfg.timezone = "\"; ${abort}".into();
        generate(&cfg, &dir).unwrap();
        let json = std::fs::read_to_string(dir.join("flake/target/sprue.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["timezone"], "\"; ${abort}");
        assert_eq!(v["nixos"]["packages"][0], "git");
        assert_eq!(
            std::fs::read_to_string(dir.join("flake/target/target.nix")).unwrap(),
            TARGET
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rejects_other_desktop_and_offline() {
        let mut c = example();
        c.desktop = "gnome".into();
        assert!(check_supported(&c).is_err());
        let mut c = example();
        c.install.mode = crate::config::InstallMode::Offline;
        assert!(check_supported(&c).is_err());
    }
}
