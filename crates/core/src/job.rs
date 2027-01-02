//! A build or install test on a worker thread, plus the state a frontend shows for it.
//! Frontends call `poll` regularly and draw what is here.
use crate::backend::{Backend, BuildDirs, ToolCheck};
use crate::config::{Config, Distro};
use crate::events::{CancelToken, JobContext, JobEvent};
use crate::history;
use crate::record::BuildRecord;
use crate::runner::step_error;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread::JoinHandle;

/// Log lines kept in memory. The log file has all of them.
pub const LOG_LIMIT: usize = 5000;
/// Events handled per `poll`, so a chatty build cannot stall the caller.
const BATCH: usize = 2000;

#[derive(Debug, Clone)]
pub enum BuildState {
    Running,
    Succeeded(BuildRecord),
    Failed(String),
    Cancelled,
}

impl From<&Result<BuildRecord>> for BuildState {
    fn from(result: &Result<BuildRecord>) -> Self {
        match result {
            Ok(record) => BuildState::Succeeded(record.clone()),
            Err(Error::Cancelled) => BuildState::Cancelled,
            Err(e) => BuildState::Failed(e.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Build,
    InstallTest,
}

pub struct BuildJob {
    kind: JobKind,
    events: Receiver<JobEvent>,
    cancel: CancelToken,
    thread: Option<JoinHandle<Result<BuildRecord>>>,
    log_file: PathBuf,
    stages: Vec<String>,
    log: VecDeque<String>,
    state: BuildState,
}

impl BuildJob {
    /// Start building `cfg`. Fails at once if it can never be built.
    pub fn start(cfg: Config) -> Result<BuildJob> {
        crate::check_buildable(&cfg)?;
        let dirs = BuildDirs::for_config(&cfg)?;
        Ok(Self::spawn(
            crate::backend_for(cfg.distro)?,
            cfg,
            dirs,
            None,
        ))
    }

    /// Install-test the ISO of `record` in a VM. Success yields `record` again.
    pub fn start_install_test(cfg: Config, record: BuildRecord) -> Result<BuildJob> {
        crate::check_buildable(&cfg)?;
        let dirs = BuildDirs::for_config(&cfg)?;
        let backend = crate::backend_for(cfg.distro)?;
        Ok(Self::spawn(backend, cfg, dirs, Some(record)))
    }

    fn spawn(
        backend: Box<dyn Backend>,
        cfg: Config,
        dirs: BuildDirs,
        tested: Option<BuildRecord>,
    ) -> BuildJob {
        let kind = match tested {
            Some(_) => JobKind::InstallTest,
            None => JobKind::Build,
        };
        let (ctx, events) = JobContext::new();
        let cancel = ctx.cancel.clone();
        let log_file = dirs.log_file.clone();
        let thread = std::thread::spawn(move || {
            let result = match tested {
                Some(record) => install_test(&*backend, &cfg, record, &dirs, &ctx),
                None => build(&*backend, &cfg, &dirs, &ctx),
            };
            // Saved by the job itself, so a result survives a closed view.
            if let Err(e) = history::save(&dirs, kind, &BuildState::from(&result)) {
                ctx.log(&format!("cannot save the result for the history: {e}"));
            }
            ctx.finish(&result);
            result
        });
        BuildJob {
            kind,
            events,
            cancel,
            thread: Some(thread),
            log_file,
            stages: Vec::new(),
            log: VecDeque::new(),
            state: BuildState::Running,
        }
    }

    /// Take in what the job reported. True if anything changed.
    pub fn poll(&mut self) -> bool {
        if self.thread.is_none() {
            return false;
        }
        let mut changed = false;
        for _ in 0..BATCH {
            match self.events.try_recv() {
                Ok(JobEvent::Stage { name }) => self.stages.push(name),
                Ok(JobEvent::Log { line }) => {
                    if self.log.len() == LOG_LIMIT {
                        self.log.pop_front();
                    }
                    self.log.push_back(line);
                }
                // The outcome comes from the thread's result.
                Ok(JobEvent::Error { .. } | JobEvent::Finished { .. }) => {}
                Err(TryRecvError::Empty) => return changed,
                // The job owns the only sender, so it has ended.
                Err(TryRecvError::Disconnected) => {
                    let Some(thread) = self.thread.take() else {
                        return changed;
                    };
                    self.state = match thread.join() {
                        Ok(result) => BuildState::from(&result),
                        Err(_) => BuildState::Failed(format!(
                            "build crashed, log: {}",
                            self.log_file.display()
                        )),
                    };
                    return true;
                }
            }
            changed = true;
        }
        changed
    }

    /// Ask the job to stop. It is over once `state` leaves `Running`.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    pub fn kind(&self) -> JobKind {
        self.kind
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state, BuildState::Running)
    }

    pub fn is_cancelling(&self) -> bool {
        self.is_running() && self.cancel.is_cancelled()
    }

    pub fn state(&self) -> &BuildState {
        &self.state
    }

    /// Stages reached so far; the last one is current or where it stopped.
    pub fn stages(&self) -> &[String] {
        &self.stages
    }

    /// The newest `LOG_LIMIT` lines.
    pub fn log(&self) -> &VecDeque<String> {
        &self.log
    }

    pub fn log_file(&self) -> &Path {
        &self.log_file
    }
}

/// The host tools each distro's jobs need. A tool may be listed for both.
/// Runs the tools to ask their versions, so keep it off the UI thread.
pub fn check_setup() -> Vec<(Distro, Vec<ToolCheck>)> {
    [Distro::Nixos, Distro::Arch]
        .into_iter()
        .filter_map(|d| Some((d, crate::backend_for(d).ok()?.check_requirements())))
        .collect()
}

/// Fails on the first missing tool that `needed` asks for.
fn require(
    backend: &dyn Backend,
    needed: impl Fn(&ToolCheck) -> bool,
    dirs: &BuildDirs,
    ctx: &JobContext,
) -> Result<()> {
    ctx.stage("check tools");
    match backend
        .check_requirements()
        .into_iter()
        .find(|t| needed(t) && !t.found)
    {
        Some(t) => {
            let message = format!("{} not found: {}", t.name, t.hint);
            Err(step_error("check tools", message, dirs))
        }
        None => Ok(()),
    }
}

fn install_test(
    backend: &dyn Backend,
    cfg: &Config,
    record: BuildRecord,
    dirs: &BuildDirs,
    ctx: &JobContext,
) -> Result<BuildRecord> {
    require(backend, |_| true, dirs, ctx)?;
    backend.test(cfg, Path::new(&record.iso_path), dirs, ctx)?;
    Ok(record)
}

fn build(
    backend: &dyn Backend,
    cfg: &Config,
    dirs: &BuildDirs,
    ctx: &JobContext,
) -> Result<BuildRecord> {
    require(backend, |t| t.to_build, dirs, ctx)?;
    backend.prepare(cfg, dirs, ctx)?;
    backend.build(cfg, dirs, ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::run;
    use std::process::Command;

    /// Logs more than `LOG_LIMIT` lines, then sleeps for `seconds`.
    struct Fake {
        seconds: &'static str,
    }

    impl Backend for Fake {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn check_supported(&self, _: &Config) -> Result<()> {
            Ok(())
        }
        fn check_requirements(&self) -> Vec<ToolCheck> {
            Vec::new()
        }
        fn prepare(&self, _: &Config, _: &BuildDirs, ctx: &JobContext) -> Result<()> {
            ctx.stage("generate");
            for i in 0..LOG_LIMIT + 10 {
                ctx.log(&i.to_string());
            }
            Ok(())
        }
        fn build(&self, _: &Config, dirs: &BuildDirs, ctx: &JobContext) -> Result<BuildRecord> {
            ctx.stage("build iso");
            let mut c = Command::new("sleep");
            c.arg(self.seconds);
            run("build iso", c, dirs, ctx)?;
            Err(step_error("build iso", "boom", dirs))
        }
        fn test(&self, _: &Config, _: &Path, _: &BuildDirs, _: &JobContext) -> Result<()> {
            Ok(())
        }
    }

    fn start(name: &str, seconds: &'static str) -> BuildJob {
        let work = std::env::temp_dir().join(format!("sprue_job_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let cfg = Config::parse(include_str!("../../../images/embedded.toml")).unwrap();
        let dirs = BuildDirs {
            log_file: work.join("log"),
            work,
        };
        BuildJob::spawn(Box::new(Fake { seconds }), cfg, dirs, None)
    }

    fn wait(job: &mut BuildJob) {
        for _ in 0..500 {
            job.poll();
            if !job.is_running() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("job did not end");
    }

    #[test]
    fn keeps_stages_newest_log_and_failure() {
        let mut job = start("fail", "0");
        wait(&mut job);
        assert_eq!(job.stages(), ["check tools", "generate", "build iso"]);
        assert_eq!(job.log().len(), LOG_LIMIT);
        assert_eq!(job.log().front().unwrap(), "10");
        assert!(matches!(job.state(), BuildState::Failed(m) if m.contains("boom")));
        assert!(!job.poll());
        let saved = std::fs::read_to_string(job.log_file().with_extension("json")).unwrap();
        assert!(saved.contains("boom"));
    }

    #[test]
    fn install_test_succeeds_with_the_tested_record() {
        let record = BuildRecord {
            config_hash: "h".into(),
            iso_path: "x.iso".into(),
            iso_sha256: "s".into(),
            iso_size: 1,
            log_path: "l".into(),
            tool_versions: Default::default(),
        };
        let cfg = Config::parse(include_str!("../../../images/embedded.toml")).unwrap();
        let work = std::env::temp_dir().join(format!("sprue_job_test_{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let dirs = BuildDirs {
            log_file: work.join("log"),
            work,
        };
        let mut job = BuildJob::spawn(
            Box::new(Fake { seconds: "0" }),
            cfg,
            dirs,
            Some(record.clone()),
        );
        wait(&mut job);
        assert_eq!(job.kind(), JobKind::InstallTest);
        assert!(matches!(job.state(), BuildState::Succeeded(r) if *r == record));
    }

    #[test]
    fn cancel_ends_as_cancelled() {
        let mut job = start("cancel", "30");
        job.cancel();
        assert!(job.is_cancelling());
        wait(&mut job);
        assert!(matches!(job.state(), BuildState::Cancelled));
    }
}
