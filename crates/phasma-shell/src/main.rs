//! `phasma-shell` : pour l'instant, outils en ligne de commande autour du cœur.
//! L'interface (fond parallax, lanceur, widgets) arrive aux jalons L3 et L4 (voir docs/MILESTONES.md).

use std::process::ExitCode;

use phasma_core::widget::WidgetDefinition;

const USAGE: &str = "Usage :
  phasma-shell --version
  phasma-shell check-widget <widget.json> [réponse-api.json]
      Valide un widget JSON (format Android) et, si une réponse d'API est donnée,
      affiche les valeurs extraites.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--version"] => {
            println!("phasma-shell {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["check-widget", widget, rest @ ..] if rest.len() <= 1 => {
            check_widget(widget, rest.first().copied())
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn check_widget(path: &str, response: Option<&str>) -> ExitCode {
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("{p} : {e}"));
    let result =
        read(path).and_then(|json| WidgetDefinition::from_json(&json).map_err(|e| e.to_string()));
    let widget = match result {
        Ok(w) => w,
        Err(e) => {
            eprintln!("KO {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "OK {} ({}), {} champ(s)",
        widget.id,
        widget.label,
        widget.fields.len()
    );
    let Some(resp_path) = response else {
        return ExitCode::SUCCESS;
    };
    let extraction = read(resp_path).and_then(|r| widget.extract(&r).map_err(|e| e.to_string()));
    match extraction {
        Ok(out) => {
            for f in &widget.fields {
                let value = out
                    .values
                    .get(&f.id)
                    .cloned()
                    .flatten()
                    .unwrap_or_else(|| "—".into());
                println!("  {} = {value}", f.label.as_deref().unwrap_or(&f.id));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("KO {e}");
            ExitCode::FAILURE
        }
    }
}
