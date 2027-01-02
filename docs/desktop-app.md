# Desktop app (GPUI + gpui-component)
- Image list: open, create, duplicate, delete with confirmation.
- Editor: distro, desktop, packages, AUR packages (Arch), settings, live validation.
- Build: stages, live log, cancel, retry.
- Result: ISO path, size, SHA-256, open folder, boot in VM, run install test.
- History: past builds and their logs. Each job saves `logs/<start>.json`
  beside its log; older jobs show no result.
- Setup check: which required tools are missing and how to get them, per distro.
The window must stay responsive during a build.

Images are stored in `$XDG_CONFIG_HOME/sprue/images/<name>.toml`
(`core::images`). Saving rewrites the file, so comments are not kept.

Run: `nix develop -c cargo run -p sprue-gui`. GPUI loads the Vulkan and Wayland
libraries at run time, so use the dev shell.

## Look
One dark theme, `crates/gui/src/theme.json`, in the colours of `assets/sprue.svg`.
Shared layout is in `ui.rs`.

To script the real window (debug builds only), build with `--features driver`
and send commands such as `click label:Save` with `GPUI_KIT_DRIVER=stdin`.
GPUI cannot take screenshots on Linux: run it in a headless `sway` and use
`grim`.
