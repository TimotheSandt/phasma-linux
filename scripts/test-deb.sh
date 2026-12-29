#!/usr/bin/env bash
# Test des paquets Debian (LNX-100), en root sur Ubuntu 26.04 jetable (conteneur de la CI ou
# `docker run`) : installation par apt (dépendances comprises), fichiers posés, bureau de COSMIC
# détourné puis rendu, services activés, thème de démarrage choisi, puis désinstallation.
# Le démarrage réel et la session COSMIC ne sont pas vérifiés ici (voir docs/GAPS.md).
#
# Usage : scripts/test-deb.sh <dossier-des-paquets>
set -euo pipefail
debs=$(realpath "$1")
ko() { echo "KO $*"; exit 1; }
export DEBIAN_FRONTEND=noninteractive

# Un faux bureau de COSMIC, pour vérifier qu'il est mis de côté puis rendu.
printf '#!/bin/sh\necho bureau-cosmic\n' > /usr/bin/cosmic-files-applet
chmod +x /usr/bin/cosmic-files-applet
# Une image de fond comme celles de COSMIC, pour les couches du démarrage.
mkdir -p /usr/share/backgrounds/cosmic
cp crates/phasma-depth/tests/fixtures/scene.png /usr/share/backgrounds/cosmic/

apt-get update -q > /dev/null
apt-get install -y -q --no-install-recommends "$debs"/phasma-model_*_all.deb "$debs"/phasma_*_amd64.deb \
  > "$debs/installation.log" 2>&1 || { tail -30 "$debs/installation.log"; ko "installation par apt"; }
echo "OK installation par apt, dépendances comprises"

for f in /usr/bin/phasma-shell /usr/bin/phasma-update /usr/share/phasma/models/model-small.onnx \
  /usr/share/plymouth/themes/phasma/logo.png /usr/share/plymouth/themes/phasma/couche-2.png \
  /usr/lib/systemd/system/phasma-update.timer /etc/xdg/autostart/phasma-wallpaper.desktop; do
  [ -s "$f" ] || ko "fichier absent : $f"
done
phasma-shell model | grep -qx /usr/share/phasma/models/model-small.onnx || ko "modèle du système pas utilisé"
fonts=$(fc-list : family)
grep -q "Instrument Serif" <<<"$fonts" || ko "polices"
echo "OK fichiers, modèle du système, polices, couches du démarrage"

[ "$(readlink /usr/bin/cosmic-files-applet)" = /usr/libexec/phasma/bureau ] || ko "bureau pas détourné"
[ "$(/usr/bin/cosmic-files-applet.cosmic)" = bureau-cosmic ] || ko "bureau d'origine perdu"
mkdir -p /root/.config/phasma && touch /root/.config/phasma/bureau-cosmic
[ "$(HOME=/root /usr/bin/cosmic-files-applet)" = bureau-cosmic ] || ko "retour au bureau de COSMIC"
rm /root/.config/phasma/bureau-cosmic
echo "OK bureau de COSMIC détourné vers PHASMA, original gardé"

[ -L /etc/systemd/system/timers.target.wants/phasma-update.timer ] || ko "minuteur pas activé"
[ -L /etc/systemd/user/default.target.wants/phasma-update-notify.path ] || ko "notification pas activée"
[ "$(readlink -f /etc/alternatives/default.plymouth)" = /usr/share/plymouth/themes/phasma/phasma.plymouth ] \
  || ko "thème de démarrage pas choisi"
echo "OK minuteur des mises à jour, notification, thème de démarrage par défaut"

# Mise à jour (le même paquet réinstallé, revue de Revuo sur #61) : le détournement déjà en place
# tient, et un autre thème de démarrage choisi par l'utilisateur n'est pas écrasé.
autre=/usr/share/plymouth/themes/autre/autre.plymouth
mkdir -p "${autre%/*}" && printf '[Plymouth Theme]\nName=autre\n' > "$autre"
update-alternatives --install /usr/share/plymouth/themes/default.plymouth default.plymouth "$autre" 10 \
  > /dev/null
update-alternatives --set default.plymouth "$autre" > /dev/null
apt-get install -y -q --reinstall "$debs"/phasma_*_amd64.deb > "$debs/mise-a-jour.log" 2>&1 \
  || { tail -30 "$debs/mise-a-jour.log"; ko "mise à jour (réinstallation)"; }
[ "$(readlink /usr/bin/cosmic-files-applet)" = /usr/libexec/phasma/bureau ] || ko "bureau après mise à jour"
[ "$(/usr/bin/cosmic-files-applet.cosmic)" = bureau-cosmic ] || ko "bureau d'origine perdu à la mise à jour"
[ "$(readlink -f /etc/alternatives/default.plymouth)" = "$autre" ] \
  || ko "thème choisi par l'utilisateur écrasé par la mise à jour"
echo "OK mise à jour : détournement gardé, thème de démarrage de l'utilisateur respecté"

apt-get remove -y -q phasma > /dev/null 2>&1 || ko "désinstallation"
[ "$(/usr/bin/cosmic-files-applet)" = bureau-cosmic ] || ko "bureau de COSMIC pas rendu"
[ ! -e /etc/systemd/system/timers.target.wants/phasma-update.timer ] || ko "minuteur resté actif"
[ "$(readlink -f /etc/alternatives/default.plymouth)" != /usr/share/plymouth/themes/phasma/phasma.plymouth ] \
  || ko "thème de démarrage resté"
echo "OK désinstallation : bureau de COSMIC rendu, minuteur et thème retirés"

apt-get purge -y -q phasma > /dev/null 2>&1 || ko "purge"
[ ! -e /usr/share/plymouth/themes/phasma ] && [ ! -e /var/lib/phasma ] || ko "fichiers restés après la purge"
! dpkg-divert --list | grep -q cosmic-files-applet || ko "détournement resté après la purge"
[ "$(/usr/bin/cosmic-files-applet)" = bureau-cosmic ] || ko "bureau de COSMIC après la purge"
echo "OK purge : thème, état et détournement retirés"
