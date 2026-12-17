#!/bin/bash
# Lancé dans le système de l'ISO Pop!_OS par construire.sh : retire Flatpak, installe PHASMA.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
apt-get update -q

# pop-desktop (paquet essentiel) dépend de flatpak : phasma-sans-flatpak en tient lieu et le
# retire, pop-desktop et le reste du bureau restent.
apt-get install -y -q --no-install-recommends /tmp/phasma-debs/*.deb
[ "$(dpkg-query -W --showformat='${db:Status-Status}' flatpak 2> /dev/null)" != installed ] \
  || { echo "flatpak encore installé" >&2; exit 1; }
dpkg --purge flatpak > /dev/null 2>&1 || true
dpkg -s phasma phasma-model phasma-sans-flatpak pop-desktop > /dev/null
apt-get clean
rm -rf /var/lib/apt/lists/* /var/lib/flatpak /etc/flatpak
