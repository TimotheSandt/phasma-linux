#!/usr/bin/env bash
# Test du lanceur PHASMA (LNX-74) sur sway sans écran : `phasma-shell launcher` (la touche Super)
# ouvre le lanceur de l'accueil ; on y tape au clavier virtuel (wtype), Entrée lance l'app, Échap
# et un clic dehors le ferment ; les quatre dispositions LA1 à LA4. La touche Super de COSMIC est
# réglée sur le lanceur PHASMA, puis remise avec « cosmic off ».
# Paquets (Ubuntu) : sway grim wtype mesa-vulkan-drivers.
#
# Usage : scripts/test-lanceur-sway.sh <dossier-cible-cargo> <dossier-de-sortie>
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
unset XCURSOR_THEME
mkdir -p "$XDG_DATA_HOME/applications" "$XDG_CONFIG_HOME/phasma"
# Deux apps témoins : les lancer écrit un fichier.
printf '[Desktop Entry]\nType=Application\nName=Témoin\nIcon=utilities-terminal\nCategories=Utility;\nExec=touch %s/lance-temoin\n' "$run" \
  > "$XDG_DATA_HOME/applications/temoin.desktop"
printf '[Desktop Entry]\nType=Application\nName=Navigateur\nIcon=web-browser\nCategories=Network;\nKeywords=web;internet;\nExec=touch %s/lance-nav\n' "$run" \
  > "$XDG_DATA_HOME/applications/nav.desktop"
printf 'home = 0\n[[page]]\napps = ["temoin", "nav"]\n' > "$XDG_CONFIG_HOME/phasma/pages.toml"
"$target/phasma-shell" style set launcher LA2 > /dev/null

WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$run/sway.cfg" > "$out/sway.log" 2>&1 &
for _ in $(seq 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY=wayland-1
# Clavier virtuel présent dès le début (sway sans appareils : sinon pas de clavier dans la session).
wtype -k F24 -s 600000 &
mkfifo "$run/pointeur"
"$target/examples/pointeur_virtuel" 1280 720 < "$run/pointeur" > "$out/pointeur.log" 2>&1 &
exec 3> "$run/pointeur"
echo "1200 680" >&3
sleep 0.5
"$target/phasma-shell" home > "$out/accueil.log" 2>&1 &
accueil=$!
for _ in $(seq 40); do [ -S "$run/phasma-lanceur.sock" ] && break; sleep 0.25; done
[ -S "$run/phasma-lanceur.sock" ] || { echo "KO l'accueil n'écoute pas la touche Super"; cat "$out/accueil.log"; exit 1; }
sleep 2

# La touche Super de COSMIC lance « phasma-shell launcher ».
keys=$XDG_CONFIG_HOME/cosmic/com.system76.CosmicSettings.Shortcuts/v1/system_actions
grep -q 'Launcher: "phasma-shell launcher"' "$keys" || { echo "KO touche Super"; cat "$keys"; exit 1; }
echo "OK touche Super réglée sur le lanceur PHASMA"

# Accent de D2 (#FF7A59) : champ actif et ligne choisie du lanceur ; absent de l'accueil seul.
check() { "$target/examples/verifier_capture" couleur "$@"; }
# Le lanceur s'ouvre et se ferme en s'animant (LNX-79) : on attend la fin, 6 s au plus.
ouvert() {
  for _ in $(seq 12); do
    sleep 0.5; grim "$out/$1.png"
    check "$out/$1.png" "#FF7A59" 500 6 > /dev/null 2>&1 && return 0
  done
  check "$out/$1.png" "#FF7A59" 500 6 > /dev/null
}
ferme() {
  for _ in $(seq 12); do
    sleep 0.5; grim "$out/$1.png"
    check "$out/$1.png" "#FF7A59" 500 6 > /dev/null 2>&1 || return 0
  done
  echo "KO lanceur resté ouvert ($1)"; exit 1
}
attendu() {
  for _ in $(seq 20); do [ -f "$run/$1" ] && break; sleep 0.25; done
  [ -f "$run/$1" ] || { echo "KO $1 absent"; cat "$out/accueil.log"; exit 1; }
  rm "$run/$1"
}

# LA2 palette : recherche, Entrée lance ; Super une deuxième fois ferme ; Échap ferme.
"$target/phasma-shell" launcher; ouvert la2-ouvert
wtype "tém"; sleep 0.8; wtype -k Return
attendu lance-temoin; ferme la2-lance
"$target/phasma-shell" launcher; ouvert la2-bis
"$target/phasma-shell" launcher; ferme la2-super
"$target/phasma-shell" launcher; ouvert la2-ter
wtype -k Escape; ferme la2-echap
# Un clic hors de la palette la ferme.
"$target/phasma-shell" launcher; ouvert la2-clic
echo "1200 680" >&3; sleep 0.3; echo "clic" >&3; ferme la2-dehors
echo "OK LA2 : recherche et Entrée, Super, Échap, clic dehors"

# LA2 : mot-clé (« web ») et flèche vers le bas.
"$target/phasma-shell" launcher; ouvert la2-mot
wtype "web"; sleep 0.8; wtype -k Return
attendu lance-nav; ferme la2-mot-lance
"$target/phasma-shell" launcher; ouvert la2-fleche
wtype -k Down; sleep 0.5; wtype -k Return
attendu lance-nav; ferme la2-fleche-lance
echo "OK LA2 : mot-clé, flèche"

for la in LA1 LA3 LA4; do
  "$target/phasma-shell" style set launcher $la > /dev/null
  sleep 3
  "$target/phasma-shell" launcher; ouvert "$la"
  wtype "nav"; sleep 0.8; wtype -k Return
  attendu lance-nav; ferme "$la-lance"
done
echo "OK LA1, LA3, LA4 : ouverts, recherche, Entrée"

kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
"$target/phasma-shell" style set cosmic off > /dev/null
[ ! -e "$keys" ] || { echo "KO touche Super pas remise"; exit 1; }
echo "OK lanceur PHASMA : touche Super, LA1 à LA4, remis avec cosmic off"
