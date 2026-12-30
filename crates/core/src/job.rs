//! A build on a worker thread, plus the state a frontend shows for it.
//! Frontends call `poll` regularly and draw what is here.
use crate::backend::{Backend, BuildDirs};
use crate::config::Config;
use crate::events::{CancelToken, JobContext, JobEvent};
use crate::nixos::NixosBackend;
use crate::record::BuildRecord;
use crate::runner::step_error;
use crate::{Error, Result};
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

pub struct BuildJob {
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
        // Only the NixOS backend exists; `check_buildable` rejects the rest.
        Ok(Self::spawn(NixosBackend, cfg, dirs))
    }

    fn spawn(backend: impl Backend + Send + 'static, cfg: Config, dirs: BuildDirs) -> BuildJob {
        let (ctx, events) = JobContext::new();
        let cancel = ctx.cancel.clone();
        let log_file = dirs.log_file.clone();
        let thread = std::thread::spawn(move || {
            let result = build(&backend, &cfg, &dirs, &ctx);
            ctx.finish(&result);
            result
        });
        BuildJob {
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
                        Ok(Ok(record)) => BuildState::Succeeded(record),
                        Ok(Err(Error::Cancelled)) => BuildState::Cancelled,
                        Ok(Err(e)) => BuildState::Failed(e.to_string()),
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

fn build(
    backend: &impl Backend,
    cfg: &Config,
    dirs: &BuildDirs,
    ctx: &JobContext,
) -> Result<BuildRecord> {
    ctx.stage("check tools");
    // Only the install test needs the VM tools, so a build does not ask for them.
    if let Some(t) = backend
        .check_requirements()
        .into_iter()
        .find(|t| t.name == "nix" && !t.found)
    {
        let message = format!("{} not found: {}", t.name, t.hint);
        return Err(step_error("check tools", message, dirs));
    }
    backend.prepare(cfg, dirs, ctx)?;
    backend.build(cfg, dirs, ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::ToolCheck;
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
        BuildJob::spawn(Fake { seconds }, cfg, dirs)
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
