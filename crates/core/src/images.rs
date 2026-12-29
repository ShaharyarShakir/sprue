//! The user's saved images: one `<name>.toml` per image in one directory.
//! Saving rewrites the file from the config, so TOML comments are not kept.
use crate::config::Config;
use crate::{Error, Result};
use std::path::{Path, PathBuf};

/// Starting point for a new image.
const TEMPLATE: &str = include_str!("../../../images/embedded.toml");

/// One saved image. `config` holds the message if the file cannot be used.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub config: std::result::Result<Config, String>,
}

#[derive(Debug, Clone)]
pub struct ImageStore {
    dir: PathBuf,
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_owned(),
        source,
    }
}

impl ImageStore {
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// `$XDG_CONFIG_HOME/sprue/images`, falling back to `~/.config`.
    pub fn user() -> Result<Self> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
            .ok_or_else(|| Error::Invalid("neither XDG_CONFIG_HOME nor HOME is set".into()))?;
        Ok(Self::at(base.join("sprue/images")))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, name: &str) -> Result<PathBuf> {
        // Never let a name reach outside the directory.
        if name.is_empty() || name.contains(['/', '\\', '.']) {
            return Err(Error::Invalid(format!("bad image name '{name}'")));
        }
        Ok(self.dir.join(format!("{name}.toml")))
    }

    /// All images, sorted by name. A missing directory is an empty list.
    pub fn list(&self) -> Result<Vec<Entry>> {
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io(&self.dir)(e)),
        };
        let mut out = Vec::new();
        for entry in entries {
            let path = entry.map_err(io(&self.dir))?.path();
            if path.extension().is_none_or(|x| x != "toml") {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if self.path(name).is_err() {
                continue;
            }
            out.push(Entry {
                name: name.to_string(),
                config: self.load(name).map_err(|e| e.to_string()),
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// The file name is the image name, whatever the file says inside.
    pub fn load(&self, name: &str) -> Result<Config> {
        let mut cfg = Config::load(&self.path(name)?)?;
        cfg.name = name.to_string();
        Ok(cfg)
    }

    /// Validate and write. `previous` is the name the image was loaded under:
    /// a different `cfg.name` renames it. Never overwrites another image.
    pub fn save(&self, cfg: &Config, previous: Option<&str>) -> Result<()> {
        cfg.validate()?;
        let path = self.path(&cfg.name)?;
        if previous != Some(cfg.name.as_str()) && path.exists() {
            return Err(Error::Invalid(format!(
                "an image named '{}' already exists",
                cfg.name
            )));
        }
        std::fs::create_dir_all(&self.dir).map_err(io(&self.dir))?;
        let text = toml::to_string(cfg).expect("config serializes");
        let tmp = self.dir.join(format!(".{}.tmp", cfg.name));
        std::fs::write(&tmp, text).map_err(io(&tmp))?;
        std::fs::rename(&tmp, &path).map_err(io(&path))?;
        if let Some(old) = previous.filter(|old| *old != cfg.name) {
            self.delete(old)?;
        }
        Ok(())
    }

    fn free_name(&self, base: &str) -> Result<String> {
        let mut name = base.to_string();
        let mut n = 2;
        while self.path(&name)?.exists() {
            name = format!("{base}-{n}");
            n += 1;
        }
        Ok(name)
    }

    fn add(&self, mut cfg: Config, base: &str) -> Result<Config> {
        cfg.name = self.free_name(base)?;
        self.save(&cfg, None)?;
        Ok(cfg)
    }

    /// A new image from the built-in embedded development template.
    pub fn create(&self) -> Result<Config> {
        self.add(Config::parse(TEMPLATE)?, "new-image")
    }

    pub fn duplicate(&self, name: &str) -> Result<Config> {
        self.add(self.load(name)?, &format!("{name}-copy"))
    }

    /// Copy a config file from anywhere into the store.
    pub fn import(&self, file: &Path) -> Result<Config> {
        let cfg = Config::load(file)?;
        let base = cfg.name.clone();
        self.add(cfg, &base)
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        let path = self.path(name)?;
        std::fs::remove_file(&path).map_err(io(&path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(tag: &str) -> ImageStore {
        let dir = std::env::temp_dir().join(format!("sprue_images_{tag}_{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        ImageStore::at(dir)
    }

    fn names(s: &ImageStore) -> Vec<String> {
        s.list().unwrap().into_iter().map(|e| e.name).collect()
    }

    #[test]
    fn create_duplicate_rename_delete() {
        let s = store("crud");
        assert!(names(&s).is_empty());
        let a = s.create().unwrap();
        let b = s.create().unwrap();
        assert_eq!(
            (a.name.as_str(), b.name.as_str()),
            ("new-image", "new-image-2")
        );
        assert_eq!(s.duplicate("new-image").unwrap().name, "new-image-copy");

        let mut renamed = a.clone();
        renamed.name = "lab".into();
        s.save(&renamed, Some("new-image")).unwrap();
        assert_eq!(names(&s), ["lab", "new-image-2", "new-image-copy"]);

        s.delete("lab").unwrap();
        assert_eq!(names(&s), ["new-image-2", "new-image-copy"]);
        std::fs::remove_dir_all(s.dir()).ok();
    }

    #[test]
    fn never_overwrites_another_image_or_escapes() {
        let s = store("safe");
        let a = s.create().unwrap();
        let mut b = s.create().unwrap();
        let old = b.name.clone();
        b.name = a.name.clone();
        assert!(s.save(&b, Some(&old)).is_err());
        assert_eq!(names(&s).len(), 2);
        assert!(s.delete("../x").is_err());
        assert!(s.load("..").is_err());
        std::fs::remove_dir_all(s.dir()).ok();
    }

    #[test]
    fn broken_file_is_listed_with_its_error() {
        let s = store("broken");
        s.create().unwrap();
        std::fs::write(s.dir().join("bad.toml"), "nope = 1").unwrap();
        let list = s.list().unwrap();
        assert_eq!(list[0].name, "bad");
        assert!(list[0].config.is_err());
        assert!(list[1].config.is_ok());
        std::fs::remove_dir_all(s.dir()).ok();
    }
}
