//! Sprue core: config, backends, job events, build records.
pub mod backend;
pub mod config;
pub mod error;
pub mod events;
pub mod nixos;
pub mod record;
pub mod runner;
pub mod vm;

pub use error::{Error, Result};
