#!/usr/bin/env bash
# Test de la veille en courbes de niveau (VR2, LNX-78) sur sway sans écran, avec le fond de la
# scène de test (balle rouge au premier plan) et l'accueil :
# - le fond écrit les contours de ses couches ($XDG_RUNTIME_DIR/phasma-veille.png) ;
# - `phasma-shell sleep` : l'écran devient noir, sauf les contours et l'heure ; il le reste
#   malgré le pointeur qui arrive sur la veille ; une touche la referme ;
# - sans contours (fond pas lancé), l'heure seule ;
# - après une minute sans activité (`style set sleep 1`, ext-idle-notify-v1), la veille vient
#   seule, et la souris la referme ;
# - `style set sleep off` : plus de veille.
# Paquets (Ubuntu) : sway grim wtype mesa-vulkan-drivers python3.
#
# Usage : scripts/test-veille-sway.sh <dossier-cible-cargo> <modèle.onnx> <dossier-de-sortie>
set -euo pipefail
target=$1 model=$2 out=$3
mkdir -p "$out"
run=$(mktemp -d)
chmod 700 "$run"
export XDG_RUNTIME_DIR=$run
printf 'output HEADLESS-1 mode 1280x720\n' > "$run/sway.cfg"
cleanup() { kill $(jobs -p) 2>/dev/null || true; }
trap cleanup EXIT
mkdir -p "$run/systeme"
for d in icons vulkan glvnd egl fonts; do
  [ -e "/usr/share/$d" ] && ln -s "/usr/share/$d" "$run/systeme/$d"
done
export XDG_DATA_HOME=$run/data XDG_CONFIG_HOME=$run/config XDG_DATA_DIRS=$run/systeme XDG_STATE_HOME=$run/state
unset XCURSOR_THEME
mkdir -p "$XDG_DATA_HOME/applications" "$XDG_CONFIG_HOME/phasma"
printf 'home = 0\n[[page]]\napps = []\n' > "$XDG_CONFIG_HOME/phasma/pages.toml"
style() { "$target/phasma-shell" style set "$@" > /dev/null; }
style style D2
style sleep off

WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$run/sway.cfg" > "$out/sway.log" 2>&1 &
for _ in $(seq 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY=wayland-1
# Un clavier virtuel présent dès le début : le siège a un clavier quand l'accueil démarre.
wtype -k F24 -s 600000 &
mkfifo "$run/pointeur"
"$target/examples/pointeur_virtuel" 1280 720 < "$run/pointeur" > "$out/pointeur.log" 2>&1 &
exec 3> "$run/pointeur"
echo "640 360" >&3

"$target/phasma-shell" wallpaper crates/phasma-depth/tests/fixtures/scene.png --model "$model" \
  > "$out/fond.log" 2>&1 &
fond=$!
for _ in $(seq 120); do
  grim "$out/fond.png" 2>/dev/null && "$target/examples/verifier_capture" balle "$out/fond.png" && break
  kill -0 $fond 2>/dev/null || { cat "$out/fond.log"; exit 1; }
  sleep 0.5
done
[ -s "$run/phasma-veille.png" ] || { echo "KO contours de la veille non écrits"; cat "$out/fond.log"; exit 1; }
echo "OK contours écrits par le fond"
"$target/phasma-shell" home > "$out/accueil.log" 2>&1 &
accueil=$!
for _ in $(seq 40); do [ -S "$run/phasma-lanceur.sock" ] && break; sleep 0.25; done
sleep 3
kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }

sombre() { grim "$out/$1.png"; "$target/examples/verifier_capture" sombre "$out/$1.png"; }
balle() { grim "$out/$1.png"; "$target/examples/verifier_capture" balle-info "$out/$1.png" | cut -d' ' -f1; }
veille() { python3 -c "import sys; sys.exit(0 if float('$1') > 0.85 and int('$2') > $3 else 1)"; }
read -r noir0 _ < <(sombre bureau)
python3 -c "import sys; sys.exit(0 if float('$noir0') < 0.5 else 1)" \
  || { echo "KO le bureau est déjà sombre ($noir0)"; exit 1; }

# Veille à la demande : noire, contours et heure. Le pointeur est sur l'écran : son arrivée
# sur la nouvelle surface ne la ferme pas.
"$target/phasma-shell" sleep
sleep 2.5
read -r noir1 allume1 < <(sombre veille)
echo "veille : $noir1 de noir, $allume1 pixels allumés"
veille "$noir1" "$allume1" 800 || { echo "KO veille pas montrée"; cat "$out/accueil.log"; exit 1; }
[ "$(balle veille-balle)" -lt 100 ] || { echo "KO la balle se voit sous la veille"; exit 1; }
# Chaque `wtype` est un nouveau clavier virtuel : sa première touche peut se perdre pendant que
# l'accueil reçoit sa disposition. Trois essais au plus.
for essai in 1 2 3; do
  wtype -k Escape
  sleep 1.5
  [ "$(balle reveil-touche)" -gt 2000 ] && break
  [ "$essai" = 3 ] && { echo "KO une touche ne ferme pas la veille"; exit 1; }
done
echo "OK veille à la demande : noire avec contours et heure, fermée par une touche"

# Sans contours : l'heure seule, donc bien moins de pixels allumés.
mv "$run/phasma-veille.png" "$run/contours.png"
"$target/phasma-shell" sleep
sleep 2.5
read -r noir2 allume2 < <(sombre veille-sans-contours)
echo "veille sans contours : $noir2 de noir, $allume2 pixels allumés"
veille "$noir2" "$allume2" 100 || { echo "KO veille sans contours"; exit 1; }
python3 -c "import sys; sys.exit(0 if $allume1 > $allume2 + 1000 else 1)" \
  || { echo "KO les contours ne se voient pas ($allume1 contre $allume2)"; exit 1; }
for essai in 1 2 3; do
  wtype -k Escape
  sleep 1.5
  [ "$(balle reveil-touche-2)" -gt 2000 ] && break
done
mv "$run/contours.png" "$run/phasma-veille.png"
echo "OK contours dessinés ($allume1 pixels allumés contre $allume2 sans eux)"

# Après une minute sans activité : la veille vient seule ; la souris la referme.
style sleep 1
sleep 3
echo "640 360" >&3
echo "veille automatique : une minute sans activité…"
sleep 66
read -r noir3 allume3 < <(sombre veille-auto)
veille "$noir3" "$allume3" 800 || { echo "KO pas de veille après une minute ($noir3 $allume3)"; cat "$out/accueil.log"; exit 1; }
for p in "500 300" "520 320" "540 340"; do echo "$p" >&3; sleep 0.2; done
sleep 1.5
[ "$(balle reveil-souris)" -gt 2000 ] || { echo "KO la souris ne ferme pas la veille"; exit 1; }
echo "OK veille après une minute sans activité, fermée par la souris"

# Coupée : rien ne vient.
style sleep off
sleep 3
echo "640 360" >&3
sleep 66
[ "$(balle sans-veille)" -gt 2000 ] || { echo "KO veille coupée mais montrée"; exit 1; }
echo "OK veille coupée"

kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
echo "OK veille VR2"
