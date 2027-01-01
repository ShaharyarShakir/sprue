//! NixOS side of the install test: the prompts and the checks.
use crate::install_test::{BOOT, INSTALL, STEP, USER};
use crate::vm::Vm;
use crate::Result;

/// Typed into the installed system. Markers are split with `""` so the echoed
/// command never matches them.
pub(super) const CHECKS: &str = r#"fail=0
ok() { echo "ok   $1"; }
no() { echo "FAIL $1"; fail=1; }
while read -r name path; do
  miss=0
  for b in "$path"/bin/*; do
    [ -e "$b" ] || continue
    [ -e "/run/current-system/sw/bin/${b##*/}" ] || miss=1
  done
  if [ -e "$path" ] && [ $miss = 0 ]; then ok "package $name"; else no "package $name"; fi
done < /etc/sprue/packages
command -v Hyprland >/dev/null && ok hyprland || no hyprland
test -e /etc/xdg/hypr/hyprland.lua && ok "hyprland config" || no "hyprland config"
for u in greetd NetworkManager; do systemctl is-active -q $u && ok $u || no $u; done
for g in wheel dialout plugdev; do id -nG | grep -qw $g && ok "group $g" || no "group $g"; done
echo "SPRUE""-RESULT=$fail""-""#;

pub(super) fn install(vm: &mut Vm, password: &str) -> Result<()> {
    vm.expect(&["nixos@nixos"], BOOT)?;
    vm.send("sudo sprue-install")?;
    vm.expect(&["Disk to install to (full path): "], 3 * STEP)?;
    vm.send("/dev/vda")?;
    vm.expect(&["Type ERASE to destroy"], STEP)?;
    vm.send("ERASE")?;
    vm.expect(&["New user name: "], STEP)?;
    vm.send(USER)?;
    vm.expect(&["New password: "], INSTALL)?;
    vm.send(password)?;
    vm.expect(&["Retype new password: "], STEP)?;
    vm.send(password)?;
    vm.expect(&["Installed. Remove the installer"], 2 * STEP)?;
    // Input typed while sudo is still running is thrown away: wait for the shell.
    vm.expect(&["nixos@nixos"], STEP)?;
    vm.send("sudo poweroff")?;
    vm.wait_exit(3 * STEP)
}
