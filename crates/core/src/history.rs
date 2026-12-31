//! Past jobs. Each job leaves `logs/<start>.log` and, when it ends,
//! `logs/<start>.json` with its result, under the image's build directory.
use crate::backend::BuildDirs;
use crate::job::{BuildState, JobKind};
use crate::record::BuildRecord;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Succeeded(BuildRecord),
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobResult {
    pub kind: JobKind,
    pub outcome: Outcome,
}

/// One past job. `result` is `None` if none was recorded: a VM boot, a job
/// from an older Sprue, one still running, or one that was killed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub image: String,
    /// Seconds since the Unix epoch.
    pub started: u64,
    /// May not exist if the job ended before running any tool.
    pub log: PathBuf,
    pub result: Option<JobResult>,
}

/// Save how the job that logs to `dirs.log_file` ended.
pub(crate) fn save(dirs: &BuildDirs, kind: JobKind, state: &BuildState) -> Result<()> {
    let outcome = match state {
        BuildState::Running => return Ok(()),
        BuildState::Succeeded(r) => Outcome::Succeeded(r.clone()),
        BuildState::Failed(m) => Outcome::Failed(m.clone()),
        BuildState::Cancelled => Outcome::Cancelled,
    };
    let path = dirs.log_file.with_extension("json");
    let json =
        serde_json::to_string_pretty(&JobResult { kind, outcome }).expect("job result serializes");
    std::fs::write(&path, json).map_err(|source| Error::Io { path, source })
}

/// Past jobs of all images, newest first.
pub fn list() -> Result<Vec<HistoryEntry>> {
    list_in(&BuildDirs::root()?)
}

/// Directory entries, or nothing if the directory is not there.
fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let io = |source| Error::Io {
        path: dir.to_owned(),
        source,
    };
    match std::fs::read_dir(dir) {
        Ok(d) => d.map(|e| e.map(|e| e.path()).map_err(io)).collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(io(e)),
    }
}

fn list_in(root: &Path) -> Result<Vec<HistoryEntry>> {
    let mut out = Vec::new();
    for work in entries(root)? {
        let Some(image) = work.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !work.is_dir() {
            continue;
        }
        let logs = work.join("logs");
        let jobs: BTreeSet<u64> = entries(&logs)?
            .iter()
            .filter(|p| p.extension().is_some_and(|x| x == "log" || x == "json"))
            .filter_map(|p| p.file_stem()?.to_str()?.parse().ok())
            .collect();
        for started in jobs {
            let log = logs.join(format!("{started}.log"));
            // An unreadable or half-written result only loses that result.
            let result = std::fs::read_to_string(log.with_extension("json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
            out.push(HistoryEntry {
                image: image.to_string(),
                started,
                log,
                result,
            });
        }
    }
    out.sort_by(|a, b| b.started.cmp(&a.started).then(a.image.cmp(&b.image)));
    Ok(out)
}

/// How long ago `then` was, for people.
pub fn age(then: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    describe(now.saturating_sub(then))
}

fn describe(secs: u64) -> String {
    let (n, unit) = match secs {
        0..60 => return "just now".into(),
        60..3600 => (secs / 60, "minute"),
        3600..86400 => (secs / 3600, "hour"),
        _ => (secs / 86400, "day"),
    };
    let s = if n == 1 { "" } else { "s" };
    format!("{n} {unit}{s} ago")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_newest_first_with_and_without_results() {
        let root = std::env::temp_dir().join(format!("sprue_history_{}", std::process::id()));
        let logs = root.join("a/logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("100.log"), "old").unwrap();
        std::fs::write(logs.join("notes.txt"), "").unwrap();
        // Failed before any tool ran: a result and no log.
        let dirs = BuildDirs {
            work: root.join("a"),
            log_file: logs.join("200.log"),
        };
        save(&dirs, JobKind::Build, &BuildState::Failed("boom".into())).unwrap();

        let found = list_in(&root).unwrap();
        assert_eq!(
            found.iter().map(|e| e.started).collect::<Vec<_>>(),
            [200, 100]
        );
        assert_eq!(found[0].image, "a");
        assert_eq!(
            found[0].result,
            Some(JobResult {
                kind: JobKind::Build,
                outcome: Outcome::Failed("boom".into())
            })
        );
        assert_eq!(found[1].result, None);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn missing_root_is_empty_and_ages_read_well() {
        assert_eq!(list_in(Path::new("/nonexistent/sprue")).unwrap(), []);
        assert_eq!(describe(5), "just now");
        assert_eq!(describe(60), "1 minute ago");
        assert_eq!(describe(7200), "2 hours ago");
        assert_eq!(describe(200_000), "2 days ago");
    }
}
