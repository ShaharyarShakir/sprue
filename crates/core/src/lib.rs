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

/// The backend that builds `distro`.
pub fn backend_for(distro: config::Distro) -> Result<Box<dyn backend::Backend>> {
    match distro {
        config::Distro::Nixos => Ok(Box::new(nixos::NixosBackend)),
        config::Distro::Arch => Ok(Box::new(arch::ArchBackend)),
        other => Err(Error::Invalid(format!("no {other:?} backend yet"))),
    }
}

/// Why a valid config cannot be built yet, if it cannot.
pub fn check_buildable(cfg: &config::Config) -> Result<()> {
    cfg.validate()?;
    backend_for(cfg.distro)?.check_supported(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_are_buildable_by_their_own_backend() {
        for (text, name) in [
            (include_str!("../../../images/embedded.toml"), "nixos"),
            (include_str!("../../../images/embedded-arch.toml"), "arch"),
        ] {
            let cfg = config::Config::parse(text).unwrap();
            check_buildable(&cfg).unwrap();
            assert_eq!(backend_for(cfg.distro).unwrap().name(), name);
        }
        assert!(backend_for(config::Distro::Ubuntu).is_err());
    }
}
