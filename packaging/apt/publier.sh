#!/usr/bin/env bash
# Dépôt apt de PHASMA (LNX-103, Q-12) : ajoute des paquets au dépôt public `phasma-apt` (servi par
# GitHub Pages) et le signe. Le dépôt ne contient que des paquets construits : le code reste dans
# `phasma-linux`, privé.
#
# Usage : packaging/apt/publier.sh <dossier-des-paquets> <dossier-du-dépôt>
# Clé de signature : GnuPG la prend dans son trousseau ($GNUPGHOME) ; PHASMA_APT_KEY_ID la choisit
# s'il y en a plusieurs. Outils : apt-utils (apt-ftparchive), gnupg.
#
# Mise en page (une seule suite, `resolute`, composant `main`) :
#   pool/main/<paquet>/<fichier>.deb
#   dists/resolute/{Release,InRelease,Release.gpg}
#   dists/resolute/main/binary-{amd64,all}/Packages{,.gz}
#   phasma-archive-keyring.asc  (clé publique, aussi livrée par le paquet `phasma`)
# Les trois dernières versions de chaque paquet restent dans le pool (retour en arrière possible
# avec `apt install paquet=version`), les plus anciennes sont retirées.
set -euo pipefail
debs=$(realpath "$1")
repo=$(realpath "$2")
here=$(cd "$(dirname "$0")" && pwd)
suite=resolute
shopt -s nullglob   # aucun paquet : dépôt vide mais signé (premier jour, apt update réussit)
garder=3

mkdir -p "$repo/pool/main"
# Une version déjà publiée n'est jamais remplacée : apt attend le même fichier pour la même
# version, et le dépôt git de phasma-apt ne reprend pas à chaque fois les ~60 Mo du modèle
# reconstruit (revue de Revuo sur #68).
for deb in "$debs"/*.deb; do
  nom=$(dpkg-deb -f "$deb" Package)
  mkdir -p "$repo/pool/main/$nom"
  publie="$repo/pool/main/$nom/${deb##*/}"
  if [ ! -e "$publie" ]; then
    cp "$deb" "$repo/pool/main/$nom/"
  elif ! cmp -s "$deb" "$publie"; then
    echo "déjà publié, gardé tel quel : ${deb##*/}" >&2
  fi
done

# Les plus anciennes versions de chaque paquet partent (ordre des versions de dpkg).
for dossier in "$repo"/pool/main/*/; do
  fichiers=()
  for f in "$dossier"*.deb; do
    v=$(dpkg-deb -f "$f" Version)
    i=${#fichiers[@]}
    while ((i > 0)) && dpkg --compare-versions "$(dpkg-deb -f "${fichiers[i-1]}" Version)" gt "$v"; do
      fichiers[i]=${fichiers[i-1]}; i=$((i - 1))
    done
    fichiers[i]=$f
  done
  for ((i = 0; i < ${#fichiers[@]} - garder; i++)); do rm -f "${fichiers[i]}"; done
done

cd "$repo"
rm -rf "dists/$suite"
for arch in amd64 all; do
  d="dists/$suite/main/binary-$arch"
  mkdir -p "$d"
  apt-ftparchive --arch "$arch" packages pool/main > "$d/Packages"
  gzip -9nk "$d/Packages"
done
apt-ftparchive \
  -o APT::FTPArchive::Release::Origin=PHASMA \
  -o APT::FTPArchive::Release::Label=PHASMA \
  -o APT::FTPArchive::Release::Suite=$suite \
  -o APT::FTPArchive::Release::Codename=$suite \
  -o APT::FTPArchive::Release::Architectures="amd64 all" \
  -o APT::FTPArchive::Release::Components=main \
  -o APT::FTPArchive::Release::Description="PHASMA pour Pop!_OS 26.04" \
  release "dists/$suite" > Release.tmp
mv Release.tmp "dists/$suite/Release"

cle=(${PHASMA_APT_KEY_ID:+--local-user "$PHASMA_APT_KEY_ID"})
gpg --batch --yes "${cle[@]}" --clearsign -o "dists/$suite/InRelease" "dists/$suite/Release"
gpg --batch --yes "${cle[@]}" --armor --detach-sign -o "dists/$suite/Release.gpg" "dists/$suite/Release"

# La clé publique, pour qui installe à la main ; Pages sans Jekyll (sinon les fichiers commençant
# par « _ » ou « . » seraient ignorés).
cp "${PHASMA_APT_PUBLIC_KEY:-$here/phasma-archive-keyring.asc}" phasma-archive-keyring.asc
touch .nojekyll
echo "dépôt prêt : $(find pool -name '*.deb' | wc -l) paquet(s), suite $suite"
