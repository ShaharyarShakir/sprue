# Decisions
- Rust; desktop UI GPUI + gpui-component. Desktop first, CLI (clap) and TUI (ratatui + crossterm) after, on one core.
- NixOS first, then Arch.
- Online installs first; config allows offline later.
- Test in VMs; the same release ISO must install on real machines.
- v1 x86_64, UEFI, no Secure Boot.
- Default desktop: Hyprland (owner's choice).
- allowUnfree approved for Brave and VS Code.
- Arch container runtime: Podman by default.
- Defaults accepted for host questions: remote is origin ShaharyarShakir/sprue.
