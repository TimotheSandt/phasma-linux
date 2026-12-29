//! Politique de mise à jour de la distribution PHASMA (LNX-11, LNX-12), sur Pop!_OS 26.04 par
//! apt (LNX-101, jalon L10 ; avant : image bootc sur Fedora).
//!
//! Trois modes, choisis par l'utilisateur :
//! - `auto` (défaut) : le système rafraîchit les dépôts et installe les mises à jour tout seul,
//!   par `unattended-upgrade` (sans redémarrer ni retirer de paquet).
//! - `prompt` : le système vérifie seulement s'il y a des mises à jour et les **propose** par une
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
/// Posé par les paquets (noyau, bibliothèques de base) qui demandent un redémarrage.
pub const REBOOT_REQUIRED: &str = "/run/reboot-required";
/// Réglages d'apt d'une mise à jour demandée par l'utilisateur ([`Step::UpgradeNow`]), livrés par
/// le paquet : sur batterie ou sur une connexion limitée aussi.
pub const ASKED_APT_CONFIG: &str = "/usr/share/phasma/mise-a-jour-demandee.conf";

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
    /// Ancienne option des Flatpak (image Fedora) : lue pour ne pas casser un ancien fichier,
    /// sans effet, jamais réécrite (Flatpak retiré au jalon L10).
    #[serde(default, skip_serializing)]
    pub flatpak: Option<bool>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            flatpak: None,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum UpdateError {
    #[error("configuration illisible : {0}")]
    Config(String),
}

impl Config {
    pub fn from_toml(text: &str) -> Result<Self, UpdateError> {
        toml::from_str(text).map_err(|e| UpdateError::Config(e.to_string()))
    }

    pub fn to_toml(&self) -> String {
        format!(
            "# Mode de mise à jour PHASMA : auto, prompt (proposée) ou manual.\nmode = \"{}\"\n",
            self.mode.as_str()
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
                flatpak: None,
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
    /// Rafraîchit la liste des paquets des dépôts (`apt-get update`).
    Refresh,
    /// Installe les mises à jour avec `unattended-upgrade` : sans question, sans redémarrer,
    /// sans retirer de paquet, en gardant les fichiers de configuration modifiés. Les dépôts
    /// suivis sont réglés par `/etc/apt/apt.conf.d/51phasma-mises-a-jour` (livré par le paquet).
    Upgrade,
    /// Comme [`Step::Upgrade`], mais demandé par l'utilisateur : `unattended-upgrade` ne renonce
    /// pas sur batterie ni sur une connexion limitée (sinon il sort sans rien faire, en code 0, et
    /// « Mettre à jour » annoncerait une mise à jour qui n'a pas eu lieu ; revue de Revuo sur #62).
    /// Le minuteur garde ces garde-fous.
    UpgradeNow,
}

impl Step {
    /// Programme et arguments à lancer.
    pub fn command(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Refresh => ("apt-get", &["update", "-q"]),
            Self::Upgrade => ("unattended-upgrade", &[]),
            // APT_CONFIG est lu avant /etc/apt/apt.conf.d : un réglage de l'administrateur y
            // garde le dernier mot.
            Self::UpgradeNow => (
                "env",
                &[
                    "APT_CONFIG=/usr/share/phasma/mise-a-jour-demandee.conf",
                    "unattended-upgrade",
                ],
            ),
        }
    }
}

/// Lance toutes les étapes avec `exec` (programme, arguments), même après un échec : un dépôt
/// injoignable n'empêche pas d'installer ce que les autres ont apporté. Renvoie les erreurs
/// réunies.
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

/// Remplace `path` d'un coup : écrit à côté, force sur le disque, renomme, puis force le dossier. Une coupure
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
    // Le renommage lui-même doit survivre à une coupure : on force aussi le dossier (revue de
    // Revuo sur #60). Un échec ici ne défait rien, le fichier est déjà en place.
    if result.is_ok()
        && let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty())
    {
        let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
    }
    result
}

/// Ce que fait le minuteur système selon le mode.
pub fn scheduled_plan(cfg: &Config) -> Vec<Step> {
    match cfg.mode {
        Mode::Auto => vec![Step::Refresh, Step::Upgrade],
        Mode::Prompt => vec![Step::Refresh],
        Mode::Manual => Vec::new(),
    }
}

/// Ce que fait `phasma-update apply` (accord de l'utilisateur ou lancement manuel).
pub fn apply_plan() -> Vec<Step> {
    vec![Step::Refresh, Step::UpgradeNow]
}

/// Commande qui simule la mise à jour, pour savoir ce qui est disponible (mode `prompt`). C'est
/// la simulation d'`unattended-upgrade` lui-même, qui fait la vraie mise à jour : la liste
/// annoncée est celle qu'« Mettre à jour » installera (mêmes dépôts, rien de retiré, paquets
/// retenus exclus), pas celle d'`apt-get dist-upgrade` (revue de Revuo sur #62). Mêmes réglages
/// que [`Step::UpgradeNow`] : sur batterie aussi, sinon la simulation ne dirait rien. Root requis ;
/// les paquets sont téléchargés d'avance dans le cache d'apt.
pub const SIMULATE: (&str, &[&str]) = (
    "env",
    &[
        "APT_CONFIG=/usr/share/phasma/mise-a-jour-demandee.conf",
        "unattended-upgrade",
        "--dry-run",
        "-v",
    ],
);

/// Lit la simulation ([`SIMULATE`]) : les paquets qui seraient mis à jour, triés ; vide si
/// `unattended-upgrade` dit qu'il n'y a rien. `None` : sortie non reconnue (format changé, erreur
/// sortie en code 0), à ne pas prendre pour « à jour » (revue de Revuo sur #62).
pub fn pending_upgrades(simulation: &str) -> Option<Vec<String>> {
    const LINE: &str = "Packages that will be upgraded:";
    const NOTHING: &str = "No packages found that can be upgraded unattended";
    let mut found = false;
    let mut list: Vec<String> = simulation
        .lines()
        .filter_map(|line| line.split_once(LINE).map(|(_, names)| names))
        .inspect(|_| found = true)
        .flat_map(str::split_whitespace)
        .map(str::to_owned)
        .collect();
    if !found && !simulation.contains(NOTHING) {
        return None;
    }
    list.sort();
    list.dedup();
    Some(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_runs_and_failures_are_gathered() {
        let mut ran = Vec::new();
        let result = run_steps(&[Step::Refresh, Step::Upgrade], |program, _| {
            ran.push(program.to_string());
            if program == "apt-get" {
                Err("apt-get update a échoué (code 100)".into())
            } else {
                Ok(())
            }
        });
        // Un dépôt injoignable n'empêche pas l'installation (G-14).
        assert_eq!(ran, ["apt-get", "unattended-upgrade"]);
        assert_eq!(result, Err("apt-get update a échoué (code 100)".into()));
        let both = run_steps(&[Step::Refresh, Step::Upgrade], |p, _| {
            Err(format!("{p} en échec"))
        });
        assert_eq!(
            both,
            Err("apt-get en échec ; unattended-upgrade en échec".into())
        );
        assert_eq!(run_steps(&[Step::Refresh], |_, _| Ok(())), Ok(()));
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
    fn default_is_auto() {
        assert_eq!(Config::default().mode, Mode::Auto);
        assert_eq!(Config::from_toml("").unwrap(), Config::default());
    }

    #[test]
    fn toml_round_trip() {
        let cfg = Config {
            mode: Mode::Prompt,
            flatpak: None,
        };
        assert_eq!(Config::from_toml(&cfg.to_toml()).unwrap(), cfg);
    }

    #[test]
    fn old_flatpak_option_is_read_and_dropped() {
        let old = Config::from_toml("mode = \"manual\"\nflatpak = true\n").unwrap();
        assert_eq!(old.mode, Mode::Manual);
        assert!(!old.to_toml().contains("flatpak"));
    }

    #[test]
    fn unknown_mode_or_key_is_an_error() {
        assert!(Config::from_toml("mode = \"jamais\"").is_err());
        assert!(Config::from_toml("mod = \"auto\"").is_err());
    }

    #[test]
    fn plans_per_mode() {
        let auto = Config::default();
        assert_eq!(scheduled_plan(&auto), [Step::Refresh, Step::Upgrade]);
        let prompt = Config {
            mode: Mode::Prompt,
            ..auto.clone()
        };
        // Proposée : seulement rafraîchir, rien n'est installé.
        assert_eq!(scheduled_plan(&prompt), [Step::Refresh]);
        let manual = Config {
            mode: Mode::Manual,
            ..auto
        };
        assert!(scheduled_plan(&manual).is_empty());
        assert_eq!(apply_plan(), [Step::Refresh, Step::UpgradeNow]);
        let (program, args) = Step::UpgradeNow.command();
        assert_eq!(program, "env");
        assert_eq!(args[0], format!("APT_CONFIG={ASKED_APT_CONFIG}"));
        assert_eq!(args[1..], ["unattended-upgrade"]);
    }

    #[test]
    fn upgrade_never_reboots_nor_asks() {
        let (program, args) = Step::Upgrade.command();
        assert_eq!(program, "unattended-upgrade");
        assert!(args.is_empty());
        let (sim_program, sim) = SIMULATE;
        let (now_program, now) = Step::UpgradeNow.command();
        assert_eq!(
            (sim_program, &sim[..2]),
            (now_program, now),
            "même outil et mêmes réglages pour annoncer et pour installer"
        );
        assert!(
            sim.contains(&"--dry-run"),
            "la vérification ne doit rien installer"
        );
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

    #[test]
    fn pending_upgrades_come_from_the_simulation() {
        // Sortie d'`unattended-upgrade --dry-run -v` (Ubuntu 26.04, LC_ALL=C), abrégée.
        let sim = "Allowed origins are: o=Ubuntu,a=resolute, o=pop-os-release, o=PHASMA
Initial blacklist: 
Initial whitelist (not strict): 
Packages that will be upgraded: tzdata phasma libssl3t64
/usr/bin/dpkg --status-fd 9 --no-triggers --configure tzdata:all
All upgrades installed
";
        assert_eq!(
            pending_upgrades(sim).unwrap(),
            ["libssl3t64", "phasma", "tzdata"]
        );
        let nothing =
            "No packages found that can be upgraded unattended and no pending auto-removals";
        assert_eq!(pending_upgrades(nothing), Some(vec![]));
        assert_eq!(
            pending_upgrades("Packages that will be upgraded: "),
            Some(vec![])
        );
        // Ni l'un ni l'autre : on ne sait pas, ce n'est pas « à jour ».
        assert_eq!(
            pending_upgrades("E: Could not get lock /var/lib/dpkg/lock"),
            None
        );
        assert_eq!(pending_upgrades(""), None);
    }
}
