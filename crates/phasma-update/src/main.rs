//! `phasma-update` : applique la politique de mise à jour choisie par l'utilisateur.
//!
//! Appelé par `phasma-update.timer` (root) avec `scheduled`, par la notification avec `apply`
//! (via pkexec), et par l'utilisateur pour `status` / `set-mode`.

use std::path::Path;
use std::process::{Command, ExitCode};

use phasma_update::{
    ETC_CONFIG, MARKER, Mode, Step, VENDOR_CONFIG, apply_plan, available_update, scheduled_plan,
};

const USAGE: &str = "Usage : phasma-update [--dry-run] <commande>
  status                 affiche le mode de mise à jour
  set-mode <mode>        auto | prompt (proposée) | manual   (root)
  scheduled              ce que fait le minuteur selon le mode   (root)
  apply                  télécharge et prépare la mise à jour maintenant   (root)
  notify                 affiche la notification « mise à jour disponible » (session utilisateur)";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let dry_run = args.first().is_some_and(|a| a == "--dry-run");
    if dry_run {
        args.remove(0);
    }
    let (cfg, cfg_err) =
        phasma_update::Config::load(Path::new(ETC_CONFIG), Path::new(VENDOR_CONFIG));
    if let Some(e) = &cfg_err {
        eprintln!("attention : {e} ; mode « prompt » utilisé par sécurité");
    }
    let runner = Runner { dry_run };
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["status"] => {
            println!("mode = {}\nflatpak = {}", cfg.mode.as_str(), cfg.flatpak);
            ExitCode::SUCCESS
        }
        ["set-mode", mode] => match Mode::parse(mode) {
            Some(mode) => {
                let new = phasma_update::Config { mode, ..cfg };
                if dry_run {
                    print!("{}", new.to_toml());
                    return ExitCode::SUCCESS;
                }
                let write = std::fs::create_dir_all("/etc/phasma").and_then(|()| {
                    phasma_update::write_atomic(Path::new(ETC_CONFIG), &new.to_toml())
                });
                match write {
                    Ok(()) => {
                        println!("mode de mise à jour : {}", mode.as_str());
                        if mode != Mode::Prompt {
                            let _ = std::fs::remove_file(MARKER);
                        }
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(&format!(
                        "écriture de {ETC_CONFIG} impossible : {e} (lancer en root)"
                    )),
                }
            }
            None => fail(&format!("mode inconnu « {mode} » (auto, prompt, manual)")),
        },
        ["scheduled"] => {
            let steps = scheduled_plan(&cfg);
            if steps.is_empty() {
                println!("mode manuel : aucune vérification automatique");
                return ExitCode::SUCCESS;
            }
            if let Err(e) = runner.run_all(&steps) {
                return fail(&e);
            }
            if cfg.mode == Mode::Prompt {
                return runner.refresh_marker();
            }
            ExitCode::SUCCESS
        }
        ["apply"] => match runner.run_all(&apply_plan(&cfg)) {
            Ok(()) if dry_run => ExitCode::SUCCESS,
            Ok(()) => {
                let _ = std::fs::remove_file(MARKER);
                println!("mise à jour prête : elle s'appliquera au prochain redémarrage");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        },
        ["notify"] => notify(dry_run),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

struct Runner {
    dry_run: bool,
}

impl Runner {
    /// Lance toutes les étapes, même après un échec, et réunit les erreurs.
    fn run_all(&self, steps: &[Step]) -> Result<(), String> {
        phasma_update::run_steps(steps, |program, args| {
            if self.dry_run {
                println!("{program} {}", args.join(" "));
                return Ok(());
            }
            let status = Command::new(program)
                .args(args.iter())
                .status()
                .map_err(|e| format!("{program} : {e}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("{program} {} a échoué ({status})", args.join(" ")))
            }
        })
    }

    /// Mode `prompt` : crée ou retire le marqueur selon ce que `bootc upgrade --check` a trouvé.
    fn refresh_marker(&self) -> ExitCode {
        if self.dry_run {
            println!("bootc status --format=json  # puis marqueur {MARKER}");
            return ExitCode::SUCCESS;
        }
        let out = match Command::new("bootc")
            .args(["status", "--format=json"])
            .output()
        {
            Ok(o) if o.status.success() => o,
            Ok(o) => return fail(&format!("bootc status a échoué ({})", o.status)),
            Err(e) => return fail(&format!("bootc : {e}")),
        };
        match available_update(&String::from_utf8_lossy(&out.stdout)) {
            Ok(Some(digest)) => {
                // Réécrit seulement pour une nouvelle image : chaque écriture déclenche le
                // `.path` de notification, et « Plus tard » doit tenir jusqu'à l'image suivante.
                if std::fs::read_to_string(MARKER).is_ok_and(|d| d == digest) {
                    println!("mise à jour disponible (déjà signalée) : {digest}");
                    return ExitCode::SUCCESS;
                }
                let res = std::fs::create_dir_all("/run/phasma")
                    .and_then(|()| std::fs::write(MARKER, &digest));
                match res {
                    Ok(()) => {
                        println!("mise à jour disponible : {digest}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(&format!("{MARKER} : {e}")),
                }
            }
            Ok(None) => {
                let _ = std::fs::remove_file(MARKER);
                println!("système à jour");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e.to_string()),
        }
    }
}

/// Notification avec un bouton ; `notify-send --action` attend la réponse et affiche l'action choisie.
fn notify(dry_run: bool) -> ExitCode {
    let args = [
        "--app-name=PHASMA",
        "--icon=software-update-available",
        "--wait",
        "--action=apply=Mettre à jour",
        "--action=later=Plus tard",
        "Mise à jour disponible",
        "Une mise à jour du système PHASMA est prête à être téléchargée.",
    ];
    if dry_run {
        println!("notify-send {}", args.join(" "));
        return ExitCode::SUCCESS;
    }
    let choice = match Command::new("notify-send").args(args).output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(e) => return fail(&format!("notify-send : {e}")),
    };
    if choice != "apply" {
        return ExitCode::SUCCESS;
    }
    let ok = Command::new("pkexec")
        .args(["/usr/bin/phasma-update", "apply"])
        .status()
        .is_ok_and(|s| s.success());
    let (title, body) = if ok {
        (
            "Mise à jour prête",
            "Elle s'appliquera au prochain redémarrage.",
        )
    } else {
        (
            "Mise à jour échouée",
            "Relancez « sudo phasma-update apply » dans un terminal pour voir l'erreur.",
        )
    };
    let _ = Command::new("notify-send")
        .args(["--app-name=PHASMA", title, body])
        .status();
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("phasma-update : {msg}");
    ExitCode::FAILURE
}
