---
title: Installing on a machine
description: Put the ISO on a USB stick and install.
---

:::danger
The installer **erases the disk you pick**, after you confirm.
:::

1. Write the ISO to a USB stick yourself. Sprue never writes to physical disks.
2. Boot it in UEFI mode with Secure Boot off.
3. Connect to the network with `nmtui`.
4. Run `sudo sprue-install`.

The installer asks for the user name and password; neither is stored in the
config or the ISO.

:::caution
Installation on real hardware has not been tested yet.
:::
