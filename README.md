<p align="center">
  <img src="assets/sprue.svg" width="128" alt="Sprue icon">
</p>

<h1 align="center">Sprue</h1>

<p align="center">
  <b>Build your own NixOS installer ISO from one TOML file.</b><br>
  A desktop app in Rust that builds the image, boots it in a VM and tests that it installs.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT licence">
  <img src="https://img.shields.io/badge/Rust-2021-orange?logo=rust" alt="Rust 2021">
  <img src="https://img.shields.io/badge/host-x86__64%20Linux-lightgrey?logo=linux&logoColor=white" alt="x86_64 Linux">
</p>

<p align="center">
  <img src="docs/screenshots/editor.png" width="800" alt="Sprue desktop app editing an image: sidebar of images, config cards and a Build ISO button">
</p>

Setting up a new machine means installing the same tools by hand. With Sprue you
list the desktop, packages and settings once, build an ISO, and install the same
system again and again. It calls the official build tools and does not replace
them.

A sprue is the channel metal is poured through to fill a mould: define once, cast
identical copies.

- **One config file** for the distro, desktop, packages, locale and keyboard.
- **Automatic install test:** installs the ISO into a blank UEFI VM, reboots and
  checks the system.
- **A record of every build:** tool versions, config hash and ISO SHA-256.
- **No secrets in the image:** the installer asks for the password, and asks
  before it erases a disk.

## Status

Work in progress.

| Part | State |
| --- | --- |
| NixOS backend: installer ISO and VM install test | works |
| Desktop app (GPUI): images, build, result, history, setup check | works |
| Arch backend: installer ISO with AUR packages, VM install test, in the app | works |
| CLI, TUI | not yet |
| Ubuntu, Fedora Atomic, Windows | planned |

## Requirements

- x86_64 Linux with Nix (flakes) and KVM.
- About 40 GB of free disk for a build and its install test.
- For Arch images: Podman, and a running polkit agent, because the build asks for
  root.
- Everything else comes from the dev shell.

## Desktop app

    nix develop -c cargo run -p sprue-gui

Create, import, edit, duplicate and delete images. They are saved in
`~/.config/sprue/images/`. Saving rewrites the file, so TOML comments are lost.
**Build ISO** builds the saved image and shows its stages and log. From the
result you can open the ISO folder, boot it in a VM or run the install test.
**History** lists past builds and their logs; **Setup check** shows which host
tools are missing.

To show the icon in your launcher and taskbar:

    install -Dm644 assets/sprue.svg ~/.local/share/icons/hicolor/scalable/apps/sprue.svg
    install -Dm644 assets/sprue.desktop ~/.local/share/applications/sprue.desktop

The launcher entry runs `sprue-gui` from your `PATH`.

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

## Docs site

    cd site && pnpm install && pnpm dev

## Licence

[MIT](LICENSE)
