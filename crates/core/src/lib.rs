//! Sprue core: config, backends, job events, build records.
pub mod arch;
pub mod backend;
pub mod config;
pub mod error;
pub mod events;
pub mod history;
pub mod images;
mod install_test;
pub mod job;
pub mod nixos;
pub mod record;
pub mod runner;
pub mod vm;

pub use error::{Error, Result};

/// Why a valid config cannot be built yet, if it cannot.
pub fn check_buildable(cfg: &config::Config) -> Result<()> {
    cfg.validate()?;
    match cfg.distro {
        config::Distro::Nixos => nixos::check_supported(cfg),
        other => Err(Error::Invalid(format!("no {other:?} backend yet"))),
    }
}
