//! Typed job events and cancellation. Frontends only consume these.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobEvent {
    Stage { name: String },
    Log { line: String },
    Error { step: String, message: String },
    Finished { success: bool },
}

#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Handed to backends: emit events, check for cancellation.
#[derive(Debug, Clone)]
pub struct JobContext {
    tx: Sender<JobEvent>,
    pub cancel: CancelToken,
}

impl JobContext {
    pub fn new() -> (JobContext, Receiver<JobEvent>) {
        let (tx, rx) = channel();
        (
            JobContext {
                tx,
                cancel: CancelToken::new(),
            },
            rx,
        )
    }
    /// A dropped receiver is not an error for the job.
    pub fn emit(&self, ev: JobEvent) {
        let _ = self.tx.send(ev);
    }
    pub fn stage(&self, name: &str) {
        self.emit(JobEvent::Stage { name: name.into() });
    }
    /// Report the outcome of a whole job.
    pub fn finish<T>(&self, result: &crate::Result<T>) {
        if let Err(e) = result {
            let step = match e {
                crate::Error::Step { step, .. } => step.clone(),
                _ => "job".into(),
            };
            self.emit(JobEvent::Error {
                step,
                message: e.to_string(),
            });
        }
        self.emit(JobEvent::Finished {
            success: result.is_ok(),
        });
    }
    pub fn log(&self, line: &str) {
        self.emit(JobEvent::Log { line: line.into() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_flow_and_cancel() {
        let (ctx, rx) = JobContext::new();
        ctx.stage("prepare");
        ctx.log("hi");
        assert_eq!(
            rx.recv().unwrap(),
            JobEvent::Stage {
                name: "prepare".into()
            }
        );
        assert_eq!(rx.recv().unwrap(), JobEvent::Log { line: "hi".into() });
        assert!(!ctx.cancel.is_cancelled());
        ctx.cancel.clone().cancel();
        assert!(ctx.cancel.is_cancelled());
        drop(rx);
        ctx.log("no panic after receiver dropped");
    }
}
