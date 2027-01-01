# Status
- PR 1 (docs split): merged.
- PR 2 (workspace skeleton): merged. Milestone 1 done.
- PR 3 (NixOS backend, install test passing): merged. Milestone 2 done.
- Milestone 3 (desktop app) started. GPUI window: merged.
- Image list and editor, README: merged. Editor clicks not yet checked by hand.
- Build view: merged. Buttons not yet clicked by hand.
- Result view (open folder, boot in VM, install test): merged. A full
  install test has not been run from the app.
- Docs site (Astro + Starlight, `site/`): PR in review. Deploys to GitHub Pages
  from `main`.
- History and setup check: merged. Last part of
  milestone 3.
- README, icon, licence and repo metadata: PR in review.
- UI redesign: PR in review. Checked by script and screenshots in headless sway,
  not by hand on Hyprland.
- Milestone 4 (Arch): installer and VM install test, PR in review. Test passed
  2027-01-01. Not yet in the desktop app, which is the rest of the milestone.
  Cancel of a real root build not tried. The NixOS install test shares code now
  and has not been rerun since (needs ~40 GB free; 21 GB free).
- Arch AUR packages (brave-bin, VS Code): PR in review. ISO built and booted in
  a VM (2026-12-31); both report their versions. Not started graphically.
  This Hyprland session runs no polkit agent, so `pkexec` cannot prompt; the
  build was run with a `sudo` helper in `SPRUE_ROOT_HELPER`.

## Facts checked (2026-12-28)
- crates.io: gpui 0.3.0; gpui-component 1.2.0 depends on `gpui =0.3.0` (aligned). Added via `gpui-kit` 1.2.0.
- GPUI window renders natively on Hyprland from the dev shell (2026-12-29).
- Host: /dev/kvm present, nix 2.34.9, ~55 GB free disk (tight for NixOS builds).

## Open questions
- Graphical session of a built image and real hardware not yet tested.
