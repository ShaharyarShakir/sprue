---
title: Config file
description: The TOML file that describes an image.
---

One TOML file describes one image. This is `images/embedded.toml`, an embedded
development system:

```toml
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

# Nixpkgs attribute names (nixos-26.11).
[nixos]
packages = ["git", "gcc", "gcc-arm-embedded", "cmake", "gdb", "openocd", "minicom", "brave", "vscode"]
```

| Field | Meaning |
| --- | --- |
| `schema_version` | Must be `1`. |
| `name` | Letters, digits, `-` and `_`; at most 64. |
| `distro` | `nixos` or `arch`. |
| `desktop` | `hyprland` only. |
| `hostname` | A valid hostname. |
| `locale`, `timezone`, `keyboard` | For example `en_US.UTF-8`, `Asia/Karachi`, `us`. |
| `install.mode` | `online` only for now. |
| `[arch] aur` | AUR packages: `brave-bin` and `visual-studio-code-bin` only. |

Unknown fields are errors. Package names are the distro's own, in that distro's
table; Sprue does not translate names between distros. The only unfree NixOS
packages allowed are Brave and VS Code.
