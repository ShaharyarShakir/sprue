//! Arch backend: run the official `mkarchiso` on a copy of the `releng`
//! profile inside a rootful Podman container. The live ISO carries
//! `sprue-install`, which installs the same packages to a disk.
use crate::backend::{build_tool, version_of, vm_tools, Backend, BuildDirs, ToolCheck};
use crate::config::{Config, Distro, InstallMode};
use crate::events::JobContext;
use crate::install_test::run_install_test;
use crate::record::BuildRecord;
use crate::runner::{run_cancel_by_file, step_error};
use crate::{Error, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

mod test;

const INSTALL_SH: &str = include_str!("files/install.sh");
const BUILD_SH: &str = include_str!("files/build.sh");
const IMAGE: &str = "docker.io/library/archlinux:latest";
/// Always added, on top of the config's packages.
const DESKTOP: &[&str] = &["hyprland", "kitty"];
/// What an installed system needs besides the live system's `DESKTOP`.
const SYSTEM: &[&str] = &[
    "base",
    "linux",
    "linux-firmware",
    "amd-ucode",
    "intel-ucode",
    "networkmanager",
    "sudo",
    "greetd",
    "greetd-tuigreet",
    "hyprlauncher",
    "noto-fonts",
    "zram-generator",
];
/// The only AUR packages that can be built, each at the commit whose PKGBUILD
/// was reviewed. Read the new PKGBUILD before moving a pin.
const AUR: &[(&str, &str)] = &[
    ("brave-bin", "a8514a13ab510ec645f8b2c81ba3e48ba58878be"),
    (
        "visual-studio-code-bin",
        "4f3dc3ef8fdf372b70b5293e1d768bab79b07e6a",
    ),
];

/// Names of the AUR packages an image can have.
pub fn aur_packages() -> impl Iterator<Item = &'static str> {
    AUR.iter().map(|(name, _)| *name)
}

fn aur_names(cfg: &Config) -> impl Iterator<Item = &str> {
    cfg.arch.iter().flat_map(|a| &a.aur).map(String::as_str)
}

pub struct ArchBackend;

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
    if let Some(p) = aur_names(cfg).find(|p| !aur_packages().any(|name| name == *p)) {
        let known: Vec<_> = aur_packages().collect();
        return bad(format!(
            "AUR package '{p}' is not supported (only {})",
            known.join(", ")
        ));
    }
    // These end up in files and paths the installer uses.
    for (field, v, extra) in [
        ("locale", &cfg.locale, "_.@-"),
        ("timezone", &cfg.timezone, "_+-/"),
        ("keyboard", &cfg.keyboard, "_-"),
    ] {
        let ok = |c: char| c.is_ascii_alphanumeric() || extra.contains(c);
        if !v.chars().all(ok) {
            return bad(format!("{field} '{v}' has unsupported characters"));
        }
    }
    Ok(())
}

/// Write the container script, the package lists and the installer into `work`.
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
    let lines = |names: &[&str]| names.iter().map(|n| format!("{n}\n")).collect::<String>();
    let own: Vec<&str> = cfg
        .arch
        .iter()
        .flat_map(|a| &a.packages)
        .map(String::as_str)
        .collect();
    let mut packages = lines(DESKTOP) + &lines(&own);
    // One "name commit" line each, taken from `AUR`, never from the config.
    let mut aur = String::new();
    for (name, commit) in AUR {
        if aur_names(cfg).any(|p| p == *name) {
            packages.push_str(name);
            packages.push('\n');
            aur.push_str(&format!("{name} {commit}\n"));
        }
    }
    write(profile.join("packages"), &packages)?;

    // Files added to the live system, for the installer.
    let bin = profile.join("airootfs/usr/local/bin");
    let share = profile.join("airootfs/usr/local/share/sprue");
    let etc = profile.join("airootfs/etc");
    for path in [&bin, &share, &etc] {
        std::fs::create_dir_all(path).map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
    }
    write(bin.join("sprue-install"), INSTALL_SH)?;
    write(share.join("packages"), &(lines(SYSTEM) + &packages))?;
    let aur_wanted: Vec<&str> = aur_names(cfg).collect();
    write(share.join("wanted"), &(lines(&own) + &lines(&aur_wanted)))?;
    for (name, value) in [
        ("hostname", &cfg.hostname),
        ("locale", &cfg.locale),
        ("timezone", &cfg.timezone),
        ("keyboard", &cfg.keyboard),
    ] {
        write(share.join(name), &format!("{value}\n"))?;
    }
    let motd = format!(
        "Sprue live system. To install {}: connect to the network (Wi-Fi: iwctl), then run sprue-install\n",
        cfg.name
    );
    write(etc.join("motd"), &motd)?;
    write(profile.join("aur"), &aur)?;
    write(work.join("build.sh"), BUILD_SH)
}

/// Names a program to use instead of `pkexec`.
const ROOT_HELPER: &str = "SPRUE_ROOT_HELPER";

/// pkexec ends with 126 if the prompt was dismissed and 127 if it could not ask.
fn explain_refusal(e: Error) -> Error {
    match e {
        Error::Step { step, message, log }
            if message.ends_with(": 126") || message.ends_with(": 127") =>
        {
            Error::Step {
                step,
                message: format!(
                    "{message}; the build needs root, and pkexec got no permission. \
                     Is a polkit agent running in this session?"
                ),
                log,
            }
        }
        e => e,
    }
}

/// `pkexec` asks for the password; `SPRUE_ROOT_HELPER` overrides it.
fn podman_command(work: &Path) -> Command {
    let helper = std::env::var_os(ROOT_HELPER).unwrap_or_else(|| "pkexec".into());
    let mut volume = work.as_os_str().to_owned();
    volume.push(":/work");
    let mut c = Command::new(helper);
    // pkexec refuses a SHELL missing from /etc/shells, as `nix develop` sets.
    c.env("SHELL", "/bin/sh");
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

    fn check_supported(&self, cfg: &Config) -> Result<()> {
        check_supported(cfg)
    }

    fn check_requirements(&self) -> Vec<ToolCheck> {
        let mut tools = vec![build_tool("podman", "install Podman")];
        // A custom helper is the user's own choice and may not know `--version`.
        if std::env::var_os(ROOT_HELPER).is_none() {
            tools.push(build_tool(
                "pkexec",
                "install polkit and run a polkit agent",
            ));
        }
        tools.extend(vm_tools());
        tools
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
        run_cancel_by_file("build iso", podman_command(&dirs.work), &cancel, dirs, ctx)
            .map_err(explain_refusal)?;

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

    fn test(&self, cfg: &Config, iso: &Path, dirs: &BuildDirs, ctx: &JobContext) -> Result<()> {
        run_install_test(&cfg.name, iso, dirs, ctx, test::install, test::CHECKS)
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
    fn installer_gets_system_and_config_packages() {
        let dir = std::env::temp_dir().join(format!("sprue_inst_{}", std::process::id()));
        generate(&example(), &dir).unwrap();
        let share = dir.join("profile/airootfs/usr/local/share/sprue");
        let read = |n: &str| std::fs::read_to_string(share.join(n)).unwrap();
        assert!(read("packages").starts_with("base\nlinux\n"));
        assert!(read("packages").ends_with("visual-studio-code-bin\n"));
        assert!(read("wanted").starts_with("git\n"));
        assert_eq!(read("timezone"), "Asia/Karachi\n");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rejects_shell_characters_in_settings() {
        let mut c = example();
        c.keyboard = "us\"; x".into();
        assert!(check_supported(&c).is_err());
    }

    #[test]
    fn aur_packages_are_pinned() {
        let dir = std::env::temp_dir().join(format!("sprue_aur_{}", std::process::id()));
        generate(&example(), &dir).unwrap();
        let aur = std::fs::read_to_string(dir.join("profile/aur")).unwrap();
        assert_eq!(aur.lines().count(), 2);
        assert!(aur.starts_with("brave-bin a8514a13"));
        let list = std::fs::read_to_string(dir.join("profile/packages")).unwrap();
        assert!(list.ends_with("brave-bin\nvisual-studio-code-bin\n"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rejects_unreviewed_aur_package() {
        let mut c = example();
        c.arch.as_mut().unwrap().aur.push("yay-bin".into());
        assert!(check_supported(&c).is_err());
    }

    #[test]
    fn refused_root_is_explained() {
        let step = |message: &str| {
            explain_refusal(Error::Step {
                step: "build iso".into(),
                message: message.into(),
                log: "log".into(),
            })
            .to_string()
        };
        assert!(step("exit status: 127").contains("polkit agent"));
        assert!(!step("exit status: 1").contains("polkit agent"));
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
