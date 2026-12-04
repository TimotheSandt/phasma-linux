#!/usr/bin/env bash
# Test des styles du bureau (LNX-70 à LNX-73) sur sway sans écran : l'accueil dessine ses cartes avec les
# couleurs du style choisi (`phasma-shell style set`), et un Screen State actif impose le sien.
# Paquets (Ubuntu) : sway grim mesa-vulkan-drivers python3.
#
# Usage : scripts/test-styles-sway.sh <dossier-cible-cargo> <dossier-de-sortie>
set -euo pipefail
target=$1 out=$2
mkdir -p "$out"
run=$(mktemp -d)
chmod 700 "$run"
export XDG_RUNTIME_DIR=$run
printf 'output HEADLESS-1 mode 1280x720 bg #303030 solid_color\n' > "$run/sway.cfg"
cleanup() { kill $(jobs -p) 2>/dev/null || true; }
trap cleanup EXIT
mkdir -p "$run/systeme"
for d in icons vulkan glvnd egl fonts; do
  [ -e "/usr/share/$d" ] && ln -s "/usr/share/$d" "$run/systeme/$d"
done
export XDG_DATA_HOME=$run/data XDG_CONFIG_HOME=$run/config XDG_DATA_DIRS=$run/systeme XDG_STATE_HOME=$run/state
mkdir -p "$XDG_DATA_HOME/applications" "$XDG_CONFIG_HOME/phasma"
# Applets de la barre comme sur un COSMIC neuf (PHASMA ne les écrit pas s'il ne les connaît pas).
barre=$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1
mkdir -p "$barre"
printf 'Some([\n    "com.system76.CosmicAppletTime",\n])' > "$barre/plugins_center"
printf 'Some(([\n    "com.system76.CosmicAppletWorkspaces",\n], [\n    "com.system76.CosmicAppletPower",\n]))' > "$barre/plugins_wings"
printf '[Desktop Entry]\nType=Application\nName=Témoin\nIcon=utilities-terminal\nExec=true\n' \
  > "$XDG_DATA_HOME/applications/temoin.desktop"
printf 'home = 0\n[[page]]\napps = ["temoin"]\nwidgets = ["meteo-test"]\n' > "$XDG_CONFIG_HOME/phasma/pages.toml"

# Widget servi par un petit serveur HTTP local (réseau local autorisé explicitement).
mkdir -p "$run/api"
cp crates/phasma-core/tests/fixtures/widget-exemple-reponse.json "$run/api/meteo.json"
python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$run/api" > "$out/api.log" 2>&1 &
for _ in $(seq 50); do port=$(grep -o 'port [0-9]*' "$out/api.log" | grep -o '[0-9]*' || true); [ -n "$port" ] && break; sleep 0.1; done
[ -n "$port" ] || { echo "KO serveur HTTP local"; exit 1; }
sed -e 's/"meteo-paris"/"meteo-test"/' -e "s#https://api.open-meteo.com[^\"]*#http://127.0.0.1:$port/meteo.json#" \
  crates/phasma-core/tests/fixtures/widget-exemple.json > "$run/meteo-test.json"
"$target/phasma-shell" widget-add "$run/meteo-test.json" --reseau-local > /dev/null

# Un état manuel qui remplace l'accueil, avec le style D1 imposé.
printf '{"id":"course","name":"Course F1","displayMode":"FULL_REPLACE","apps":["temoin"],"widgets":["meteo-test"]}' > "$run/course.json"
"$target/phasma-shell" state-add "$run/course.json" > /dev/null
"$target/phasma-shell" state style course D1 | tee "$out/etat.txt"

"$target/phasma-shell" style set style D4 > /dev/null
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$run/sway.cfg" > "$out/sway.log" 2>&1 &
for _ in $(seq 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY=wayland-1
"$target/phasma-shell" home > "$out/accueil.log" 2>&1 &
accueil=$!
check() { "$target/examples/verifier_capture" couleur "$@"; }
# La carte du widget prend la surface du style : D4 « Instrument », papier clair #F4F3F0.
for _ in $(seq 40); do
  sleep 0.5; grim "$out/d4.png"
  check "$out/d4.png" "#F4F3F0" 20000 2 > /dev/null 2>&1 && break
  kill -0 $accueil || { cat "$out/accueil.log"; exit 1; }
done
check "$out/d4.png" "#F4F3F0" 20000 2
# Changement de style pendant que l'accueil tourne (relu en 2 s) : D1, cartes #161616.
"$target/phasma-shell" style set style D1 > /dev/null
sleep 3; grim "$out/d1.png"
check "$out/d1.png" "#161616" 20000 2
"$target/phasma-shell" style set style D4 > /dev/null
sleep 3
# L'état actif impose D1 : sa page a le liseré de sa couleur (#E5302A) et ses cartes #161616.
"$target/phasma-shell" state activate course > /dev/null
sleep 3; grim "$out/etat-d1.png"
check "$out/etat-d1.png" "#E5302A" 1500 8
check "$out/etat-d1.png" "#161616" 20000 2
"$target/phasma-shell" style | tee "$out/style.txt"
grep -q "Pendant l'état « Course F1 » : Matrice" "$out/style.txt"
# Fin de l'état : retour au style de l'utilisateur.
"$target/phasma-shell" state deactivate > /dev/null
sleep 3; grim "$out/retour.png"
check "$out/retour.png" "#F4F3F0" 20000 2

# Thème de COSMIC (LNX-71) : écrit par l'accueil au style retenu (D4 : clair, accent orange),
# puis rendu tel qu'avant PHASMA avec « cosmic off ».
cosmic=$XDG_CONFIG_HOME/cosmic
grep -qx false "$cosmic/com.system76.CosmicTheme.Mode/v1/is_dark" || { echo "KO COSMIC pas en thème clair"; exit 1; }
grep -qi "FF5A1F" "$cosmic/com.system76.CosmicTheme.Light.Builder/v2/accent" || { echo "KO accent"; cat "$cosmic/com.system76.CosmicTheme.Light.Builder/v2/accent"; exit 1; }
echo "OK COSMIC au style D4 (thème clair, accent #FF5A1F)"
# Barre (LNX-72) : D4 garde barre et dock, avec la pastille d'état PHASMA dans la barre.
grep -q "fr.phasma.StateApplet" "$cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings" || { echo "KO pastille absente de la barre"; exit 1; }
grep -q "Dock" "$cosmic/com.system76.CosmicPanel/v1/entries" || { echo "KO dock retiré en D4"; exit 1; }
"$target/phasma-shell" style set bar BA2 > /dev/null
sleep 3
grep -q "Dock" "$cosmic/com.system76.CosmicPanel/v1/entries" && { echo "KO dock gardé en BA2"; exit 1; }
grep -qx "Bottom" "$cosmic/com.system76.CosmicPanel.Panel/v1/anchor" || { echo "KO barre pas en bas en BA2"; exit 1; }
echo "OK barre de COSMIC : pastille d'état, BA2 en barre unique en bas sans dock"
# Curseurs (LNX-73) : D4 = CU5 réticule, thème XCursor écrit et hérité par « default ».
icons=$XDG_DATA_HOME/icons
grep -q "CU5" "$icons/phasma-curseur/index.theme" || { echo "KO thème de curseurs"; exit 1; }
for c in default pointer text wait progress; do
  head -c 4 "$icons/phasma-curseur/cursors/$c" | grep -q Xcur || { echo "KO curseur $c"; exit 1; }
done
grep -q "Inherits=phasma-curseur" "$icons/default/index.theme" || { echo "KO default n'hérite pas"; exit 1; }
echo "OK curseurs CU5 écrits et pris par le thème default"
"$target/phasma-shell" style set cosmic off | tail -1 | tee "$out/cosmic-off.txt"
grep -q "réglages d'avant PHASMA remis" "$out/cosmic-off.txt"
[ ! -e "$cosmic/com.system76.CosmicTheme.Mode" ] || { echo "KO réglages de COSMIC pas remis"; exit 1; }
# La barre retrouve ses applets d'avant, sans réglage PHASMA.
[ ! -e "$cosmic/com.system76.CosmicPanel.Panel/v1/anchor" ] && grep -q CosmicAppletPower "$barre/plugins_wings" \
  && ! grep -q "fr.phasma.StateApplet" "$barre/plugins_wings" || { echo "KO barre de COSMIC pas remise"; exit 1; }
[ ! -e "$icons/phasma-curseur" ] && [ ! -e "$icons/default" ] || { echo "KO curseurs pas remis"; exit 1; }

# Annonce de bascule (SS2) : un état qui démarre de lui-même (planning toute la journée) s'annonce
# en haut de l'écran, dans sa couleur (#00C853), puis l'annonce part seule après 6 s.
printf '{"id":"journee","name":"Journée","displayMode":"OVERLAY_LEFT","accentColor":4278241363,"trigger":{"type":"schedule","slots":[{"days":["MONDAY","TUESDAY","WEDNESDAY","THURSDAY","FRIDAY","SATURDAY","SUNDAY"],"start":"00:00","end":"23:59"}]}}' > "$run/journee.json"
"$target/phasma-shell" state-add "$run/journee.json" > /dev/null
# Déclencheur stable 30 s puis évaluation toutes les 30 s : jusqu'à environ 70 s.
for _ in $(seq 100); do
  sleep 1; grim "$out/annonce.png"
  check "$out/annonce.png" "#00C853" 300 8 > /dev/null 2>&1 && break
  kill -0 $accueil || { cat "$out/accueil.log"; exit 1; }
done
check "$out/annonce.png" "#00C853" 300 8
sleep 9; grim "$out/annonce-partie.png"
if check "$out/annonce-partie.png" "#00C853" 300 8 > /dev/null 2>&1; then echo "KO annonce restée"; exit 1; fi
echo "OK annonce de bascule, partie seule"

# Pastille d'état (SS1) : hors de cosmic-panel, l'applet s'ouvre en fenêtre et montre le point
# de l'état actif (« Journée », #00C853). Sa liste s'ouvre au clic : non testable sans souris.
"$target/phasma-shell" applet > "$out/applet.log" 2>&1 &
applet=$!
for _ in $(seq 20); do
  sleep 0.5; grim "$out/pastille.png"
  check "$out/pastille.png" "#00C853" 20 8 > /dev/null 2>&1 && break
  kill -0 $applet || { cat "$out/applet.log"; exit 1; }
done
check "$out/pastille.png" "#00C853" 20 8
kill $applet
echo "OK styles : D4, D1, style imposé par l'état, retour au style de l'utilisateur, thème, barre et curseurs de COSMIC, annonce, pastille"
