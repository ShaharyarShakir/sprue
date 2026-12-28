use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("config parse error: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("invalid config: {0}")]
    Invalid(String),
    #[error("io error at {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A build step failed. Always names the step and the full log file.
    #[error("step '{step}' failed: {message} (full log: {log})")]
    Step {
        step: String,
        message: String,
        log: PathBuf,
    },
    #[error("cancelled")]
    Cancelled,
}
