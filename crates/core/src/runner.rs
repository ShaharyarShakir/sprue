//! Runs a host tool: arguments passed directly, output streamed to the job
//! and the log file, killed on cancel.
use crate::backend::BuildDirs;
use crate::events::JobContext;
use crate::{Error, Result};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

pub fn open_log(dirs: &BuildDirs) -> Result<File> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&dirs.log_file)
        .map_err(|source| Error::Io {
            path: dirs.log_file.clone(),
            source,
        })
}

pub fn step_error(step: &str, message: impl Into<String>, dirs: &BuildDirs) -> Error {
    Error::Step {
        step: step.into(),
        message: message.into(),
        log: dirs.log_file.clone(),
    }
}

fn pump(r: impl Read + Send + 'static, is_stdout: bool, tx: Sender<(bool, String)>) {
    std::thread::spawn(move || {
        let mut r = BufReader::new(r);
        let mut buf = Vec::new();
        while matches!(r.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
            let line = String::from_utf8_lossy(&buf).trim_end().to_string();
            if tx.send((is_stdout, line)).is_err() {
                break;
            }
            buf.clear();
        }
    });
}

/// Run to completion and return stdout.
pub fn run(step: &str, mut cmd: Command, dirs: &BuildDirs, ctx: &JobContext) -> Result<String> {
    if ctx.cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let mut log = open_log(dirs)?;
    let _ = writeln!(log, "== {step}: {cmd:?}");
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| step_error(step, format!("cannot start: {e}"), dirs))?;
    let (tx, rx) = channel();
    pump(child.stdout.take().expect("piped"), true, tx.clone());
    pump(child.stderr.take().expect("piped"), false, tx);

    let mut stdout = String::new();
    loop {
        if ctx.cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok((is_stdout, line)) => {
                let _ = writeln!(log, "{line}");
                ctx.log(&line);
                if is_stdout {
                    stdout.push_str(&line);
                    stdout.push('\n');
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let status = child
        .wait()
        .map_err(|e| step_error(step, e.to_string(), dirs))?;
    if !status.success() {
        return Err(step_error(step, status.to_string(), dirs));
    }
    Ok(stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(name: &str) -> BuildDirs {
        let work = std::env::temp_dir().join(format!("sprue_runner_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        BuildDirs {
            log_file: work.join("log"),
            work,
        }
    }

    #[test]
    fn captures_output_and_names_failures() {
        let d = dirs("out");
        let (ctx, _rx) = JobContext::new();
        let mut c = Command::new("echo");
        c.arg("$(not a shell)");
        assert_eq!(run("echo", c, &d, &ctx).unwrap(), "$(not a shell)\n");
        let e = run("boom", Command::new("false"), &d, &ctx).unwrap_err();
        assert!(e.to_string().contains("boom") && e.to_string().contains("log"));
        std::fs::remove_dir_all(d.work).ok();
    }

    #[test]
    fn cancel_kills() {
        let d = dirs("cancel");
        let (ctx, _rx) = JobContext::new();
        let cancel = ctx.cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            cancel.cancel();
        });
        let mut c = Command::new("sleep");
        c.arg("30");
        assert!(matches!(run("sleep", c, &d, &ctx), Err(Error::Cancelled)));
        std::fs::remove_dir_all(d.work).ok();
    }
}
