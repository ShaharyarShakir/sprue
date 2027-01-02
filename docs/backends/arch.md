# Arch backend (second)
- Apply the config to a copy of an archiso profile.
- Run `mkarchiso` in a privileged Arch container (Podman by default), as root:
  `pkexec podman run`. Rootless fails (pacstrap cannot mount `/dev`).
  Without a polkit agent in the session `pkexec` fails with 127.
  `SPRUE_ROOT_HELPER` replaces `pkexec`. Cancel is a flag file in the work dir.
- Try: `nix develop -c cargo run -p sprue-core --example arch -- images/embedded-arch.toml [--test]`
- `brave-bin` and `visual-studio-code-bin` come from the AUR (`[arch] aur`),
  built as a non-root user into a local repo. Each is pinned to a reviewed
  commit in `arch/mod.rs`; show the owner the new PKGBUILD before moving a pin.
  The installer installs them from a local repo on the ISO; the installed
  system does not update them.
- Make the installed system match the config, not only the live system.
- Offer a pinned package archive date for repeatable builds.
- Study omacom-io/omarchy-iso for installer and offline mirror ideas.
