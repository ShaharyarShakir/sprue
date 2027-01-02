---
title: Getting started
description: What you need and how to build your first ISO.
---

Setting up a new machine means installing the same tools by hand. With Sprue you
list the desktop, packages and settings once, build an ISO, and install the same
system again and again. Sprue calls the official build tools; it does not replace
them.

## Requirements

- x86_64 Linux with Nix (flakes) and KVM.
- About 40 GB of free disk for a build and its install test.
- For Arch images: Podman, and a running polkit agent, because the build asks for
  root.
- Everything else comes from the dev shell.

## Open the app

```sh
git clone https://github.com/ShaharyarShakir/sprue
cd sprue
nix develop -c cargo run -p sprue-gui
```

## Build without the app

Until the CLI exists, from inside `nix develop`:

```sh
cargo run -p sprue-core --example nixos -- images/embedded.toml
```

Add `--test` to install the ISO into a blank virtual machine and check it (see
[Testing](../testing/)). Output and logs go to
`~/.local/share/sprue/builds/<name>/`.
