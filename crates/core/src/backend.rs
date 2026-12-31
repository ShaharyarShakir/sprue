//! One `Backend` per OS. Implementations run on a worker thread and report
//! through `JobContext`; they must poll `ctx.cancel` between steps.
use crate::config::Config;
use crate::events::JobContext;
use crate::record::BuildRecord;
use crate::{Error, Result};
use std::path::{Path, PathBuf};

/// One required host tool and whether it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCheck {
    pub name: String,
    pub found: bool,
    pub version: Option<String>,
    /// How to get it if missing.
    pub hint: String,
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

pub trait Backend {
    fn name(&self) -> &'static str;
    /// Which required tools are present on this host.
    fn check_requirements(&self) -> Vec<ToolCheck>;
    /// Generate files (flake, profile, ...) into `dirs.work`.
    fn prepare(&self, cfg: &Config, dirs: &BuildDirs, ctx: &JobContext) -> Result<()>;
    /// Produce the ISO and its record.
    fn build(&self, cfg: &Config, dirs: &BuildDirs, ctx: &JobContext) -> Result<BuildRecord>;
    /// Boot the ISO in a VM and run the install test.
    fn test(&self, cfg: &Config, iso: &Path, dirs: &BuildDirs, ctx: &JobContext) -> Result<()>;
}
