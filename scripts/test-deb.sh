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
# Source du dépôt PHASMA (LNX-103) posée ; retirée pour la suite, qui ne joint pas le vrai dépôt
# (scripts/test-apt.sh teste un dépôt servi en local).
[ -s /etc/apt/sources.list.d/phasma.sources ] && [ -s /usr/share/keyrings/phasma-archive-keyring.asc ] \
  || ko "source du dépôt PHASMA"
rm /etc/apt/sources.list.d/phasma.sources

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

# Mises à jour par apt (LNX-101) : le passage quotidien d'unattended-upgrades est coupé, le mode
# proposé rafraîchit puis simule sans rien installer, le mode auto passe par unattended-upgrade.
conf=$(apt-config dump)
grep -qx 'APT::Periodic::Unattended-Upgrade "0";' <<<"$conf" || ko "unattended-upgrades encore quotidien"
# Dépôts connus seulement, et aucune option de dpkg imposée à tout apt (revue de Revuo, #62 et #63).
grep -q '"origin=pop-os-release";' <<<"$conf" && ! grep -q 'origin=\*' <<<"$conf" || ko "dépôts suivis"
! grep -q 'force-confold' <<<"$conf" || ko "option de dpkg imposée à tout apt"
# Mise à jour demandée : aussi sur batterie et connexion limitée (revue de Revuo sur #62).
demande=$(APT_CONFIG=/usr/share/phasma/mise-a-jour-demandee.conf apt-config dump)
grep -qx 'Unattended-Upgrade::OnlyOnACPower "false";' <<<"$demande" \
  && grep -qx 'Unattended-Upgrade::Skip-Updates-On-Metered-Connections "false";' <<<"$demande" \
  || ko "réglages de la mise à jour demandée"
phasma-update --dry-run apply > "$debs/apply.txt"
grep -qx "apt-get update -q" "$debs/apply.txt" \
  && grep -qx "env APT_CONFIG=/usr/share/phasma/mise-a-jour-demandee.conf unattended-upgrade" "$debs/apply.txt" \
  || { cat "$debs/apply.txt"; ko "plan de mise à jour"; }
phasma-update set-mode prompt > /dev/null
before=$(dpkg-query -W --showformat='${Package} ${Version}\n' | md5sum)
phasma-update scheduled > "$debs/propose.txt" || { cat "$debs/propose.txt"; ko "mode proposé"; }
[ "$(dpkg-query -W --showformat='${Package} ${Version}\n' | md5sum)" = "$before" ] || ko "le mode proposé a installé"
if grep -q "disponible" "$debs/propose.txt"; then
  [ -s /run/phasma/update-available ] || ko "marqueur de la notification absent"
  echo "OK mode proposé : $(wc -l < /run/phasma/update-available) paquet(s) signalé(s), rien d'installé"
else
  grep -qx "système à jour" "$debs/propose.txt" || { cat "$debs/propose.txt"; ko "mode proposé"; }
  echo "OK mode proposé : système à jour, rien d'installé"
fi
phasma-update set-mode auto > /dev/null
# Accord de l'utilisateur (ce que lance la notification) : les mises à jour s'installent.
pending() { apt-get -s -q dist-upgrade | grep -c '^Inst ' || true; }
avant=$(pending)
phasma-update apply > "$debs/apply-reel.txt" 2>&1 || { tail -20 "$debs/apply-reel.txt"; ko "phasma-update apply"; }
apres=$(pending)
[ "$avant" -eq 0 ] || [ "$apres" -lt "$avant" ] || ko "apply n'a rien installé ($avant puis $apres)"
[ ! -e /run/phasma/update-available ] || ko "marqueur resté après apply"
echo "OK apply : mises à jour installées par unattended-upgrade ($avant paquet(s) en attente, $apres après)"
# La liste annoncée est celle qu'apply installe : juste après, le mode proposé n'a plus rien à
# signaler (avec la simulation de dist-upgrade, les paquets retenus revenaient sans fin).
phasma-update set-mode prompt > /dev/null
phasma-update scheduled > "$debs/propose-apres.txt" || { cat "$debs/propose-apres.txt"; ko "mode proposé"; }
grep -qx "système à jour" "$debs/propose-apres.txt" && [ ! -e /run/phasma/update-available ] \
  || { cat "$debs/propose-apres.txt"; ko "mises à jour encore annoncées après apply"; }
phasma-update set-mode auto > /dev/null
echo "OK après apply, le mode proposé n'annonce plus rien"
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

# phasma-sans-flatpak (LNX-102) : tient lieu de flatpak pour qui en dépend et le retire.
if ls "$debs"/phasma-sans-flatpak_*_all.deb > /dev/null 2>&1; then
  apt-get install -y -q --no-install-recommends flatpak > /dev/null 2>&1 || ko "installation de flatpak"
  apt-get install -y -q "$debs"/phasma-sans-flatpak_*_all.deb > /dev/null 2>&1 || ko "phasma-sans-flatpak"
  [ "$(dpkg-query -W --showformat='${db:Status-Status}' flatpak 2> /dev/null)" != installed ] || ko "flatpak resté"
  echo "OK phasma-sans-flatpak : Flatpak retiré"
fi
