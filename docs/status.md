# Status
- PR 1 (docs split): merged.
- PR 2 (workspace skeleton, core config/events/backend trait/record, Nix dev shell): in review. Milestone 1 done once merged.
- Next: milestone 2, NixOS backend.

## Facts checked (2026-12-28)
- crates.io: gpui 0.3.0; gpui-component 1.2.0 depends on `gpui =0.3.0` (aligned). Add both at milestone 3.
- Host: /dev/kvm present, nix 2.34.9, ~55 GB free disk (tight for NixOS builds).

## Open questions
- Verify `nixos-rebuild build-image` supports an installer ISO.
- Vulkan/Wayland check for GPUI (milestone 3).
- Package attrs in images/embedded.toml unverified against nixpkgs.
