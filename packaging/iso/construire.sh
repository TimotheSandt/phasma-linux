#!/usr/bin/env bash
# ISO d'installation PHASMA (LNX-102, jalon L10) : l'ISO officielle de Pop!_OS 26.04, dont le
# système (squashfs) reçoit les paquets PHASMA et perd Flatpak (retours de l'ISO du 2026-12-10).
# L'installateur, le démarrage et le reste de Pop!_OS ne changent pas.
# En root (mount, chroot), avec squashfs-tools et xorriso, et le réseau (apt dans le chroot).
#
# Usage : packaging/iso/construire.sh <pop-os.iso> <dossier-des-paquets> <sortie.iso>
set -euo pipefail
src=$(realpath "$1") debs=$(realpath "$2") out=$(realpath -m "$3")
here=$(dirname "$(realpath "$0")")
work=$(mktemp -d -p "${TMPDIR:-/var/tmp}" phasma-iso.XXXXXX)
root=$work/root
mounted=()
cleanup() {
  for ((i = ${#mounted[@]} - 1; i >= 0; i--)); do umount -l "${mounted[i]}" || true; done
  rm -rf --one-file-system "$work"
}
trap cleanup EXIT

# Le dossier du système vient du menu de démarrage (son nom change à chaque construction).
xorriso -osirrox on -indev "$src" -extract /boot/grub/grub.cfg "$work/grub.cfg" 2> /dev/null
live=$(grep -o 'rd\.live\.dir=[^ ]*' "$work/grub.cfg" | head -1 | cut -d= -f2)
[ -n "$live" ] || { echo "dossier du système introuvable dans grub.cfg" >&2; exit 1; }
echo "Système de l'ISO : $live/filesystem.squashfs"
xorriso -osirrox on -indev "$src" -extract "$live/filesystem.squashfs" "$work/fs.sqfs" 2> /dev/null
comp=$(unsquashfs -s "$work/fs.sqfs" | sed -n 's/^Compression //p')
unsquashfs -q -d "$root" "$work/fs.sqfs"
rm "$work/fs.sqfs"

for d in dev dev/pts proc sys; do
  mount --bind "/$d" "$root/$d"
  mounted+=("$root/$d")
done
# Réseau pour apt, sans toucher au résolveur du système installé.
mv "$root/etc/resolv.conf" "$work/resolv.conf.orig" 2> /dev/null || true
cp -L /etc/resolv.conf "$root/etc/resolv.conf"
# Aucun service lancé dans le chroot.
printf '#!/bin/sh\nexit 101\n' > "$root/usr/sbin/policy-rc.d"
chmod +x "$root/usr/sbin/policy-rc.d"
mkdir -p "$root/tmp/phasma-debs"
cp "$debs"/phasma*.deb "$root/tmp/phasma-debs/"
install -m 0755 "$here/chroot.sh" "$root/tmp/phasma-chroot.sh"
chroot "$root" env -u TMPDIR /tmp/phasma-chroot.sh

rm -rf "$root/tmp/phasma-debs" "$root/tmp/phasma-chroot.sh" "$root/usr/sbin/policy-rc.d"
rm -f "$root/etc/resolv.conf"
[ ! -e "$work/resolv.conf.orig" ] && [ ! -L "$work/resolv.conf.orig" ] || mv "$work/resolv.conf.orig" "$root/etc/resolv.conf"
for ((i = ${#mounted[@]} - 1; i >= 0; i--)); do umount "${mounted[i]}"; done
mounted=()

# Liste des paquets et taille, comme l'ISO d'origine (l'installateur s'en sert).
mkdir -p "$work/iso"
chroot "$root" dpkg-query -W --showformat='${Package}\t${Version}\n' > "$work/iso/filesystem.manifest"
du -sx --block-size=1 "$root" | cut -f1 > "$work/iso/filesystem.size"
mksquashfs "$root" "$work/iso/filesystem.squashfs" -noappend -comp "$comp" -quiet
rm -rf --one-file-system "$root"

# Empreintes : md5sum.txt de l'ISO, mis à jour pour les fichiers remplacés.
xorriso -osirrox on -indev "$src" -extract /md5sum.txt "$work/md5sum.txt" 2> /dev/null
chmod u+w "$work/md5sum.txt"
for f in filesystem.squashfs filesystem.manifest filesystem.size; do
  sum=$(md5sum "$work/iso/$f" | cut -d' ' -f1)
  sed -i "s|^[0-9a-f]*  \.$live/$f\$|$sum  .$live/$f|" "$work/md5sum.txt"
done

# Même démarrage (BIOS et UEFI, même nom de volume que le menu attend), système remplacé.
rm -f "$out"
xorriso -indev "$src" -outdev "$out" -boot_image any replay \
  -map "$work/iso/filesystem.squashfs" "$live/filesystem.squashfs" \
  -map "$work/iso/filesystem.manifest" "$live/filesystem.manifest" \
  -map "$work/iso/filesystem.size" "$live/filesystem.size" \
  -map "$work/md5sum.txt" /md5sum.txt
ls -lh "$out"
