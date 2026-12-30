# Sprue

One TOML config in, a custom installable OS image out.

A sprue is the channel metal is poured through to fill a mould. Sprue does the
same for systems: define once, cast identical copies.

## Status

Work in progress.

| Part | State |
| --- | --- |
| NixOS backend: installer ISO and VM install test | works |
| Desktop app (GPUI): image list and editor | works |
| Desktop app: build with stages, live log, cancel, retry | works |
| Desktop app: result, boot in VM, install test | works |
| Desktop app: history, setup check | not yet |
| Arch backend | not yet |
| CLI, TUI | not yet |

## Requirements

- x86_64 Linux with Nix (flakes) and KVM.
- About 40 GB of free disk for a build and its install test.
- Everything else comes from the dev shell.

## Desktop app

    nix develop -c cargo run -p sprue-gui

Create, import, edit, duplicate and delete images. They are saved in
`~/.config/sprue/images/`. Saving rewrites the file, so TOML comments are lost.
**Build ISO** builds the saved image and shows its stages and log. From the
result you can open the ISO folder, boot it in a VM or run the install test.

## Build an ISO

Until the CLI exists, from inside `nix develop`:

    cargo run -p sprue-core --example nixos -- images/embedded.toml

Add `--test` to install the ISO into a blank UEFI virtual machine, reboot it and
check the installed system. Output and logs go to
`~/.local/share/sprue/builds/<name>/`, with a record of tool versions, config
hash and ISO SHA-256.

## Config

[`images/embedded.toml`](images/embedded.toml) is the example, an embedded
development system:

    schema_version = 1
    name = "embedded"
    distro = "nixos"
    desktop = "hyprland"
    hostname = "devbox"
    locale = "en_US.UTF-8"
    timezone = "Asia/Karachi"
    keyboard = "us"

    [install]
    mode = "online"

    [nixos]
    packages = ["git", "gcc", "cmake", "gdb", "openocd"]

Unknown fields are errors. Package names are the distro's own.

## Installing on a machine

Write the ISO to a USB stick yourself, boot it in UEFI mode with Secure Boot
off, connect to the network with `nmtui`, then run `sudo sprue-install`. It
**erases the disk you pick**, after you confirm. It asks for the user name and
password; neither is stored in the config or the ISO.

## Limitations

- NixOS only, with Hyprland only.
- Installing needs a network connection.
- The install test does not check the graphical session, Wi-Fi or real hardware.
- Real hardware is not tested yet.

## Development

    cargo clippy --all-targets -- -D warnings
    cargo test

`crates/core` holds all logic; `gui`, `cli` and `tui` are frontends. See
[`docs/`](docs/). Standard CI runners cannot run the KVM install test.
