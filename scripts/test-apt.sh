#!/usr/bin/env bash
# Test du dépôt apt (LNX-103), en root sur Ubuntu 26.04 jetable (conteneur de la CI ou
# `docker run`) : publication par packaging/apt/publier.sh avec une clé jetable, dépôt servi en
# local, installation par apt avec vérification de la signature, mise à jour proposée puis
# installée par phasma-update (l'origine PHASMA est bien suivie), dépôt altéré refusé, trois
# versions gardées. La vraie publication (GitHub Pages, clé de la CI) n'est pas faite ici.
#
# Usage : scripts/test-apt.sh <dossier-des-paquets>
set -euo pipefail
debs=$(realpath "$1")
ko() { echo "KO $*"; exit 1; }
export DEBIAN_FRONTEND=noninteractive
work=$(mktemp -d)
trap 'kill "${serveur:-}" 2> /dev/null || true; rm -rf "$work"' EXIT

apt-get update -q > /dev/null
apt-get install -y -q --no-install-recommends apt-utils gnupg python3 > /dev/null

# Clé jetable, sans phrase de passe ; publier.sh prend la clé publique livrée, ici remplacée.
export GNUPGHOME=$work/gnupg
mkdir -m 700 "$GNUPGHOME"
gpg --batch --quiet --passphrase '' --quick-gen-key "PHASMA essai <essai@phasma.invalid>" ed25519 sign 1d
cle=$work/cle.asc
gpg --armor --export > "$cle"
export PHASMA_APT_PUBLIC_KEY=$cle

# Version suivante du paquet `phasma` : le même, renuméroté.
renumeroter() { # <deb> <version> <sortie>
  local x=$work/x
  rm -rf "$x"; dpkg-deb -R "$1" "$x"
  sed -i "s/^Version: .*/Version: $2/" "$x/DEBIAN/control"
  dpkg-deb --root-owner-group -Zxz --build "$x" "$3" > /dev/null
}
deb=$(ls "$debs"/phasma_*_amd64.deb)
v=$(dpkg-deb -f "$deb" Version)

mkdir "$work/lot1" "$work/repo"
cp "$debs"/phasma-model_*_all.deb "$deb" "$work/lot1/"
packaging/apt/publier.sh "$work/lot1" "$work/repo" > /dev/null
[ -s "$work/repo/dists/resolute/InRelease" ] && [ -s "$work/repo/phasma-archive-keyring.asc" ] \
  && [ -e "$work/repo/.nojekyll" ] || ko "dépôt incomplet"
grep -qx "Origin: PHASMA" "$work/repo/dists/resolute/Release" || ko "origine du dépôt"
echo "OK publication : dépôt signé, origine PHASMA"

(cd "$work/repo" && exec python3 -m http.server -b 127.0.0.1 8099 > /dev/null 2>&1) &
serveur=$!
for _ in $(seq 40); do python3 -c 'import urllib.request as u; u.urlopen("http://127.0.0.1:8099/")' 2> /dev/null && break; sleep 0.25; done
cp "$cle" /usr/share/keyrings/phasma-essai.asc
sources=/etc/apt/sources.list.d/phasma-essai.sources
printf 'Types: deb\nURIs: http://127.0.0.1:8099\nSuites: resolute\nComponents: main\nSigned-By: /usr/share/keyrings/phasma-essai.asc\n' \
  > "$sources"

# Un faux bureau de COSMIC et un fond, comme dans test-deb.sh.
printf '#!/bin/sh\necho bureau-cosmic\n' > /usr/bin/cosmic-files-applet && chmod +x /usr/bin/cosmic-files-applet
mkdir -p /usr/share/backgrounds/cosmic
cp crates/phasma-depth/tests/fixtures/scene.png /usr/share/backgrounds/cosmic/

apt-get update -q > "$work/update.log" 2>&1 || { cat "$work/update.log"; ko "apt-get update sur le dépôt"; }
apt-get install -y -q --no-install-recommends phasma > "$work/install.log" 2>&1 \
  || { tail -30 "$work/install.log"; ko "installation depuis le dépôt"; }
[ "$(dpkg-query -W -f '${Version}' phasma)" = "$v" ] || ko "version installée"
[ -s /etc/apt/sources.list.d/phasma.sources ] && [ -s /usr/share/keyrings/phasma-archive-keyring.asc ] \
  || ko "source ou clé du vrai dépôt absente du paquet"
# Le vrai dépôt n'est pas joint ici : seule la source locale reste.
rm /etc/apt/sources.list.d/phasma.sources
echo "OK installation par apt depuis le dépôt signé (phasma $v, sa source et sa clé posées)"

# Une nouvelle version publiée : le mode proposé l'annonce, apply l'installe (origine PHASMA suivie).
mkdir "$work/lot2"
renumeroter "$deb" "$v.1" "$work/lot2/phasma_${v}.1_amd64.deb"
packaging/apt/publier.sh "$work/lot2" "$work/repo" > /dev/null
phasma-update set-mode prompt > /dev/null
apt-get update -q > /dev/null 2>&1
phasma-update scheduled > "$work/propose.txt" || { cat "$work/propose.txt"; ko "mode proposé"; }
grep -qx phasma /run/phasma/update-available || { cat "$work/propose.txt"; ko "nouvelle version non annoncée"; }
phasma-update apply > "$work/apply.txt" 2>&1 || { tail -20 "$work/apply.txt"; ko "apply"; }
[ "$(dpkg-query -W -f '${Version}' phasma)" = "$v.1" ] || { tail -20 "$work/apply.txt"; ko "nouvelle version pas installée"; }
echo "OK mise à jour : $v.1 annoncée par le mode proposé, installée par phasma-update apply"

# Trois versions gardées.
for n in 2 3; do
  mkdir "$work/lot$((n + 1))"
  renumeroter "$deb" "$v.$n" "$work/lot$((n + 1))/phasma_${v}.${n}_amd64.deb"
  packaging/apt/publier.sh "$work/lot$((n + 1))" "$work/repo" > /dev/null
done
reste=$(cd "$work/repo/pool/main/phasma" && ls)
[ "$(wc -l <<< "$reste")" -eq 3 ] && ! grep -q "phasma_${v}_amd64.deb" <<< "$reste" \
  || { echo "$reste"; ko "versions gardées"; }
echo "OK trois versions de phasma gardées, la plus ancienne retirée"

# Republier une version déjà là ne change pas son fichier (même version, même empreinte).
avant=$(sha256sum "$work"/repo/pool/main/phasma-model/*.deb)
modele=$(ls "$debs"/phasma-model_*_all.deb)
mkdir "$work/lot5"; sleep 1   # reconstruit avec d'autres dates : autres octets, même version
renumeroter "$modele" "$(dpkg-deb -f "$modele" Version)" "$work/lot5/${modele##*/}"
! cmp -s "$modele" "$work/lot5/${modele##*/}" || ko "paquet reconstruit identique, test sans objet"
packaging/apt/publier.sh "$work/lot5" "$work/repo" > /dev/null
[ "$(sha256sum "$work"/repo/pool/main/phasma-model/*.deb)" = "$avant" ] || ko "version publiée remplacée"
echo "OK une version déjà publiée n'est pas remplacée"

# Dépôt altéré après signature : apt le refuse.
sed -i 's/^Label: PHASMA/Label: PHASMA altere/' "$work/repo/dists/resolute/InRelease"
if apt-get update -q > "$work/altere.log" 2>&1 && ! grep -q "^W:.*127.0.0.1" "$work/altere.log"; then
  cat "$work/altere.log"; ko "dépôt altéré accepté"
fi
echo "OK dépôt altéré refusé par apt"
