//! Per-build record: tool versions, config hash, ISO SHA-256.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let io = |source| Error::Io {
        path: path.to_owned(),
        source,
    };
    let mut f = std::fs::File::open(path).map_err(io)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(io)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildRecord {
    pub config_hash: String,
    pub iso_path: String,
    pub iso_sha256: String,
    pub iso_size: u64,
    pub log_path: String,
    pub tool_versions: BTreeMap<String, String>,
}

impl BuildRecord {
    pub fn new(
        config_hash: String,
        iso: &Path,
        log: &Path,
        tool_versions: BTreeMap<String, String>,
    ) -> Result<Self> {
        let iso_size = std::fs::metadata(iso)
            .map_err(|source| Error::Io {
                path: iso.to_owned(),
                source,
            })?
            .len();
        Ok(Self {
            config_hash,
            iso_path: iso.display().to_string(),
            iso_sha256: sha256_file(iso)?,
            iso_size,
            log_path: log.display().to_string(),
            tool_versions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_of_known_file() {
        let p = std::env::temp_dir().join("sprue_sha_test.bin");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(
            sha256_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let r = BuildRecord::new("h".into(), &p, &p, BTreeMap::new()).unwrap();
        assert_eq!(r.iso_size, 3);
        std::fs::remove_file(p).ok();
    }
}
