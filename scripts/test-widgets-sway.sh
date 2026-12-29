#!/usr/bin/env bash
# Test de la place des widgets (LNX-75) sur sway sans écran, avec le fond parallax de la scène de
# test (balle rouge au premier plan) :
# - WD2 : la colonne réserve sa place (l'espace des fenêtres rétrécit) ;
# - WD1 : la carte posée sur la balle (`pages place`) la cache, aussi après un redémarrage du
#   fond ; la carte suit sa nouvelle place, et se déplace à la souris en mode « Modifier » ;
# - WD4 : Super + W (`phasma-shell dashboard`) assombrit l'écran, Échap le referme ; la touche
#   est réglée dans les raccourcis de COSMIC, et rendue avec « dashboard off ».
# Paquets (Ubuntu) : sway grim wtype mesa-vulkan-drivers python3 jq.
#
# Usage : scripts/test-widgets-sway.sh <dossier-cible-cargo> <modèle.onnx> <dossier-de-sortie>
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

# Un widget dont l'API est un petit serveur HTTP local (réseau local : autorisé explicitement).
mkdir -p "$run/api"
cp crates/phasma-core/tests/fixtures/widget-exemple-reponse.json "$run/api/meteo.json"
python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$run/api" > "$out/api.log" 2>&1 &
for _ in $(seq 50); do port=$(grep -o 'port [0-9]*' "$out/api.log" | grep -o '[0-9]*' || true); [ -n "$port" ] && break; sleep 0.1; done
[ -n "$port" ] || { echo "KO serveur HTTP local"; cat "$out/api.log"; exit 1; }
sed -e 's/"meteo-paris"/"meteo-test"/' -e "s#https://api.open-meteo.com[^\"]*#http://127.0.0.1:$port/meteo.json#" \
  crates/phasma-core/tests/fixtures/widget-exemple.json > "$run/meteo-test.json"
"$target/phasma-shell" widget-add "$run/meteo-test.json" --reseau-local > /dev/null
"$target/phasma-shell" pages widget 1 meteo-test > /dev/null
style() { "$target/phasma-shell" style set "$@" > /dev/null; }
style style D2
style widgets WD3
style widget-look WS1

WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$run/sway.cfg" > "$out/sway.log" 2>&1 &
for _ in $(seq 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY=wayland-1
export SWAYSOCK=$(ls "$run"/sway-ipc.*.sock)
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
"$target/phasma-shell" home > "$out/accueil.log" 2>&1 &
accueil=$!
for _ in $(seq 40); do [ -S "$run/phasma-lanceur.sock" ] && break; sleep 0.25; done
sleep 3
kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
echo "640 360" >&3

balle() { sleep 1.5; grim "$out/$1.png"; "$target/examples/verifier_capture" balle-info "$out/$1.png"; }
read -r base bx by < <(balle wd3)
echo "balle seule (WD3) : $base pixels en ($bx, $by)"
[ "${base%.*}" -gt 2000 ] || { echo "KO balle trop petite"; exit 1; }

# WD2 : la colonne réserve 340 px à droite (l'espace des fenêtres rétrécit).
largeur() { swaymsg -t get_workspaces | jq '.[0].rect.width'; }
[ "$(largeur)" = 1280 ] || { echo "KO espace des fenêtres avant WD2 : $(largeur)"; exit 1; }
style widgets WD2
for _ in $(seq 20); do [ "$(largeur)" = 940 ] && break; sleep 0.25; done
[ "$(largeur)" = 940 ] || { echo "KO WD2 : espace des fenêtres $(largeur) au lieu de 940"; exit 1; }
grim "$out/wd2.png"
style widgets WD3
style widget-look WS1
for _ in $(seq 20); do [ "$(largeur)" = 1280 ] && break; sleep 0.25; done
[ "$(largeur)" = 1280 ] || { echo "KO colonne pas retirée"; exit 1; }
echo "OK WD2 : la colonne réserve sa place, retirée en WD3"

# WD1 : carte pleine (WS1) posée sur la balle : elle en cache une partie.
x=$(python3 -c "print(round(($bx - 150) / 1280, 3))")
y=$(python3 -c "print(round(($by - 40) / 720, 3))")
"$target/phasma-shell" pages place 1 meteo-test "$x" "$y" > /dev/null
style widgets WD1
sleep 1.5
read -r carte _ _ < <(balle wd1)
echo "WD1 : $carte pixels de balle visibles"
python3 -c "import sys; sys.exit(0 if $carte < 0.85 * $base else 1)" \
  || { echo "KO WD1 : la carte n'est pas sur la balle"; exit 1; }
# Le fond redémarre (sa surface est recréée) : la carte reste devant lui.
kill $fond; wait $fond 2>/dev/null || true
"$target/phasma-shell" wallpaper crates/phasma-depth/tests/fixtures/scene.png --model "$model" \
  > "$out/fond2.log" 2>&1 &
fond=$!
for _ in $(seq 60); do
  grim "$out/fond2.png" 2>/dev/null && "$target/examples/verifier_capture" balle "$out/fond2.png" && break
  sleep 0.5
done
echo "640 360" >&3
read -r carte2 _ _ < <(balle wd1-fond-relance)
python3 -c "import sys; sys.exit(0 if $carte2 < 0.85 * $base else 1)" \
  || { echo "KO WD1 : carte passée sous le fond relancé ($carte2)"; exit 1; }
# Ailleurs (en haut à gauche) : la balle est de nouveau entière.
"$target/phasma-shell" pages place 1 meteo-test 0.05 0.1 > /dev/null
sleep 1.5
read -r libre _ _ < <(balle wd1-deplace)
python3 -c "import sys; sys.exit(0 if $libre > 0.97 * $base else 1)" \
  || { echo "KO WD1 : la carte n'a pas suivi sa nouvelle place ($libre)"; exit 1; }
echo "OK WD1 : carte à la place choisie, devant le fond même relancé"
# Déplacement à la souris : clic droit sur le fond, « Modifier l'accueil » (LNX-92), puis la
# poignée du widget glissée au milieu.
echo "640 400" >&3; sleep 0.3; echo "clic-droit" >&3; sleep 1; grim "$out/wd1-menu.png"
echo "700 462" >&3; sleep 0.3; echo "clic" >&3; sleep 1.5
grim "$out/wd1-modifier.png"
echo "100 50" >&3; sleep 0.3; echo "appui" >&3; sleep 0.3
for p in "200 100" "350 170" "500 230" "600 270"; do echo "$p" >&3; sleep 0.2; done
echo "lache" >&3; sleep 1
grim "$out/wd1-glisse.png"
place=$("$target/phasma-shell" pages | grep -o 'libre en [0-9.]* [0-9.]*')
echo "après glisser : $place"
python3 -c "import sys; x, y = map(float, '$place'.split()[2:]); sys.exit(0 if 0.40 < x < 0.48 and 0.36 < y < 0.46 else 1)" \
  || { echo "KO WD1 : déplacement à la souris non enregistré"; cat "$out/accueil.log"; exit 1; }
echo "OK WD1 : widget déplacé à la souris en mode Modifier, place enregistrée"
style widgets WD3

# WD4 : Super + W assombrit tout (la balle n'est plus rouge vif), Échap referme.
keys=$XDG_CONFIG_HOME/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom
grep -q 'Spawn("phasma-shell dashboard")' "$keys" || { echo "KO Super + W"; cat "$keys"; exit 1; }
# Le tableau de bord s'ouvre et se ferme en s'animant (LNX-79) : 6 s au plus.
"$target/phasma-shell" dashboard
for _ in $(seq 12); do
  sleep 0.5; read -r voile _ _ < <(balle wd4)
  [ "${voile%.*}" -lt 100 ] && break
done
[ "${voile%.*}" -lt 100 ] || { echo "KO WD4 : écran pas assombri ($voile)"; exit 1; }
wtype -k Escape
for _ in $(seq 12); do
  sleep 0.5; read -r rendu _ _ < <(balle wd4-echap)
  [ "${rendu%.*}" -gt 2000 ] && break
done
[ "${rendu%.*}" -gt 2000 ] || { echo "KO WD4 : pas refermé par Échap"; exit 1; }
style dashboard off
sleep 3
"$target/phasma-shell" dashboard
read -r rien _ _ < <(balle wd4-off)
[ "${rien%.*}" -gt 2000 ] || { echo "KO WD4 désactivé mais montré"; exit 1; }
grep -q 'phasma-shell dashboard' "$keys" 2>/dev/null && { echo "KO Super + W pas rendu à COSMIC"; exit 1; }
echo "OK WD4 : Super + W montre le tableau de bord, Échap le ferme, désactivable"

kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
kill -0 $fond || { echo "KO le fond s'est arrêté"; cat "$out/fond2.log"; exit 1; }
echo "OK widgets WD1 à WD4"
