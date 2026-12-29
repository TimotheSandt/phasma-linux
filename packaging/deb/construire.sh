#!/usr/bin/env bash
# Paquets Debian de PHASMA pour Pop!_OS 26.04 (LNX-100, jalon L10) :
# - `phasma` (amd64) : phasma-shell, phasma-update, polices, thème de démarrage, services ;
# - `phasma-model` (all) : le modèle de profondeur MiDaS (~66 Mo), dans un paquet à part pour
#   ne pas le retélécharger à chaque mise à jour de PHASMA (version 2.1-<révision>, croissante).
# À lancer sur Ubuntu 26.04 (base de Pop!_OS 26.04), depuis la racine du dépôt, avec cargo,
# dpkg-dev et librsvg2-bin : les dépendances des binaires sont calculées par dpkg-shlibdeps.
#
# Usage : packaging/deb/construire.sh <dossier-de-sortie> [<version>]
# Sans version : l'étiquette du commit (v0.6.0 → 0.6.0), sinon la dernière étiquette suivie de la
# date du commit (0.6.0+20261217071500.gabc1234) : les étiquettes sont posées sur `main`, hors de
# l'histoire des jalons, et la date fait monter la version d'un commit au suivant.
set -euo pipefail
out=$(realpath -m "$1")
version=${2:-}
if [ -z "$version" ]; then
  if tag=$(git describe --tags --exact-match --match 'v[0-9]*' 2> /dev/null); then
    version=${tag#v}
  else
    last=$(git tag -l 'v[0-9]*' --sort=-v:refname | head -1)
    when=$(TZ=UTC git log -1 --format=%cd --date=format-local:%Y%m%d%H%M%S)
    version="$(sed 's/^v//' <<<"${last:-v0.0.0}")+$when.g$(git rev-parse --short HEAD)"
  fi
fi
grep -Eq '^[0-9][0-9A-Za-z.+~]*$' <<<"$version" || { echo "version invalide : $version" >&2; exit 2; }
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cargo build --release --locked -p phasma-shell -p phasma-update
bin=${CARGO_TARGET_DIR:-target}/release

# --- phasma-model ---
m=$work/model
mkdir -p "$m/DEBIAN" "$m/usr/share/phasma/models"
# Téléchargé (ou repris du cache) par notre code, qui vérifie l'empreinte SHA-256.
cp "$("$bin/phasma-shell" model)" "$m/usr/share/phasma/models/"
# Version croissante du paquet du modèle (revue de Revuo sur #61 : une empreinte ne se trie pas).
# Changer de modèle : nouvelle empreinte ici et révision + 1, sinon la construction s'arrête.
model_revision=1
model_sum=2d8c6cb8f415229d
[ "$(sha256sum "$m/usr/share/phasma/models/model-small.onnx" | cut -c1-16)" = "$model_sum" ] \
  || { echo "modèle inattendu : changer model_sum et model_revision" >&2; exit 1; }
model_version="2.1-$model_revision"
cat > "$m/DEBIAN/control" <<CTRL
Package: phasma-model
Version: $model_version
Architecture: all
Maintainer: PHASMA <noreply@phasma.invalid>
Section: graphics
Priority: optional
Installed-Size: $(du -sk "$m/usr" | cut -f1)
Homepage: https://github.com/isl-org/MiDaS
Description: modèle de profondeur MiDaS v2.1 small pour PHASMA
 Découpe le fond d'écran en couches de profondeur (fond parallax, démarrage).
 Fichier officiel, empreinte SHA-256 vérifiée au téléchargement. Licence MIT.
CTRL
dpkg-deb --root-owner-group -Zxz --build "$m" "$out/phasma-model_${model_version}_all.deb"

# --- phasma-sans-flatpak ---
# Pop!_OS 26.04 : pop-desktop (paquet essentiel) dépend de flatpak. Ce paquet vide en tient lieu
# (Provides) et l'écarte (Conflicts) : l'ISO PHASMA n'a pas Flatpak (retours de l'ISO du
# 2026-12-10), sans retirer pop-desktop ni ce qu'il installe.
f=$work/sans-flatpak
mkdir -p "$f/DEBIAN" "$f/usr/share/doc/phasma-sans-flatpak"
printf 'PHASMA : Flatpak retiré de la distribution.\n' > "$f/usr/share/doc/phasma-sans-flatpak/README"
cat > "$f/DEBIAN/control" <<CTRL
Package: phasma-sans-flatpak
Version: 1
Architecture: all
Maintainer: PHASMA <noreply@phasma.invalid>
Section: admin
Priority: optional
Provides: flatpak
Conflicts: flatpak
Replaces: flatpak
Description: PHASMA sans Flatpak
 Tient lieu de flatpak pour les paquets qui en dépendent (pop-desktop) et le retire.
CTRL
dpkg-deb --root-owner-group -Zxz --build "$f" "$out/phasma-sans-flatpak_1_all.deb"

# --- phasma ---
p=$work/phasma
mkdir -p "$p/DEBIAN" "$p/usr/bin" "$p/usr/share/fonts/phasma" "$p/usr/share/doc/phasma"
install -m 0755 "$bin/phasma-shell" "$bin/phasma-update" "$p/usr/bin/"
cp -a image/system_files/. "$p/"
# Clé publique du dépôt apt (LNX-103), nommée par /etc/apt/sources.list.d/phasma.sources.
install -D -m 0644 packaging/apt/phasma-archive-keyring.asc "$p/usr/share/keyrings/phasma-archive-keyring.asc"
bash image/fetch-fonts.sh image/fonts.sha256 "$p/usr/share/fonts/phasma" > /dev/null
rsvg-convert -w 520 image/plymouth/phasma-m4.svg -o "$p/usr/share/plymouth/themes/phasma/logo.png"
# Le bureau de COSMIC (cosmic-files-applet) est détourné vers le script PHASMA (Q-04) : le
# fichier d'origine est mis de côté par preinst (dpkg-divert), rendu par postrm.
ln -s /usr/libexec/phasma/bureau "$p/usr/bin/cosmic-files-applet"
printf 'PHASMA\nLicence : voir https://github.com/TimotheSandt/phasma-linux\nPolices : SIL OFL 1.1.\n' \
  > "$p/usr/share/doc/phasma/copyright"
for s in preinst postinst prerm postrm; do
  install -m 0755 "packaging/deb/phasma/$s" "$p/DEBIAN/$s"
done
# Tout ce que le paquet pose dans /etc est un fichier de configuration (conffiles) : dpkg garde
# la version modifiée par l'administrateur lors d'une mise à jour.
find "$p/etc" -type f | sed "s|^$p||" > "$p/DEBIAN/conffiles"

mkdir -p "$work/shlib/debian"
printf 'Source: phasma\n\nPackage: phasma\nArchitecture: amd64\n' > "$work/shlib/debian/control"
shlibs=$(cd "$work/shlib" && dpkg-shlibdeps -O "$p/usr/bin/phasma-shell" "$p/usr/bin/phasma-update" \
  | sed -n 's/^shlibs:Depends=//p')
cat > "$p/DEBIAN/control" <<CTRL
Package: phasma
Version: $version
Architecture: amd64
Maintainer: PHASMA <noreply@phasma.invalid>
Section: x11
Priority: optional
Installed-Size: $(du -sk "$p/usr" "$p/etc" | awk '{s+=$1} END {print s}')
Depends: $shlibs, phasma-model (= $model_version), plymouth, plymouth-label, fontconfig, unattended-upgrades
Recommends: cosmic-session
Homepage: https://github.com/TimotheSandt/phasma-linux
Description: bureau PHASMA pour COSMIC
 Fond d'écran découpé en couches de profondeur et animé en parallax, page d'accueil avec
 widgets, lanceur, Screen States, veille et démarrage PHASMA, mises à jour automatiques.
CTRL
dpkg-deb --root-owner-group -Zxz --build "$p" "$out/phasma_${version}_amd64.deb"
ls -l "$out"
