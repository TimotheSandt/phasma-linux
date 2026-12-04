//! Curseurs du style (LNX-73) : CU1 à CU5, dessinés comme dans le rapport de la refonte
//! (`docs/design/2026-12-03-refonte-da-bureau.html`, mêmes tracés SVG sur 32 × 32), rendus aux
//! tailles usuelles et écrits en thème XCursor `phasma-curseur` dans les icônes de
//! l'utilisateur. Le thème `default` de l'utilisateur en hérite (sauvegardé avant, remis
//! ensuite) et le thème de COSMIC le nomme (`cursor_theme`).
//!
//! Format XCursor : voir `man 3 Xcursor` (en-tête `Xcur`, table des images, puis chaque image en
//! ARGB prémultiplié, petit-boutiste).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use phasma_core::style::{CursorStyle, Rgba};

/// Nom du thème de curseurs écrit par PHASMA.
pub const THEME: &str = "phasma-curseur";
/// Tailles écrites (px) : COSMIC et les apps prennent la plus proche de `XCURSOR_SIZE`.
pub const SIZES: [u32; 4] = [24, 32, 48, 64];
/// Images de l'animation d'attente, et durée de chacune (ms).
pub const FRAMES: u32 = 12;
pub const FRAME_MS: u32 = 70;

/// Forme du curseur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Normal,
    Link,
    Text,
    Wait,
}

impl Shape {
    pub const ALL: [Shape; 4] = [Shape::Normal, Shape::Link, Shape::Text, Shape::Wait];

    /// Fichier écrit, puis les autres noms (liens) que cherchent les apps.
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Shape::Normal => &["default", "left_ptr", "arrow", "top_left_arrow"],
            Shape::Link => &["pointer", "hand2", "hand1", "hand", "pointing_hand"],
            Shape::Text => &["text", "xterm", "ibeam"],
            Shape::Wait => &["wait", "watch", "progress", "left_ptr_watch", "half-busy"],
        }
    }
}

const AR: &str = "M6 3 L6 25 L11.5 20 L15 28 L18.5 26.5 L15 18.5 L22 18.5 Z";
const HAND: &str = "M12 15V5.5a2 2 0 0 1 4 0V13l5 .8a2.5 2.5 0 0 1 2 2.8L22 24a3 3 0 0 1-3 2.5h-6a3 3 0 0 1-2.4-1.2L6.8 20a2 2 0 0 1 2.9-2.7z";
const IB: &str =
    "M11 5c2 0 4 1 5 2.5C17 6 19 5 21 5M11 27c2 0 4-1 5-2.5 1 1.5 3 2.5 5 2.5M16 7.5v17";
const CROSS: &str = "M16 3v9M16 20v9M3 16h9M20 16h9";
const THIN_AR: &str = "M6 3 L6 22 L10.5 18 L13.5 25 L16 24 L13 17 L19 17Z";

fn solid(p: &str) -> String {
    format!(
        r##"<path d="{p}" fill="#111" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/>"##
    )
}

fn beam(w: f32) -> String {
    format!(
        r##"<path d="{IB}" fill="none" stroke="#fff" stroke-width="{}" stroke-linecap="round"/><path d="{IB}" fill="none" stroke="#111" stroke-width="{w}" stroke-linecap="round"/>"##,
        w + 2.4
    )
}

fn dotted(p: &str, outer: f32, inner: f32) -> String {
    format!(
        r##"<path d="{p}" fill="none" stroke="#111" stroke-width="{outer}" stroke-dasharray="0 3.4" stroke-linecap="round"/><path d="{p}" fill="none" stroke="#fff" stroke-width="{inner}" stroke-dasharray="0 3.4" stroke-linecap="round"/>"##
    )
}

fn ridge(p: &str, ac: &str) -> String {
    format!(
        r##"<defs><clipPath id="haut"><path d="M0 0H32V16.5L21 12.5 13.5 18.5 0 14.5Z"/></clipPath><clipPath id="forme"><path d="{p}"/></clipPath></defs><path d="{p}" fill="{ac}"/><path d="{p}" fill="#111" clip-path="url(#haut)"/><path d="M0 14.5 L13.5 18.5 L21 12.5 L32 16.5" fill="none" stroke="#fff" stroke-width="1.3" clip-path="url(#forme)"/><path d="{p}" fill="none" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/>"##
    )
}

/// Le contenu tourné de `angle` degrés autour de (`cx`, `cy`) : l'animation d'attente.
fn spin(angle: f32, cx: f32, cy: f32, inner: &str) -> String {
    format!(r#"<g transform="rotate({angle} {cx} {cy})">{inner}</g>"#)
}

fn spinner(ac: &str, angle: f32) -> String {
    let (cx, cy) = (23.0, 24.0);
    spin(
        angle,
        cx,
        cy,
        &format!(
            r##"<circle cx="{cx}" cy="{cy}" r="5" fill="none" stroke="#111" stroke-width="3.4"/><circle cx="{cx}" cy="{cy}" r="5" fill="none" stroke="#fff" stroke-width="1.6"/><path d="M{cx} {}a5 5 0 0 1 5 5" fill="none" stroke="{ac}" stroke-width="2.4" stroke-linecap="round"/>"##,
            cy - 5.0
        ),
    )
}

/// Tracé SVG (32 × 32) d'une forme, à l'image `frame` de l'attente, et son point actif.
pub fn svg(style: CursorStyle, shape: Shape, accent: Rgba, frame: u32) -> (String, (f32, f32)) {
    let ac = format!("#{:02X}{:02X}{:02X}", accent.r, accent.g, accent.b);
    let angle = 360.0 * frame as f32 / FRAMES as f32;
    let tip = (6.0, 3.0);
    let finger = (14.0, 3.5);
    let center = (16.0, 16.0);
    let (body, hot) = match (style, shape) {
        (CursorStyle::Arrow, Shape::Normal) => (solid(AR), tip),
        (CursorStyle::Arrow, Shape::Link) => (solid(HAND), finger),
        (CursorStyle::Arrow, Shape::Text) => (beam(1.4), center),
        (CursorStyle::Arrow, Shape::Wait) => (solid(AR) + &spinner(&ac, angle), tip),
        (CursorStyle::Dots, Shape::Normal) => (dotted(AR, 4.6, 2.6), tip),
        (CursorStyle::Dots, Shape::Link) => (dotted(HAND, 4.6, 2.6), finger),
        (CursorStyle::Dots, Shape::Text) => (dotted(IB, 4.4, 2.4), center),
        (CursorStyle::Dots, Shape::Wait) => {
            let mut dots = String::new();
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                let (fill, r) = if i == 0 { (ac.as_str(), 2.6) } else { ("#fff", 1.8) };
                let _ = write!(
                    dots,
                    r##"<circle cx="{:.1}" cy="{:.1}" r="{r}" fill="{fill}" stroke="#111" stroke-width="1"/>"##,
                    16.0 + 9.0 * a.cos(),
                    16.0 + 9.0 * a.sin()
                );
            }
            (spin(angle, 16.0, 16.0, &dots), center)
        }
        (CursorStyle::Ring, Shape::Normal) => (
            r##"<circle cx="16" cy="16" r="10" fill="none" stroke="#111" stroke-opacity=".5" stroke-width="3"/><circle cx="16" cy="16" r="10" fill="none" stroke="#fff" stroke-width="1.4"/><circle cx="16" cy="16" r="3.6" fill="#fff" stroke="#111" stroke-width="1.4"/>"##.into(),
            center,
        ),
        (CursorStyle::Ring, Shape::Link) => (
            format!(
                r##"<circle cx="16" cy="16" r="13" fill="{ac}" fill-opacity=".28" stroke="{ac}" stroke-width="1.8"/><circle cx="16" cy="16" r="3" fill="#fff" stroke="#111"/>"##
            ),
            center,
        ),
        (CursorStyle::Ring, Shape::Text) => (beam(1.2), center),
        (CursorStyle::Ring, Shape::Wait) => (
            format!(
                r##"<circle cx="16" cy="16" r="10" fill="none" stroke="#fff" stroke-opacity=".35" stroke-width="2.4"/>{}<circle cx="16" cy="16" r="3" fill="#fff" stroke="#111"/>"##,
                spin(
                    angle,
                    16.0,
                    16.0,
                    &format!(
                        r#"<path d="M16 6a10 10 0 0 1 10 10" fill="none" stroke="{ac}" stroke-width="2.6" stroke-linecap="round"/>"#
                    )
                )
            ),
            center,
        ),
        (CursorStyle::Ridge, Shape::Normal) => (ridge(AR, &ac), tip),
        (CursorStyle::Ridge, Shape::Link) => (ridge(HAND, &ac), finger),
        (CursorStyle::Ridge, Shape::Text) => (
            beam(1.4)
                + &format!(r#"<path d="M16 17v7.5" stroke="{ac}" stroke-width="1.6"/>"#),
            center,
        ),
        (CursorStyle::Ridge, Shape::Wait) => (ridge(AR, &ac) + &spinner(&ac, angle), tip),
        (CursorStyle::Reticle, Shape::Normal) => (
            solid(THIN_AR) + r##"<path d="M6 0.5v1.5M0.5 3h2" stroke="#fff" stroke-width="1.2"/>"##,
            tip,
        ),
        (CursorStyle::Reticle, Shape::Link) => (
            format!(
                r##"<path d="{CROSS}" stroke="#111" stroke-width="4" stroke-linecap="round"/><path d="{CROSS}" stroke="#fff" stroke-width="1.6" stroke-linecap="round"/><circle cx="16" cy="16" r="2.2" fill="{ac}" stroke="#111"/>"##
            ),
            center,
        ),
        (CursorStyle::Reticle, Shape::Text) => (
            beam(1.2) + r##"<path d="M13 16h6" stroke="#111" stroke-width="1.2"/>"##,
            center,
        ),
        (CursorStyle::Reticle, Shape::Wait) => (
            format!(
                r##"<path d="{CROSS}" stroke="#111" stroke-width="3.4" stroke-linecap="round"/><path d="{CROSS}" stroke="#fff" stroke-width="1.4" stroke-linecap="round"/>{}"##,
                spin(
                    angle,
                    16.0,
                    16.0,
                    &format!(
                        r#"<path d="M16 7a9 9 0 0 1 9 9M16 25a9 9 0 0 1-9-9" fill="none" stroke="{ac}" stroke-width="2.2" stroke-linecap="round"/>"#
                    )
                )
            ),
            center,
        ),
    };
    (
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32">{body}</svg>"#
        ),
        hot,
    )
}

/// Une image de curseur : ARGB prémultiplié, ligne par ligne.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub size: u32,
    pub hot: (u32, u32),
    pub delay_ms: u32,
    pub argb: Vec<u32>,
}

/// Rend le tracé à `size` px de côté.
pub fn render(svg: &str, hot: (f32, f32), size: u32, delay_ms: u32) -> Result<Image, String> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default())
        .map_err(|e| format!("tracé du curseur illisible : {e}"))?;
    let mut pix = resvg::tiny_skia::Pixmap::new(size, size).ok_or("taille de curseur nulle")?;
    let scale = size as f32 / 32.0;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    // tiny-skia : RGBA prémultiplié ; XCursor : ARGB prémultiplié dans un entier.
    let argb = pix
        .pixels()
        .iter()
        .map(|p| {
            u32::from(p.alpha()) << 24
                | u32::from(p.red()) << 16
                | u32::from(p.green()) << 8
                | u32::from(p.blue())
        })
        .collect();
    let at = |v: f32| ((v * scale).round() as u32).min(size - 1);
    Ok(Image {
        size,
        hot: (at(hot.0), at(hot.1)),
        delay_ms,
        argb,
    })
}

/// Fichier XCursor contenant `images` (toutes tailles et images d'animation).
pub fn encode(images: &[Image]) -> Vec<u8> {
    const IMAGE: u32 = 0xfffd_0002;
    let mut out = Vec::new();
    let put = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    let n = images.len() as u32;
    out.extend_from_slice(b"Xcur");
    put(&mut out, 16);
    put(&mut out, 0x1_0000);
    put(&mut out, n);
    let mut pos = 16 + 12 * n;
    for img in images {
        put(&mut out, IMAGE);
        put(&mut out, img.size);
        put(&mut out, pos);
        pos += 36 + 4 * img.argb.len() as u32;
    }
    for img in images {
        for v in [
            36,
            IMAGE,
            img.size,
            1,
            img.size,
            img.size,
            img.hot.0,
            img.hot.1,
            img.delay_ms,
        ] {
            put(&mut out, v);
        }
        for p in &img.argb {
            put(&mut out, *p);
        }
    }
    out
}

/// Toutes les images d'une forme : chaque taille, et pour l'attente chaque image animée.
pub fn images(style: CursorStyle, shape: Shape, accent: Rgba) -> Result<Vec<Image>, String> {
    let frames = if shape == Shape::Wait { FRAMES } else { 1 };
    let mut out = Vec::new();
    for size in SIZES {
        for f in 0..frames {
            let (svg, hot) = svg(style, shape, accent, f);
            let delay = if frames > 1 { FRAME_MS } else { 0 };
            out.push(render(&svg, hot, size, delay)?);
        }
    }
    Ok(out)
}

/// Dossier des icônes de l'utilisateur (`$XDG_DATA_HOME/icons`, sinon `~/.local/share/icons`).
pub fn icons_dir_for(xdg_data_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    match (
        xdg_data_home.filter(|v| !v.is_empty()),
        home.filter(|v| !v.is_empty()),
    ) {
        (Some(x), _) => Some(Path::new(x).join("icons")),
        (None, Some(h)) => Some(Path::new(h).join(".local/share/icons")),
        (None, None) => None,
    }
}

pub fn icons_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var(k).ok();
    icons_dir_for(var("XDG_DATA_HOME").as_deref(), var("HOME").as_deref())
}

fn at(p: &Path, e: &dyn std::fmt::Display) -> String {
    format!("{} : {e}", p.display())
}

/// Écrit le thème `phasma-curseur` (dans un dossier temporaire, puis renommé) ; les formes que
/// PHASMA ne dessine pas viennent d'Adwaita.
pub fn write_theme(icons: &Path, style: CursorStyle, accent: Rgba) -> Result<PathBuf, String> {
    // Dossier temporaire propre à cet écrivain : l'accueil et `phasma-shell style set` peuvent
    // écrire en même temps.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = icons.join(THEME);
    // Même style, même accent : le thème en place est déjà le bon.
    let index = index_theme(style, accent);
    if dir.join("cursors").is_dir()
        && std::fs::read_to_string(dir.join("index.theme")).is_ok_and(|t| t == index)
    {
        return Ok(dir);
    }
    let tmp = icons.join(format!(".{THEME}.{}.{n}.tmp", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let result = fill_theme(&tmp, style, accent).and_then(|()| swap_in(&tmp, &dir));
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    result.map(|()| dir)
}

/// Remplace `dir` par `tmp`. Un autre écrivain peut poser le sien entre l'effacement et le
/// renommage : on réessaie (le dernier arrivé gagne).
fn swap_in(tmp: &Path, dir: &Path) -> Result<(), String> {
    // L'ancien thème part sous un nom à lui, puis le nouveau prend sa place : un curseur chargé
    // à ce moment ne manque le thème que le temps d'un renommage. Un autre écrivain peut
    // remettre un thème entre les deux : on recommence.
    let old = tmp.with_extension("old");
    let mut last = None;
    for _ in 0..8 {
        match std::fs::rename(dir, &old) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                last = Some(e);
                continue;
            }
        }
        let placed = std::fs::rename(tmp, dir);
        let _ = std::fs::remove_dir_all(&old);
        match placed {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
    }
    Err(last.map_or_else(|| "échec".into(), |e| at(dir, &e)))
}

/// Écrit le thème complet dans `tmp`.
/// `index.theme` du thème : nomme la forme et l'accent, ce qui permet de savoir si le thème en
/// place est déjà le bon.
fn index_theme(style: CursorStyle, accent: Rgba) -> String {
    format!(
        "[Icon Theme]\nName=PHASMA {} {}\nComment=Curseurs du style PHASMA, accent {accent} (écrits par PHASMA)\nInherits=Adwaita\n",
        style.code(),
        style.label()
    )
}

fn fill_theme(tmp: &Path, style: CursorStyle, accent: Rgba) -> Result<(), String> {
    let cursors = tmp.join("cursors");
    std::fs::create_dir_all(&cursors).map_err(|e| at(&cursors, &e))?;
    std::fs::write(tmp.join("index.theme"), index_theme(style, accent)).map_err(|e| at(tmp, &e))?;
    for shape in Shape::ALL {
        let names = shape.names();
        let file = cursors.join(names[0]);
        std::fs::write(&file, encode(&images(style, shape, accent)?)).map_err(|e| at(&file, &e))?;
        for alias in &names[1..] {
            let link = cursors.join(alias);
            std::os::unix::fs::symlink(names[0], &link).map_err(|e| at(&link, &e))?;
        }
    }
    Ok(())
}

const DEFAULT_THEME: &str = "default/index.theme";
const ABSENT: &str = "absent";

/// Fait hériter le thème `default` de l'utilisateur de `phasma-curseur`. Avant la première
/// fois, son `index.theme` est gardé dans `backup` (ou noté absent).
pub fn point_default(icons: &Path, backup: &Path) -> Result<(), String> {
    let file = icons.join(DEFAULT_THEME);
    if !backup_complete(backup) {
        save_default(&file, backup)?;
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| at(parent, &e))?;
    }
    std::fs::write(
        &file,
        format!("[Icon Theme]\n# Écrit par PHASMA (phasma-shell style set cosmic off pour remettre)\nInherits={THEME},Adwaita\n"),
    )
    .map_err(|e| at(&file, &e))
}

/// Sauvegarde faite jusqu'au bout : elle contient l'ancien `index.theme`, ou la note « absent ».
fn backup_complete(backup: &Path) -> bool {
    backup.join("index.theme").is_file() || backup.join(ABSENT).is_file()
}

/// Sauvegarde du thème `default` écrite à côté puis renommée d'un coup : `backup` n'existe
/// jamais à moitié. Un reste d'une sauvegarde interrompue est remplacé.
fn save_default(file: &Path, backup: &Path) -> Result<(), String> {
    let tmp = backup.with_extension(format!("{}.tmp", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let result = (|| {
        std::fs::create_dir_all(&tmp).map_err(|e| at(&tmp, &e))?;
        if file.is_file() {
            std::fs::copy(file, tmp.join("index.theme")).map_err(|e| at(file, &e))?;
        } else {
            std::fs::write(tmp.join(ABSENT), "").map_err(|e| at(&tmp, &e))?;
        }
        if backup.exists() {
            std::fs::remove_dir_all(backup).map_err(|e| at(backup, &e))?;
        }
        std::fs::rename(&tmp, backup).map_err(|e| at(backup, &e))
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    result
}

/// Remet le thème `default` d'avant PHASMA et retire `phasma-curseur`. Renvoie vrai si quelque
/// chose a été remis.
pub fn restore(icons: &Path, backup: &Path) -> Result<bool, String> {
    let dir = icons.join(THEME);
    if !backup_complete(backup) {
        // Rien de sauvegardé : `default` n'a pas été touché. Reste à retirer le thème PHASMA
        // (écrit juste avant un échec) et une sauvegarde interrompue.
        let theme = dir.exists();
        if theme {
            std::fs::remove_dir_all(&dir).map_err(|e| at(&dir, &e))?;
        }
        if backup.exists() {
            std::fs::remove_dir_all(backup).map_err(|e| at(backup, &e))?;
        }
        return Ok(theme);
    }
    let file = icons.join(DEFAULT_THEME);
    if backup.join(ABSENT).exists() {
        if file.exists() {
            std::fs::remove_file(&file).map_err(|e| at(&file, &e))?;
        }
        if let Some(parent) = file.parent() {
            // Dossier créé par PHASMA : retiré s'il est vide.
            let _ = std::fs::remove_dir(parent);
        }
    } else {
        std::fs::copy(backup.join("index.theme"), &file).map_err(|e| at(&file, &e))?;
    }
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| at(&dir, &e))?;
    }
    std::fs::remove_dir_all(backup).map_err(|e| at(backup, &e))?;
    Ok(true)
}

/// Thème de curseurs imposé par la session (`XCURSOR_THEME`), qui passe avant `default`.
pub fn session_override(xcursor_theme: Option<&str>) -> Option<String> {
    xcursor_theme
        .filter(|t| !t.is_empty() && *t != THEME && *t != "default")
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCENT: Rgba = Rgba {
        r: 0xFF,
        g: 0x7A,
        b: 0x59,
        a: 0xFF,
    };

    fn alpha(img: &Image, x: u32, y: u32) -> u32 {
        img.argb[(y * img.size + x) as usize] >> 24
    }

    #[test]
    fn every_cursor_renders_and_is_read_back_by_xcursor() {
        for &style in CursorStyle::ALL {
            for shape in Shape::ALL {
                let imgs = images(style, shape, ACCENT).unwrap();
                let frames = if shape == Shape::Wait { FRAMES } else { 1 };
                assert_eq!(imgs.len() as u32, SIZES.len() as u32 * frames);
                for img in &imgs {
                    let drawn = img.argb.iter().filter(|p| *p >> 24 > 0).count();
                    assert!(
                        drawn > (img.size * img.size / 40) as usize,
                        "{style:?} {shape:?} {} px : presque vide ({drawn})",
                        img.size
                    );
                }
                // Lu par le même lecteur que les compositeurs (crate xcursor).
                let parsed = xcursor::parser::parse_xcursor(&encode(&imgs)).unwrap();
                assert_eq!(parsed.len(), imgs.len());
                for (p, i) in parsed.iter().zip(&imgs) {
                    assert_eq!((p.width, p.height, p.size), (i.size, i.size, i.size));
                    assert_eq!((p.xhot, p.yhot, p.delay), (i.hot.0, i.hot.1, i.delay_ms));
                }
            }
        }
    }

    #[test]
    fn hotspot_is_on_the_tip() {
        let img = &images(CursorStyle::Arrow, Shape::Normal, ACCENT).unwrap()[1];
        assert_eq!((img.size, img.hot), (32, (6, 3)));
        // La pointe est dessinée, le coin opposé est vide.
        assert!(alpha(img, 6, 4) > 0);
        assert_eq!(alpha(img, 30, 2), 0);
    }

    #[test]
    fn ridge_and_wait_use_the_accent() {
        let has_accent = |imgs: &[Image]| {
            imgs.iter().any(|i| {
                i.argb.iter().any(|p| {
                    let (a, r, g, b) = (p >> 24, (p >> 16) & 255, (p >> 8) & 255, p & 255);
                    a == 255 && r == 0xFF && g == 0x7A && b == 0x59
                })
            })
        };
        assert!(has_accent(
            &images(CursorStyle::Ridge, Shape::Normal, ACCENT).unwrap()
        ));
        assert!(has_accent(
            &images(CursorStyle::Ring, Shape::Wait, ACCENT).unwrap()
        ));
        assert!(!has_accent(
            &images(CursorStyle::Arrow, Shape::Normal, ACCENT).unwrap()
        ));
        // L'attente tourne : deux images de suite diffèrent.
        let w = images(CursorStyle::Dots, Shape::Wait, ACCENT).unwrap();
        assert_ne!(w[0].argb, w[1].argb);
        assert_eq!(w[0].delay_ms, FRAME_MS);
    }

    #[test]
    fn theme_written_then_default_restored_exactly() {
        let root = std::env::temp_dir().join(format!("phasma-curseur-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (icons, backup) = (root.join("icons"), root.join("state/curseur-avant"));
        std::fs::create_dir_all(icons.join("default")).unwrap();
        let before = "[Icon Theme]\nInherits=JuxCursor,Adwaita\n";
        std::fs::write(icons.join(DEFAULT_THEME), before).unwrap();

        let dir = write_theme(&icons, CursorStyle::Ridge, ACCENT).unwrap();
        point_default(&icons, &backup).unwrap();
        // Un deuxième style ne remplace pas la sauvegarde d'avant PHASMA.
        write_theme(&icons, CursorStyle::Ring, ACCENT).unwrap();
        point_default(&icons, &backup).unwrap();
        for name in Shape::ALL.iter().flat_map(|s| s.names()) {
            let bytes = std::fs::read(dir.join("cursors").join(name)).unwrap();
            assert!(xcursor::parser::parse_xcursor(&bytes).is_some(), "{name}");
        }
        assert!(
            std::fs::read_to_string(icons.join(DEFAULT_THEME))
                .unwrap()
                .contains("Inherits=phasma-curseur")
        );

        assert!(restore(&icons, &backup).unwrap());
        assert_eq!(
            std::fs::read_to_string(icons.join(DEFAULT_THEME)).unwrap(),
            before
        );
        assert!(!dir.exists());
        assert!(!restore(&icons, &backup).unwrap());

        // Sans thème `default` avant : retiré en partant.
        std::fs::remove_dir_all(icons.join("default")).unwrap();
        point_default(&icons, &backup).unwrap();
        assert!(restore(&icons, &backup).unwrap());
        assert!(!icons.join("default").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn concurrent_writers_do_not_break_each_other() {
        // L'accueil et `phasma-shell style set` peuvent écrire le thème en même temps.
        let icons =
            std::env::temp_dir().join(format!("phasma-curseurs-conc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&icons);
        let writers: Vec<_> = [CursorStyle::Dots, CursorStyle::Ridge]
            .into_iter()
            .map(|style| {
                let icons = icons.clone();
                std::thread::spawn(move || {
                    (0..4)
                        .map(|_| write_theme(&icons, style, ACCENT).map(|_| ()))
                        .collect::<Result<Vec<_>, _>>()
                })
            })
            .collect();
        for w in writers {
            w.join().unwrap().unwrap();
        }
        assert!(icons.join(THEME).join("cursors/default").is_file());
        let left: Vec<_> = std::fs::read_dir(&icons)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, vec![std::ffi::OsString::from(THEME)], "pas de reste");
        std::fs::remove_dir_all(&icons).unwrap();
    }

    #[test]
    fn same_theme_is_not_rewritten() {
        // L'accueil réécrit le thème à chaque nouveau `Look` : rien à refaire si le style et
        // l'accent n'ont pas changé.
        use std::os::unix::fs::MetadataExt;
        let icons =
            std::env::temp_dir().join(format!("phasma-curseurs-meme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&icons);
        let dir = write_theme(&icons, CursorStyle::Ridge, ACCENT).unwrap();
        let ino = std::fs::metadata(&dir).unwrap().ino();
        write_theme(&icons, CursorStyle::Ridge, ACCENT).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().ino(), ino, "pas réécrit");
        write_theme(&icons, CursorStyle::Ridge, Rgba::rgb(0x00C853)).unwrap();
        assert_ne!(
            std::fs::metadata(&dir).unwrap().ino(),
            ino,
            "autre accent : réécrit"
        );
        std::fs::remove_dir_all(&icons).unwrap();
    }

    #[test]
    fn restore_removes_the_theme_even_without_backup() {
        // Thème écrit, mais `default` jamais pointé dessus (échec entre les deux) : `cosmic off`
        // retire quand même le thème PHASMA.
        let root = std::env::temp_dir().join(format!("phasma-curseur-seul-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (icons, backup) = (root.join("icons"), root.join("state/curseur-avant"));
        let dir = write_theme(&icons, CursorStyle::Ridge, ACCENT).unwrap();
        assert!(restore(&icons, &backup).unwrap());
        assert!(!dir.exists());
        assert!(!restore(&icons, &backup).unwrap(), "plus rien à remettre");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn interrupted_backup_is_done_again() {
        // Une sauvegarde interrompue (dossier créé, copie ratée) ne doit pas passer pour faite.
        let root =
            std::env::temp_dir().join(format!("phasma-curseur-coupe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (icons, backup) = (root.join("icons"), root.join("state/curseur-avant"));
        std::fs::create_dir_all(icons.join("default")).unwrap();
        let before = "[Icon Theme]\nInherits=JuxCursor,Adwaita\n";
        std::fs::write(icons.join(DEFAULT_THEME), before).unwrap();
        std::fs::create_dir_all(&backup).unwrap();
        point_default(&icons, &backup).unwrap();
        assert!(restore(&icons, &backup).unwrap());
        assert_eq!(
            std::fs::read_to_string(icons.join(DEFAULT_THEME)).unwrap(),
            before
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn session_theme_wins() {
        assert_eq!(
            session_override(Some("JuxCursor")),
            Some("JuxCursor".into())
        );
        assert_eq!(session_override(Some(THEME)), None);
        assert_eq!(session_override(Some("")), None);
        assert_eq!(session_override(None), None);
    }
}
