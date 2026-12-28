# Product and scope

## What we are building
Sprue is a Rust application that turns one config file into a custom, installable
OS image with my packages, apps and settings already chosen.

A sprue is the channel metal is poured through to fill a mould. Sprue does the
same for systems: define once, cast identical copies.

Problem: setting up a new machine or VM means installing the same tools by hand,
and every distro has its own image tooling.

## End product
A desktop app, plus a CLI and a TUI with the same features, that lets me:
1. Create or open an image config.
2. Pick the OS, desktop environment, packages, apps and settings.
3. Build an ISO and watch the stages and live log.
4. Boot the result in a VM from the app and run an automatic install test.
5. Write the ISO to USB myself and install it on a real machine.
6. Change one line later and rebuild.

Supported systems when finished: NixOS, Arch Linux, Ubuntu, Fedora Atomic
(immutable) and Windows.

## About the owner and why this matters
- Linux kernel, driver and embedded development. Host is NixOS (Hyprland).
- Busy university student. Keep plans and replies short.
- For own use and for a resume (DevOps and AI-native engineering roles, applying
  January 2027). Must work end to end and be easy to demo. A narrow tool that
  works beats a broad one that half works.

## What already exists, and how Sprue differs
- Packer mostly builds VM and cloud disk images. Sprue builds installer ISOs
  from a distro-independent config and boot-tests them.
- Omarchy (omacom-io/omarchy-iso) is worth studying for the Arch installer and
  its offline package mirror. It builds one opinionated system, Sprue builds
  what the config says.
- goldboot, Cubic, NTLite and BlueBuild cover parts of the problem.
Sprue calls the official build tools. It does not replace them.

## Default image: embedded development
Brave, VS Code (Microsoft build), Git, GCC, an ARM cross-compiler, CMake, GDB,
OpenOCD, a serial terminal. Include firmware, Wi-Fi support, and the user group
and udev rules needed for serial ports and debug probes. The list must be
editable. Desktop environment: Hyprland (decided, see decisions.md).

## Safety
- No passwords, tokens or private keys in any ISO, config or log. The user sets
  the password during install.
- The installer lists disks, and the user chooses and confirms the target
  before anything is erased.
- Unattended install exists only in a separate, clearly named VM test image.
- Ask before running anything as root on my host, and explain why.
- Never write to a USB stick or physical disk yourself.
