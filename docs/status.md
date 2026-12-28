# Status
- PR 1 (docs split): merged.
- PR 2 (workspace skeleton): merged. Milestone 1 done.
- PR 3 (NixOS backend, install test passing): in review. Milestone 2 done once merged.
- Next: milestone 3, desktop app.

## Facts checked (2026-12-28)
- crates.io: gpui 0.3.0; gpui-component 1.2.0 depends on `gpui =0.3.0` (aligned). Add both at milestone 3.
- Host: /dev/kvm present, nix 2.34.9, ~55 GB free disk (tight for NixOS builds).

## Open questions
- Vulkan/Wayland check for GPUI (milestone 3).
- Graphical Hyprland session and real hardware not yet tested.
