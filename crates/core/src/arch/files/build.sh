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

# AUR packages: makepkg refuses root, so build as a throwaway user into a local
# repo. They only unpack release binaries, so no build dependencies are needed.
if [ -s /work/profile/aur ]; then
    pacman -S --noconfirm --needed base-devel git
    useradd -m builder
    install -d -o builder /tmp/repo
    while read -r name commit; do
        runuser -u builder -- git clone "https://aur.archlinux.org/$name.git" "/tmp/repo/$name"
        runuser -u builder -- git -C "/tmp/repo/$name" checkout --detach "$commit"
        (cd "/tmp/repo/$name" && runuser -u builder -- env PKGDEST=/tmp/repo makepkg --nodeps)
    done </work/profile/aur
    repo-add /tmp/repo/sprue.db.tar.gz /tmp/repo/*.pkg.tar.*
    # Used to build the image only; it is not copied into it.
    printf '\n[sprue]\nSigLevel = Optional TrustAll\nServer = file:///tmp/repo\n' >>/tmp/profile/pacman.conf
fi

mkarchiso -v -r -w /tmp/work -o /work/out /tmp/profile
pacman -Q archiso >/work/out/versions
for f in /tmp/repo/*.pkg.tar.*; do
    [ -e "$f" ] && pacman -Qp "$f" >>/work/out/versions
done
true
