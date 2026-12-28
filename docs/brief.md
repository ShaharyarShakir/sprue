# Sprue: complete project brief

This file is the whole context for the project. I should not need to explain it
again anywhere else. Read all of it, then reply with a plan and your questions.
Do not write code until I approve the plan.

## 1. What we are building
Sprue is a Rust application that turns one config file into a custom, installable
OS image with my packages, apps and settings already chosen.

A sprue is the channel metal is poured through to fill a mould. Sprue does the
same for systems: define once, cast identical copies.

Problem: setting up a new machine or VM means installing the same tools by hand,
and every distro has its own image tooling.

## 2. The end product
A desktop app, plus a CLI and a TUI with the same features, that lets me:
1. Create or open an image config.
2. Pick the OS, desktop environment, packages, apps and settings.
3. Build an ISO and watch the stages and live log.
4. Boot the result in a VM from the app and run an automatic install test.
5. Write the ISO to USB myself and install it on a real machine.
6. Change one line later and rebuild.

Supported systems when finished: NixOS, Arch Linux, Ubuntu, Fedora Atomic
(immutable) and Windows.

CLI shape (a proposal, improve it if needed):

    sprue new <name> --distro nixos
    sprue validate images/embedded.toml
    sprue build images/embedded.toml
    sprue test images/embedded.toml
    sprue list

## 3. About me and why this matters
- I do Linux kernel, driver and embedded development. My host is NixOS.
- I am a busy university student. Keep plans and replies short.
- This is for my own use and for my resume (DevOps and AI-native engineering
  roles, applying January 2027). It must work end to end and be easy to demo.
  A narrow tool that works beats a broad one that half works.

## 4. What already exists, and how Sprue differs
- Packer mostly builds VM and cloud disk images. Sprue builds installer ISOs
  from a distro-independent config and boot-tests them.
- Omarchy (omacom-io/omarchy-iso) is worth studying for the Arch installer and
  its offline package mirror. It builds one opinionated system, Sprue builds
  what the config says.
- goldboot, Cubic, NTLite and BlueBuild cover parts of the problem.
Sprue calls the official build tools. It does not replace them.

## 5. Decisions already made
- Language: Rust. Desktop UI: GPUI with gpui-component.
- Desktop app first. CLI and TUI follow on the same core.
- TUI: ratatui + crossterm. CLI: clap.
- Start with NixOS, then Arch.
- Online installs first. The config must allow offline installs later.
- Test in VMs. The same release ISO must install on real machines.
- v1 is x86_64 and UEFI, without Secure Boot.

## 6. Architecture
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
tracing. Say why if you choose differently.

GPUI recently moved to its own repository with a new crates.io release, and
gpui-component changes often. Check current docs, and make sure both resolve to
the same GPUI source and version. Do not rely on memory for any tool here.

## 7. Config
TOML with `schema_version`. Unknown fields are errors. Illustrative only:

    schema_version = 1
    name = "embedded"
    distro = "nixos"
    desktop = "ASK-ME"
    hostname = "devbox"
    locale = "en_US.UTF-8"
    timezone = "Asia/Karachi"
    keyboard = "us"

    [install]
    mode = "online"

    [nixos]
    packages = ["git", "gcc", "cmake", "gdb", "openocd", "brave", "vscode"]

Package names differ between distros, so keep packages in per-distro tables.
Do not build a name-translation layer unless I ask.

## 8. Default image: embedded development
Brave, VS Code (Microsoft build), Git, GCC, an ARM cross-compiler, CMake, GDB,
OpenOCD, a serial terminal. Include firmware, Wi-Fi support, and the user group
and udev rules needed for serial ports and debug probes. The list must be
editable. Ask me which desktop environment.

## 9. Desktop app
- Image list: open, create, duplicate, delete with confirmation.
- Editor: distro, desktop, packages, settings, live validation.
- Build: stages, live log, cancel, retry.
- Result: ISO path, size, SHA-256, open folder, boot in VM, run install test.
- History: past builds and their logs.
- Setup check: which required tools are missing and how to get them.
The window must stay responsive during a build.

## 10. Backends, in order
NixOS:
- Generate a flake and modules from the config. Keep a flake lock.
- Build with `nixos-rebuild build-image`. Check the image variants in the docs.
- Allow unfree packages only where needed.

Arch:
- Apply the config to a copy of an archiso profile.
- Run `mkarchiso` in a privileged Arch container.
- `brave-bin` and `visual-studio-code-bin` come from the AUR. Build them as a
  non-root user into a local repo. Show me the PKGBUILDs first.
- Make the installed system match the config, not only the live system.
- Offer a pinned package archive date for repeatable builds.

Ubuntu (later): autoinstall with cloud-init, repack with xorriso.

Fedora Atomic (later): generate a bootc Containerfile, build with Podman, make
install media with `image-builder` (bootc-image-builder was merged into it).

Windows (last): autounattend.xml, silent installers or winget at first login,
drivers and files with wimlib. Some changes need DISM in a Windows VM. I supply
the official Windows ISO. Never bypass licensing or activation.

## 11. Safety
- No passwords, tokens or private keys in any ISO, config or log. The user sets
  the password during install.
- The installer lists disks, and the user chooses and confirms the target
  before anything is erased.
- Unattended install exists only in a separate, clearly named VM test image.
- Ask before running anything as root on my host, and explain why.
- Never write to a USB stick or physical disk yourself.

## 12. Testing
- Unit tests for config parsing and file generation.
- Install test per distro: build, boot in QEMU/KVM with UEFI, install to a blank
  virtual disk, reboot, check that the listed programs exist.
- A milestone is done only when its test passes and you show the output. If
  something cannot be tested, say so.
- I will test one real machine myself. Give me a short checklist for it.

## 13. Milestones
1. Workspace, Nix dev shell, config, core events.
2. NixOS backend with a passing install test.
3. Desktop app on NixOS. This is the first demo.
4. Arch backend, available in the app, with a passing install test.
5. CLI.
6. TUI.
7. CI, README, screenshots, a short demo script. State what CI cannot test.
8. Ubuntu.
9. Fedora Atomic.
10. Windows.
11. Offline installs.

Milestones 1 to 4 and 7 matter most for January. If time runs short, say so and
propose what to cut.

## 14. How to work with me
- First reply: a plan of one page or less, your questions, and the risks.
- Stop after each milestone and wait for me.
- Say when something is unclear. Come back with a plan before big changes.
- Small, focused commits.
- Run at most two parallel sessions or agents, to save my Pro usage.

## 15. Split the context into small files
Do this first, after I approve the plan, so sessions do not load this whole
brief every time. Create these files (empty, or with just a title, where there
is nothing to put in yet):

- `CLAUDE.md`: under 60 lines. What Sprue is, the hard rules (safety, how to
  work), and an index saying when to read each file below.
- `docs/product.md`: end product and scope
- `docs/architecture.md`: core, frontends, config
- `docs/backends/nixos.md`, `arch.md`, `ubuntu.md`, `fedora.md`, `windows.md`
- `docs/desktop-app.md`, `docs/cli.md`, `docs/tui.md`
- `docs/testing.md`
- `docs/roadmap.md`: milestones
- `docs/status.md`: what works, what is next, open questions
- `docs/decisions.md`: decisions and why

Then:
- Move the content of this brief into those files without dropping anything,
  and keep this file as `docs/brief.md`, not read unless I ask.
- In `CLAUDE.md`, name files as plain paths. Do not use `@` imports, because
  those load the files into every session.
- Each session: read `CLAUDE.md` and `docs/status.md`, then only the files the
  task needs.
- Update `docs/status.md` before you stop. When I change a decision, update the
  file it belongs to.

## 16. Git, pull requests and parallel work
Hard rules. Copy them into `CLAUDE.md`.

- Never merge anything into `main`. Never commit or push to `main`. Never
  force-push to it. Do not run `gh pr merge` or turn on auto-merge.
- You only push your own branch and open a pull request on GitHub. I review and
  merge every PR myself.
- I work in T3 Code. Do each parallel task in its own git worktree and branch,
  using T3 Code's worktree feature. If you cannot create one yourself, tell me
  which threads to start and give me the first message for each.
- One task, one worktree, one branch, one PR. Keep PRs small.
- Run tasks in parallel only if they do not depend on unmerged work and do not
  edit the same files. Merge-order matters: say it in the PR description.
- Start new work from an up-to-date `main`. After I merge, rebase your open
  branches if needed.
- Each PR says what changed, how it was tested, and what was not tested.
- To avoid conflicts in `docs/status.md`, edit only the lines for your own task.
- The first PR is the docs split and `CLAUDE.md`, then the workspace skeleton
  with the core interfaces. Wait for me to merge these before parallel work.
- Also add `.claude/settings.json` with deny rules for `gh pr merge` and for
  pushing to `main`.
