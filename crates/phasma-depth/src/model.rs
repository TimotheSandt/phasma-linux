//! Téléchargement du modèle MiDaS au premier lancement (G-09).
//!
//! Le fichier va dans `$XDG_CACHE_HOME/phasma/models/` (sinon `~/.cache/phasma/models/`). Il n'est
//! accepté que si son SHA-256 est exactement celui du fichier officiel ([`MODEL_SHA256`]).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::midas::{MODEL_SHA256, MODEL_URL};

/// Nom du fichier dans le cache.
pub const MODEL_FILE: &str = "model-small.onnx";

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("dossier de cache introuvable (ni XDG_CACHE_HOME ni HOME)")]
    NoCacheDir,
    #[error("{path} : {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("téléchargement de {MODEL_URL} impossible : {0}")]
    Download(String),
    #[error("empreinte SHA-256 inattendue pour {path} : {actual}")]
    Checksum { path: PathBuf, actual: String },
}

/// Dossier des modèles, d'après les variables d'environnement données.
pub fn models_dir(xdg_cache_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    match (
        xdg_cache_home.filter(|v| !v.is_empty()),
        home.filter(|v| !v.is_empty()),
    ) {
        (Some(xdg), _) => Some(PathBuf::from(xdg).join("phasma/models")),
        (None, Some(home)) => Some(PathBuf::from(home).join(".cache/phasma/models")),
        (None, None) => None,
    }
}

/// SHA-256 d'un flux, en hexadécimal.
pub fn sha256_hex(mut reader: impl Read) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> ModelError + '_ {
    move |source| ModelError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Vrai si `path` existe et a l'empreinte `expected`.
pub fn is_valid(path: &Path, expected: &str) -> bool {
    std::fs::File::open(path)
        .and_then(sha256_hex)
        .is_ok_and(|h| h == expected)
}

/// Chemin du modèle dans le cache, téléchargé s'il manque ou s'il est abîmé.
pub fn ensure_model() -> Result<PathBuf, ModelError> {
    let env = |k| std::env::var(k).ok();
    let dir = models_dir(env("XDG_CACHE_HOME").as_deref(), env("HOME").as_deref())
        .ok_or(ModelError::NoCacheDir)?;
    let path = dir.join(MODEL_FILE);
    if is_valid(&path, MODEL_SHA256) {
        return Ok(path);
    }
    std::fs::create_dir_all(&dir).map_err(io(&dir))?;
    // Nom propre à ce processus : deux lancements simultanés n'écrivent pas dans le même fichier.
    let partial = dir.join(format!("{MODEL_FILE}.{}.part", std::process::id()));
    if let Err(e) = download(MODEL_URL, &partial) {
        let _ = std::fs::remove_file(&partial);
        return Err(e);
    }
    install_verified(&partial, &path, MODEL_SHA256)?;
    Ok(path)
}

/// Copie `url` dans `dest`.
fn download(url: &str, dest: &Path) -> Result<(), ModelError> {
    let mut response = ureq::get(url)
        .call()
        .map_err(|e| ModelError::Download(e.to_string()))?;
    let mut reader = response.body_mut().with_config().limit(200 << 20).reader();
    let mut file = std::fs::File::create(dest).map_err(io(dest))?;
    std::io::copy(&mut reader, &mut file).map_err(|e| ModelError::Download(e.to_string()))?;
    file.flush().map_err(io(dest))
}

/// Vérifie l'empreinte de `partial` puis le renomme en `path` (jamais de fichier douteux en place).
/// En cas d'erreur, `partial` est supprimé.
pub fn install_verified(partial: &Path, path: &Path, expected: &str) -> Result<(), ModelError> {
    let actual = std::fs::File::open(partial)
        .and_then(sha256_hex)
        .map_err(io(partial))?;
    if actual != expected {
        let _ = std::fs::remove_file(partial);
        return Err(ModelError::Checksum {
            path: partial.to_path_buf(),
            actual,
        });
    }
    std::fs::rename(partial, path).map_err(io(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_dir_follows_xdg() {
        assert_eq!(
            models_dir(Some("/x"), Some("/h")),
            Some("/x/phasma/models".into())
        );
        assert_eq!(
            models_dir(Some(""), Some("/h")),
            Some("/h/.cache/phasma/models".into())
        );
        assert_eq!(models_dir(None, None), None);
    }

    #[test]
    fn sha256_of_known_input() {
        assert_eq!(
            sha256_hex(&b"abc"[..]).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn only_a_matching_file_is_installed() {
        let dir = std::env::temp_dir().join(format!("phasma-model-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (part, dest) = (dir.join("m.part"), dir.join("m.onnx"));
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

        std::fs::write(&part, b"abd").unwrap();
        assert!(matches!(
            install_verified(&part, &dest, abc),
            Err(ModelError::Checksum { .. })
        ));
        assert!(
            !part.exists() && !dest.exists(),
            "le fichier douteux est supprimé"
        );

        std::fs::write(&part, b"abc").unwrap();
        install_verified(&part, &dest, abc).unwrap();
        assert!(is_valid(&dest, abc) && !part.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
