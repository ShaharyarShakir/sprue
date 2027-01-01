# Testing
- Unit tests for config parsing and file generation.
- Install test per distro: build, boot in QEMU/KVM with UEFI, install to a blank
  virtual disk, reboot, check that the listed programs exist.
- A milestone is done only when its test passes and the output is shown. If
  something cannot be tested, say so.
- CI cannot run KVM boot tests on standard runners; state this in the README.
- NixOS install test: boots the release ISO with a serial console, types the
  installer's prompts, reboots from disk, logs in and checks packages, services
  and groups. Needs ~40 GB free.
- Arch install test: the same flow, logging in to the live system as root.
  `SPRUE_ROOT_HELPER`/`pkexec` is needed for the build only.
- It does not check the graphical session, Wi-Fi or real hardware.

Real machine checklist (owner, UEFI, Secure Boot off):
- [ ] ISO boots from USB; Wi-Fi connects with `nmtui`.
- [ ] `sudo sprue-install` lists the right disks and does not offer the USB stick.
- [ ] Reboot reaches the login screen; Hyprland starts; SUPER+Q opens a terminal.
- [ ] Brave and VS Code start; a serial port and debug probe work without sudo.
