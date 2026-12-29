//! Téléchargement du modèle MiDaS au premier lancement (G-09).
//!
//! L'image système PHASMA livre le modèle dans [`SYSTEM_MODELS_DIR`] : aucun réseau n'est alors
//! nécessaire. Sinon le fichier est téléchargé dans `$XDG_CACHE_HOME/phasma/models/` (sinon
//! `~/.cache/phasma/models/`). Un fichier n'est accepté que si son SHA-256 est exactement celui du
//! fichier officiel ([`MODEL_SHA256`]).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::midas::{MODEL_BYTES, MODEL_SHA256, MODEL_URL};

/// Nom du fichier dans le cache.
pub const MODEL_FILE: &str = "model-small.onnx";

/// Dossier du modèle livré avec l'image système.
pub const SYSTEM_MODELS_DIR: &str = "/usr/share/phasma/models";

/// Délai pour joindre le serveur.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Délai maximal sans recevoir de données pendant le téléchargement.
const READ_TIMEOUT: Duration = Duration::from_secs(60);
/// Durée maximale d'un téléchargement complet (66 Mo, même sur une connexion lente).
const GLOBAL_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Un fichier partiel plus vieux que ça vient d'un téléchargement interrompu (aucun téléchargement
/// en cours ne dure plus longtemps que [`GLOBAL_TIMEOUT`]).
const STALE_PART_AGE: Duration = Duration::from_secs(60 * 60);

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

/// Vrai si le modèle du système est présent et a la bonne taille. Son empreinte n'est pas
/// recalculée à chaque session : il vient du paquet `phasma-model` (dpkg en garde l'empreinte),
/// et le fichier a été contrôlé au SHA-256 pendant la construction du paquet.
pub fn is_system_model(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == MODEL_BYTES)
}

/// Chemin du modèle : celui du système s'il est là, sinon celui du cache, téléchargé s'il
/// manque ou s'il est abîmé.
pub fn ensure_model() -> Result<PathBuf, ModelError> {
    let system = Path::new(SYSTEM_MODELS_DIR).join(MODEL_FILE);
    if is_system_model(&system) {
        return Ok(system);
    }
    let env = |k| std::env::var(k).ok();
    let dir = models_dir(env("XDG_CACHE_HOME").as_deref(), env("HOME").as_deref())
        .ok_or(ModelError::NoCacheDir)?;
    let path = dir.join(MODEL_FILE);
    if is_valid(&path, MODEL_SHA256) {
        return Ok(path);
    }
    std::fs::create_dir_all(&dir).map_err(io(&dir))?;
    remove_stale_parts(&dir, SystemTime::now(), STALE_PART_AGE);
    // Nom propre à ce processus : deux lancements simultanés n'écrivent pas dans le même fichier.
    let partial = dir.join(format!("{MODEL_FILE}.{}.part", std::process::id()));
    if let Err(e) = download(MODEL_URL, &partial) {
        let _ = std::fs::remove_file(&partial);
        return Err(e);
    }
    install_verified(&partial, &path, MODEL_SHA256)?;
    Ok(path)
}

/// Supprime les fichiers partiels de téléchargements interrompus (coupure, arrêt brutal) plus
/// vieux que `max_age`. Les erreurs sont ignorées : ce n'est que du ménage.
pub fn remove_stale_parts(dir: &Path, now: SystemTime, max_age: Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !(name.starts_with(MODEL_FILE) && name.ends_with(".part")) {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > max_age));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Copie `url` dans `dest`, avec les certificats du système et des délais bornés.
fn download(url: &str, dest: &Path) -> Result<(), ModelError> {
    use ureq::tls::{RootCerts, TlsConfig};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .timeout_global(Some(GLOBAL_TIMEOUT))
        .build()
        .into();
    let mut response = agent
        .get(url)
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
    // Sur le disque avant le renommage : une coupure ne laisse pas un modèle vide sous son
    // vrai nom (G-14).
    std::fs::File::open(partial)
        .and_then(|f| f.sync_all())
        .map_err(io(partial))?;
    std::fs::rename(partial, path).map_err(|e| {
        let _ = std::fs::remove_file(partial);
        io(path)(e)
    })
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

        // Renommage impossible (la destination est un dossier non vide) : le partiel est supprimé.
        let blocked = dir.join("bloque");
        std::fs::create_dir_all(blocked.join("x")).unwrap();
        std::fs::write(&part, b"abc").unwrap();
        assert!(matches!(
            install_verified(&part, &blocked, abc),
            Err(ModelError::Io { .. })
        ));
        assert!(!part.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn system_model_is_recognised_by_its_size() {
        let dir = std::env::temp_dir().join(format!("phasma-sysmodel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(MODEL_FILE);
        assert!(!is_system_model(&path), "absent");
        std::fs::write(&path, b"trop court").unwrap();
        assert!(!is_system_model(&path), "tronqué");
        std::fs::File::create(&path)
            .unwrap()
            .set_len(MODEL_BYTES)
            .unwrap();
        assert!(is_system_model(&path));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_old_partial_files_are_removed() {
        let dir = std::env::temp_dir().join(format!("phasma-parts-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join(format!("{MODEL_FILE}.123.part"));
        let other = dir.join("autre.part");
        let model = dir.join(MODEL_FILE);
        for f in [&part, &other, &model] {
            std::fs::write(f, b"x").unwrap();
        }
        let hour = Duration::from_secs(3600);

        remove_stale_parts(&dir, SystemTime::now(), hour);
        assert!(part.exists(), "un téléchargement récent peut être en cours");

        remove_stale_parts(&dir, SystemTime::now() + 2 * hour, hour);
        assert!(!part.exists(), "le partiel abandonné est supprimé");
        assert!(
            other.exists() && model.exists(),
            "rien d'autre n'est touché"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
