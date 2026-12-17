#!/usr/bin/env bash
# Test du thème de démarrage Plymouth (VR3, LNX-78), sans démarrer de machine :
# - `phasma-shell boot-theme` écrit les trois couches (réduites, avec transparence) ;
# - le script du thème ne charge que des fichiers que l'image fournit (logo.png, couches) ;
# - le fichier .plymouth pointe vers le bon dossier, et le paquet installe le thème
#   (le paquet phasma : logo rendu, couches écrites, thème par défaut, initramfs refait).
# Le rendu au vrai démarrage n'est pas vérifié ici (voir docs/GAPS.md).
#
# Usage : scripts/test-demarrage.sh <dossier-cible-cargo> <modèle.onnx> <dossier-de-sortie>
set -euo pipefail
target=$1 model=$2 out=$3
mkdir -p "$out"
theme=image/system_files/usr/share/plymouth/themes/phasma

"$target/phasma-shell" boot-theme "$out" crates/phasma-depth/tests/fixtures/scene.png \
  --model "$model" | tee "$out/boot-theme.log"
for i in 0 1 2; do
  [ -s "$out/couche-$i.png" ] || { echo "KO couche-$i.png absente"; exit 1; }
done
[ ! -e "$out/couche-3.png" ] || { echo "KO plus de trois couches"; exit 1; }
python3 - "$out" <<'PY'
import struct, sys, zlib
def png_info(path):
    data = open(path, 'rb').read()
    assert data[:8] == b'\x89PNG\r\n\x1a\n', path
    w, h, depth, color = struct.unpack('>IIBB', data[16:26])
    return w, h, depth, color
for i in range(3):
    w, h, depth, color = png_info(f"{sys.argv[1]}/couche-{i}.png")
    assert max(w, h) <= 1280, (i, w, h)
    assert color == 6, f"couche-{i} sans transparence (type {color})"
print("OK couches : trois PNG RGBA, côté le plus long", max(w, h))
PY

# Le script ne charge que logo.png et les couches.
for f in $(grep -o 'Image("[^"]*")' "$theme/phasma.script" | sed 's/Image("\(.*\)")/\1/' | sort -u); do
  case $f in logo.png) ;; *) echo "KO image inattendue dans le script : $f"; exit 1 ;; esac
done
for i in 0 1 2; do
  grep -q "\"couche-$i.png\"" "$theme/phasma.script" || { echo "KO couche-$i.png pas chargée"; exit 1; }
done
grep -q "LAYERS = 3;" "$theme/phasma.script" || { echo "KO nombre de couches du script"; exit 1; }
# Accolades et parenthèses équilibrées (une erreur de syntaxe laisse un écran noir).
python3 - "$theme/phasma.script" <<'PY'
import re, sys
text = re.sub(r'"[^"\n]*"', '""', open(sys.argv[1]).read())
text = re.sub(r'#[^\n]*', '', text)
for a, b in ['{}', '()', '[]']:
    assert text.count(a) == text.count(b), f"{a}{b} déséquilibrées"
print("OK script : accolades et parenthèses équilibrées")
PY
grep -qx 'ScriptFile=/usr/share/plymouth/themes/phasma/phasma.script' "$theme/phasma.plymouth"
grep -qx 'ImageDir=/usr/share/plymouth/themes/phasma' "$theme/phasma.plymouth"
grep -qx 'ModuleName=script' "$theme/phasma.plymouth"
echo "OK fichier .plymouth"

# Le paquet phasma installe tout (LNX-100).
for needle in 'rsvg-convert -w 520 image/plymouth/phasma-m4.svg' 'cp -a image/system_files/.'; do
  grep -qF -- "$needle" packaging/deb/construire.sh || { echo "KO construire.sh : $needle"; exit 1; }
done
for needle in 'phasma-shell boot-theme "$theme"' 'update-alternatives --install /usr/share/plymouth/themes/default.plymouth' \
  'update-initramfs -u'; do
  grep -qF -- "$needle" packaging/deb/phasma/postinst || { echo "KO postinst : $needle"; exit 1; }
done
echo "OK démarrage VR3 : couches, script et installation par le paquet phasma"
