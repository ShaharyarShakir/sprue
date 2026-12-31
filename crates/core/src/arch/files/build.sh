#!/usr/bin/env bash
# Runs as root inside an archlinux container, with the build's work directory
# at /work. No config value is ever interpolated into this script.
set -euo pipefail

# Keep the output readable by the host user, also after a failure.
trap 'chown -R --reference=/work /work/out' EXIT

# The host user cannot signal a root process: cancel arrives as a file.
( while [ ! -e /work/cancel ]; do sleep 1; done; kill -TERM -- -1 ) &

pacman -Syu --noconfirm --needed archiso
cp -r /usr/share/archiso/configs/releng /tmp/profile
# One name per line; duplicates of releng's own packages are fine.
cat /work/profile/packages >>/tmp/profile/packages.x86_64
sed -i 's/^iso_name=.*/iso_name="sprue"/' /tmp/profile/profiledef.sh

mkarchiso -v -r -w /tmp/work -o /work/out /tmp/profile
pacman -Q archiso >/work/out/versions
