#!/usr/bin/env bash
# Télécharge les polices listées dans fonts.sha256 dans <dossier>/<famille>/ et vérifie chaque
# empreinte : un fichier différent arrête la construction de l'image.
# Usage : image/fetch-fonts.sh image/fonts.sha256 <dossier>
# Cache : $PHASMA_FONTS_CACHE (défaut ~/.cache/phasma/fonts) ; une police déjà là avec la bonne
# empreinte n'est pas retéléchargée (GitHub répond 429 aux téléchargements trop rapprochés).
set -euo pipefail
list=$1 out=$2
cache=${PHASMA_FONTS_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/phasma/fonts}
commit=$(grep -o 'commit [0-9a-f]\{40\}' "$list" | cut -d' ' -f2)
grep -v '^#' "$list" | while read -r sum path; do
  [ -n "$path" ] || continue
  dest="$out/$(basename "$(dirname "$path")")/$(basename "$path")"
  mkdir -p "$(dirname "$dest")"
  url="https://raw.githubusercontent.com/google/fonts/$commit/$(sed -e 's/\[/%5B/g' -e 's/\]/%5D/g' -e 's/,/%2C/g' <<<"$path")"
  cached="$cache/$sum"
  if ! echo "$sum  $cached" | sha256sum -c --quiet - > /dev/null 2>&1; then
    mkdir -p "$cache"
    curl -sSfL --retry 5 --retry-delay 15 -o "$cached.part" "$url"
    echo "$sum  $cached.part" | sha256sum -c --quiet -
    mv "$cached.part" "$cached"
  fi
  cp "$cached" "$dest"
done
echo "OK polices dans $out"
