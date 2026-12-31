//! Arch backend: run the official `mkarchiso` on a copy of the `releng`
//! profile inside a rootful Podman container. So far it builds a live ISO
//! with the config's packages; there is no installer yet.
use crate::backend::{Backend, BuildDirs, ToolCheck};
use crate::config::{Config, Distro, InstallMode};
use crate::events::JobContext;
use crate::record::BuildRecord;
use crate::runner::{run_cancel_by_file, step_error};
use crate::vm::Firmware;
use crate::{Error, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const BUILD_SH: &str = include_str!("files/build.sh");
const IMAGE: &str = "docker.io/library/archlinux:latest";
/// Always added, on top of the config's packages.
const DESKTOP: &[&str] = &["hyprland", "kitty"];

pub struct ArchBackend;

fn version_of(tool: &str) -> Option<String> {
    let out = Command::new(tool).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    out.status
        .success()
        .then(|| text.lines().next().unwrap_or_default().to_string())
}

fn check_supported(cfg: &Config) -> Result<()> {
    let bad = |m: String| Err(Error::Invalid(m));
    if cfg.distro != Distro::Arch {
        return bad("this backend builds arch only".into());
    }
    if cfg.desktop != "hyprland" {
        return bad(format!(
            "desktop '{}' unsupported (only hyprland)",
            cfg.desktop
        ));
    }
    if cfg.install.mode != InstallMode::Online {
        return bad("offline install is not supported yet".into());
    }
    Ok(())
}

/// Write the container script and the package list into `work`.
fn generate(cfg: &Config, work: &Path) -> Result<()> {
    check_supported(cfg)?;
    let profile = work.join("profile");
    std::fs::create_dir_all(&profile).map_err(|source| Error::Io {
        path: profile.clone(),
        source,
    })?;
    let write = |path: PathBuf, text: &str| {
        std::fs::write(&path, text).map_err(|source| Error::Io { path, source })
    };
    let mut packages = String::new();
    let own = cfg.arch.iter().flat_map(|a| &a.packages);
    for p in DESKTOP.iter().copied().chain(own.map(String::as_str)) {
        packages.push_str(p);
        packages.push('\n');
    }
    write(profile.join("packages"), &packages)?;
    write(work.join("build.sh"), BUILD_SH)
}

/// `pkexec` asks for the password; `SPRUE_ROOT_HELPER` overrides it.
fn podman_command(work: &Path) -> Command {
    let helper = std::env::var_os("SPRUE_ROOT_HELPER").unwrap_or_else(|| "pkexec".into());
    let mut volume = work.as_os_str().to_owned();
    volume.push(":/work");
    let mut c = Command::new(helper);
    c.args(["podman", "run", "--rm", "--privileged", "--pull=newer"])
        .arg("--volume")
        .arg(volume)
        .args([IMAGE, "bash", "/work/build.sh"]);
    c
}

impl Backend for ArchBackend {
    fn name(&self) -> &'static str {
        "arch"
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
            tool("podman", "install Podman"),
            tool("pkexec", "install polkit and run a polkit agent"),
            tool("qemu-system-x86_64", "run inside `nix develop`"),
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
        generate(cfg, &dirs.work)
    }

    fn build(&self, cfg: &Config, dirs: &BuildDirs, ctx: &JobContext) -> Result<BuildRecord> {
        ctx.stage("build iso");
        let out = dirs.work.join("out");
        let cancel = dirs.work.join("cancel");
        // Leftovers of an earlier job; `out` holds only our own files.
        for r in [std::fs::remove_dir_all(&out), std::fs::remove_file(&cancel)] {
            match r {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(step_error("build iso", e.to_string(), dirs));
                }
                _ => {}
            }
        }
        std::fs::create_dir_all(&out).map_err(|source| Error::Io {
            path: out.clone(),
            source,
        })?;
        run_cancel_by_file("build iso", podman_command(&dirs.work), &cancel, dirs, ctx)?;

        ctx.stage("record");
        let iso = std::fs::read_dir(&out)
            .ok()
            .and_then(|d| {
                d.filter_map(|e| e.ok().map(|e| e.path()))
                    .find(|p| p.extension().is_some_and(|x| x == "iso"))
            })
            .ok_or_else(|| step_error("record", "no ISO in the build output", dirs))?;
        let mut versions = BTreeMap::new();
        if let Some(v) = version_of("podman") {
            versions.insert("podman".into(), v);
        }
        if let Ok(text) = std::fs::read_to_string(out.join("versions")) {
            for (name, v) in text.lines().filter_map(|l| l.split_once(' ')) {
                versions.insert(name.into(), v.into());
            }
        }
        let record = BuildRecord::new(cfg.hash(), &iso, &dirs.log_file, versions)?;
        let path = dirs.work.join("record.json");
        let json = serde_json::to_string_pretty(&record).expect("record serializes");
        std::fs::write(&path, json).map_err(|source| Error::Io { path, source })?;
        Ok(record)
    }

    fn test(&self, _: &Config, _: &Path, dirs: &BuildDirs, _: &JobContext) -> Result<()> {
        Err(step_error(
            "install test",
            "the Arch backend has no installer to test yet",
            dirs,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Config {
        Config::parse(include_str!("../../../../images/embedded-arch.toml")).unwrap()
    }

    #[test]
    fn generates_script_and_package_list() {
        let dir = std::env::temp_dir().join(format!("sprue_arch_{}", std::process::id()));
        generate(&example(), &dir).unwrap();
        let list = std::fs::read_to_string(dir.join("profile/packages")).unwrap();
        assert!(list.starts_with("hyprland\nkitty\ngit\n"));
        assert_eq!(
            std::fs::read_to_string(dir.join("build.sh")).unwrap(),
            BUILD_SH
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn work_dir_is_one_argument() {
        let c = podman_command(Path::new("/a b/$(x)"));
        assert!(c.get_args().any(|a| a == "/a b/$(x):/work"));
    }

    #[test]
    fn rejects_other_desktop() {
        let mut c = example();
        c.desktop = "gnome".into();
        assert!(check_supported(&c).is_err());
    }
}
