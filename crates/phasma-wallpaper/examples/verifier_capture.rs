//! Outil de test : vérifie des captures d'écran du fond (voir `scripts/test-fond-sway.sh`).
//!
//! - `non-noire <capture.png>` : réussit si l'écran n'est plus noir (le fond est affiché).
//! - `parallax <centre> <haut-gauche> <bas-droite> <retour>` : sur la scène de test
//!   (`crates/phasma-depth/tests/fixtures/scene.png`), la balle rouge du premier plan doit se
//!   décaler à l'opposé du pointeur d'environ `max_offset_px` (24 px), puis revenir au centre.

use std::process::ExitCode;

use image::RgbImage;

fn open(path: &str) -> Result<RgbImage, String> {
    image::open(path)
        .map(|i| i.to_rgb8())
        .map_err(|e| format!("{path} : {e}"))
}

/// Centre des pixels rouges de la balle.
fn ball(img: &RgbImage) -> Option<(f32, f32)> {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for (x, y, p) in img.enumerate_pixels() {
        let [r, g, b] = p.0;
        if r > 180 && g < 90 && b < 80 {
            sx += x as f32;
            sy += y as f32;
            n += 1.0;
        }
    }
    (n > 100.0).then(|| (sx / n, sy / n))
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["non-noire", path] => open(path).and_then(|img| {
            let mean =
                img.as_raw().iter().map(|v| *v as f64).sum::<f64>() / img.as_raw().len() as f64;
            if mean > 20.0 {
                Ok(())
            } else {
                Err(String::new())
            }
        }),
        ["parallax", ref rest @ ..] => parallax(rest),
        _ => Err("usage : verifier_capture non-noire <png> | parallax <4 png>".into()),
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
