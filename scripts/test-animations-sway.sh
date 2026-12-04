#!/usr/bin/env bash
# Test des animations des surfaces PHASMA (MB1 à MB5, LNX-79) et du cadre de l'éditeur des
# états (FE2, FE4) sur sway sans écran. Les animations sont ralenties 20 fois
# (PHASMA_MOTION_SCALE=20) pour être capturées en route :
# - MB1 ressort et MB2 montée depuis le dock : la palette du lanceur arrive d'en dessous ;
# - MB3 apparition et MB5 fondu : elle est à demi transparente au début ;
# - MB4 matrice : des carrés couvrent la palette avant qu'elle se montre ;
# - fermeture : la palette est encore là au début de la fermeture, partie à la fin ;
# - éditeur : FE2 montre trois points (fermer en accent) en haut à gauche, FE4 un filet
#   d'accent sous un en-tête en chasse fixe, FE1 ni l'un ni l'autre.
# Paquets (Ubuntu) : sway grim wtype mesa-vulkan-drivers python3.
#
# Usage : scripts/test-animations-sway.sh <dossier-cible-cargo> <dossier-de-sortie>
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
printf 'home = 0\n[[page]]\napps = []\n' > "$XDG_CONFIG_HOME/phasma/pages.toml"
style() { "$target/phasma-shell" style set "$@" > /dev/null; }
style style D2
style launcher LA2
style sleep off

WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$run/sway.cfg" > "$out/sway.log" 2>&1 &
for _ in $(seq 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY=wayland-1
wtype -k F24 -s 600000 &

PHASMA_MOTION_SCALE=20 "$target/phasma-shell" home > "$out/accueil.log" 2>&1 &
accueil=$!
for _ in $(seq 40); do [ -S "$run/phasma-lanceur.sock" ] && break; sleep 0.25; done
sleep 3
kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }

vc() { "$target/examples/verifier_capture" "$@"; }
capture() { grim "$out/$1.png"; }
centre() { vc centre "$out/$1.png" "#303030"; }
capture bureau
read -r base _ < <(centre bureau)

accent="#FF7A59"
ecart() { vc ecart "$out/$1.png" "$out/$2.png"; }
accent_info() { vc centre-couleur "$out/$1.png" "$accent"; }
# Rafale de captures pendant une animation (l'accueil en debug dessine peu d'images par seconde :
# on cherche au moins une image intermédiaire, ni le départ ni l'arrivée).
# Sous sway sans écran (rendu logiciel), une capture prend de 0,3 à 1,5 s pendant une animation.
rafale() {
  local fin=$(( $(date +%s%N) + $2 * 1000000 )) i=0
  while [ "$(date +%s%N)" -lt $fin ]; do i=$((i + 1)); capture "$1-$i"; done
  echo $i
}
intermediaires() {
  local nom=$1 nb=$2 a=$3 b=$4 n=0
  for i in $(seq "$nb"); do
    if [ "$(ecart "$nom-$i" "$a")" -gt 300 ] && [ "$(ecart "$nom-$i" "$b")" -gt 300 ]; then
      n=$((n + 1))
    fi
  done
  echo $n
}

# Durées d'ouverture (ms, avant ralentissement par 20) : MB1 520, MB2 340, MB3 260, MB4 480,
# MB5 150 ; fermeture : 0,6 fois (MB5 : 150).
for mb in MB1 MB2 MB3 MB4 MB5; do
  style motion $mb
  sleep 2.5
  case $mb in
    MB1) ouv=10400 ferm=6240 ;;
    MB2) ouv=6800 ferm=4080 ;;
    MB3) ouv=5200 ferm=3120 ;;
    MB4) ouv=9600 ferm=5760 ;;
    MB5) ouv=3000 ferm=3000 ;;
  esac
  "$target/phasma-shell" launcher
  no=$(rafale "$mb-o" $ouv)
  sleep 3; capture "$mb-ouvert"
  vc couleur "$out/$mb-ouvert.png" "$accent" 500 > /dev/null \
    || { echo "KO $mb : lanceur pas ouvert"; cat "$out/accueil.log"; exit 1; }
  n=$(intermediaires "$mb-o" "$no" bureau "$mb-ouvert")
  [ "$n" -ge 1 ] || { echo "KO $mb : aucune image entre le bureau et le lanceur ouvert"; exit 1; }
  read -r acc_n acc_y < <(accent_info "$mb-ouvert")
  case $mb in
    MB2)
      # Montée depuis le dock : l'accent passe plus bas que sa place.
      bas=0
      for i in $(seq "$no"); do
        read -r an ay < <(accent_info "$mb-o-$i")
        if [ "$an" -gt 200 ] && [ "$ay" -gt $((acc_y + 40)) ]; then bas=1; fi
      done
      [ "$bas" = 1 ] || { echo "KO MB2 : la palette ne monte pas d'en bas"; exit 1; }
      ;;
    MB4)
      # Matrice : le front de la vague, en carrés d'accent, en plus de l'accent de la palette.
      vague=0
      for i in $(seq "$no"); do
        read -r an _ < <(accent_info "$mb-o-$i")
        if [ "$an" -gt $((acc_n + 3000)) ]; then vague=1; fi
      done
      [ "$vague" = 1 ] || { echo "KO MB4 : pas de carrés d'accent"; exit 1; }
      ;;
  esac
  "$target/phasma-shell" launcher
  nf=$(rafale "$mb-f" $ferm)
  sleep 3; capture "$mb-ferme"
  [ "$(ecart "$mb-ferme" bureau)" -lt 500 ] || { echo "KO $mb : lanceur pas refermé"; exit 1; }
  nf=$(intermediaires "$mb-f" "$nf" "$mb-ouvert" bureau)
  [ "$nf" -ge 1 ] || { echo "KO $mb : fermeture sans image intermédiaire"; exit 1; }
  echo "OK $mb : $n image(s) en route à l'ouverture, $nf à la fermeture"
done

# Tableau de bord (WD4) : il s'ouvre et se ferme aussi en route (MB5).
"$target/phasma-shell" dashboard
nt=$(rafale tableau-o 3000)
sleep 3; capture tableau
"$target/phasma-shell" dashboard
sleep 5; capture tableau-ferme
n=$(intermediaires tableau-o "$nt" bureau tableau)
[ "$n" -ge 1 ] && [ "$(ecart tableau-ferme bureau)" -lt 500 ] \
  || { echo "KO tableau de bord : $n image(s) en route"; exit 1; }
echo "OK tableau de bord en fondu"

# Éditeur des états : cadre FE1 (barre de COSMIC), FE2 (trois points), FE4 (en-tête module).
editeur() {
  style frame "$1"
  "$target/phasma-shell" states-editor > "$out/editeur-$1.log" 2>&1 &
  local pid=$!
  sleep 4
  capture "editeur-$1"
  kill $pid; wait $pid 2>/dev/null || true
  sleep 1
}
editeur FE1; editeur FE2; editeur FE4
# Sway met la fenêtre sur tout l'écran, sous sa barre de titre : les points de FE2 en haut à
# gauche, le filet de FE4 sous l'en-tête (y de 55 à 70).
points() { vc zone "$out/editeur-$1.png" "$accent" 0 0 140 50; }
# Filet en accent si l'éditeur a le focus, gris sinon (sous sway, libcosmic ne voit pas toujours
# le focus de la fenêtre qui vient de s'ouvrir).
filet() {
  echo $(( $(vc zone "$out/editeur-$1.png" "$accent" 0 55 1280 70) \
    + $(vc zone "$out/editeur-$1.png" "#3D4341" 0 55 1280 70) ))
}
echo "point « fermer » : FE1 $(points FE1), FE2 $(points FE2) ; filet : FE1 $(filet FE1), FE4 $(filet FE4) pixels"
[ "$(points FE2)" -ge 60 ] && [ "$(points FE1)" -lt 20 ] || { echo "KO FE2 : pas de point « fermer » en accent"; exit 1; }
[ "$(filet FE4)" -ge 1000 ] && [ "$(filet FE1)" -lt 100 ] && [ "$(filet FE2)" -lt 100 ] \
  || { echo "KO FE4 : pas de filet d'accent"; exit 1; }
echo "OK cadres FE2 et FE4 de l'éditeur"

kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
echo "OK animations MB1 à MB5, cadres FE2 et FE4"
