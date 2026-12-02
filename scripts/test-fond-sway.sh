#!/usr/bin/env bash
# Test de bout en bout du fond parallax (LNX-20) sur un vrai compositeur Wayland, sans écran :
# sway sans affichage (backend headless), GPU logiciel (llvmpipe), pointeur virtuel.
# Paquets (Ubuntu) : sway grim mesa-vulkan-drivers.
#
# Usage : scripts/test-fond-sway.sh <dossier-cible-cargo> <modèle.onnx> <dossier-de-sortie>
#   (les binaires phasma-shell et examples/pointeur_virtuel doivent être compilés dans le dossier cible)
set -euo pipefail
target=$1 model=$2 out=$3
mkdir -p "$out"
run=$(mktemp -d)
chmod 700 "$run"
export XDG_RUNTIME_DIR=$run
printf 'output HEADLESS-1 mode 1280x720\n' > "$run/sway.cfg"
cleanup() { kill $(jobs -p) 2>/dev/null || true; }
trap cleanup EXIT

WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$run/sway.cfg" > "$out/sway.log" 2>&1 &
for _ in $(seq 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY=wayland-1

mkfifo "$run/pointeur"
"$target/examples/pointeur_virtuel" 1280 720 < "$run/pointeur" > "$out/pointeur.log" 2>&1 &
exec 3> "$run/pointeur"
echo "640 360" >&3

"$target/phasma-shell" wallpaper crates/phasma-depth/tests/fixtures/scene.png --model "$model" \
  > "$out/fond.log" 2>&1 &
fond=$!
# Attendre la première image (calcul de profondeur compris).
for _ in $(seq 120); do
  grim "$out/centre.png" 2>/dev/null && "$target/examples/verifier_capture" balle "$out/centre.png" && break
  kill -0 $fond 2>/dev/null || { cat "$out/fond.log"; exit 1; }
  sleep 0.5
done
"$target/examples/verifier_capture" balle "$out/centre.png" || { echo "KO fond jamais affiché"; cat "$out/fond.log"; exit 1; }
sleep 1
grim "$out/centre.png"
echo "0 0" >&3; sleep 2; grim "$out/haut-gauche.png"
echo "1280 720" >&3; sleep 2; grim "$out/bas-droite.png"
echo "640 360" >&3; sleep 2; grim "$out/retour.png"
"$target/examples/verifier_capture" parallax "$out/centre.png" "$out/haut-gauche.png" "$out/bas-droite.png" "$out/retour.png"
