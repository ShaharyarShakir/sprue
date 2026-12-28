# sprue-install: interactive installer. TARGET is set by the wrapper.
die() { echo "sprue-install: $*" >&2; exit 1; }

[ "$(id -u)" = 0 ] || die "run with sudo"
[ -d /sys/firmware/efi ] || die "not booted in UEFI mode"
curl -sf --retry 10 --retry-delay 3 --retry-all-errors -o /dev/null \
  https://cache.nixos.org/nix-cache-info || die "no network. Run nmtui first."
mountpoint -q /mnt && die "/mnt is already mounted"

# The disk this installer booted from is never offered.
live=$(findmnt -no SOURCE /iso || true)
live_disk=""
if [ -n "$live" ]; then
  parent=$(lsblk -no PKNAME "$live" | head -n1)
  if [ -n "$parent" ]; then live_disk=/dev/$parent; else live_disk=$live; fi
fi

mapfile -t disks < <(lsblk -dpno NAME,TYPE | awk -v live="$live_disk" '$2 == "disk" && $1 != live && $1 !~ /zram/ { print $1 }')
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

wipefs -aq "$disk"
sgdisk --zap-all "$disk" >/dev/null
sgdisk -n1:0:+1G -t1:ef00 -c1:ESP -n2:0:0 -t2:8300 -c2:nixos "$disk" >/dev/null
udevadm settle
mapfile -t parts < <(lsblk -pnro NAME,TYPE "$disk" | awk '$2 == "part" { print $1 }')
mkfs.fat -F32 -n ESP "${parts[0]}" >/dev/null
mkfs.ext4 -qF -L nixos "${parts[1]}"
udevadm settle
mount "${parts[1]}" /mnt
mkdir -p /mnt/boot
mount -o umask=0077 "${parts[0]}" /mnt/boot

nixos-generate-config --root /mnt
rm /mnt/etc/nixos/configuration.nix
cp --no-preserve=mode "$TARGET"/* /mnt/etc/nixos/
printf '{"username":"%s"}\n' "$username" >/mnt/etc/nixos/local.json
host=$(nix eval --raw --impure --expr '(builtins.fromJSON (builtins.readFile /mnt/etc/nixos/sprue.json)).hostname')

nixos-install --root /mnt --flake "/mnt/etc/nixos#$host" --no-root-passwd --no-channel-copy

echo "Set the password for $username."
until nixos-enter --root /mnt -- /run/current-system/sw/bin/passwd "$username"; do
  echo "Try again."
done
sync
umount -R /mnt || die "installed, but cannot unmount /mnt"
echo "Installed. Remove the installer and reboot."
