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
- Milestone 4 (Arch): installer and VM install test, merged. Arch in the desktop
  app: PR in review. Checked by script in headless sway (2027-01-02): a real root
  build through `pkexec`, cancel of a real root build (stopped in 2 s), and the
  install test, which passed on the 2027-01-01 ISO. The ISO built from the app
  that day was not install-tested. Not clicked by hand.
  The NixOS install test shares code with Arch and has not been rerun since
  (needs ~40 GB free; 25 GB free).
- Arch AUR packages (brave-bin, VS Code): merged. ISO built and booted in
  a VM (2026-12-31); both report their versions. Not started graphically.
  `hyprpolkitagent` now runs in this session, so `pkexec` can prompt.

## Facts checked (2026-12-28)
- crates.io: gpui 0.3.0; gpui-component 1.2.0 depends on `gpui =0.3.0` (aligned). Added via `gpui-kit` 1.2.0.
- GPUI window renders natively on Hyprland from the dev shell (2026-12-29).
- Host: /dev/kvm present, nix 2.34.9, ~55 GB free disk (tight for NixOS builds).

## Open questions
- Graphical session of a built image and real hardware not yet tested.
