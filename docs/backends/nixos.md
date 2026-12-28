# NixOS backend (first)
- Code: `crates/core/src/nixos/`. The `.nix` and installer files in `files/` are
  static; config values reach Nix only through `sprue.json`.
- nixpkgs `nixos-26.11`. ISO: `system.build.images.iso-installer` (the variant
  `nixos-rebuild build-image` uses).
- Lock file is kept in the build dir (`~/.local/share/sprue/builds/<name>/flake/`)
  and copied onto the installed system.
- The system is evaluated before the ISO build, so bad package names fail early.
- Unfree: only Brave and VS Code.
- Desktop: hyprland only, greetd + tuigreet. Installer: `sudo sprue-install`.

Build and install-test (until the CLI exists), inside `nix develop`:

    cargo run -p sprue-core --example nixos -- images/embedded.toml --test
