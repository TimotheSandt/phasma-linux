#!/usr/bin/env bash
# Démarre l'ISO PHASMA dans une VM (KVM, UEFI) et vérifie la session live (LNX-102) :
# - la VM démarre et affiche quelque chose (dernière capture pas d'une seule couleur) ;
# - rien n'est écrit sur le disque sans question (l'installateur de Pop!_OS attend l'utilisateur).
# L'installation elle-même et le premier démarrage du système installé ne sont pas faits ici
# (voir docs/GAPS.md).
#
# Usage : scripts/test-iso-vm.sh <phasma.iso> <dossier-de-sortie> [<minutes>]
set -euo pipefail
iso=$1 out=$2 minutes=${3:-6}
mkdir -p "$out"
work=$(mktemp -d)
trap 'kill "$vm" 2> /dev/null || true; rm -rf "$work"' EXIT
qemu-img create -q -f qcow2 "$work/disque.qcow2" 40G
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$work/vars.fd"
qemu-system-x86_64 -enable-kvm -cpu host -smp 2 -m 6144 \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file="$work/vars.fd" \
  -cdrom "$iso" -drive file="$work/disque.qcow2",if=virtio \
  -display none -vga virtio -serial file:"$out/serie.log" \
  -monitor unix:"$work/moniteur.sock",server,nowait &
vm=$!
for i in $(seq 1 $((minutes * 2))); do
  sleep 30
  kill -0 "$vm" 2> /dev/null || { echo "KO la VM s'est arrêtée"; exit 1; }
  echo "screendump $work/ecran.ppm" | socat - UNIX-CONNECT:"$work/moniteur.sock" > /dev/null || true
  [ -s "$work/ecran.ppm" ] && pnmtopng "$work/ecran.ppm" > "$out/ecran-$(printf %02d "$i").png"
done
echo "quit" | socat - UNIX-CONNECT:"$work/moniteur.sock" > /dev/null || true
last=$(ls "$out"/ecran-*.png 2> /dev/null | sort | tail -1)
[ -n "$last" ] || { echo "KO aucune capture, la VM n'a pas démarré (KVM ?)"; exit 1; }
colors=$(pngtopnm "$last" | ppmhist -noheader | wc -l)
echo "Couleurs sur $last : $colors"
[ "$colors" -gt 50 ] || { echo "KO écran uni à la fin du démarrage"; exit 1; }
used=$(qemu-img info --output=json "$work/disque.qcow2" | python3 -c "import sys, json; print(json.load(sys.stdin)['actual-size'])")
echo "Disque de la VM : $used octets écrits"
[ "$used" -lt 50000000 ] || { echo "KO le disque a été écrit sans question"; exit 1; }
echo "OK ISO : la session live démarre, le disque reste vide"
