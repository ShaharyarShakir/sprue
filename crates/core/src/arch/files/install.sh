#!/usr/bin/env bash
# sprue-install: interactive installer, run as root on the live system. What to
# install is read from $SHARE; nothing from the config is part of this script.
set -Eeuo pipefail
SHARE=/usr/local/share/sprue

die() { echo "sprue-install: $*" >&2; exit 1; }
trap 'echo "sprue-install: failed at line $LINENO: $BASH_COMMAND" >&2' ERR

[ "$(id -u)" = 0 ] || die "run as root"
[ -d /sys/firmware/efi ] || die "not booted in UEFI mode"
curl -sf --retry 10 --retry-delay 3 --retry-all-errors -o /dev/null \
  https://archlinux.org/ || die "no network. Wi-Fi: run iwctl first."
mountpoint -q /mnt && die "/mnt is already mounted"

# The medium this installer booted from is never offered. It is found by its
# mount, and by UUID for when the system was copied to RAM.
uuid=$(sed -n 's/.*archisosearchuuid=\([^ ]*\).*/\1/p' /proc/cmdline)
live_parts=$(findmnt -no SOURCE /run/archiso/bootmnt || true)
if [ -n "$uuid" ]; then
  live_parts+=$'\n'$(lsblk -pnro NAME,UUID | awk -v u="$uuid" '$2 == u { print $1 }')
fi
live_disks=""
for part in $live_parts; do
  parent=$(lsblk -dno PKNAME "$part" | head -n1)
  if [ -n "$parent" ]; then live_disks+=" /dev/$parent"; else live_disks+=" $part"; fi
done

mapfile -t disks < <(lsblk -dpno NAME,TYPE | awk -v live="$live_disks " \
  '$2 == "disk" && index(live, " " $1 " ") == 0 && $1 !~ /zram/ { print $1 }')
[ "${#disks[@]}" -gt 0 ] || die "no disk found"
echo "Disks:"
lsblk -dpo NAME,SIZE,MODEL,SERIAL "${disks[@]}"

read -rp "Disk to install to (full path): " disk
printf '%s\n' "${disks[@]}" | grep -qxF -- "$disk" || die "'$disk' is not in the list"
[ -z "$(lsblk -no MOUNTPOINTS "$disk" | tr -d '[:space:]')" ] || die "$disk is in use"
read -rp "Type ERASE to destroy everything on $disk: " answer
[ "$answer" = ERASE ] || die "not confirmed, nothing changed"

read -rp "New user name: " username
[[ $username =~ ^[a-z_][a-z0-9_-]{0,30}$ && $username != root ]] || die "invalid user name"

hostname=$(<"$SHARE/hostname")
locale=$(<"$SHARE/locale")
timezone=$(<"$SHARE/timezone")
keyboard=$(<"$SHARE/keyboard")
[ -f "/usr/share/zoneinfo/$timezone" ] || die "unknown time zone '$timezone'"

wipefs -aq "$disk"
sgdisk --zap-all "$disk" >/dev/null
sgdisk -n1:0:+1G -t1:ef00 -c1:ESP -n2:0:0 -t2:8300 -c2:arch "$disk" >/dev/null
udevadm settle
mapfile -t parts < <(lsblk -pnro NAME,TYPE "$disk" | awk '$2 == "part" { print $1 }')
mkfs.fat -F32 -n ESP "${parts[0]}" >/dev/null
mkfs.ext4 -qF -L arch "${parts[1]}"
udevadm settle
mount "${parts[1]}" /mnt
mkdir -p /mnt/boot /mnt/etc
mount -o umask=0077 "${parts[0]}" /mnt/boot

# Read by mkinitcpio while the kernel is installed.
printf 'KEYMAP=%s\nXKBLAYOUT=%s\n' "$keyboard" "$keyboard" >/mnt/etc/vconsole.conf

# Keys and mirrors are set up by services that may still be running.
systemctl start pacman-init.service
systemctl start reflector.service || true
grep -q '^Server' /etc/pacman.d/mirrorlist ||
  echo 'Server = https://geo.mirror.pkgbuild.com/$repo/os/$arch' >>/etc/pacman.d/mirrorlist

conf=$(mktemp)
cp /etc/pacman.conf "$conf"
# The AUR packages built with the image.
if [ -d "$SHARE/repo" ]; then
  printf '\n[sprue]\nSigLevel = Optional TrustAll\nServer = file://%s/repo\n' "$SHARE" >>"$conf"
fi
mapfile -t packages <"$SHARE/packages"
pacstrap -C "$conf" -K /mnt "${packages[@]}"

genfstab -U /mnt >>/mnt/etc/fstab
echo "$hostname" >/mnt/etc/hostname
ln -sf "/usr/share/zoneinfo/$timezone" /mnt/etc/localtime
awk -v l="#$locale" '$1 == l { sub(/^#/, "") } 1' /mnt/etc/locale.gen >/tmp/locale.gen
cp /tmp/locale.gen /mnt/etc/locale.gen
awk -v l="$locale" '$1 == l { found = 1 } END { exit !found }' /mnt/etc/locale.gen ||
  die "unknown locale '$locale'"
echo "LANG=$locale" >/mnt/etc/locale.conf
arch-chroot /mnt locale-gen
arch-chroot /mnt hwclock --systohc

mkdir -p /mnt/etc/xdg/hypr /mnt/etc/greetd /mnt/etc/sprue
sed "s/kb_layout  = \"us\"/kb_layout  = \"$keyboard\"/" /mnt/usr/share/hypr/hyprland.lua \
  >/mnt/etc/xdg/hypr/hyprland.lua
grep -qF "kb_layout  = \"$keyboard\"" /mnt/etc/xdg/hypr/hyprland.lua ||
  die "cannot set the keyboard layout in the Hyprland config"
cat >/mnt/etc/greetd/config.toml <<'CONF'
[terminal]
vt = 1

[default_session]
command = "tuigreet --time --cmd start-hyprland"
user = "greeter"
CONF
printf '[zram0]\n' >/mnt/etc/systemd/zram-generator.conf
cp "$SHARE/wanted" /mnt/etc/sprue/packages
arch-chroot /mnt systemctl enable NetworkManager.service greetd.service

# plugdev is the group of openocd's udev rules; uucp owns serial ports.
arch-chroot /mnt groupadd -rf plugdev
arch-chroot /mnt useradd -m -G wheel,uucp,plugdev "$username"
echo '%wheel ALL=(ALL:ALL) ALL' >/mnt/etc/sudoers.d/10-wheel
chmod 440 /mnt/etc/sudoers.d/10-wheel
arch-chroot /mnt passwd -l root >/dev/null

arch-chroot /mnt bootctl --variables=yes install
root_uuid=$(blkid -s UUID -o value "${parts[1]}")
mkdir -p /mnt/boot/loader/entries
printf 'default arch.conf\ntimeout 3\n' >/mnt/boot/loader/loader.conf
cat >/mnt/boot/loader/entries/arch.conf <<CONF
title Arch Linux
linux /vmlinuz-linux
initrd /initramfs-linux.img
options root=UUID=$root_uuid rw
CONF

echo "Set the password for $username."
until arch-chroot /mnt passwd "$username"; do
  echo "Try again."
done
sync
umount -R /mnt || die "installed, but cannot unmount /mnt"
echo "Installed. Remove the installer and reboot."
