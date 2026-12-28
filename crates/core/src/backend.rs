//! One `Backend` per OS. Implementations run on a worker thread and report
//! through `JobContext`; they must poll `ctx.cancel` between steps.
use crate::config::Config;
use crate::events::JobContext;
use crate::record::BuildRecord;
use crate::Result;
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
