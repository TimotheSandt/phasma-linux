//! Outil de test : vérifie des captures d'écran du fond (voir `scripts/test-fond-sway.sh`).
//!
//! - `balle <capture.png>` : réussit si la balle rouge de la scène de test est visible (le fond est
//!   affiché ; sway peint d'abord son propre fond uni).
//! - `parallax <centre> <haut-gauche> <bas-droite> <retour>` : sur la scène de test
//!   (`crates/phasma-depth/tests/fixtures/scene.png`), la balle rouge du premier plan doit se
//!   décaler à l'opposé du pointeur d'environ `max_offset_px` (24 px), puis revenir au centre.
//! - `balle-info <capture.png>` : affiche « <pixels> <x> <y> » de la balle rouge (nombre de
//!   pixels rouges et leur centre), pour les tests des widgets libres (`test-widgets-sway.sh`).
//! - `couleur <capture.png> <#RRGGBB> <pixels-min> [tolérance]` : au moins `pixels-min` pixels de
//!   cette couleur (à `tolérance` près par composante, 6 par défaut). Sert aux tests des styles
//!   (`scripts/test-styles-sway.sh`).
//! - `ecart <a.png> <b.png>` : affiche le nombre de pixels qui diffèrent entre deux captures de
//!   même taille (navigation de `scripts/test-etats-sway.sh`).
//! - `pixel <capture.png> <x> <y>` : affiche la couleur d'un pixel en `#RRGGBB`.
//! - `sombre <capture.png>` : affiche « <part de pixels noirs> <pixels allumés> » (noir : toutes
//!   les composantes sous 12 ; allumé : une composante au-dessus de 60), pour la veille
//!   (`scripts/test-veille-sway.sh`).
//! - `centre <capture.png> <#fond>` : affiche « <pixels> <y moyen> » des pixels qui ne sont pas
//!   de la couleur du fond (à 6 près), pour suivre une surface qui monte
//!   (`scripts/test-animations-sway.sh`).
//! - `centre-couleur <capture.png> <#RRGGBB>` : affiche « <pixels> <y moyen> » des pixels de
//!   cette couleur (à 6 près).
//! - `zone <capture.png> <#RRGGBB> <x0> <y0> <x1> <y1>` : affiche le nombre de pixels de cette
//!   couleur (à 6 près) dans le rectangle.

use std::process::ExitCode;

use image::RgbImage;

fn open(path: &str) -> Result<RgbImage, String> {
    image::open(path)
        .map(|i| i.to_rgb8())
        .map_err(|e| format!("{path} : {e}"))
}

/// Centre des pixels rouges de la balle.
fn ball(img: &RgbImage) -> Option<(f32, f32)> {
    let (n, x, y) = ball_pixels(img);
    (n > 100.0).then_some((x, y))
}

/// Nombre de pixels rouges de la balle, et leur centre.
fn ball_pixels(img: &RgbImage) -> (f32, f32, f32) {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for (x, y, p) in img.enumerate_pixels() {
        let [r, g, b] = p.0;
        if r > 180 && g < 90 && b < 80 {
            sx += x as f32;
            sy += y as f32;
            n += 1.0;
        }
    }
    let m = f32::max(n, 1.0);
    (n, sx / m, sy / m)
}

fn parallax(paths: &[&str]) -> Result<(), String> {
    let mut pos = Vec::new();
    for p in paths {
        let b = ball(&open(p)?).ok_or_else(|| format!("{p} : balle introuvable"))?;
        println!("{p} : balle en ({:.1}, {:.1})", b.0, b.1);
        pos.push(b);
    }
    let [centre, top_left, bottom_right, back] = pos[..] else {
        return Err("4 captures attendues".into());
    };
    // Seul l'axe horizontal est mesuré finement : la balle touche le bas de l'écran, donc son
    // centre vertical visible dépend de la part coupée.
    let (dl, dr) = (top_left.0 - centre.0, bottom_right.0 - centre.0);
    println!("décalage pointeur en haut à gauche : {dl:+.1} px, en bas à droite : {dr:+.1} px");
    let ok = (15.0..=30.0).contains(&dl)
        && (-30.0..=-15.0).contains(&dr)
        && top_left.1 > centre.1
        && bottom_right.1 < centre.1
        && (back.0 - centre.0).abs() < 2.0;
    if ok {
        println!("OK : le premier plan suit le pointeur à l'opposé, puis revient au centre");
        Ok(())
    } else {
        Err(format!(
            "décalages inattendus (retour : {:+.1} px)",
            back.0 - centre.0
        ))
    }
}

/// Nombre de pixels proches de `hex` (`#RRGGBB`).
fn parse_hex(hex: &str) -> Result<[u8; 3], String> {
    let h = hex.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16)
        .ok()
        .filter(|_| h.len() == 6)
        .ok_or_else(|| format!("couleur « {hex} » : #RRGGBB"))?;
    Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn close(p: [u8; 3], want: [u8; 3], tol: u8) -> bool {
    p.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= tol)
}

fn count_color(img: &RgbImage, hex: &str, tol: u8) -> Result<usize, String> {
    let want = parse_hex(hex)?;
    Ok(img.pixels().filter(|p| close(p.0, want, tol)).count())
}

fn color(path: &str, hex: &str, min: &str, tol: Option<&str>) -> Result<(), String> {
    let min: usize = min
        .parse()
        .map_err(|_| format!("nombre de pixels « {min} »"))?;
    let tol: u8 = tol
        .map_or(Ok(6), str::parse)
        .map_err(|_| "tolérance".to_string())?;
    let n = count_color(&open(path)?, hex, tol)?;
    if n >= min {
        println!("OK {path} : {n} pixel(s) {hex}");
        Ok(())
    } else {
        Err(format!(
            "{path} : {n} pixel(s) {hex}, au moins {min} attendus"
        ))
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        // Échec silencieux : le script appelle ce mode en boucle en attendant le fond.
        ["balle", path] => {
            open(path).and_then(|img| ball(&img).map(|_| ()).ok_or_else(String::new))
        }
        ["parallax", ref rest @ ..] => parallax(rest),
        ["balle-info", path] => open(path).map(|img| {
            let (n, x, y) = ball_pixels(&img);
            println!("{n:.0} {x:.0} {y:.0}");
        }),
        ["couleur", path, hex, min] => color(path, hex, min, None),
        ["couleur", path, hex, min, tol] => color(path, hex, min, Some(tol)),
        ["ecart", a, b] => open(a).and_then(|a| {
            let b = open(b)?;
            if a.dimensions() != b.dimensions() {
                return Err("captures de tailles différentes".into());
            }
            let n = a.pixels().zip(b.pixels()).filter(|(p, q)| p != q).count();
            println!("{n}");
            Ok(())
        }),
        ["pixel", path, x, y] => open(path).and_then(|img| {
            let at = |v: &str| v.parse::<u32>().map_err(|e| format!("{v} : {e}"));
            let (x, y) = (at(x)?, at(y)?);
            let p = img
                .get_pixel_checked(x, y)
                .ok_or_else(|| format!("({x}, {y}) hors de la capture"))?;
            println!("#{:02X}{:02X}{:02X}", p[0], p[1], p[2]);
            Ok(())
        }),
        ["centre" | "centre-couleur", path, hex] => open(path).and_then(|img| {
            let want = parse_hex(hex)?;
            let matching = args[0] == "centre-couleur";
            let (mut n, mut sy) = (0u64, 0u64);
            for (_, y, p) in img.enumerate_pixels() {
                if close(p.0, want, 6) == matching {
                    n += 1;
                    sy += u64::from(y);
                }
            }
            println!("{n} {}", sy.checked_div(n).unwrap_or(0));
            Ok(())
        }),
        ["zone", path, hex, x0, y0, x1, y1] => open(path).and_then(|img| {
            let want = parse_hex(hex)?;
            let at = |v: &str| v.parse::<u32>().map_err(|e| format!("{v} : {e}"));
            let (x0, y0, x1, y1) = (at(x0)?, at(y0)?, at(x1)?, at(y1)?);
            let n = img
                .enumerate_pixels()
                .filter(|(x, y, p)| {
                    (x0..x1).contains(x) && (y0..y1).contains(y) && close(p.0, want, 6)
                })
                .count();
            println!("{n}");
            Ok(())
        }),
        ["sombre", path] => open(path).map(|img| {
            let total = (img.width() * img.height()).max(1) as f32;
            let black = img.pixels().filter(|p| p.0.iter().all(|&c| c < 12)).count();
            let lit = img.pixels().filter(|p| p.0.iter().any(|&c| c > 60)).count();
            println!("{:.3} {lit}", black as f32 / total);
        }),
        _ => Err(
            "usage : verifier_capture balle <png> | balle-info <png> | parallax <4 png> | couleur <png> <#RRGGBB> <min> [tol] | ecart <png> <png> | pixel <png> <x> <y> | sombre <png> | centre <png> <#fond> | centre-couleur <png> <#RRGGBB> | zone <png> <#RRGGBB> <x0> <y0> <x1> <y1>"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("KO {e}");
            }
            ExitCode::FAILURE
        }
    }
}
