//! Politique de mise à jour de la distribution PHASMA (LNX-11, LNX-12).
//!
//! Trois modes, choisis par l'utilisateur :
//! - `auto` (défaut) : le système télécharge et prépare la nouvelle image tout seul ; elle
//!   s'applique au redémarrage suivant. Les Flatpak système sont mis à jour aussi.
//! - `prompt` : le système vérifie seulement s'il y a une mise à jour et la **propose** par une
//!   notification ; rien n'est installé sans l'accord de l'utilisateur.
//! - `manual` : aucune vérification automatique ; l'utilisateur lance `phasma-update apply`.
//!
//! Ce module ne lance aucune commande : il décide quoi lancer ([`Step`]) et lit les sorties.
//! `main.rs` exécute.

use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Fichier modifiable par l'administrateur (prioritaire).
pub const ETC_CONFIG: &str = "/etc/phasma/updates.toml";
/// Valeurs livrées avec l'image.
pub const VENDOR_CONFIG: &str = "/usr/share/phasma/updates.toml";
/// Présent quand une mise à jour attend l'accord de l'utilisateur (mode `prompt`).
/// Le service utilisateur `phasma-update-notify.path` surveille ce fichier.
pub const MARKER: &str = "/run/phasma/update-available";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Prompt,
    Manual,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Auto),
            "prompt" => Some(Self::Prompt),
            "manual" => Some(Self::Manual),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Prompt => "prompt",
            Self::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub mode: Mode,
    /// Mettre aussi à jour les applications Flatpak installées pour tout le système.
    #[serde(default = "yes")]
    pub flatpak: bool,
}

fn yes() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            flatpak: true,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum UpdateError {
    #[error("configuration illisible : {0}")]
    Config(String),
    #[error("statut bootc illisible : {0}")]
    Status(String),
}

impl Config {
    pub fn from_toml(text: &str) -> Result<Self, UpdateError> {
        toml::from_str(text).map_err(|e| UpdateError::Config(e.to_string()))
    }

    pub fn to_toml(&self) -> String {
        format!(
            "# Mode de mise à jour PHASMA : auto, prompt (proposée) ou manual.\nmode = \"{}\"\nflatpak = {}\n",
            self.mode.as_str(),
            self.flatpak
        )
    }

    /// Charge `/etc` puis `/usr/share`, sinon les valeurs par défaut.
    ///
    /// Un fichier présent mais invalide ne doit ni bloquer la sécurité, ni installer en silence
    /// contre l'avis de l'utilisateur : on retombe sur `prompt` et on renvoie l'erreur à journaliser.
    /// Seul un fichier **absent** fait passer au suivant ; un fichier illisible (droits, octets
    /// non UTF-8…) compte comme cassé.
    pub fn load(etc: &Path, vendor: &Path) -> (Self, Option<UpdateError>) {
        let broken = |e: UpdateError| {
            let cfg = Self {
                mode: Mode::Prompt,
                flatpak: true,
            };
            (cfg, Some(e))
        };
        for path in [etc, vendor] {
            match std::fs::read_to_string(path) {
                Ok(text) => {
                    return match Self::from_toml(&text) {
                        Ok(cfg) => (cfg, None),
                        Err(UpdateError::Config(e)) => {
                            broken(UpdateError::Config(format!("{} : {e}", path.display())))
                        }
                        Err(e) => broken(e),
                    };
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return broken(UpdateError::Config(format!("{} : {e}", path.display()))),
            }
        }
        (Self::default(), None)
    }
}

/// Une action système.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Télécharge et prépare la nouvelle image, appliquée au prochain démarrage (sans redémarrer).
    StageImage,
    /// Récupère seulement les métadonnées de la nouvelle image.
    CheckImage,
    /// Met à jour les Flatpak système.
    UpdateFlatpaks,
}

impl Step {
    /// Programme et arguments à lancer.
    pub fn command(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::StageImage => ("bootc", &["upgrade", "--quiet"]),
            Self::CheckImage => ("bootc", &["upgrade", "--check", "--quiet"]),
            Self::UpdateFlatpaks => ("flatpak", &["update", "--system", "--noninteractive", "-y"]),
        }
    }
}

/// Lance toutes les étapes avec `exec` (programme, arguments), même après un échec : une
/// image en échec n'empêche pas les Flatpak. Renvoie les erreurs réunies.
pub fn run_steps(
    steps: &[Step],
    mut exec: impl FnMut(&str, &[&str]) -> Result<(), String>,
) -> Result<(), String> {
    let errors: Vec<String> = steps
        .iter()
        .filter_map(|step| {
            let (program, args) = step.command();
            exec(program, args).err()
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" ; "))
    }
}

/// Remplace `path` d'un coup : écrit à côté, force sur le disque, puis renomme. Une coupure
/// laisse l'ancien fichier ou le nouveau, jamais un fichier à moitié écrit.
pub fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    let result = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(contents.as_bytes())?;
        f.sync_all()
    });
    let result = result.and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Ce que fait le minuteur système selon le mode.
pub fn scheduled_plan(cfg: &Config) -> Vec<Step> {
    match cfg.mode {
        Mode::Auto => apply_plan(cfg),
        Mode::Prompt => vec![Step::CheckImage],
        Mode::Manual => Vec::new(),
    }
}

/// Ce que fait `phasma-update apply` (accord de l'utilisateur ou lancement manuel).
pub fn apply_plan(cfg: &Config) -> Vec<Step> {
    let mut steps = vec![Step::StageImage];
    if cfg.flatpak {
        steps.push(Step::UpdateFlatpaks);
    }
    steps
}

/// Lit la sortie de `bootc status --format=json` : renvoie l'empreinte de l'image disponible
/// si `bootc upgrade --check` en a trouvé une différente de l'image en cours, sinon `None`.
pub fn available_update(status_json: &str) -> Result<Option<String>, UpdateError> {
    #[derive(Deserialize)]
    struct Root {
        status: Status,
    }
    #[derive(Deserialize)]
    struct Status {
        booted: Option<Entry>,
        staged: Option<Entry>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Entry {
        image: Option<Image>,
        cached_update: Option<Image>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Image {
        image_digest: String,
    }

    let root: Root = parse_json(status_json)?;
    let Some(booted) = root.status.booted else {
        return Ok(None);
    };
    let current = booted.image.map(|i| i.image_digest);
    let staged = root
        .status
        .staged
        .and_then(|s| s.image)
        .map(|i| i.image_digest);
    Ok(booted
        .cached_update
        .map(|u| u.image_digest)
        // Déjà préparée : rien à proposer, il suffit de redémarrer.
        .filter(|d| Some(d) != current.as_ref() && Some(d) != staged.as_ref()))
}

fn parse_json<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, UpdateError> {
    serde_json::from_str(json).map_err(|e| UpdateError::Status(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_runs_and_failures_are_gathered() {
        let mut ran = Vec::new();
        let result = run_steps(&[Step::StageImage, Step::UpdateFlatpaks], |program, _| {
            ran.push(program.to_string());
            if program == "bootc" {
                Err("bootc upgrade a échoué (code 1)".into())
            } else {
                Ok(())
            }
        });
        // L'image en échec n'empêche pas les Flatpak (G-14).
        assert_eq!(ran, ["bootc", "flatpak"]);
        assert_eq!(result, Err("bootc upgrade a échoué (code 1)".into()));
        let both = run_steps(&[Step::StageImage, Step::UpdateFlatpaks], |p, _| {
            Err(format!("{p} en échec"))
        });
        assert_eq!(both, Err("bootc en échec ; flatpak en échec".into()));
        assert_eq!(run_steps(&[Step::CheckImage], |_, _| Ok(())), Ok(()));
    }

    #[test]
    fn config_is_replaced_whole() {
        let dir = std::env::temp_dir().join(format!("phasma-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("updates.toml");
        std::fs::write(&path, "mode = \"auto\"\n").unwrap();
        write_atomic(&path, "mode = \"manual\"\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "mode = \"manual\"\n"
        );
        // Aucun fichier temporaire laissé à côté.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_is_auto_with_flatpak() {
        assert_eq!(
            Config::default(),
            Config {
                mode: Mode::Auto,
                flatpak: true
            }
        );
        assert_eq!(Config::from_toml("").unwrap(), Config::default());
    }

    #[test]
    fn toml_round_trip() {
        let cfg = Config {
            mode: Mode::Prompt,
            flatpak: false,
        };
        assert_eq!(Config::from_toml(&cfg.to_toml()).unwrap(), cfg);
    }

    #[test]
    fn unknown_mode_or_key_is_an_error() {
        assert!(Config::from_toml("mode = \"jamais\"").is_err());
        assert!(Config::from_toml("mod = \"auto\"").is_err());
    }

    #[test]
    fn plans_per_mode() {
        let auto = Config::default();
        assert_eq!(
            scheduled_plan(&auto),
            [Step::StageImage, Step::UpdateFlatpaks]
        );
        let prompt = Config {
            mode: Mode::Prompt,
            ..auto.clone()
        };
        assert_eq!(scheduled_plan(&prompt), [Step::CheckImage]);
        let manual = Config {
            mode: Mode::Manual,
            flatpak: false,
        };
        assert!(scheduled_plan(&manual).is_empty());
        assert_eq!(apply_plan(&manual), [Step::StageImage]);
    }

    #[test]
    fn staging_never_reboots() {
        let (_, args) = Step::StageImage.command();
        assert!(!args.contains(&"--apply"), "--apply redémarre la machine");
    }

    #[test]
    fn load_falls_back_to_prompt_on_broken_file() {
        let dir = std::env::temp_dir().join(format!("phasma-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let etc = dir.join("etc.toml");
        let vendor = dir.join("vendor.toml");
        std::fs::write(&vendor, "mode = \"manual\"\n").unwrap();
        assert_eq!(Config::load(&etc, &vendor).0.mode, Mode::Manual);
        std::fs::write(&etc, "mode = ???").unwrap();
        let (cfg, err) = Config::load(&etc, &vendor);
        assert_eq!(cfg.mode, Mode::Prompt);
        assert!(err.is_some());
        // Octets non UTF-8 : illisible, donc cassé (et pas « absent » → vendor en `manual`).
        std::fs::write(&etc, [0xff, 0xfe, b'\n']).unwrap();
        let (cfg, err) = Config::load(&etc, &vendor);
        assert_eq!(cfg.mode, Mode::Prompt);
        assert!(err.unwrap().to_string().contains("etc.toml"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(Config::load(&etc, &vendor), (Config::default(), None));
    }

    const STATUS: &str = r#"{"apiVersion":"org.containers.bootc/v1","kind":"BootcHost",
      "status":{"staged":null,"rollback":null,
        "booted":{"image":{"image":{"image":"ghcr.io/timothesandt/phasma-linux:latest","transport":"registry"},
          "version":"44.20261201","timestamp":null,"imageDigest":"sha256:aaa"},
          "cachedUpdate":CACHED,"incompatible":false,"pinned":false}}}"#;

    #[test]
    fn detects_available_update() {
        let with = STATUS.replace(
            "CACHED",
            r#"{"imageDigest":"sha256:bbb","version":"44.20261202"}"#,
        );
        assert_eq!(
            available_update(&with).unwrap().as_deref(),
            Some("sha256:bbb")
        );
        let none = STATUS.replace("CACHED", "null");
        assert_eq!(available_update(&none).unwrap(), None);
        let same = STATUS.replace("CACHED", r#"{"imageDigest":"sha256:aaa"}"#);
        assert_eq!(available_update(&same).unwrap(), None);
    }

    #[test]
    fn already_staged_update_is_not_proposed_again() {
        let json = STATUS
            .replace("CACHED", r#"{"imageDigest":"sha256:bbb"}"#)
            .replace(
                r#""staged":null"#,
                r#""staged":{"image":{"imageDigest":"sha256:bbb"},"cachedUpdate":null}"#,
            );
        assert_eq!(available_update(&json).unwrap(), None);
    }

    #[test]
    fn garbage_status_is_an_error() {
        assert!(available_update("pas du json").is_err());
    }
}
