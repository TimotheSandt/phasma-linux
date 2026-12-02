//! `phasma-shell` : pour l'instant, outils en ligne de commande autour du cœur.
//! L'interface (fond parallax, lanceur, widgets) arrive aux jalons L3 et L4 (voir docs/MILESTONES.md).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use phasma_core::widget::WidgetDefinition;
use phasma_depth::layers::{DepthMap, split_layers};

const USAGE: &str = "Usage :
  phasma-shell --version
  phasma-shell check-widget <widget.json> [réponse-api.json]
      Valide un widget JSON (format Android) et, si une réponse d'API est donnée,
      affiche les valeurs extraites.
  phasma-shell depth <image> (--model <model-small.onnx> | --depth <profondeur.png>)
                     [--layers N] [--feather R] --out <dossier>
      Découpe une image en N couches de profondeur (2 à 8, défaut 4) pour le fond parallax.
      Écrit profondeur.png (blanc = proche) et couche-0.png (fond) … couche-<N-1>.png.";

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
        ["depth", rest @ ..] => match DepthArgs::parse(rest) {
            Ok(a) => report(depth(&a)),
            Err(e) => {
                eprintln!("{e}\n\n{USAGE}");
                ExitCode::from(2)
            }
        },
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

fn report(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("KO {e}");
            ExitCode::FAILURE
        }
    }
}

/// Source de la carte de profondeur : le modèle MiDaS, ou une carte déjà calculée.
#[derive(Debug, PartialEq)]
enum DepthSource {
    Model(PathBuf),
    Map(PathBuf),
}

#[derive(Debug, PartialEq)]
struct DepthArgs {
    image: PathBuf,
    source: DepthSource,
    layers: usize,
    feather: u32,
    out: PathBuf,
}

impl DepthArgs {
    fn parse(args: &[&str]) -> Result<Self, String> {
        let (mut image, mut source, mut out) = (None, None, None);
        let (mut layers, mut feather) = (4usize, 6u32);
        let mut it = args.iter();
        while let Some(arg) = it.next() {
            let mut value = || {
                it.next()
                    .map(|v| v.to_string())
                    .ok_or_else(|| format!("{arg} attend une valeur"))
            };
            match *arg {
                "--model" | "--depth" if source.is_some() => {
                    return Err("--model et --depth s'excluent".into());
                }
                "--model" => source = Some(DepthSource::Model(value()?.into())),
                "--depth" => source = Some(DepthSource::Map(value()?.into())),
                "--layers" => layers = value()?.parse().map_err(|_| "--layers attend un entier")?,
                "--feather" => {
                    feather = value()?.parse().map_err(|_| "--feather attend un entier")?
                }
                "--out" => out = Some(PathBuf::from(value()?)),
                a if a.starts_with("--") => return Err(format!("option inconnue : {a}")),
                a if image.is_none() => image = Some(PathBuf::from(a)),
                a => return Err(format!("argument en trop : {a}")),
            }
        }
        Ok(Self {
            image: image.ok_or("image manquante")?,
            source: source.ok_or("--model ou --depth est requis")?,
            layers,
            feather,
            out: out.ok_or("--out est requis")?,
        })
    }
}

fn depth(a: &DepthArgs) -> Result<(), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    let image = image::open(&a.image)
        .map_err(|e| at(&a.image, &e))?
        .to_rgb8();
    let depth = match &a.source {
        DepthSource::Model(model) => estimate(model, &image)?,
        DepthSource::Map(map) => {
            let gray = image::open(map).map_err(|e| at(map, &e))?.to_luma8();
            let gray = image::imageops::resize(
                &gray,
                image.width(),
                image.height(),
                image::imageops::FilterType::Triangle,
            );
            DepthMap::from_gray(&gray).map_err(|e| at(map, &e))?
        }
    };
    let layers = split_layers(&image, &depth, a.layers, a.feather).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&a.out).map_err(|e| at(&a.out, &e))?;
    let save = |name: String, img: &dyn Fn(&Path) -> image::ImageResult<()>| {
        let path = a.out.join(name);
        img(&path).map_err(|e| at(&path, &e))?;
        println!("  {}", path.display());
        Ok::<_, String>(())
    };
    println!(
        "OK {} couche(s) {}x{} :",
        layers.len(),
        image.width(),
        image.height()
    );
    save("profondeur.png".into(), &|p| depth.to_gray().save(p))?;
    for (i, layer) in layers.iter().enumerate() {
        save(format!("couche-{i}.png"), &|p| layer.save(p))?;
    }
    Ok(())
}

fn estimate(model: &Path, image: &image::RgbImage) -> Result<DepthMap, String> {
    let midas = phasma_depth::midas::Midas::load(model).map_err(|e| e.to_string())?;
    midas.estimate(image).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_args() {
        let a = DepthArgs::parse(&["img.jpg", "--depth", "d.png", "--out", "o", "--layers", "3"])
            .unwrap();
        assert_eq!(a.source, DepthSource::Map("d.png".into()));
        assert_eq!((a.layers, a.feather), (3, 6));
        assert_eq!(a.out, PathBuf::from("o"));
        for bad in [
            &["img.jpg", "--out", "o"][..],
            &["img.jpg", "--model", "m", "--depth", "d", "--out", "o"],
            &["img.jpg", "--model", "m"],
            &["img.jpg", "--model"],
            &["img.jpg", "x", "--model", "m", "--out", "o"],
            &[
                "img.jpg", "--model", "m", "--out", "o", "--layers", "beaucoup",
            ],
        ] {
            assert!(DepthArgs::parse(bad).is_err(), "{bad:?}");
        }
    }
}
