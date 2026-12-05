//! Le style retenu (LNX-70) traduit pour libcosmic : couleurs, arrondis, polices et cartes.

use cosmic::iced::{Background, Border, Color, Shadow, Vector};
use cosmic::widget::container;
use phasma_core::style::{Look, Rgba, Typeface, WidgetLook};

pub fn color(c: Rgba) -> Color {
    let [r, g, b, a] = c.to_f32();
    Color::from_rgba(r, g, b, a)
}

/// `c` à l'opacité `a`, multipliée par celle du style (animations, LNX-79).
fn with_alpha(look: &Look, c: Rgba, a: f32) -> Color {
    let mut out = color(c);
    out.a = a * look.opacity;
    out
}

/// Police des titres et de l'horloge (la police du système si elle n'est pas installée).
pub fn display_font(t: Typeface, bold: bool) -> cosmic::font::Font {
    let base = if bold {
        cosmic::font::bold()
    } else {
        cosmic::font::default()
    };
    match t.display_family() {
        Some(family) => cosmic::font::Font {
            family: cosmic::iced::font::Family::Name(family),
            ..base
        },
        None => base,
    }
}

/// Fond d'une carte de widget selon WS1 à WS5. `readable` : un fond est toujours mis (tableau
/// de bord WD4, par-dessus les fenêtres : demande de Timothe).
pub fn card_style(look: &Look, readable: bool) -> container::Style {
    let t = &look.tokens;
    let radius = f32::from(look.radius);
    let (background, border) = match look.widget_look {
        WidgetLook::Card => (Some(color(t.surface)), Border::default()),
        WidgetLook::Glass => (
            Some({
                // L'alpha de `surface` porte déjà l'opacité du style.
                let mut c = color(t.surface);
                c.a = c.a.max(0.16 * look.opacity);
                c
            }),
            Border {
                color: with_alpha(look, t.ink, 0.18),
                width: 1.0,
                radius: 0.0.into(),
            },
        ),
        WidgetLook::Module => (
            Some(color(t.surface)),
            Border {
                color: color(t.line),
                width: 1.0,
                radius: 0.0.into(),
            },
        ),
        WidgetLook::Flat | WidgetLook::Embedded => (None, Border::default()),
    };
    let background = match (background, readable) {
        (Some(b), _) => Some(b),
        (None, true) => Some(with_alpha(look, t.background, 0.82)),
        (None, false) => None,
    };
    container::Style {
        background: background.map(Background::Color),
        text_color: Some(color(t.ink)),
        border: Border {
            radius: radius.into(),
            ..border
        },
        // Sans fond, une ombre sous le texte le garde lisible sur l'image.
        shadow: if background.is_none() {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.55 * look.opacity),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 6.0,
            }
        } else {
            Shadow::default()
        },
        ..Default::default()
    }
}

/// Étiquette d'une app posée sur le fond.
pub fn label_style(look: &Look) -> container::Style {
    let t = &look.tokens;
    container::Style {
        background: Some(Background::Color(with_alpha(look, t.background, 0.55))),
        text_color: Some(color(t.ink)),
        border: Border {
            radius: (f32::from(look.radius) / 2.0).into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Panneau plein (page d'un état, tiroir des apps) : le fond du style, voilé.
pub fn panel_style(look: &Look, alpha: f32) -> container::Style {
    let t = &look.tokens;
    container::Style {
        background: Some(Background::Color(with_alpha(look, t.background, alpha))),
        text_color: Some(color(t.ink)),
        border: Border {
            radius: f32::from(look.radius).into(),
            color: look.state_color.map_or(Color::TRANSPARENT, color),
            width: if look.state_color.is_some() { 2.0 } else { 0.0 },
        },
        ..Default::default()
    }
}

/// Ligne choisie au clavier dans le lanceur : l'accent, voilé.
pub fn selected_style(look: &Look) -> container::Style {
    container::Style {
        background: Some(Background::Color(with_alpha(look, look.accent, 0.28))),
        border: Border {
            radius: (f32::from(look.radius) / 2.0).into(),
            color: color(look.accent),
            width: 1.0,
        },
        ..Default::default()
    }
}
