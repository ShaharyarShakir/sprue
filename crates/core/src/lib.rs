//! Sprue core: config, backends, job events, build records.
pub mod backend;
pub mod config;
pub mod error;
pub mod events;
pub mod record;

pub use error::{Error, Result};
