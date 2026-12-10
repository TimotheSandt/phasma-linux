#!/usr/bin/env bash
# Test des Screen States au bureau (LNX-76) sur sway sans écran, sans le fond :
# - SS3 : tant qu'un état est actif, un liseré de sa couleur fait le tour de l'écran ;
# - PX3 : la molette horizontale tourne les pages de l'accueil, la verticale passe aux pages des
#   états et revient à la même page de l'accueil ;
# - SS4 : l'éditeur (`phasma-shell states-editor`) s'ouvre sur l'état, change son nom et son
#   style, et l'enregistre sans perdre le reste du fichier.
# Paquets (Ubuntu) : sway grim wtype mesa-vulkan-drivers python3 jq.
#
# Usage : scripts/test-etats-sway.sh <dossier-cible-cargo> <dossier-de-sortie>
set -euo pipefail
target=$1 out=$2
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
# Deux apps témoins, une par page : un clic sur l'icône écrit un fichier.
for app in a b; do
  printf '[Desktop Entry]\nType=Application\nName=Témoin %s\nIcon=utilities-terminal\nExec=sh -c "echo %s >> %s/lance-%s"\n' \
    "$app" "$app" "$run" "$app" > "$XDG_DATA_HOME/applications/temoin-$app.desktop"
done
printf 'paged = true\nhome = 0\n[[page]]\napps = ["temoin-a"]\n[[page]]\napps = ["temoin-b"]\n' \
  > "$XDG_CONFIG_HOME/phasma/pages.toml"
# Un état vert, en page à gauche ; « android » : une clé que l'éditeur ne connaît pas.
cat > "$run/sport.json" <<'JSON'
{"id": "sport", "name": "Sport", "displayMode": "OVERLAY_LEFT", "accentColor": 4278241363,
 "trigger": {"type": "manual", "android": 7}, "apps": ["temoin-b"], "priority": 1}
JSON
"$target/phasma-shell" state-add "$run/sport.json" > /dev/null
style() { "$target/phasma-shell" style set "$@" > /dev/null; }
style parallax PX3
style signals SS3
# Barre de titre de COSMIC sur l'éditeur (FE1) : les clics de SS4 visent ses champs à ces places
# (D2 a FE2 : pas de barre, titre dans la page ; testé dans test-animations-sway.sh).
style frame FE1

WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$run/sway.cfg" > "$out/sway.log" 2>&1 &
for _ in $(seq 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY=wayland-1
export SWAYSOCK=$(ls "$run"/sway-ipc.*.sock)
wtype -k F24 -s 600000 &
mkfifo "$run/pointeur"
"$target/examples/pointeur_virtuel" 1280 720 < "$run/pointeur" > "$out/pointeur.log" 2>&1 &
exec 3> "$run/pointeur"
echo "640 500" >&3

"$target/phasma-shell" home > "$out/accueil.log" 2>&1 &
accueil=$!
for _ in $(seq 40); do [ -S "$run/phasma-lanceur.sock" ] && break; sleep 0.25; done
sleep 3
kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
pixel() { "$target/examples/verifier_capture" pixel "$1" "$2" "$3"; }
ecart() { "$target/examples/verifier_capture" ecart "$1" "$2"; }

# SS3 : pas d'état, pas de bord ; l'état actif borde l'écran de sa couleur.
grim "$out/sans-etat.png"
[ "$(pixel "$out/sans-etat.png" 1 360)" != "#00C853" ] || { echo "KO bord sans état"; exit 1; }
"$target/phasma-shell" state activate sport > /dev/null
sleep 3
grim "$out/bords.png"
for p in "1 360" "1278 360" "640 1" "640 718"; do
  c=$(pixel "$out/bords.png" $p)
  [ "$c" = "#00C853" ] || { echo "KO SS3 : ($p) est $c"; cat "$out/accueil.log"; exit 1; }
done
[ "$(pixel "$out/bords.png" 640 360)" != "#00C853" ] || { echo "KO SS3 : tout l'écran est teint"; exit 1; }
echo "OK SS3 : bords de la couleur de l'état actif"

# PX3 : à l'horizontale, la page 2 (Témoin b) ; à la verticale, la page de l'état, puis retour.
# Sous sway sans écran, un rendu peut tarder : chaque capture attend (jusqu'à 6 s) que l'écran
# s'écarte de la référence (plus) ou la rejoigne (moins), en bougeant le pointeur d'un pixel.
attend() { # attend <capture> <référence> plus|moins <seuil>
  for _ in $(seq 12); do
    echo "641 500" >&3; sleep 0.2; echo "640 500" >&3; sleep 0.3
    grim "$1"
    e=$(ecart "$2" "$1")
    if [ "$3" = plus ]; then [ "$e" -gt "$4" ] && return 0; else [ "$e" -lt "$4" ] && return 0; fi
  done
}
echo "molette-h 1" >&3; attend "$out/page-2.png" "$out/bords.png" plus 200
sleep 0.5; grim "$out/page-2.png"
echo "molette 1" >&3; attend "$out/page-etat.png" "$out/page-2.png" plus 2000
echo "molette -1" >&3; attend "$out/page-2-retour.png" "$out/page-2.png" moins 200
diff_etat=$(ecart "$out/page-2.png" "$out/page-etat.png")
diff_retour=$(ecart "$out/page-2.png" "$out/page-2-retour.png")
echo "écarts : page de l'état $diff_etat px, retour $diff_retour px"
[ "$diff_etat" -gt 2000 ] || { echo "KO PX3 : la verticale n'a pas montré l'état"; exit 1; }
[ "$diff_retour" -lt 200 ] || { echo "KO PX3 : retour sur une autre page"; exit 1; }
echo "82 118" >&3; sleep 0.5; echo "double-clic" >&3
for _ in $(seq 20); do [ -f "$run/lance-b" ] && break; sleep 0.25; done
[ -f "$run/lance-b" ] && [ ! -f "$run/lance-a" ] || { echo "KO PX3 : pas sur la page 2"; cat "$out/accueil.log"; exit 1; }
echo "OK PX3 : pages à l'horizontale, état à la verticale, retour à la même page"

"$target/phasma-shell" state deactivate > /dev/null
sleep 3
grim "$out/fin-etat.png"
[ "$(pixel "$out/fin-etat.png" 1 360)" != "#00C853" ] || { echo "KO SS3 : bord resté après l'état"; exit 1; }
echo "OK SS3 : bords retirés à la fin de l'état"

# SS4 : l'éditeur.
"$target/phasma-shell" states-editor sport > "$out/editeur.log" 2>&1 &
for _ in $(seq 40); do swaymsg -t get_tree | grep -q '"app_id": "fr.phasma.StatesEditor"' && break; sleep 0.25; done
swaymsg -t get_tree | grep -q '"app_id": "fr.phasma.StatesEditor"' || { echo "KO éditeur pas ouvert"; cat "$out/editeur.log"; exit 1; }
# Laisse sway placer la fenêtre (elle occupe l'écran : les places ci-dessous en dépendent).
sleep 3
grim "$out/editeur.png"
# Clic qui doit changer la fenêtre. Sous sway sans écran, la fenêtre de l'éditeur ne se
# redessine qu'au prochain rendu de l'écran, que provoque un mouvement du pointeur (curseur
# logiciel) : on le bouge d'un pixel après le clic, comme le ferait une vraie souris (GAPS G-23).
bouge() { echo "$(($1 + 1)) $2" >&3; sleep 0.2; echo "$1 $2" >&3; sleep 0.6; }
clic_qui_change() {
  echo "$1 $2" >&3; sleep 0.3; bouge "$1" "$2"
  # Laisse le clic précédent finir de redessiner avant la capture de référence.
  sleep 1; bouge "$1" "$2"
  grim "$out/avant.png"
  echo "appui" >&3; sleep 0.15; echo "lache" >&3; sleep 0.3
  # Sans nouveau clic : on laisse jusqu'à trois rendus à la fenêtre pour se redessiner.
  for _ in 1 2 3; do
    bouge "$1" "$2"
    grim "$out/apres.png"
    [ "$(ecart "$out/avant.png" "$out/apres.png")" -gt "${4:-1000}" ] && return 0
  done
  echo "KO SS4 : le clic en ($1, $2) ne change rien ($3)"; cat "$out/editeur.log"; exit 1
}
clic_qui_change 760 114 "champ Nom" 600
wtype " du soir"; sleep 0.3; bouge 760 114
clic_qui_change 629 286 "style D1"
clic_qui_change 432 200 "Quand : Planning"
grim "$out/editeur-saisi.png"
"$target/examples/verifier_capture" couleur "$out/editeur-saisi.png" "#00C853" 15000 > /dev/null \
  || { echo "KO SS4 : pas de frise de la semaine"; exit 1; }
clic_qui_change 340 688 "Enregistrer"
grim "$out/editeur-enregistre.png"
python3 - "$XDG_CONFIG_HOME/phasma/states/sport.json" <<'PY' || { echo "KO SS4 : fichier"; cat "$XDG_CONFIG_HOME/phasma/states/sport.json"; exit 1; }
import json, sys
s = json.load(open(sys.argv[1]))
assert s["name"] == "Sport du soir", s["name"]
assert s["launcherStyle"] == "MATRIX", s
t = s["trigger"]
assert t["type"] == "schedule" and t["android"] == 7, t
slot = t["slots"][0]
assert slot["days"] == ["MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY"], slot
assert (slot["start"], slot["end"]) == ("09:00", "17:00"), slot
assert s["apps"] == ["temoin-b"] and s["displayMode"] == "OVERLAY_LEFT" and s["priority"] == 1, s
assert s["accentColor"] == 4278241363, s
PY
"$target/phasma-shell" states | grep -q "Sport du soir" || { echo "KO SS4 : état illisible après l'éditeur"; exit 1; }
echo "OK SS4 : éditeur, nom, style D1, planning et frise, enregistré sans perte"

kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
echo "OK Screen States au bureau : SS3, PX3, SS4"
