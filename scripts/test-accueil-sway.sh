#!/usr/bin/env bash
# Test de bout en bout de la page d'accueil (LNX-30, LNX-32) et de son lien avec le fond (LNX-20),
# sur sway sans écran (backend headless, rendu logiciel) avec un pointeur virtuel.
# Comme sous COSMIC, l'accueil couvre le bureau : le fond ne reçoit plus la souris lui-même, il
# bouge seulement si l'accueil lui transmet le pointeur.
# Paquets (Ubuntu) : sway grim wtype mesa-vulkan-drivers libxkbcommon-dev dbus systemd python3.
#
# Usage : scripts/test-accueil-sway.sh <dossier-cible-cargo> <modèle.onnx> <dossier-de-sortie>
set -euo pipefail
target=$1 model=$2 out=$3
mkdir -p "$out"
run=$(mktemp -d)
chmod 700 "$run"
export XDG_RUNTIME_DIR=$run
printf 'output HEADLESS-1 mode 1280x720\n' > "$run/sway.cfg"
# Bus de session privé : l'accueil y reprend org.freedesktop.FileManager1 sans toucher à la
# session de l'utilisateur.
bus=$(dbus-daemon --session --fork --print-address=1 --print-pid=1 --address="unix:path=$run/bus")
export DBUS_SESSION_BUS_ADDRESS=$(head -1 <<<"$bus")
buspid=$(tail -1 <<<"$bus")
cleanup() { kill $(jobs -p) "$buspid" 2>/dev/null || true; }
trap cleanup EXIT

# Deux apps témoins, une par page : un clic sur l'icône écrit un fichier.
# Seules les apps témoins sont installées (les positions dans « Apps » ne dépendent pas de la
# machine) ; les icônes et les pilotes graphiques (Vulkan, EGL) du système restent visibles.
mkdir -p "$run/systeme"
for d in icons vulkan glvnd egl; do
  [ -e "/usr/share/$d" ] && ln -s "/usr/share/$d" "$run/systeme/$d"
done
export XDG_DATA_HOME=$run/data XDG_CONFIG_HOME=$run/config XDG_DATA_DIRS=$run/systeme XDG_STATE_HOME=$run/state
mkdir -p "$XDG_DATA_HOME/applications" "$XDG_CONFIG_HOME/phasma"
for app in a b; do
  printf '[Desktop Entry]\nType=Application\nName=Témoin %s\nIcon=utilities-terminal\nExec=sh -c "echo %s > %s/lance-%s"\n' \
    "$app" "$app" "$run" "$app" > "$XDG_DATA_HOME/applications/temoin-$app.desktop"
done
printf 'paged = true\nhome = 0\n[[page]]\napps = ["temoin-a"]\n[[page]]\napps = ["temoin-b"]\n' \
  > "$XDG_CONFIG_HOME/phasma/pages.toml"

# Un widget dont l'API est un petit serveur HTTP local (réseau local : autorisé explicitement).
mkdir -p "$run/api"
cp crates/phasma-core/tests/fixtures/widget-exemple-reponse.json "$run/api/meteo.json"
python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$run/api" > "$out/api.log" 2>&1 &
for _ in $(seq 50); do port=$(grep -o 'port [0-9]*' "$out/api.log" | grep -o '[0-9]*' || true); [ -n "$port" ] && break; sleep 0.1; done
[ -n "$port" ] || { echo "KO serveur HTTP local"; cat "$out/api.log"; exit 1; }
sed -e 's/"meteo-paris"/"meteo-test"/' -e "s#https://api.open-meteo.com[^\"]*#http://127.0.0.1:$port/meteo.json#" \
  crates/phasma-core/tests/fixtures/widget-exemple.json > "$run/meteo-test.json"
"$target/phasma-shell" widget-add "$run/meteo-test.json" --reseau-local
"$target/phasma-shell" widget-test meteo-test | tee "$out/widget-test.txt"
grep -q "Température (°C) = 7.0" "$out/widget-test.txt"
"$target/phasma-shell" pages widget 1 meteo-test > /dev/null
"$target/phasma-shell" pages > "$out/pages.txt"

WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway -c "$run/sway.cfg" > "$out/sway.log" 2>&1 &
for _ in $(seq 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY=wayland-1

# Clavier virtuel présent dès le début (sway sans appareils : sinon pas de clavier dans la session).
wtype -k F24 -s 600000 &
mkfifo "$run/pointeur"
"$target/examples/pointeur_virtuel" 1280 720 < "$run/pointeur" > "$out/pointeur.log" 2>&1 &
exec 3> "$run/pointeur"
echo "640 360" >&3

"$target/phasma-shell" wallpaper crates/phasma-depth/tests/fixtures/scene.png --model "$model" \
  > "$out/fond.log" 2>&1 &
fond=$!
for _ in $(seq 120); do
  grim "$out/centre.png" 2>/dev/null && "$target/examples/verifier_capture" balle "$out/centre.png" && break
  kill -0 $fond 2>/dev/null || { cat "$out/fond.log"; exit 1; }
  sleep 0.5
done
[ -S "$run/phasma-pointer.sock" ] || { echo "KO le fond n'écoute pas l'accueil"; cat "$out/fond.log"; exit 1; }

# Faux gestionnaire de fichiers : note le dossier demandé.
mkdir -p "$run/bin"
printf '#!/bin/sh\necho "$1" >> %s/dossiers-ouverts\n' "$run" > "$run/bin/cosmic-files"
chmod +x "$run/bin/cosmic-files"
PATH="$run/bin:$PATH" "$target/phasma-shell" home > "$out/accueil.log" 2>&1 &
accueil=$!
sleep 4
kill -0 $accueil || { echo "KO l'accueil s'est arrêté"; cat "$out/accueil.log"; exit 1; }
grim "$out/accueil.png"
# L'accueil a appelé l'API du widget (2e requête après celle de widget-test) ; la CI peut être lente.
for _ in $(seq 30); do [ "$(grep -c 'GET /meteo.json' "$out/api.log")" -ge 2 ] && break; sleep 0.5; done
[ "$(grep -c 'GET /meteo.json' "$out/api.log")" -ge 2 ] || { echo "KO widget jamais appelé par l'accueil"; cat "$out/accueil.log"; exit 1; }
sleep 1; grim "$out/accueil.png"
echo "OK widget : l'accueil a appelé son API"

# 1. Le fond suit le pointeur reçu par l'accueil.
echo "640 360" >&3; sleep 2; grim "$out/centre.png"
echo "0 0" >&3; sleep 2; grim "$out/haut-gauche.png"
echo "1280 720" >&3; sleep 2; grim "$out/bas-droite.png"
echo "640 360" >&3; sleep 2; grim "$out/retour.png"
"$target/examples/verifier_capture" parallax "$out/centre.png" "$out/haut-gauche.png" "$out/bas-droite.png" "$out/retour.png"

# 2. Un double clic sur la première icône de la page 1 lance « Témoin a » (un clic la
# sélectionne seulement, LNX-92).
echo "82 118" >&3; sleep 0.5; echo "double-clic" >&3
for _ in $(seq 20); do [ -f "$run/lance-a" ] && break; sleep 0.25; done
[ -f "$run/lance-a" ] || { echo "KO clic sur Témoin a sans effet"; cat "$out/accueil.log"; exit 1; }
echo "OK clic : Témoin a lancé"

# 3. Un cran de molette passe à la page 2 : la même place lance « Témoin b ».
echo "640 500" >&3; echo "molette 1" >&3; sleep 1; grim "$out/page-2.png"
echo "82 118" >&3; sleep 0.5; echo "double-clic" >&3
for _ in $(seq 20); do [ -f "$run/lance-b" ] && break; sleep 0.25; done
[ -f "$run/lance-b" ] || { echo "KO page 2 : Témoin b non lancé"; cat "$out/accueil.log"; exit 1; }
[ ! -f "$run/lance-a.2" ] && echo "OK molette : page 2, Témoin b lancé"

# 3 bis. Pages coupées (défaut depuis les retours de l'ISO) : la page d'accueil seule, la molette
# ne change plus de page ; les autres pages restent dans le fichier.
clic_lance() { # clic_lance <app> : un double clic en (82, 118) doit lancer cette app, et seulement elle
  rm -f "$run/lance-a" "$run/lance-b"
  echo "82 118" >&3; sleep 0.5; echo "double-clic" >&3
  for _ in $(seq 20); do [ -f "$run/lance-$1" ] && break; sleep 0.25; done
  [ -f "$run/lance-$1" ] || { echo "KO pages coupées : $1 non lancé"; cat "$out/accueil.log"; exit 1; }
}
"$target/phasma-shell" pages off > /dev/null; sleep 3
clic_lance a
echo "640 500" >&3; echo "molette 1" >&3; sleep 1
clic_lance a
[ ! -f "$run/lance-b" ] || { echo "KO pages coupées : la molette a changé de page"; exit 1; }
grep -q "temoin-b" "$XDG_CONFIG_HOME/phasma/pages.toml" || { echo "KO pages coupées : page 2 perdue"; exit 1; }
"$target/phasma-shell" pages on > /dev/null; sleep 3
echo "OK pages coupées : page d'accueil seule, molette sans effet, page 2 gardée"

# 4. « Afficher dans le dossier » (org.freedesktop.FileManager1) ouvre le dossier de l'élément.
busctl --address="$DBUS_SESSION_BUS_ADDRESS" call org.freedesktop.FileManager1 /org/freedesktop/FileManager1 \
  org.freedesktop.FileManager1 ShowItems ass 1 "file:///home/t/T%C3%A9l%C3%A9chargements/photo.jpg" ""
for _ in $(seq 20); do [ -f "$run/dossiers-ouverts" ] && break; sleep 0.25; done
grep -qx "/home/t/Téléchargements" "$run/dossiers-ouverts" || { echo "KO FileManager1"; cat "$out/accueil.log"; exit 1; }
echo "OK FileManager1 : dossier /home/t/Téléchargements ouvert"

# 5. Ajouter une app depuis le lanceur (LNX-91) : clic droit sur « Témoin b » dans la liste des
# apps, elle s'ajoute à la page montrée (page 1). Plus de bouton « Apps » sur l'accueil.
pages_file="$XDG_CONFIG_HOME/phasma/pages.toml"
echo "640 500" >&3; echo "molette -1" >&3; sleep 1; grim "$out/accueil-barre.png"
# LA1 : la grille de toutes les apps (LA2 ne montre que celles de la page sans recherche).
"$target/phasma-shell" style set launcher LA1 > /dev/null; sleep 2
# Le lanceur s'ouvre en s'animant (lent sous sway en rendu logiciel) : 3 s, et le pointeur
# bouge sur l'app avant le clic pour que la nouvelle surface le reçoive.
"$target/phasma-shell" launcher; sleep 3; grim "$out/lanceur.png"
# Sous sway sans écran, le premier clic droit sur le lanceur à peine ouvert est parfois perdu
# (une fois sur trois ou quatre en local, cause non trouvée, G-01) : jusqu'à trois essais.
for essai in 1 2 3; do
  echo "240 220" >&3; sleep 0.3; echo "245 225" >&3; sleep 0.3
  echo "clic-droit" >&3; sleep 1
  grep -q temoin-b <(python3 -c "import sys,tomllib; print(tomllib.load(open(sys.argv[1],'rb'))['page'][0]['apps'])" "$pages_file") && break
  echo "clic droit sur le lanceur sans effet (essai $essai)"
done
grim "$out/lanceur-ajout.png"
python3 - "$pages_file" <<'PY' || { echo "KO ajout depuis le lanceur"; cat "$pages_file"; exit 1; }
import sys, tomllib
pages = tomllib.load(open(sys.argv[1], "rb"))["page"]
assert pages[0]["apps"] == ["temoin-a", "temoin-b"], pages
PY
[ ! -f "$run/lance-b" ] || { echo "KO le clic droit a lancé l'app"; exit 1; }
"$target/phasma-shell" launcher; sleep 1
echo "OK lanceur : clic droit sur Témoin b, ajouté à la page 1 sans le lancer"
# Édition directe (LNX-92). Un clic sur le fond désélectionne ; un clic sélectionne Témoin a
# sans le lancer, un second clic sur l'app sélectionnée la lance ; clic droit, « Vers la page
# suivante » : elle passe à la page 2.
# Le lanceur ouvert a effacé la sélection laissée par les doubles clics de l'étape 3 bis.
echo "640 400" >&3; sleep 0.3; echo "645 405" >&3; sleep 0.3; echo "clic" >&3; sleep 0.5
rm -f "$run/lance-a"
echo "82 118" >&3; sleep 0.3; echo "clic" >&3; sleep 1.5; grim "$out/selection.png"
[ ! -f "$run/lance-a" ] || { echo "KO un simple clic a lancé l'app"; exit 1; }
echo "OK sélection : un clic ne lance pas l'app"
echo "clic" >&3
for _ in $(seq 20); do [ -f "$run/lance-a" ] && break; sleep 0.25; done
[ -f "$run/lance-a" ] || { echo "KO un clic sur l'app sélectionnée ne l'a pas lancée"; exit 1; }
echo "OK un clic sur l'app sélectionnée la lance"
# Un clic sur l'app, hors de son menu ouvert, ferme le menu sans la lancer (revue de Revuo sur
# #64). Le menu s'ouvre sous le pointeur, vers la droite et le bas : on clique au-dessus à gauche,
# toujours sur la tuile, puis le pointeur revient pour l'étape suivante.
rm -f "$run/lance-a"
echo "clic-droit" >&3; sleep 1; grim "$out/menu-app-ouvert.png"
echo "70 104" >&3; sleep 0.3; echo "72 106" >&3; sleep 0.3; echo "clic" >&3; sleep 1.5
grim "$out/menu-ferme.png"
[ ! -f "$run/lance-a" ] || { echo "KO un clic qui ferme le menu a lancé l'app"; exit 1; }
echo "OK un clic qui ferme le menu de l'app ne la lance pas"
echo "82 118" >&3; sleep 0.3
echo "clic-droit" >&3; sleep 1; grim "$out/menu-app.png"
echo "140 214" >&3; sleep 0.3; echo "clic" >&3; sleep 1
python3 - "$pages_file" <<'PY' || { echo "KO déplacement par le menu"; cat "$pages_file"; exit 1; }
import sys, tomllib
pages = tomllib.load(open(sys.argv[1], "rb"))["page"]
assert pages[0]["apps"] == ["temoin-b"], pages
assert pages[1]["apps"] == ["temoin-b", "temoin-a"], pages
PY
echo "OK clic droit : Témoin a déplacé vers la page 2 par son menu, enregistré"
# Clic droit sur le fond, « Modifier l'accueil » : la barre des pages (plus de bouton « Modifier »).
echo "640 400" >&3; sleep 0.3; echo "clic-droit" >&3; sleep 1; grim "$out/menu-fond.png"
echo "700 462" >&3; sleep 0.3; echo "clic" >&3; sleep 1; grim "$out/modifier.png"

# 6. « + Page » ajoute une page après la page courante, « Retirer la page » la retire.
echo "561 607" >&3; sleep 0.3; echo "clic" >&3; sleep 1; grim "$out/page-ajoutee.png"
python3 - "$pages_file" <<'PY' || { echo "KO « + Page »"; cat "$pages_file"; exit 1; }
import sys, tomllib
pages = tomllib.load(open(sys.argv[1], "rb"))["page"]
assert [p["apps"] for p in pages] == [["temoin-b"], [], ["temoin-b", "temoin-a"]], pages
PY
echo "OK « + Page » : page vide ajoutée en 2e position, enregistrée"
echo "692 607" >&3; sleep 0.3; echo "clic" >&3; sleep 1
python3 - "$pages_file" <<'PY' || { echo "KO « Retirer la page »"; cat "$pages_file"; exit 1; }
import sys, tomllib
pages = tomllib.load(open(sys.argv[1], "rb"))["page"]
assert [p["apps"] for p in pages] == [["temoin-b"], ["temoin-b", "temoin-a"]], pages
PY
echo "OK « Retirer la page » : la page vide est retirée"
echo "792 607" >&3; sleep 0.3; echo "clic" >&3; sleep 1   # « Terminé »
# Une sélection ne survit pas à un changement de page (revue de Revuo sur #59) : Témoin b
# sélectionné sur la page 2, molette vers la page 1 (où il est aussi), Suppr ne retire rien.
echo "82 118" >&3; sleep 0.3; echo "clic" >&3; sleep 0.5
echo "640 500" >&3; echo "molette -1" >&3; sleep 1; wtype -k Delete; sleep 1
python3 - "$pages_file" <<'PY' || { echo "KO sélection gardée après un changement de page"; cat "$pages_file"; exit 1; }
import sys, tomllib
pages = tomllib.load(open(sys.argv[1], "rb"))["page"]
assert [p["apps"] for p in pages] == [["temoin-b"], ["temoin-b", "temoin-a"]], pages
PY
echo "OK sélection effacée au changement de page : Suppr ne retire rien"
echo "640 500" >&3; echo "molette 1" >&3; sleep 1
# Suppr retire l'app sélectionnée (le clavier va à l'accueil quand on le clique). Page montrée :
# la 2, qui a pris la place de la page vide retirée.
echo "82 118" >&3; sleep 0.3; echo "clic" >&3; sleep 0.5; wtype -k Delete; sleep 1
python3 - "$pages_file" <<'PY' || { echo "KO Suppr"; cat "$pages_file"; exit 1; }
import sys, tomllib
pages = tomllib.load(open(sys.argv[1], "rb"))["page"]
assert [p["apps"] for p in pages] == [["temoin-b"], ["temoin-a"]], pages
PY
echo "OK Suppr : Témoin b sélectionné puis retiré de la page 2 (montrée après « Retirer la page »)"
# Glisser une app (LNX-93). Page 2 : Témoin a puis Témoin b ; b glissée sur a passe devant.
"$target/phasma-shell" pages add 2 temoin-b > /dev/null; sleep 3
glisse() { # glisse <x y de départ> <x y>… : bouton tenu, pointeur déplacé par étapes, relâché
  echo "$1" >&3; sleep 0.3; echo "appui" >&3; sleep 0.3; shift
  for p in "$@"; do echo "$p" >&3; sleep 0.25; done
  echo "lache" >&3; sleep 1
}
glisse "226 118" "200 118" "150 118" "100 118" "82 118"
python3 - "$pages_file" <<'PY' || { echo "KO glisser dans la page"; cat "$pages_file"; exit 1; }
import sys, tomllib
pages = tomllib.load(open(sys.argv[1], "rb"))["page"]
assert [p["apps"] for p in pages] == [["temoin-b"], ["temoin-b", "temoin-a"]], pages
PY
echo "OK glisser : Témoin b rangé devant Témoin a, enregistré"
# Témoin a tenu au bord gauche : la page 1 vient, il y est lâché.
echo "226 118" >&3; sleep 0.3; echo "appui" >&3; sleep 0.3
for p in "180 200" "100 250" "40 300" "10 300"; do echo "$p" >&3; sleep 0.25; done
sleep 1.5; grim "$out/glisse-bord.png"
for p in "200 350" "640 400"; do echo "$p" >&3; sleep 0.25; done
echo "lache" >&3; sleep 1
python3 - "$pages_file" <<'PY' || { echo "KO glisser au bord"; cat "$pages_file"; exit 1; }
import sys, tomllib
pages = tomllib.load(open(sys.argv[1], "rb"))["page"]
assert [p["apps"] for p in pages] == [["temoin-b", "temoin-a"], ["temoin-b"]], pages
PY
echo "OK bord de l'écran : Témoin a tenu à gauche, la page 1 est venue, il y est posé"

# 7. Screen State manuel qui remplace l'accueil : activé en ligne de commande, mis en pause d'un clic.
printf '{"id":"jeu","name":"Soirée jeu","apps":["temoin-a"],"widgets":["meteo-test"]}\n' > "$run/jeu.json"
"$target/phasma-shell" state-add "$run/jeu.json" > /dev/null
"$target/phasma-shell" state activate jeu > /dev/null
sleep 3; grim "$out/etat-actif.png"
echo "1062 119" >&3; sleep 0.3; echo "clic" >&3; sleep 1
"$target/phasma-shell" states > "$out/etats.txt"
grep -q "Soirée jeu.*\[en pause\]" "$out/etats.txt" || { echo "KO « Mettre en pause »"; cat "$out/etats.txt"; exit 1; }
echo "OK Screen State manuel : affiché à la place de l'accueil, mis en pause d'un clic"

# 8. Screen State automatique (température du widget > 5), affiché en page de gauche.
printf '{"id":"chaud","name":"Il fait doux","priority":1,"displayMode":"OVERLAY_LEFT","trigger":{"type":"api","condition":{"widgetId":"meteo-test","field":"temperature","operator":"gt","value":"5"}},"apps":["temoin-b"]}\n' > "$run/chaud.json"
"$target/phasma-shell" state-add "$run/chaud.json" > /dev/null
# Anti-rebond de 30 s, réévaluation toutes les 30 s : au plus ~65 s.
for _ in $(seq 90); do
  "$target/phasma-shell" states > "$out/etats.txt" 2>/dev/null
  grep -q "Il fait doux.*\[ACTIF\]" "$out/etats.txt" && break
  sleep 1
done
grep -q "Il fait doux.*\[ACTIF\]" "$out/etats.txt" || { echo "KO déclencheur d'API"; cat "$out/etats.txt" "$out/accueil.log"; exit 1; }
echo "640 500" >&3; echo "molette -1" >&3; sleep 1; echo "molette -1" >&3; sleep 1; grim "$out/etat-gauche.png"
echo "OK Screen State automatique : activé par la valeur du widget (anti-rebond compris)"
