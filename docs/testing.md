# Testing
- Unit tests for config parsing and file generation.
- Install test per distro: build, boot in QEMU/KVM with UEFI, install to a blank
  virtual disk, reboot, check that the listed programs exist.
- A milestone is done only when its test passes and the output is shown. If
  something cannot be tested, say so.
- CI cannot run KVM boot tests on standard runners; state this in the README.
- Owner tests one real machine; keep a short checklist here (TODO).
