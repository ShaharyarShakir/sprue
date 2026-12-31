//! Image config (TOML, `schema_version = 1`). Unknown fields are errors.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Distro {
    Nixos,
    Arch,
    Ubuntu,
    Fedora,
    Windows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallMode {
    #[default]
    Online,
    Offline,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Install {
    #[serde(default)]
    pub mode: InstallMode,
}

/// Packages are per-distro; there is no name translation layer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageSet {
    #[serde(default)]
    pub packages: Vec<String>,
    /// AUR packages; Arch only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aur: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    pub name: String,
    pub distro: Distro,
    pub desktop: String,
    pub hostname: String,
    pub locale: String,
    pub timezone: String,
    pub keyboard: String,
    #[serde(default)]
    pub install: Install,
    pub nixos: Option<PackageSet>,
    pub arch: Option<PackageSet>,
}

fn valid_hostname(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 63
        && !h.starts_with('-')
        && !h.ends_with('-')
        && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Names go into file paths and generated files: keep them conservative.
fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn valid_pkg(p: &str) -> bool {
    !p.is_empty()
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_+.@".contains(c))
}

impl Config {
    pub fn parse(text: &str) -> Result<Config> {
        let cfg: Config = toml::from_str(text)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn load(path: &std::path::Path) -> Result<Config> {
        let text = std::fs::read_to_string(path).map_err(|source| Error::Io {
            path: path.to_owned(),
            source,
        })?;
        Self::parse(&text)
    }

    pub fn validate(&self) -> Result<()> {
        let bad = |m: String| Err(Error::Invalid(m));
        if self.schema_version != SCHEMA_VERSION {
            return bad(format!(
                "schema_version {} unsupported (expected {SCHEMA_VERSION})",
                self.schema_version
            ));
        }
        if !valid_name(&self.name) {
            return bad(format!(
                "name '{}' must be 1-64 chars of [A-Za-z0-9_-]",
                self.name
            ));
        }
        if !valid_hostname(&self.hostname) {
            return bad(format!(
                "hostname '{}' is not a valid hostname",
                self.hostname
            ));
        }
        for (field, v) in [
            ("desktop", &self.desktop),
            ("locale", &self.locale),
            ("timezone", &self.timezone),
            ("keyboard", &self.keyboard),
        ] {
            if v.is_empty() {
                return bad(format!("{field} must not be empty"));
            }
        }
        let table = match self.distro {
            Distro::Nixos => &self.nixos,
            Distro::Arch => &self.arch,
            _ => &None,
        };
        if matches!(self.distro, Distro::Nixos | Distro::Arch) && table.is_none() {
            return bad(format!(
                "distro {:?} needs its own package table",
                self.distro
            ));
        }
        for set in [&self.nixos, &self.arch].into_iter().flatten() {
            if let Some(p) = set.packages.iter().find(|p| !valid_pkg(p)) {
                return bad(format!("invalid package name '{p}'"));
            }
        }
        if self.nixos.as_ref().is_some_and(|s| !s.aur.is_empty()) {
            return bad("aur packages belong in [arch]".into());
        }
        Ok(())
    }

    /// Stable SHA-256 of the canonical (re-serialized) config, hex.
    pub fn hash(&self) -> String {
        let canon = toml::to_string(self).expect("config serializes");
        crate::record::hex(&Sha256::digest(canon.as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = include_str!("../../../images/embedded.toml");

    #[test]
    fn parses_example() {
        let c = Config::parse(GOOD).unwrap();
        assert_eq!(c.distro, Distro::Nixos);
        assert_eq!(c.install.mode, InstallMode::Online);
        assert!(c.nixos.unwrap().packages.contains(&"git".to_string()));
    }

    #[test]
    fn unknown_field_rejected() {
        let t = format!("{GOOD}\nbogus = 1\n");
        assert!(matches!(Config::parse(&t), Err(Error::Parse(_))));
    }

    #[test]
    fn unknown_nested_field_rejected() {
        let t = GOOD.replace("mode = \"online\"", "mode = \"online\"\nx = 1");
        assert!(matches!(Config::parse(&t), Err(Error::Parse(_))));
    }

    #[test]
    fn wrong_schema_version() {
        let t = GOOD.replace("schema_version = 1", "schema_version = 2");
        assert!(matches!(Config::parse(&t), Err(Error::Invalid(_))));
    }

    #[test]
    fn bad_hostname_and_package() {
        let t = GOOD.replace("devbox", "bad host");
        assert!(matches!(Config::parse(&t), Err(Error::Invalid(_))));
        let t = GOOD.replace("\"git\"", "\"git; rm -rf /\"");
        assert!(matches!(Config::parse(&t), Err(Error::Invalid(_))));
    }

    #[test]
    fn missing_distro_table() {
        let t = GOOD.replace("distro = \"nixos\"", "distro = \"arch\"");
        assert!(matches!(Config::parse(&t), Err(Error::Invalid(_))));
    }

    #[test]
    fn hash_is_stable_and_sensitive() {
        let a = Config::parse(GOOD).unwrap();
        let b = Config::parse(GOOD).unwrap();
        assert_eq!(a.hash(), b.hash());
        let c = Config::parse(&GOOD.replace("devbox", "other")).unwrap();
        assert_ne!(a.hash(), c.hash());
        assert_eq!(a.hash().len(), 64);
    }
}
