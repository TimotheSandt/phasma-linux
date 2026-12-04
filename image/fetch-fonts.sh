#!/usr/bin/env bash
# Télécharge les polices listées dans fonts.sha256 dans <dossier>/<famille>/ et vérifie chaque
# empreinte : un fichier différent arrête la construction de l'image.
# Usage : image/fetch-fonts.sh image/fonts.sha256 <dossier>
set -euo pipefail
list=$1 out=$2
commit=$(grep -o 'commit [0-9a-f]\{40\}' "$list" | cut -d' ' -f2)
grep -v '^#' "$list" | while read -r sum path; do
  [ -n "$path" ] || continue
  dest="$out/$(basename "$(dirname "$path")")/$(basename "$path")"
  mkdir -p "$(dirname "$dest")"
  url="https://raw.githubusercontent.com/google/fonts/$commit/$(sed -e 's/\[/%5B/g' -e 's/\]/%5D/g' -e 's/,/%2C/g' <<<"$path")"
  curl -sSfL --retry 3 -o "$dest" "$url"
  echo "$sum  $dest" | sha256sum -c --quiet -
done
echo "OK polices dans $out"
