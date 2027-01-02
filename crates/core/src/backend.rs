//! One `Backend` per OS. Implementations run on a worker thread and report
//! through `JobContext`; they must poll `ctx.cancel` between steps.
use crate::config::Config;
use crate::events::JobContext;
use crate::record::BuildRecord;
use crate::vm::Firmware;
use crate::{Error, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// One required host tool and whether it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCheck {
    pub name: String,
    pub found: bool,
    pub version: Option<String>,
    /// How to get it if missing.
    pub hint: String,
    /// Needed by every build, not only by the VM and the install test.
    pub to_build: bool,
}

/// The first line of `tool --version`, or `None` if it cannot run.
pub(crate) fn version_of(tool: &str) -> Option<String> {
    let out = Command::new(tool).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    out.status
        .success()
        .then(|| text.lines().next().unwrap_or_default().to_string())
}

/// A tool every build needs.
pub(crate) fn build_tool(name: &str, hint: &str) -> ToolCheck {
    let version = version_of(name);
    ToolCheck {
        name: name.into(),
        found: version.is_some(),
        version,
        hint: hint.into(),
        to_build: true,
    }
}

/// What the VM and the install test need, the same for every backend.
pub(crate) fn vm_tools() -> Vec<ToolCheck> {
    let tool = |name| ToolCheck {
        to_build: false,
        ..build_tool(name, "run inside `nix develop`")
    };
    let plain = |name: &str, found, hint: &str| ToolCheck {
        name: name.into(),
        found,
        version: None,
        hint: hint.into(),
        to_build: false,
    };
    vec![
        tool("qemu-system-x86_64"),
        tool("qemu-img"),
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

/// Where a build lives. Always outside the source tree.
#[derive(Debug, Clone)]
pub struct BuildDirs {
    pub work: PathBuf,
    pub log_file: PathBuf,
}

impl BuildDirs {
    /// `$XDG_DATA_HOME/sprue/builds`, one directory per image inside.
    pub fn root() -> Result<PathBuf> {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")))
            .ok_or_else(|| Error::Invalid("neither XDG_DATA_HOME nor HOME is set".into()))?;
        Ok(data.join("sprue/builds"))
    }

    /// `<root>/<name>`, with a new log file per job.
    pub fn for_config(cfg: &Config) -> Result<BuildDirs> {
        let work = Self::root()?.join(&cfg.name);
        let logs = work.join("logs");
        std::fs::create_dir_all(&logs).map_err(|source| Error::Io {
            path: logs.clone(),
            source,
        })?;
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Ok(BuildDirs {
            log_file: logs.join(format!("{secs}.log")),
            work,
        })
    }
}

pub trait Backend: Send {
    fn name(&self) -> &'static str;
    /// Why this backend cannot build `cfg`, if it cannot.
    fn check_supported(&self, cfg: &Config) -> Result<()>;
    /// Which required tools are present on this host.
    fn check_requirements(&self) -> Vec<ToolCheck>;
    /// Generate files (flake, profile, ...) into `dirs.work`.
    fn prepare(&self, cfg: &Config, dirs: &BuildDirs, ctx: &JobContext) -> Result<()>;
    /// Produce the ISO and its record.
    fn build(&self, cfg: &Config, dirs: &BuildDirs, ctx: &JobContext) -> Result<BuildRecord>;
    /// Boot the ISO in a VM and run the install test.
    fn test(&self, cfg: &Config, iso: &Path, dirs: &BuildDirs, ctx: &JobContext) -> Result<()>;
}
