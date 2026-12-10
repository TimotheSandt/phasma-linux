#!/usr/bin/env bash
# Test du parallax des pages et des états (LNX-77) sur sway sans écran, avec le fond de la scène
# de test (balle rouge au premier plan) et l'accueil, pointeur immobile au centre :
# - PX1 : de la page 1 à la page 2, la balle (premier plan) glisse vers la gauche ;
# - PX3 : la molette verticale passe à la page d'un état, la balle glisse vers le haut, puis
#   revient ;
# - MB5 (sobre) : le fond revient au centre, il ne glisse plus.
# Paquets (Ubuntu) : sway grim mesa-vulkan-drivers python3.
#
# Usage : scripts/test-parallax-sway.sh <dossier-cible-cargo> <modèle.onnx> <dossier-de-sortie>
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
# Deux pages vides : seul le fond change d'une capture à l'autre.
printf 'paged = true\nhome = 0\n[[page]]\napps = []\n[[page]]\napps = []\n' > "$XDG_CONFIG_HOME/phasma/pages.toml"
cat > "$run/sport.json" <<'JSON'
{"id": "sport", "name": "Sport", "displayMode": "OVERLAY_LEFT", "trigger": {"type": "manual"}}
JSON
"$target/phasma-shell" state-add "$run/sport.json" > /dev/null
style() { "$target/phasma-shell" style set "$@" > /dev/null; }
style style D2
style motion MB1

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
for _ in $(seq 120); do
  grim "$out/fond.png" 2>/dev/null && "$target/examples/verifier_capture" balle "$out/fond.png" && break
  kill -0 $fond 2>/dev/null || { cat "$out/fond.log"; exit 1; }
  sleep 0.5
done
"$target/phasma-shell" home > "$out/accueil.log" 2>&1 &
accueil=$!
for _ in $(seq 40); do [ -S "$run/phasma-lanceur.sock" ] && break; sleep 0.25; done
sleep 3
kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
# Pointeur au centre (aucun décalage dû à la souris), loin des boutons de l'accueil.
echo "640 360" >&3
balle() { sleep 2; grim "$out/$1.png"; "$target/examples/verifier_capture" balle-info "$out/$1.png"; }
ecart() { python3 -c "import sys; print(round(float(sys.argv[2]) - float(sys.argv[1])))" "$1" "$2"; }

# PX1 : page 1 (place -1), puis page 2 (place 1) : le premier plan glisse vers la gauche.
read -r _ x1 y1 < <(balle page-1)
echo "molette 1" >&3
read -r _ x2 y2 < <(balle page-2)
dx=$(ecart "$x1" "$x2")
echo "PX1 : page 1 → page 2, balle déplacée de $dx px à l'horizontale"
[ "$dx" -lt -40 ] || { echo "KO PX1 : le fond n'a pas glissé"; cat "$out/accueil.log"; exit 1; }
echo "molette -1" >&3
read -r _ x1b _ < <(balle page-1-retour)
[ "$(ecart "$x1" "$x1b" | tr -d -)" -le 2 ] || { echo "KO PX1 : retour à la page 1 ailleurs ($x1 / $x1b)"; exit 1; }
echo "OK PX1 : les couches glissent avec la page, et reviennent"

# PX3 : un état en page à gauche ; la verticale passe à sa page, le premier plan monte.
style parallax PX3
"$target/phasma-shell" state activate sport > /dev/null
sleep 3
read -r _ _ ya < <(balle accueil-px3)
echo "molette 1" >&3
read -r _ xe ye < <(balle etat-px3)
dy=$(ecart "$ya" "$ye")
echo "PX3 : accueil → état, balle déplacée de $dy px à la verticale"
[ "$dy" -lt -40 ] || { echo "KO PX3 : le fond n'a pas glissé vers le haut"; cat "$out/accueil.log"; exit 1; }
echo "molette -1" >&3
read -r _ _ yr < <(balle accueil-px3-retour)
[ "$(ecart "$ya" "$yr" | tr -d -)" -le 2 ] || { echo "KO PX3 : retour ailleurs ($ya / $yr)"; exit 1; }
echo "OK PX3 : pages à l'horizontale, états à la verticale"

# MB5 : sobre, le fond revient au centre quelle que soit la page.
"$target/phasma-shell" state deactivate > /dev/null
style parallax PX1
style motion MB5
sleep 3
read -r _ xs _ < <(balle sobre)
style motion MB1
sleep 3
read -r _ xm _ < <(balle anime)
d=$(ecart "$xs" "$xm")
echo "MB5 → MB1 sur la page 1 : $d px"
[ "$d" -gt 20 ] || { echo "KO MB5 : le fond glissait déjà, ou ne glisse plus"; exit 1; }
echo "OK MB5 : fond centré, sans glissement"

kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
kill -0 $fond || { echo "KO le fond s'est arrêté"; cat "$out/fond.log"; exit 1; }
echo "OK parallax des pages et des états"
