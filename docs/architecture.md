# Architecture

Cargo workspace:
- `crates/core`: all logic. Config, backends, job runner, progress events, logs,
  cancellation, artifacts, VM testing.
- `crates/gui`: GPUI desktop app.
- `crates/cli`, `crates/tui`.
- `images/`: example configs.
- `docs/`: architecture, roadmap, status.

Rules:
- Frontends contain no build logic. Anything one can do, core exposes.
- One `Backend` trait per OS: check requirements, prepare, build, test.
- Jobs run off the UI thread and emit typed events: stage, log line, error,
  finished.
- Pass arguments to processes directly. Never build shell strings from config
  values.
- Errors name the failed step and the full log file.
- Build output goes to its own directory, never into the source tree.
- Record tool versions, config hash and ISO SHA-256 for each build.
- Verify checksums and signatures of downloaded base images.

Suggested crates: serde, toml, tokio, anyhow or thiserror, reqwest, sha2,
tracing. Say why if choosing differently.

GPUI recently moved to its own repository with a new crates.io release, and
gpui-component changes often. Check current docs, and make sure both resolve to
the same GPUI source and version. Do not rely on memory for any tool here.

## Config
TOML with `schema_version`. Unknown fields are errors. Illustrative only:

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
    packages = ["git", "gcc", "cmake", "gdb", "openocd", "brave", "vscode"]

Package names differ between distros, so keep packages in per-distro tables.
Do not build a name-translation layer unless asked.
Online installs first; the config must allow offline installs later.
v1 is x86_64 and UEFI, without Secure Boot.
