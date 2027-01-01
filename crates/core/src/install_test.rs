//! Install test, shared by the backends: boot the release ISO, answer the
//! installer's prompts, reboot from the disk, log in and check what the config
//! asked for.
use crate::backend::BuildDirs;
use crate::events::JobContext;
use crate::runner::{run, step_error};
use crate::vm::{Firmware, Vm, VmSpec};
use crate::{Error, Result};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub(crate) const USER: &str = "tester";
pub(crate) const BOOT: Duration = Duration::from_secs(5 * 60);
pub(crate) const INSTALL: Duration = Duration::from_secs(90 * 60);
pub(crate) const STEP: Duration = Duration::from_secs(60);

/// Random, typed once into the VM, never written anywhere.
fn throwaway_password() -> Result<String> {
    let path = Path::new("/dev/urandom");
    let mut b = [0u8; 12];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut b))
        .map_err(|source| Error::Io {
            path: path.into(),
            source,
        })?;
    Ok(crate::record::hex(&b))
}

/// Returns the check report.
fn check(vm: &mut Vm, password: &str, checks: &str) -> Result<(bool, String)> {
    vm.expect(&["login: "], BOOT)?;
    vm.send(USER)?;
    vm.expect(&["Password: "], STEP)?;
    vm.send(password)?;
    vm.expect(&["tester@"], STEP)?;
    vm.send("stty -echo; echo READY\"\"-MARK")?;
    vm.expect(&["READY-MARK"], STEP)?;
    // A quoted heredoc so bash reads the script verbatim.
    vm.send("cat > /tmp/check.sh <<'SPRUE_EOF'")?;
    for line in checks.lines() {
        vm.send(line)?;
    }
    vm.send("SPRUE_EOF")?;
    vm.send("bash /tmp/check.sh")?;
    let (_, report) = vm.expect(&["SPRUE-RESULT="], 3 * STEP)?;
    let (i, _) = vm.expect(&["0-", "1-"], STEP)?;
    Ok((i == 0, report))
}

/// Boot `iso` on a blank disk, let `install` drive the installer, reboot from
/// the disk, log in and run `checks`.
pub(crate) fn run_install_test(
    name: &str,
    iso: &Path,
    dirs: &BuildDirs,
    ctx: &JobContext,
    install: fn(&mut Vm, &str) -> Result<()>,
    checks: &str,
) -> Result<()> {
    let firmware = Firmware::from_env()
        .ok_or_else(|| step_error("test", "no OVMF firmware; run inside `nix develop`", dirs))?;
    let disk = dirs.work.join("test-disk.qcow2");
    let vars = dirs.work.join("test-vars.fd");
    // Fresh disk and firmware variables every run; only these two files.
    for p in [&disk, &vars] {
        if p.exists() {
            std::fs::remove_file(p).map_err(|source| Error::Io {
                path: p.clone(),
                source,
            })?;
        }
    }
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
    run("create test disk", c, dirs, ctx)?;

    let password = throwaway_password()?;
    let spec = |iso, smbios| VmSpec {
        firmware: &firmware,
        vars: &vars,
        disk: &disk,
        iso,
        smbios,
    };

    ctx.stage("test: install");
    install(
        &mut Vm::start("test: install", spec(Some(iso), &[]), dirs, ctx)?,
        &password,
    )?;

    ctx.stage("test: installed system");
    // A serial login for the test only, injected by the VM; the image is unchanged.
    let serial = ["io.systemd.credential:getty.ttys.serial=ttyS0".to_string()];
    let mut vm = Vm::start("test: boot", spec(None, &serial), dirs, ctx)?;
    let (passed, report) = check(&mut vm, &password, checks)?;
    for line in report.lines().map(str::trim) {
        if line.starts_with("ok ") || line.starts_with("FAIL ") {
            ctx.log(&format!("check {name}: {line}"));
        }
    }
    if !passed {
        let failed: Vec<&str> = report
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("FAIL "))
            .collect();
        return Err(step_error("test: checks", failed.join(", "), dirs));
    }
    // Kept after a failure for debugging; large, so removed after a pass.
    drop(vm);
    for p in [&disk, &vars] {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}
