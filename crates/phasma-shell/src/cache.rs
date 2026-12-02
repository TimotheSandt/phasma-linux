//! Cache des cartes de profondeur : MiDaS ne tourne qu'une fois par image.
//!
//! Le chargement du modèle et l'estimation prennent l'essentiel du temps de démarrage du fond.
//! La carte est gardée en PNG 16 bits dans `$XDG_CACHE_HOME/phasma/depth/` (sinon
//! `~/.cache/phasma/depth/`), sous une clé qui dépend des octets de l'image, du modèle et de la
//! taille de travail : changer l'un des trois donne une autre clé.

use std::path::{Path, PathBuf};

use image::{ImageBuffer, Luma};
use phasma_depth::layers::DepthMap;
use phasma_depth::model::sha256_hex;

/// À changer si le calcul de la profondeur change (invalide tout l'ancien cache).
const FORMAT: &str = "phasma-depth-v1";

type Gray16 = ImageBuffer<Luma<u16>, Vec<u16>>;

/// Dossier du cache, d'après les variables d'environnement données.
pub fn cache_dir(xdg_cache_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    phasma_depth::model::models_dir(xdg_cache_home, home)
        .and_then(|models| models.parent().map(|p| p.join("depth")))
}

/// Clé du cache pour une image (ses octets), un modèle (son empreinte) et une taille de travail.
pub fn key(image_bytes: &[u8], model_sha256: &str, max_side: u32) -> String {
    let image = sha256_hex(image_bytes).expect("la lecture d'un tableau en mémoire n'échoue pas");
    let all = format!("{FORMAT}\n{image}\n{model_sha256}\n{max_side}");
    sha256_hex(all.as_bytes()).expect("la lecture d'un tableau en mémoire n'échoue pas")
}

fn file(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{key}.png"))
}

/// Carte en cache, si elle existe et a la taille attendue. Un fichier abîmé compte comme absent.
pub fn load(dir: &Path, key: &str, (width, height): (u32, u32)) -> Option<DepthMap> {
    let img = image::open(file(dir, key)).ok()?.into_luma16();
    if img.dimensions() != (width, height) {
        return None;
    }
    let data = img.pixels().map(|Luma([v])| from_u16(*v)).collect();
    Some(DepthMap {
        width,
        height,
        data,
    })
}

/// Valeur sur 16 bits, telle qu'elle est gardée dans le cache.
fn to_u16(v: f32) -> u16 {
    (v * u16::MAX as f32).round().clamp(0.0, u16::MAX as f32) as u16
}

fn from_u16(v: u16) -> f32 {
    v as f32 / u16::MAX as f32
}

/// Carte arrondie à la précision du cache : une carte calculée et la même relue depuis le cache
/// donnent alors exactement les mêmes couches.
pub fn quantize(depth: DepthMap) -> DepthMap {
    DepthMap {
        data: depth
            .data
            .into_iter()
            .map(|v| from_u16(to_u16(v)))
            .collect(),
        ..depth
    }
}

/// Enregistre la carte (fichier temporaire puis renommage : jamais de fichier à moitié écrit).
pub fn store(dir: &Path, key: &str, depth: &DepthMap) -> Result<(), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    std::fs::create_dir_all(dir).map_err(|e| at(dir, &e))?;
    let img = Gray16::from_fn(depth.width, depth.height, |x, y| {
        Luma([to_u16(depth.data[(y * depth.width + x) as usize])])
    });
    let path = file(dir, key);
    let tmp = dir.join(format!("{key}.{}.tmp.png", std::process::id()));
    img.save(&tmp).map_err(|e| at(&tmp, &e))?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        at(&path, &e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_dir_sits_next_to_models() {
        assert_eq!(cache_dir(Some("/x"), None), Some("/x/phasma/depth".into()));
        assert_eq!(
            cache_dir(None, Some("/h")),
            Some("/h/.cache/phasma/depth".into())
        );
    }

    #[test]
    fn key_changes_with_each_input() {
        let k = key(b"image", "m1", 3840);
        assert_eq!(k, key(b"image", "m1", 3840));
        assert_eq!(k.len(), 64);
        for other in [
            key(b"image2", "m1", 3840),
            key(b"image", "m2", 3840),
            key(b"image", "m1", 1920),
        ] {
            assert_ne!(k, other);
        }
    }

    #[test]
    fn store_then_load_keeps_values() {
        let dir = std::env::temp_dir().join(format!("phasma-depth-cache-{}", std::process::id()));
        let depth = DepthMap {
            width: 3,
            height: 2,
            data: vec![0.0, 0.25, 0.5, 0.75, 1.0, 0.123_456],
        };
        store(&dir, "k", &depth).unwrap();
        let back = load(&dir, "k", (3, 2)).unwrap();
        for (a, b) in depth.data.iter().zip(&back.data) {
            assert!((a - b).abs() < 1.0 / 65535.0, "{a} {b}");
        }
        assert_eq!(back, quantize(depth), "relue = arrondie, à l'identique");
        assert_eq!(load(&dir, "k", (2, 3)), None, "taille différente");
        assert_eq!(load(&dir, "absent", (3, 2)), None);
        std::fs::write(dir.join("abime.png"), b"pas un png").unwrap();
        assert_eq!(load(&dir, "abime", (3, 2)), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
