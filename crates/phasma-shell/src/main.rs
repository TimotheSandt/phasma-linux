//! `phasma-shell` : outils en ligne de commande autour du cœur, et fond d'écran parallax
//! (`wallpaper`). Le lanceur et les widgets arrivent au jalon L4 (voir docs/MILESTONES.md).

mod cache;
mod catalog;
mod file_manager;
mod pages_file;
mod settings;
mod states_store;
mod style_file;
mod widgets_store;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use phasma_core::widget::WidgetDefinition;
use phasma_depth::layers::{DepthMap, split_layers};
use phasma_depth::parallax::ParallaxConfig;

const USAGE: &str = "Usage :
  phasma-shell --version
  phasma-shell check-widget <widget.json> [réponse-api.json]
      Valide un widget JSON (format Android) et, si une réponse d'API est donnée,
      affiche les valeurs extraites.
  phasma-shell depth <image> [--model <model-small.onnx> | --depth <profondeur.png>]
                     [--layers N] [--feather R] --out <dossier>
      Découpe une image en N couches de profondeur (2 à 8, défaut 4) pour le fond parallax.
      Écrit profondeur.png (blanc = proche) et couche-0.png (fond) … couche-<N-1>.png.
      Sans --model ni --depth, le modèle MiDaS officiel est téléchargé une fois dans
      ~/.cache/phasma/models (empreinte SHA-256 vérifiée).
  phasma-shell wallpaper [<image> [mêmes options que depth, sans --out]]
      Affiche l'image en fond d'écran parallax (Wayland, COSMIC ou tout compositeur
      avec wlr-layer-shell). Les couches suivent la souris quand elle est sur le bureau.
      Sans image : celle des réglages (voir wallpaper-set), sinon un fond du système.
      La profondeur calculée est gardée dans ~/.cache/phasma/depth (calcul une seule fois).
  phasma-shell wallpaper-set <image> [--layers N] [--feather R]
      Choisit l'image du fond (~/.config/phasma/wallpaper.toml) et prépare sa profondeur.
  phasma-shell wallpaper-config
      Affiche les réglages du fond réellement utilisés et d'où ils viennent.
  phasma-shell model
      Télécharge le modèle MiDaS s'il manque et affiche son chemin.
  phasma-shell home
      Affiche la page d'accueil sur chaque écran (apps de la page, points des pages) et
      transmet la souris au fond parallax. Molette ou points : changer de page.
  phasma-shell launcher
      Montre ou cache le lanceur PHASMA de l'accueil (touche Super) ; sans accueil, lance celui
      de COSMIC.
  phasma-shell dashboard
      Montre ou cache le tableau de bord des widgets (WD4, Super + W) de l'accueil.
  phasma-shell sleep
      Montre tout de suite la veille de l'accueil (VR2) : contours des couches du fond et heure
      sur noir. Elle vient seule après quelques minutes sans activité (style set sleep).
  phasma-shell boot-theme <dossier> [<image> [mêmes options que wallpaper]]
      Écrit dans <dossier> les trois couches du démarrage (VR3, thème Plymouth « phasma ») :
      couche-0.png (fond) à couche-2.png, réduites, depuis le fond du système par défaut.
  phasma-shell applet
      Pastille d'état pour la barre de COSMIC (lancée par cosmic-panel) : état actif et liste
      des états (activer, pause, reprendre, désactiver).
  phasma-shell apps [texte]
      Liste les apps installées (identifiant puis nom), filtrées par un texte.
  phasma-shell launch <app>
      Lance une app par son identifiant (voir apps).
  phasma-shell pages
      Affiche les pages d'accueil et leurs apps (~/.config/phasma/pages.toml).
  phasma-shell pages add <page> <app> | remove <page> <app> | move <page> <app> <page-cible>
  phasma-shell pages on | off
      Plusieurs pages d'accueil, ou la page d'accueil seule (par défaut ; les autres sont gardées).
  phasma-shell pages new [après-page] | delete <page> | home <page>
  phasma-shell pages widget <page> <widget> | unwidget <page> <widget>
      Modifie les pages, numérotées à partir de 1 ; chaque page a ses propres apps et widgets.
  phasma-shell pages place <page> <widget> <x> <y>
      Place d'un widget libre (WD1), en fractions de l'écran de 0 à 1 (coin haut-gauche).
  phasma-shell widget-add <widget.json> [--reseau-local]
      Installe un widget (format Android) dans ~/.config/phasma/widgets. --reseau-local
      l'autorise à appeler la machine ou le réseau local (refusé sinon).
  phasma-shell widgets
      Liste les widgets installés.
  phasma-shell widget-test <widget>
      Appelle l'API d'un widget installé et affiche ses valeurs.
  phasma-shell state-add <état.json>
      Installe un Screen State (~/.config/phasma/states) : nom, déclencheur au format Android,
      priorité, displayMode (FULL_REPLACE ou OVERLAY_LEFT), apps et widgets de sa page.
  phasma-shell states
      Liste les Screen States, leur déclencheur, et l'état actif ou suspendu.
  phasma-shell state activate <état> | deactivate | suspend | resume <état> | dismiss <état>
      Active à la main, désactive définitivement, met en pause (page à gauche), reprend, ou
      retire un état en pause. L'accueil applique le changement dans les 2 s.
  phasma-shell states-editor [état]
      Ouvre l'éditeur des Screen States (SS4) : quand (à la main, planning, condition), alors
      (style imposé, couleur, priorité, affichage), frise de la semaine et aperçu.
  phasma-shell state style <état> <style|aucun>
      Style imposé pendant l'état (D1 à D5, ou MATRIX, STRATA, SPECTRE, INSTRUMENT, INDEX).
  phasma-shell style
      Style du bureau retenu (~/.config/phasma/style.toml), et celui de l'état actif.
  phasma-shell style set <réglage> <valeur> | style reset <réglage>
      Réglages : style (D1 à D5), accent (#RRGGBB), radius (0 à 32), typeface, bar (BA1 à BA5),
      frame (FE1 à FE5), cursor (CU1 à CU5), launcher (LA1 à LA4), widgets (WD1 à WD3),
      widget-look (WS1 à WS5), motion (MB1 à MB5), parallax (PX1, PX3 : pages à l'horizontale,
      Screen States à la verticale), signals (SS1,SS2,SS3), dashboard,
      reduce-motion, cosmic (on/off), sleep (minutes avant la veille VR2, 1 à 240, ou off).
      « reset » revient à la valeur du style.
      Avec cosmic on (défaut), le thème de COSMIC suit le style ; cosmic off remet les réglages
      de COSMIC d'avant PHASMA (gardés dans ~/.local/state/phasma/cosmic-avant) : un réglage
      changé dans COSMIC entre-temps (thème, barre) est perdu.
  phasma-shell style apply
      Applique tout de suite le style retenu à COSMIC (ou remet ses réglages si cosmic off).";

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
        ["depth", rest @ ..] => match DepthArgs::parse(rest, true) {
            Ok(a) => report(depth(&a)),
            Err(e) => {
                eprintln!("{e}\n\n{USAGE}");
                ExitCode::from(2)
            }
        },
        ["wallpaper"] => report(wallpaper_settings().and_then(|(a, _)| wallpaper(&a))),
        ["wallpaper-config"] => report(wallpaper_config()),
        ["wallpaper-set", rest @ ..] => match DepthArgs::parse(rest, false) {
            Ok(a) => report(wallpaper_set(&a)),
            Err(e) => {
                eprintln!("{e}\n\n{USAGE}");
                ExitCode::from(2)
            }
        },
        ["wallpaper", rest @ ..] => match DepthArgs::parse(rest, false) {
            Ok(a) => report(wallpaper(&a)),
            Err(e) => {
                eprintln!("{e}\n\n{USAGE}");
                ExitCode::from(2)
            }
        },
        ["apps", filter @ ..] if filter.len() <= 1 => report(list_apps(filter.first().copied())),
        ["launch", app] => report(launch(app)),
        ["home"] => report(home()),
        ["applet"] => report(applet()),
        ["states-editor"] => report(states_editor(None)),
        ["states-editor", id] => report(states_editor(Some(id))),
        ["launcher"] => report(launcher()),
        ["dashboard"] => report(dashboard()),
        ["sleep"] => report(sleep()),
        ["boot-theme", dir, rest @ ..] => report(boot_theme(dir, rest)),
        ["pages", rest @ ..] => report(pages(rest)),
        ["widget-add", file] => report(widget_add(file, false)),
        ["widget-add", file, "--reseau-local"] => report(widget_add(file, true)),
        ["widgets"] => report(list_widgets()),
        ["widget-test", id] => report(widget_test(id)),
        ["state-add", file] => report(state_add(file)),
        ["states"] => report(list_states()),
        ["state", "style", id, style] => report(state_style(id, style)),
        ["state", rest @ ..] => report(state_command(rest)),
        ["style"] => report(show_style()),
        ["style", "set", key, value] => report(style_change(key, Some(value))),
        ["style", "reset", key] => report(style_change(key, None)),
        ["style", "apply"] => report(style_apply()),
        ["model"] => report(
            phasma_depth::model::ensure_model()
                .map(|p| println!("{}", p.display()))
                .map_err(|e| e.to_string()),
        ),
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

/// Source de la carte de profondeur : le modèle MiDaS (téléchargé ou donné), ou une carte déjà
/// calculée.
#[derive(Debug, PartialEq)]
enum DepthSource {
    DownloadedModel,
    Model(PathBuf),
    Map(PathBuf),
}

#[derive(Debug, PartialEq)]
struct DepthArgs {
    image: PathBuf,
    source: DepthSource,
    layers: usize,
    feather: u32,
    out: Option<PathBuf>,
}

impl DepthArgs {
    fn parse(args: &[&str], with_out: bool) -> Result<Self, String> {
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
                "--out" if with_out => out = Some(PathBuf::from(value()?)),
                a if a.starts_with("--") => return Err(format!("option inconnue : {a}")),
                a if image.is_none() => image = Some(PathBuf::from(a)),
                a => return Err(format!("argument en trop : {a}")),
            }
        }
        Ok(Self {
            image: image.ok_or("image manquante")?,
            source: source.unwrap_or(DepthSource::DownloadedModel),
            layers,
            feather,
            out: match (with_out, out) {
                (true, None) => return Err("--out est requis".into()),
                (_, out) => out,
            },
        })
    }
}

/// Plus grand côté accepté pour l'image source : au-delà, elle est réduite (mémoire GPU et
/// temps de calcul), ce qui reste plus net qu'un écran 4K.
const MAX_SIDE: u32 = 3840;

/// Image, profondeur et couches calculées selon les options.
fn compute_layers(
    a: &DepthArgs,
) -> Result<(image::RgbImage, DepthMap, Vec<image::RgbaImage>), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    let bytes = std::fs::read(&a.image).map_err(|e| at(&a.image, &e))?;
    let mut source = image::load_from_memory(&bytes).map_err(|e| at(&a.image, &e))?;
    if source.width().max(source.height()) > MAX_SIDE {
        source = source.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3);
    }
    let image = source.to_rgb8();
    let depth = match &a.source {
        DepthSource::DownloadedModel => {
            let model = phasma_depth::model::ensure_model().map_err(|e| e.to_string())?;
            cached_estimate(&model, phasma_depth::midas::MODEL_SHA256, &bytes, &image)?
        }
        DepthSource::Model(model) => {
            let sha = std::fs::File::open(model)
                .and_then(phasma_depth::model::sha256_hex)
                .map_err(|e| at(model, &e))?;
            cached_estimate(model, &sha, &bytes, &image)?
        }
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
    Ok((image, depth, layers))
}

fn depth(a: &DepthArgs) -> Result<(), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    let out = a.out.as_ref().ok_or("--out est requis")?;
    let (image, depth, layers) = compute_layers(a)?;
    std::fs::create_dir_all(out).map_err(|e| at(out, &e))?;
    let save = |name: String, img: &dyn Fn(&Path) -> image::ImageResult<()>| {
        let path = out.join(name);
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

fn wallpaper(a: &DepthArgs) -> Result<(), String> {
    let (image, _, layers) = compute_layers(a)?;
    println!(
        "Fond parallax : {} couche(s) {}x{}",
        layers.len(),
        image.width(),
        image.height()
    );
    let runtime = std::env::var("XDG_RUNTIME_DIR").ok();
    if let Some(path) = phasma_core::sleep::contour_path(runtime.as_deref())
        && let Err(e) = write_contours(&layers, &path)
    {
        eprintln!("Attention : contours de la veille non écrits ({e})");
    }
    let socket = phasma_core::pointer::socket_path(runtime.as_deref());
    phasma_wallpaper::run(layers, ParallaxConfig::default(), socket.as_deref())
        .map_err(|e| e.to_string())
}

/// Contours des couches pour la veille de l'accueil (VR2), écrits d'un coup (fichier temporaire
/// puis renommage) : l'accueil ne lit jamais un fichier à moitié écrit.
fn write_contours(layers: &[image::RgbaImage], path: &Path) -> Result<(), String> {
    let (w, h) = layers.first().map_or((0, 0), |l| l.dimensions());
    let (cw, ch) = phasma_core::sleep::contour_size(w, h);
    let mask = phasma_depth::contours::contour_mask(layers, cw, ch);
    let tmp = path.with_extension(format!("{}.tmp.png", std::process::id()));
    mask.save(&tmp).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Nombre de couches du démarrage (VR3) : le thème Plymouth les attend toutes les trois.
const BOOT_LAYERS: usize = 3;
/// Côté le plus long des couches du démarrage : elles vont dans l'initramfs, petites donc.
const BOOT_SIDE: u32 = 1280;

/// Couches du démarrage (VR3) : le fond par défaut (ou l'image donnée), en trois couches réduites.
fn boot_theme(dir: &str, rest: &[&str]) -> Result<(), String> {
    let mut a = if rest.is_empty() {
        wallpaper_settings()?.0
    } else {
        DepthArgs::parse(rest, false)?
    };
    a.layers = BOOT_LAYERS;
    let (image, _, layers) = compute_layers(&a)?;
    let dir = Path::new(dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    let long = image.width().max(image.height()).max(1);
    let scale = (BOOT_SIDE as f64 / long as f64).min(1.0);
    let side = |v: u32| ((v as f64 * scale).round() as u32).max(1);
    let (w, h) = (side(image.width()), side(image.height()));
    for (i, layer) in layers.iter().enumerate() {
        let small = image::imageops::resize(layer, w, h, image::imageops::FilterType::Triangle);
        let path = dir.join(format!("couche-{i}.png"));
        small
            .save(&path)
            .map_err(|e| format!("{} : {e}", path.display()))?;
        println!("  {}", path.display());
    }
    println!("OK démarrage : {} couche(s) {w}x{h}", layers.len());
    Ok(())
}

/// Profondeur depuis le cache si possible, sinon calculée avec MiDaS puis mise en cache.
/// Le cache n'est qu'une accélération : s'il est inutilisable, on calcule quand même.
fn cached_estimate(
    model: &Path,
    model_sha256: &str,
    image_bytes: &[u8],
    image: &image::RgbImage,
) -> Result<DepthMap, String> {
    let env = |k| std::env::var(k).ok();
    let dir = cache::cache_dir(env("XDG_CACHE_HOME").as_deref(), env("HOME").as_deref());
    let key = cache::key(image_bytes, model_sha256, MAX_SIDE);
    if let Some(depth) = dir
        .as_deref()
        .and_then(|d| cache::load(d, &key, image.dimensions()))
    {
        println!("Profondeur : en cache");
        return Ok(depth);
    }
    let depth = cache::quantize(estimate(model, image)?);
    println!("Profondeur : calculée avec MiDaS");
    if let Some(dir) = dir
        && let Err(e) = cache::store(&dir, &key, &depth)
    {
        eprintln!("Attention : cache de profondeur non écrit ({e})");
    }
    Ok(depth)
}

/// Fichiers de réglages, du plus prioritaire au moins prioritaire.
fn settings_files() -> Vec<PathBuf> {
    let env = |k| std::env::var(k).ok();
    settings::user_file(env("XDG_CONFIG_HOME").as_deref(), env("HOME").as_deref())
        .into_iter()
        .chain([PathBuf::from(settings::VENDOR_FILE)])
        .collect()
}

/// Options du fond d'après les réglages, et le fichier d'où elles viennent.
fn wallpaper_settings() -> Result<(DepthArgs, Option<PathBuf>), String> {
    let loaded = settings::load(&settings_files());
    for w in &loaded.warnings {
        eprintln!("Attention : {w}");
    }
    let s = loaded.settings;
    let image = match s.image {
        Some(image) => image,
        None => {
            let dirs = settings::SYSTEM_BACKGROUNDS.map(Path::new);
            settings::first_image(&dirs).ok_or(
                "aucune image de fond : choisis-en une avec phasma-shell wallpaper-set <image>",
            )?
        }
    };
    let args = DepthArgs {
        image,
        source: DepthSource::DownloadedModel,
        layers: s.layers,
        feather: s.feather,
        out: None,
    };
    Ok((args, loaded.source))
}

fn wallpaper_config() -> Result<(), String> {
    let (a, source) = wallpaper_settings()?;
    match source {
        Some(f) => println!("Réglages : {}", f.display()),
        None => println!("Réglages : valeurs par défaut (aucun fichier)"),
    }
    println!("Image : {}", a.image.display());
    println!("Couches : {}, fondu : {} px", a.layers, a.feather);
    if !a.image.is_file() {
        return Err(format!("{} : image introuvable", a.image.display()));
    }
    Ok(())
}

fn wallpaper_set(a: &DepthArgs) -> Result<(), String> {
    if a.source != DepthSource::DownloadedModel {
        return Err("wallpaper-set n'accepte ni --model ni --depth".into());
    }
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    let image = std::fs::canonicalize(&a.image).map_err(|e| at(&a.image, &e))?;
    let new = settings::WallpaperSettings {
        image: Some(image.clone()),
        layers: a.layers,
        feather: a.feather,
    };
    // Valide comme le ferait la lecture, avant d'écrire.
    settings::WallpaperSettings::from_toml(&new.to_toml())?;
    // Prépare la profondeur maintenant : le prochain démarrage du fond sera immédiat.
    let args = DepthArgs {
        image,
        source: DepthSource::DownloadedModel,
        layers: a.layers,
        feather: a.feather,
        out: None,
    };
    compute_layers(&args)?;
    let file = settings_files()
        .into_iter()
        .next()
        .filter(|f| f.as_os_str() != settings::VENDOR_FILE)
        .ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| at(dir, &e))?;
    }
    // Fichier temporaire puis renommage : une coupure ne laisse jamais de réglages tronqués.
    let tmp = file.with_extension(format!("toml.{}.tmp", std::process::id()));
    std::fs::write(&tmp, new.to_toml()).map_err(|e| at(&tmp, &e))?;
    std::fs::rename(&tmp, &file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        at(&file, &e)
    })?;
    println!("OK fond choisi : {}", args.image.display());
    println!("  réglages : {}", file.display());
    println!("Il s'affichera à la prochaine ouverture de session (ou : phasma-shell wallpaper).");
    Ok(())
}

fn list_apps(filter: Option<&str>) -> Result<(), String> {
    let catalog = catalog::scan_session();
    for p in &catalog.problems {
        eprintln!("attention : {p}");
    }
    let filter = filter.map(str::to_lowercase);
    let mut shown = 0;
    for app in &catalog.apps {
        let e = &app.entry;
        if filter
            .as_ref()
            .is_some_and(|f| !e.search_text().contains(f) && !e.id.to_lowercase().contains(f))
        {
            continue;
        }
        println!("{}\t{}", e.id, e.name);
        shown += 1;
    }
    println!("{shown} app(s) sur {}", catalog.apps.len());
    Ok(())
}

fn launch(id: &str) -> Result<(), String> {
    let catalog = catalog::scan_session();
    let app = catalog
        .get(id)
        .ok_or_else(|| format!("app « {id} » introuvable (voir phasma-shell apps)"))?;
    catalog::launch(app)?;
    println!("OK {} lancée", app.entry.name);
    Ok(())
}

fn home() -> Result<(), String> {
    use std::sync::{Arc, Mutex};
    let catalog = catalog::scan_session();
    let file = pages_file::session_file();
    let (pages, warning) = pages_file::load(file.as_deref(), catalog.ids());
    let invalid_at_start = warning.is_some();
    if let Some(w) = warning {
        eprintln!("attention : {w}");
    }
    let tiles = catalog
        .apps
        .iter()
        .map(|a| {
            let e = &a.entry;
            let tile = phasma_home::Tile {
                id: e.id.clone(),
                name: e.name.clone(),
                icon: e.icon.clone(),
                generic_name: e.generic_name.clone(),
                keywords: e.keywords.clone(),
                categories: e.categories.clone(),
            };
            (e.id.clone(), tile)
        })
        .collect();
    let apps = Arc::new(catalog);
    let launch_apps = Arc::clone(&apps);
    let launch: phasma_home::LaunchFn = Arc::new(move |id: &str| {
        let app = launch_apps
            .get(id)
            .ok_or_else(|| format!("app « {id} » introuvable"))?;
        catalog::launch(app)
    });
    // Relecture quand le fichier change (édité à la main ou par `phasma-shell pages`).
    let modified = |f: &Path| std::fs::metadata(f).and_then(|m| m.modified()).ok();
    let last = Arc::new(Mutex::new(file.as_deref().and_then(modified)));
    // Modifications faites à la souris dans l'accueil : écrites dans le même fichier, dont la
    // date est retenue pour ne pas le relire aussitôt.
    let (save_file, save_last) = (file.clone(), Arc::clone(&last));
    // Fichier invalide au démarrage : gardé sous `.invalide` avant la première écriture.
    let keep_invalid = std::sync::atomic::AtomicBool::new(invalid_at_start);
    let save: phasma_home::SaveFn = Arc::new(move |pages: &phasma_core::pages::Home| {
        let f = save_file
            .as_deref()
            .ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
        // Le drapeau n'est levé qu'après un renommage réussi : sinon, le prochain essai
        // garde encore le fichier invalide avant d'écrire.
        if keep_invalid.load(std::sync::atomic::Ordering::SeqCst) {
            pages_file::keep_invalid(f)?;
            keep_invalid.store(false, std::sync::atomic::Ordering::SeqCst);
        }
        pages_file::save(f, pages)?;
        if let Ok(mut l) = save_last.lock() {
            *l = modified(f);
        }
        Ok(())
    });
    let reload_apps = Arc::clone(&apps);
    let reload: phasma_home::ReloadFn = Arc::new(move || {
        let f = file.as_deref()?;
        let now = modified(f);
        let mut last = last.lock().ok()?;
        if now == *last {
            return None;
        }
        *last = now;
        let (pages, warning) = pages_file::load(Some(f), reload_apps.ids());
        if let Some(w) = warning {
            eprintln!("attention : {w}");
        }
        Some(pages)
    });
    let pointer_socket =
        phasma_core::pointer::socket_path(std::env::var("XDG_RUNTIME_DIR").ok().as_deref());
    // Widgets installés ; un widget illisible est signalé et ignoré.
    let (widget_defs, perms) = installed_widgets().unwrap_or_default();
    let widgets = widget_defs
        .values()
        .map(|w| {
            let card = phasma_home::WidgetCard {
                id: w.id.clone(),
                label: w.label.clone(),
                interval: std::time::Duration::from_secs(w.api.polling_interval_sec),
            };
            (w.id.clone(), card)
        })
        .collect();
    let defs = Arc::new(widget_defs);
    let fetch: phasma_home::FetchFn = Arc::new(move |id: &str| {
        let w = defs
            .get(id)
            .ok_or_else(|| format!("widget « {id} » non installé"))?;
        widgets_store::fetch_values(w, perms.allows_local(id))
    });
    let StateSources {
        states,
        engine,
        save_engine,
        reload_engine,
        reload_states,
        style,
        reload_style,
    } = state_sources();
    // Dans l'image, l'accueil remplace cosmic-files-applet : il reprend son service D-Bus.
    let _file_manager = file_manager::serve();
    phasma_home::run(phasma_home::Flags {
        home: pages,
        tiles,
        launch,
        reload,
        save,
        pointer_socket,
        widgets,
        fetch,
        states,
        engine,
        save_engine,
        reload_engine,
        reload_states,
        style,
        reload_style,
        sync_cosmic: std::sync::Arc::new(phasma_theme::sync),
        launcher_socket: phasma_core::launcher::socket_path(
            std::env::var("XDG_RUNTIME_DIR").ok().as_deref(),
        ),
        open: Arc::new(open_uri),
        recent: Arc::new(recent_files),
    })
}

/// Ouvre un fichier avec l'app par défaut (`xdg-open`), sans attendre.
fn open_uri(uri: &str) -> Result<(), String> {
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(uri);
    spawn_reaped(cmd)
        .map(|_| ())
        .map_err(|e| format!("xdg-open : {e}"))
}

/// Lance `cmd` sans l'attendre ; un fil l'attend pour qu'il ne reste pas en zombie.
fn spawn_reaped(
    mut cmd: std::process::Command,
) -> std::io::Result<std::thread::JoinHandle<std::io::Result<std::process::ExitStatus>>> {
    let mut child = cmd.stdin(std::process::Stdio::null()).spawn()?;
    Ok(std::thread::spawn(move || child.wait()))
}

/// Fichiers récents de l'utilisateur (`$XDG_DATA_HOME/recently-used.xbel`).
fn recent_files() -> Vec<phasma_core::launcher::RecentFile> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let Some(data) = var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|h| Path::new(&h).join(".local/share")))
    else {
        return Vec::new();
    };
    std::fs::read_to_string(data.join("recently-used.xbel"))
        .map(|x| phasma_core::launcher::recent_files(&x, 8))
        .unwrap_or_default()
}

/// Touche Super (LNX-74) : demande à l'accueil de montrer ou cacher son lanceur. Accueil absent
/// (bureau de COSMIC, session sans PHASMA) : le lanceur de COSMIC.
fn launcher() -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let sent = phasma_core::launcher::socket_path(std::env::var("XDG_RUNTIME_DIR").ok().as_deref())
        .is_some_and(|path| {
            std::os::unix::net::UnixDatagram::unbound()
                .and_then(|s| s.send_to(phasma_core::launcher::TOGGLE, path))
                .is_ok()
        });
    if sent {
        return Ok(());
    }
    let e = std::process::Command::new("cosmic-launcher").exec();
    Err(format!("accueil PHASMA absent, et cosmic-launcher : {e}"))
}

/// Super + W : demande à l'accueil de montrer ou cacher le tableau de bord (WD4).
fn dashboard() -> Result<(), String> {
    let path = phasma_core::launcher::socket_path(std::env::var("XDG_RUNTIME_DIR").ok().as_deref())
        .ok_or("XDG_RUNTIME_DIR absent")?;
    std::os::unix::net::UnixDatagram::unbound()
        .and_then(|s| s.send_to(phasma_core::launcher::DASHBOARD, &path))
        .map(|_| ())
        .map_err(|e| format!("accueil PHASMA absent ({}) : {e}", path.display()))
}

/// Montre la veille de l'accueil (VR2) tout de suite.
fn sleep() -> Result<(), String> {
    let path = phasma_core::launcher::socket_path(std::env::var("XDG_RUNTIME_DIR").ok().as_deref())
        .ok_or("XDG_RUNTIME_DIR absent")?;
    std::os::unix::net::UnixDatagram::unbound()
        .and_then(|s| s.send_to(phasma_core::sleep::SHOW, &path))
        .map(|_| ())
        .map_err(|e| format!("accueil PHASMA absent ({}) : {e}", path.display()))
}

/// Screen States et style, avec leurs relectures, partagés par l'accueil et la pastille.
struct StateSources {
    states: Vec<phasma_core::states::ScreenStateDef>,
    engine: phasma_core::states::EngineState,
    save_engine: phasma_home::SaveEngineFn,
    reload_engine: phasma_home::ReloadEngineFn,
    reload_states: phasma_home::ReloadStatesFn,
    style: phasma_core::style::StyleSettings,
    reload_style: phasma_home::ReloadStyleFn,
}

fn state_sources() -> StateSources {
    use std::sync::{Arc, Mutex};
    let modified = |f: &Path| std::fs::metadata(f).and_then(|m| m.modified()).ok();
    // Screen States : définitions relues quand le dossier change, état du moteur relu quand
    // `phasma-shell state …` l'a changé (date du fichier).
    let states_dir = states_store::states_dir();
    let dir_modified = |d: &Path| std::fs::metadata(d).and_then(|m| m.modified()).ok();
    let states: Vec<_> = installed_states()
        .unwrap_or_default()
        .into_values()
        .collect();
    let states_last = Mutex::new(states_dir.as_deref().and_then(dir_modified));
    let reload_states: phasma_home::ReloadStatesFn = Arc::new(move || {
        let d = states_dir.as_deref()?;
        let now = dir_modified(d);
        let mut last = states_last.lock().ok()?;
        if now == *last {
            return None;
        }
        *last = now;
        Some(states_store::load_all(d).0.into_values().collect())
    });
    let engine_path = states_store::engine_file();
    let (engine, warning) = engine_path
        .as_deref()
        .map(states_store::load_engine)
        .unwrap_or_default();
    if let Some(w) = warning {
        eprintln!("attention : {w}");
    }
    let engine_last = Arc::new(Mutex::new(engine_path.as_deref().and_then(modified)));
    let (save_path, save_engine_last) = (engine_path.clone(), Arc::clone(&engine_last));
    let save_engine: phasma_home::SaveEngineFn = Arc::new(move |e| {
        let f = save_path
            .as_deref()
            .ok_or("dossier d'état introuvable (ni XDG_STATE_HOME ni HOME)")?;
        states_store::save_engine(f, e)?;
        if let Ok(mut l) = save_engine_last.lock() {
            *l = modified(f);
        }
        Ok(())
    });
    let reload_engine: phasma_home::ReloadEngineFn = Arc::new(move || {
        let f = engine_path.as_deref()?;
        let now = modified(f);
        let mut last = engine_last.lock().ok()?;
        if now == *last {
            return None;
        }
        *last = now;
        Some(states_store::load_engine(f).0)
    });
    // Style (LNX-70) : relu quand le fichier de l'utilisateur change.
    let style = load_style();
    let style_path = style_file::user_file();
    let style_last = Mutex::new(style_path.as_deref().and_then(modified));
    let reload_style: phasma_home::ReloadStyleFn = Arc::new(move || {
        let f = style_path.as_deref()?;
        let now = modified(f);
        let mut last = style_last.lock().ok()?;
        if now == *last {
            return None;
        }
        *last = now;
        // Fichier cassé pendant que l'accueil tourne : signalé, le dernier style valide reste.
        let others: Vec<PathBuf> = style_file::files().into_iter().skip(1).collect();
        match style_file::load_for_edit(f, &others) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("attention : {e}");
                None
            }
        }
    });
    StateSources {
        states,
        engine,
        save_engine,
        reload_engine,
        reload_states,
        style,
        reload_style,
    }
}

/// Pastille d'état dans la barre de COSMIC (SS1) : lancée par `cosmic-panel`.
fn applet() -> Result<(), String> {
    let s = state_sources();
    phasma_home::applet::run(phasma_home::applet::AppletFlags {
        states: s.states,
        engine: s.engine,
        save_engine: s.save_engine,
        reload_engine: s.reload_engine,
        reload_states: s.reload_states,
        style: s.style,
        reload_style: s.reload_style,
    })
}

/// Éditeur des Screen States (SS4) : une fenêtre.
fn states_editor(open: Option<&str>) -> Result<(), String> {
    use std::sync::Arc;
    let dir = states_store::states_dir()
        .ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
    let (d1, d2, d3, d4) = (dir.clone(), dir.clone(), dir.clone(), dir.clone());
    let look = load_style().look();
    phasma_home::editor::run(phasma_home::editor::EditorFlags {
        load: Arc::new(move || states_store::load_all(&d1).0.into_values().collect()),
        read: Arc::new(move |id| states_store::read_state(&d2, id)),
        write: Arc::new(move |id, text| states_store::write_state(&d3, id, text)),
        remove: Arc::new(move |id| states_store::remove_state(&d4, id)),
        accent: look.accent,
        open: open.map(str::to_owned),
        frame: look.frame,
        dir,
    })
}

fn widgets_dir() -> Result<std::path::PathBuf, String> {
    widgets_store::config_dir()
        .map(|d| d.join("widgets"))
        .ok_or_else(|| "dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)".into())
}

fn permissions_file() -> Result<std::path::PathBuf, String> {
    widgets_store::config_dir()
        .map(|d| d.join("widgets.toml"))
        .ok_or_else(|| "dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)".into())
}

type Widgets = std::collections::BTreeMap<String, phasma_core::widget::WidgetDefinition>;

fn installed_widgets() -> Result<(Widgets, widgets_store::Permissions), String> {
    let (all, problems) = widgets_store::load_all(&widgets_dir()?);
    for p in problems {
        eprintln!("attention : {p}");
    }
    Ok((all, widgets_store::Permissions::load(&permissions_file()?)))
}

fn widget_add(file: &str, allow_local: bool) -> Result<(), String> {
    let w = widgets_store::install(&widgets_dir()?, Path::new(file))?;
    let pfile = permissions_file()?;
    let mut perms = widgets_store::Permissions::load(&pfile);
    let had = perms.allows_local(&w.id);
    if allow_local != had {
        perms.reseau_local.retain(|id| id != &w.id);
        if allow_local {
            perms.reseau_local.push(w.id.clone());
        }
        perms.save(&pfile)?;
    }
    println!("OK widget {} ({}) installé", w.id, w.label);
    if allow_local {
        println!("  autorisé à appeler le réseau local");
    }
    println!(
        "Pour l'afficher : phasma-shell pages widget <page> {}",
        w.id
    );
    Ok(())
}

fn list_widgets() -> Result<(), String> {
    let (all, perms) = installed_widgets()?;
    for (id, w) in &all {
        let local = if perms.allows_local(id) {
            " [réseau local autorisé]"
        } else {
            ""
        };
        println!(
            "{id}\t{} (toutes les {} s){local}",
            w.label, w.api.polling_interval_sec
        );
    }
    println!("{} widget(s)", all.len());
    Ok(())
}

fn widget_test(id: &str) -> Result<(), String> {
    let (all, perms) = installed_widgets()?;
    let w = all
        .get(id)
        .ok_or_else(|| format!("widget « {id} » non installé (voir phasma-shell widgets)"))?;
    let values = widgets_store::fetch_values(w, perms.allows_local(id))?;
    println!("OK {} ({})", w.id, w.label);
    for (label, value) in values.display {
        println!("  {label} = {value}");
    }
    Ok(())
}

type States = std::collections::BTreeMap<String, phasma_core::states::ScreenStateDef>;

fn installed_states() -> Result<States, String> {
    let dir = states_store::states_dir()
        .ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
    let (all, problems) = states_store::load_all(&dir);
    for p in problems {
        eprintln!("attention : {p}");
    }
    Ok(all)
}

fn engine_file() -> Result<std::path::PathBuf, String> {
    states_store::engine_file()
        .ok_or_else(|| "dossier d'état introuvable (ni XDG_STATE_HOME ni HOME)".into())
}

fn state_add(file: &str) -> Result<(), String> {
    let dir = states_store::states_dir()
        .ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
    let d = states_store::install(&dir, Path::new(file))?;
    println!("OK Screen State {} ({}) installé", d.id, d.name);
    println!(
        "  déclencheur : {}",
        phasma_core::states::describe(&d.trigger())
    );
    Ok(())
}

fn list_states() -> Result<(), String> {
    let all = installed_states()?;
    let (engine, warning) = states_store::load_engine(&engine_file()?);
    if let Some(w) = warning {
        eprintln!("attention : {w}");
    }
    for (id, d) in &all {
        let mut status = String::new();
        if engine.active.as_ref().is_some_and(|a| &a.state_id == id) {
            status.push_str(" [ACTIF]");
        }
        if let Some(s) = engine.suspended.iter().find(|s| &s.state_id == id) {
            // « Évènement en cours » n'a de sens que pour un déclencheur automatique.
            status.push_str(if s.event_still_active && d.trigger().is_automatic() {
                " [en pause, évènement en cours]"
            } else {
                " [en pause]"
            });
        }
        if engine.dismissed.contains(id) {
            status.push_str(" [désactivé jusqu'à la fin de l'évènement]");
        }
        println!(
            "{id}\t{} (priorité {}) : {}{status}",
            d.name,
            d.priority,
            phasma_core::states::describe(&d.trigger())
        );
    }
    println!("{} Screen State(s)", all.len());
    Ok(())
}

fn state_command(args: &[&str]) -> Result<(), String> {
    use phasma_core::states::{
        ActivationSource, DeactivationReason, EngineCommand as C, Transition, reduce,
    };
    let all = installed_states()?;
    let known = |id: &str| -> Result<String, String> {
        all.contains_key(id)
            .then(|| id.to_string())
            .ok_or_else(|| format!("Screen State « {id} » inconnu (voir phasma-shell states)"))
    };
    let command = match args {
        ["activate", id] => C::Activate {
            state_id: known(id)?,
            source: ActivationSource::User,
            ends_with_event: false,
        },
        ["deactivate"] => C::Deactivate(DeactivationReason::Manual),
        ["suspend"] => C::SuspendActive,
        ["resume", id] => C::Resume {
            state_id: known(id)?,
            ends_with_event: all[*id].trigger().is_automatic(),
        },
        ["dismiss", id] => C::DismissSuspended(known(id)?),
        _ => return Err(USAGE.into()),
    };
    let file = engine_file()?;
    let (engine, warning) = states_store::load_engine(&file);
    if let Some(w) = warning {
        eprintln!("attention : {w}");
    }
    match reduce(&engine, &command, states_store::now_ms()) {
        Transition::Applied(next) => {
            states_store::save_engine(&file, &next)?;
            println!("OK");
            list_states()
        }
        Transition::Unchanged => {
            println!("Rien à changer");
            Ok(())
        }
        Transition::Rejected(r) => Err(format!("refusé : {r:?}")),
    }
}

fn state_style(id: &str, style: &str) -> Result<(), String> {
    let style = match style {
        "aucun" | "none" => None,
        s => Some(phasma_core::style::LauncherStyle::parse(s).ok_or_else(|| {
            format!("style « {s} » : D1 à D5, MATRIX, STRATA, SPECTRE, INSTRUMENT, INDEX ou aucun")
        })?),
    };
    let all = installed_states()?;
    if !all.contains_key(id) {
        return Err(format!(
            "Screen State « {id} » inconnu (voir phasma-shell states)"
        ));
    }
    let dir = states_store::states_dir()
        .ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
    style_file::set_state_style(&dir.join(format!("{id}.json")), style)?;
    match style {
        Some(s) => println!("OK {id} : style {} imposé pendant l'état", s.label()),
        None => println!("OK {id} : style de l'utilisateur pendant l'état"),
    }
    Ok(())
}

fn load_style() -> phasma_core::style::StyleSettings {
    let (s, _, warnings) = style_file::load(&style_file::files());
    for w in warnings {
        eprintln!("attention : {w}");
    }
    s
}

fn show_style() -> Result<(), String> {
    let (settings, source, warnings) = style_file::load(&style_file::files());
    for w in warnings {
        eprintln!("attention : {w}");
    }
    match &source {
        Some(f) => println!("Réglages : {}", f.display()),
        None => println!("Réglages : aucun fichier, style par défaut"),
    }
    let states: Vec<_> = installed_states()?.into_values().collect();
    let (engine, _) = states_store::load_engine(&engine_file()?);
    let shown = phasma_core::style::shown_state(&engine, &states);
    let look = settings.look_for(shown);
    print_look(&look);
    if let Some(d) = shown {
        println!(
            "Pendant l'état « {} » : {}",
            d.name,
            d.launcher_style()
                .map_or("style de l'utilisateur", |s| s.label())
        );
    }
    Ok(())
}

fn print_look(l: &phasma_core::style::Look) {
    let t = &l.tokens;
    let code = t.style.code().map(|c| format!("{c} ")).unwrap_or_default();
    println!("Style : {code}{} ({})", t.style.label(), t.style.name());
    println!(
        "  accent {} · arrondi {} · police {:?}",
        l.accent, l.radius, l.typeface
    );
    println!("  barre {} {}", l.bar.code(), l.bar.label());
    println!("  fenêtres {} {}", l.frame.code(), l.frame.label());
    println!("  curseur {} {}", l.cursor.code(), l.cursor.label());
    println!("  lanceur {} {}", l.launcher.code(), l.launcher.label());
    println!(
        "  widgets {} {} · cartes {} {}{}",
        l.widgets.code(),
        l.widgets.label(),
        l.widget_look.code(),
        l.widget_look.label(),
        if l.dashboard {
            " · tableau de bord WD4"
        } else {
            ""
        }
    );
    println!("  animations {} {}", l.motion.code(), l.motion.label());
    println!("  navigation {} {}", l.parallax.code(), l.parallax.label());
    match l.sleep_after {
        Some(m) => println!("  veille VR2 après {m} min sans activité"),
        None => println!("  veille VR2 coupée"),
    }
    let sig: Vec<&str> = l.signals.iter().map(|s| s.code()).collect();
    println!(
        "  signaux des états : {}",
        if sig.is_empty() {
            "aucun".into()
        } else {
            sig.join(", ")
        }
    );
    if let (Some(name), Some(c)) = (&l.state_name, l.state_color) {
        println!("  état actif : {name} (couleur {c})");
    }
}

/// Style retenu maintenant : choix de l'utilisateur et état actif.
fn current_look(settings: &phasma_core::style::StyleSettings) -> phasma_core::style::Look {
    let states: Vec<_> = installed_states()
        .map(|s| s.into_values().collect())
        .unwrap_or_default();
    let (engine, _) = engine_file()
        .map(|f| states_store::load_engine(&f))
        .unwrap_or_default();
    settings.look_for(phasma_core::style::shown_state(&engine, &states))
}

fn style_apply() -> Result<(), String> {
    let s = load_style();
    println!("{}", phasma_theme::sync(&current_look(&s), s.cosmic)?);
    Ok(())
}

fn style_change(key: &str, value: Option<&str>) -> Result<(), String> {
    let file = style_file::user_file()
        .ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
    let others: Vec<PathBuf> = style_file::files().into_iter().skip(1).collect();
    let mut s = style_file::load_for_edit(&file, &others)?;
    style_file::set(&mut s, key, value)?;
    style_file::save(&file, &s)?;
    println!("OK {}", file.display());
    let look = current_look(&s);
    print_look(&look);
    println!("{}", phasma_theme::sync(&look, s.cosmic)?);
    Ok(())
}

/// Numéro de page donné par l'utilisateur (1 = première) → index.
fn page_index(n: &str) -> Result<usize, String> {
    match n.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n - 1),
        _ => Err(format!("numéro de page invalide : {n} (1 = première page)")),
    }
}

fn pages(args: &[&str]) -> Result<(), String> {
    let catalog = catalog::scan_session();
    let file = pages_file::session_file();
    let (mut home, warning) = pages_file::load(file.as_deref(), catalog.ids());
    if let Some(w) = &warning {
        eprintln!("attention : {w}");
    }
    let known = |app: &str| -> Result<(), String> {
        catalog
            .get(app)
            .map(|_| ())
            .ok_or_else(|| format!("app « {app} » introuvable (voir phasma-shell apps)"))
    };
    let e = |e: phasma_core::pages::PageError| e.to_string();
    let changed = match args {
        [] => false,
        ["add", page, app] => {
            known(app)?;
            home.add_app(page_index(page)?, app, None).map_err(e)?;
            true
        }
        ["remove", page, app] => {
            home.remove_app(page_index(page)?, app).map_err(e)?;
            true
        }
        ["move", from, app, to] => {
            home.move_app(page_index(from)?, app, page_index(to)?, None)
                .map_err(e)?;
            true
        }
        ["on"] | ["off"] => {
            // Plusieurs pages d'accueil, ou la page d'accueil seule (par défaut).
            home.paged = args[0] == "on";
            true
        }
        ["new"] => {
            home.add_page(None).map_err(e)?;
            true
        }
        ["new", after] => {
            home.add_page(Some(page_index(after)?)).map_err(e)?;
            true
        }
        ["delete", page] => {
            home.remove_page(page_index(page)?).map_err(e)?;
            true
        }
        ["widget", page, w] => {
            let (installed, _) = installed_widgets()?;
            if !installed.contains_key(*w) {
                return Err(format!(
                    "widget « {w} » non installé (voir phasma-shell widgets)"
                ));
            }
            home.add_widget(page_index(page)?, w).map_err(e)?;
            true
        }
        ["unwidget", page, w] => {
            home.remove_widget(page_index(page)?, w).map_err(e)?;
            true
        }
        ["place", page, w, x, y] => {
            let num = |v: &str| {
                v.replace(',', ".")
                    .parse::<f32>()
                    .ok()
                    .filter(|f| (0.0..=1.0).contains(f))
                    .ok_or_else(|| format!("« {v} » : une fraction de 0 à 1 attendue"))
            };
            home.set_spot(page_index(page)?, w, num(x)?, num(y)?)
                .map_err(e)?;
            true
        }
        ["home", page] => {
            let i = page_index(page)?;
            if i >= home.pages.len() {
                return Err(phasma_core::pages::PageError::NoPage(i).to_string());
            }
            home.home = i;
            true
        }
        _ => return Err(USAGE.into()),
    };
    if changed {
        let file = file.ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
        if warning.is_some()
            && let Some(kept) = pages_file::keep_invalid(&file)?
        {
            println!("Ancien fichier invalide gardé : {}", kept.display());
        }
        pages_file::save(&file, &home)?;
        println!("OK pages enregistrées : {}", file.display());
    }
    let installed: std::collections::HashSet<&str> = catalog.ids().collect();
    if !home.paged {
        println!("Pages coupées : seule la page d'accueil se montre (phasma-shell pages on).");
    }
    for (i, page) in home.pages.iter().enumerate() {
        let star = if i == home.home { " (accueil)" } else { "" };
        let name = page
            .name
            .as_deref()
            .map(|n| format!(" « {n} »"))
            .unwrap_or_default();
        println!("Page {}{name}{star}", i + 1);
        let visible = home.visible_apps(i, &installed);
        if visible.is_empty() {
            println!("  (vide)");
        }
        for id in visible {
            let name = catalog.get(id).map_or(id, |a| a.entry.name.as_str());
            println!("  {name} [{id}]");
        }
        for w in &page.widgets {
            let [x, y] = page.spot(w);
            println!("  widget : {w} (libre en {x:.2} {y:.2})");
        }
        let missing = page.apps.len() - home.visible_apps(i, &installed).len();
        if missing > 0 {
            println!("  + {missing} app(s) non installée(s), gardée(s) dans le fichier");
        }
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
    fn spawned_opener_is_reaped() {
        // Revue de #44 : `xdg-open` lancé sans `wait` restait en zombie tant que l'accueil tournait.
        let waiter = spawn_reaped(std::process::Command::new("true")).unwrap();
        assert!(waiter.join().unwrap().unwrap().success());
        assert!(spawn_reaped(std::process::Command::new("/pas/de/programme")).is_err());
    }

    #[test]
    fn depth_args() {
        let a = DepthArgs::parse(
            &["img.jpg", "--depth", "d.png", "--out", "o", "--layers", "3"],
            true,
        )
        .unwrap();
        assert_eq!(a.source, DepthSource::Map("d.png".into()));
        assert_eq!((a.layers, a.feather), (3, 6));
        assert_eq!(a.out, Some(PathBuf::from("o")));
        let auto = DepthArgs::parse(&["img.jpg", "--out", "o"], true).unwrap();
        assert_eq!(auto.source, DepthSource::DownloadedModel);
        let wall = DepthArgs::parse(&["img.jpg", "--layers", "5"], false).unwrap();
        assert_eq!((wall.layers, wall.out), (5, None));
        for (bad, with_out) in [
            (&["img.jpg"][..], true),
            (
                &["img.jpg", "--model", "m", "--depth", "d", "--out", "o"],
                true,
            ),
            (&["img.jpg", "--model"], true),
            (&["img.jpg", "x", "--model", "m", "--out", "o"], true),
            (
                &[
                    "img.jpg", "--model", "m", "--out", "o", "--layers", "beaucoup",
                ],
                true,
            ),
            (&["img.jpg", "--out", "o"], false),
            (&[], false),
        ] {
            assert!(DepthArgs::parse(bad, with_out).is_err(), "{bad:?}");
        }
    }
}
