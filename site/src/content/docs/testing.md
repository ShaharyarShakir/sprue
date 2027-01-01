---
title: Testing
description: What the tests cover and what they do not.
---

```sh
cargo clippy --all-targets -- -D warnings
cargo test
```

## Install test

The NixOS install test boots the release ISO in QEMU/KVM with UEFI, answers the
installer's prompts over a serial console, reboots from the virtual disk, logs in
and checks the packages, services and groups. It needs about 40 GB free.

```sh
cargo run -p sprue-core --example nixos -- images/embedded.toml --test
```

## Not covered

- The graphical session, Wi-Fi and real hardware.
- Standard CI runners cannot run the KVM install test.
