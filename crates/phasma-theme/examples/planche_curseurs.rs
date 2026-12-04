//! Planche des curseurs CU1 à CU5 (lignes) : normal, lien, texte, attente (colonnes), à 64 px,
//! sur fond sombre puis clair. Usage : `planche_curseurs <sortie.png> [#accent]`.

use phasma_core::style::{CursorStyle, Rgba};
use phasma_theme::cursor::{self, Shape};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args
        .first()
        .ok_or("usage : planche_curseurs <sortie.png> [#accent]")?;
    let accent = match args.get(1) {
        Some(a) => Rgba::parse(a).ok_or("accent illisible")?,
        None => Rgba::parse("#FF7A59").ok_or("accent")?,
    };
    let (cell, cols, rows) = (
        80u32,
        Shape::ALL.len() as u32 * 2,
        CursorStyle::ALL.len() as u32,
    );
    let mut sheet = image::RgbaImage::new(cell * cols, cell * rows);
    for (row, &style) in CursorStyle::ALL.iter().enumerate() {
        for (half, bg) in [[48u8, 48, 48], [240, 240, 236]].into_iter().enumerate() {
            for (col, shape) in Shape::ALL.into_iter().enumerate() {
                let x0 = (half * Shape::ALL.len() + col) as u32 * cell;
                let y0 = row as u32 * cell;
                let (svg, hot) = cursor::svg(style, shape, accent, 1);
                let img = cursor::render(&svg, hot, 64, 0)?;
                for y in 0..cell {
                    for x in 0..cell {
                        let (ix, iy) = (x.wrapping_sub(8), y.wrapping_sub(8));
                        let p = if ix < 64 && iy < 64 {
                            img.argb[(iy * 64 + ix) as usize]
                        } else {
                            0
                        };
                        let a = p >> 24;
                        // Prémultiplié : couleur + fond × (1 − alpha).
                        let ch =
                            |s: u32, b: u8| (s + u32::from(b) * (255 - a) / 255).min(255) as u8;
                        sheet.put_pixel(
                            x0 + x,
                            y0 + y,
                            image::Rgba([
                                ch((p >> 16) & 255, bg[0]),
                                ch((p >> 8) & 255, bg[1]),
                                ch(p & 255, bg[2]),
                                255,
                            ]),
                        );
                    }
                }
            }
        }
    }
    sheet.save(out).map_err(|e| format!("{out} : {e}"))?;
    println!("OK {out}");
    Ok(())
}
