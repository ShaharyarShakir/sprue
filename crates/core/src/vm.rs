//! QEMU/KVM with UEFI, driven through its serial console like a person at a
//! keyboard.
use crate::backend::BuildDirs;
use crate::events::JobContext;
use crate::runner::{open_log, run, step_error};
use crate::{Error, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub struct Firmware {
    pub code: PathBuf,
    pub vars_template: PathBuf,
}

impl Firmware {
    /// Paths come from the dev shell.
    pub fn from_env() -> Option<Firmware> {
        let get = |k| {
            std::env::var_os(k)
                .map(PathBuf::from)
                .filter(|p| p.is_file())
        };
        Some(Firmware {
            code: get("SPRUE_OVMF_CODE")?,
            vars_template: get("SPRUE_OVMF_VARS")?,
        })
    }
}

pub struct VmSpec<'a> {
    pub firmware: &'a Firmware,
    pub vars: &'a Path,
    pub disk: &'a Path,
    pub iso: Option<&'a Path>,
    /// Extra `-smbios` strings (systemd credentials).
    pub smbios: &'a [String],
}

/// A VM with a window, for trying an ISO by hand. It outlives this handle.
pub struct Desktop {
    child: Child,
    log: PathBuf,
}

impl Desktop {
    /// Boot `iso` with a blank disk, replaced on every start. The disk boots
    /// first, so a system installed in the VM starts after its reboot.
    pub fn boot(iso: &Path, dirs: &BuildDirs) -> Result<Desktop> {
        const STEP: &str = "boot in VM";
        let firmware = Firmware::from_env()
            .ok_or_else(|| step_error(STEP, "no OVMF firmware; run inside `nix develop`", dirs))?;
        let disk = dirs.work.join("vm-disk.qcow2");
        let vars = dirs.work.join("vm-vars.fd");
        for p in [&disk, &vars] {
            match std::fs::remove_file(p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(Error::Io {
                        path: p.clone(),
                        source: e,
                    })
                }
                _ => {}
            }
        }
        // Not `fs::copy`: the template is read-only and the copy must not be.
        let template = std::fs::read(&firmware.vars_template).map_err(|source| Error::Io {
            path: firmware.vars_template.clone(),
            source,
        })?;
        std::fs::write(&vars, template).map_err(|source| Error::Io {
            path: vars.clone(),
            source,
        })?;
        let mut c = Command::new("qemu-img");
        c.args(["create", "-f", "qcow2"]).arg(&disk).arg("40G");
        run("create VM disk", c, dirs, &JobContext::new().0)?;

        let mut c = Command::new("qemu-system-x86_64");
        c.args(["-machine", "q35,accel=kvm", "-cpu", "host"])
            .args(["-smp", "4", "-m", "6144"])
            .args(["-device", "virtio-vga", "-display", "gtk"])
            .args(["-nic", "user,model=virtio-net-pci"])
            .arg("-drive")
            .arg(drive("if=pflash,format=raw,readonly=on", &firmware.code))
            .arg("-drive")
            .arg(drive("if=pflash,format=raw", &vars))
            .arg("-drive")
            .arg(drive("if=none,id=disk,format=qcow2", &disk))
            .args(["-device", "virtio-blk-pci,drive=disk,bootindex=0"])
            .arg("-drive")
            .arg(drive("if=none,id=cd,media=cdrom,readonly=on", iso))
            .args(["-device", "ide-cd,drive=cd,bootindex=1"]);
        let mut log = open_log(dirs)?;
        let _ = writeln!(log, "== {STEP}: {c:?}");
        let child = c
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .map_err(|e| step_error(STEP, format!("cannot start qemu: {e}"), dirs))?;
        Ok(Desktop {
            child,
            log: dirs.log_file.clone(),
        })
    }

    /// `None` while the VM runs, then how it ended.
    pub fn poll(&mut self) -> Option<Result<()>> {
        let failed = |message: String| Error::Step {
            step: "boot in VM".into(),
            message,
            log: self.log.clone(),
        };
        match self.child.try_wait() {
            Ok(None) => None,
            Ok(Some(status)) if status.success() => Some(Ok(())),
            Ok(Some(status)) => Some(Err(failed(status.to_string()))),
            Err(e) => Some(Err(failed(e.to_string()))),
        }
    }
}

pub struct Vm<'a> {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Vec<u8>>,
    /// Serial output not yet consumed by `expect`.
    pending: String,
    /// Partial line not yet sent to the job log.
    line: String,
    log: File,
    step: String,
    dirs: &'a BuildDirs,
    ctx: &'a JobContext,
}

/// Drop terminal escape sequences and control characters.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.next() {
                // CSI ends at a letter; OSC at BEL or the next escape.
                Some('[') => drop(chars.find(|c| c.is_ascii_alphabetic())),
                Some(']') => drop(chars.find(|&c| c == '\x07' || c == '\x1b')),
                _ => {}
            }
        } else if !c.is_control() {
            out.push(c);
        }
    }
    out
}

/// A `-drive` value; QEMU splits on commas, so they are doubled.
fn drive(opts: &str, file: &Path) -> String {
    format!(
        "{opts},file={}",
        file.display().to_string().replace(',', ",,")
    )
}

impl<'a> Vm<'a> {
    pub fn start(
        step: &str,
        spec: VmSpec,
        dirs: &'a BuildDirs,
        ctx: &'a JobContext,
    ) -> Result<Vm<'a>> {
        let mut c = Command::new("qemu-system-x86_64");
        c.args(["-machine", "q35,accel=kvm", "-cpu", "host"])
            .args(["-smp", "4", "-m", "6144"])
            .args(["-display", "none", "-serial", "stdio", "-monitor", "none"])
            .args(["-nic", "user,model=virtio-net-pci"])
            .arg("-drive")
            .arg(drive(
                "if=pflash,format=raw,readonly=on",
                &spec.firmware.code,
            ))
            .arg("-drive")
            .arg(drive("if=pflash,format=raw", spec.vars))
            .arg("-drive")
            .arg(drive("if=none,id=disk,format=qcow2", spec.disk))
            .args([
                "-device",
                "virtio-blk-pci,drive=disk,serial=sprue-test,bootindex=1",
            ]);
        if let Some(iso) = spec.iso {
            c.arg("-drive")
                .arg(drive("if=none,id=cd,media=cdrom,readonly=on", iso))
                .args(["-device", "ide-cd,drive=cd,bootindex=0"]);
        }
        for s in spec.smbios {
            c.arg("-smbios").arg(format!("type=11,value={s}"));
        }
        let mut log = open_log(dirs)?;
        let _ = writeln!(log, "== {step}: {c:?}");
        let mut child = c
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log.try_clone().map_err(|source| Error::Io {
                path: dirs.log_file.clone(),
                source,
            })?)
            .spawn()
            .map_err(|e| step_error(step, format!("cannot start qemu: {e}"), dirs))?;
        let stdin = child.stdin.take().expect("piped");
        let mut out = child.stdout.take().expect("piped");
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n @ 1..) = out.read(&mut buf) {
                if tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        Ok(Vm {
            child,
            stdin,
            rx,
            pending: String::new(),
            line: String::new(),
            log,
            step: step.into(),
            dirs,
            ctx,
        })
    }

    fn fail(&self, message: String) -> Error {
        step_error(&self.step, message, self.dirs)
    }

    /// Next chunk of serial output, or None when QEMU has closed it.
    fn read(&mut self, deadline: Instant) -> Result<Option<()>> {
        loop {
            if self.ctx.cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(self.fail("timed out".into()));
            }
            match self.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(bytes) => {
                    let _ = self.log.write_all(&bytes);
                    let text = String::from_utf8_lossy(&bytes);
                    self.line.push_str(&text);
                    while let Some(end) = self.line.find(['\n', '\r']) {
                        let line = plain(&self.line[..end]);
                        if !line.trim().is_empty() {
                            self.ctx.log(&line);
                        }
                        self.line.drain(..=end);
                    }
                    self.pending.push_str(&text);
                    return Ok(Some(()));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
            }
        }
    }

    /// Wait for any of `patterns`; returns its index and the text before it.
    /// `sprue-install:` errors end the wait at once.
    pub fn expect(&mut self, patterns: &[&str], timeout: Duration) -> Result<(usize, String)> {
        let deadline = Instant::now() + timeout;
        loop {
            let hit = patterns
                .iter()
                .enumerate()
                .filter_map(|(i, p)| self.pending.find(p).map(|at| (at, i, p.len())))
                .min();
            if let Some((at, i, len)) = hit {
                let before = self.pending[..at].to_string();
                self.pending.drain(..at + len);
                return Ok((i, before));
            }
            if let Some(at) = self.pending.find("sprue-install: ") {
                if let Some(end) = self.pending[at..].find('\n') {
                    return Err(self.fail(self.pending[at..at + end].trim().to_string()));
                }
            }
            if self.read(deadline)?.is_none() {
                return Err(self.fail(format!("VM exited while waiting for {patterns:?}")));
            }
        }
    }

    pub fn send(&mut self, line: &str) -> Result<()> {
        self.stdin
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|()| self.stdin.flush())
            .map_err(|e| self.fail(format!("cannot type into VM: {e}")))
    }

    /// Wait for the guest to power off.
    pub fn wait_exit(&mut self, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        while self.read(deadline)?.is_some() {
            self.pending.clear();
        }
        let _ = self.child.wait();
        Ok(())
    }
}

impl Drop for Vm<'_> {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_escapes_and_quotes_commas() {
        assert_eq!(plain("\x1b[1;32mok\x1b[0m \x1b]0;title\x07done"), "ok done");
        assert_eq!(drive("if=none", Path::new("/a,b")), "if=none,file=/a,,b");
    }
}
