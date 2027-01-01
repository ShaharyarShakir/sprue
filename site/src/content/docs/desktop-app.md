---
title: Desktop app
description: Create images, build them and test the result.
---

```sh
nix develop -c cargo run -p sprue-gui
```

- **Images:** create, import, edit, duplicate and delete. They are saved in
  `~/.config/sprue/images/`. Saving rewrites the file, so TOML comments are lost.
- **Build ISO:** builds the saved image and shows its stages and log.
- **Result:** open the ISO folder, boot it in a VM or run the install test.
- **History:** past builds and their logs.
- **Setup check:** which host tools are missing.

## Launcher icon

From the repository root:

```sh
install -Dm644 assets/sprue.svg ~/.local/share/icons/hicolor/scalable/apps/sprue.svg
install -Dm644 assets/sprue.desktop ~/.local/share/applications/sprue.desktop
```

The launcher entry runs `sprue-gui` from your `PATH`.
