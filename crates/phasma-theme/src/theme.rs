//! Thème de COSMIC tiré du style retenu (LNX-71) : FE1 (arrondis, couleurs, liseré de la
//! fenêtre active à l'accent), FE3 (verre de COSMIC, liseré uni : l'irisé attend Q-07), FE5
//! (accent et fond des apps teintés par l'état). FE2 et FE4 complets ne concernent que les apps
//! de PHASMA (LNX-79) ; pour les autres, ils passent par les mêmes réglages que FE1.

use std::path::Path;

use cosmic_config::{Config, CosmicConfigEntry};
use cosmic_theme::palette::{Srgb, Srgba};
use cosmic_theme::{
    CornerRadii, DARK_THEME_BUILDER_ID, DARK_THEME_ID, FontConfig, LIGHT_THEME_BUILDER_ID,
    LIGHT_THEME_ID, Theme, ThemeBuilder, ThemeMode,
};
use phasma_core::style::{Look, Rgba, WindowFrame};

fn srgb(c: Rgba) -> Srgb {
    let [r, g, b, _] = c.to_f32();
    Srgb::new(r, g, b)
}

fn srgba(c: Rgba) -> Srgba {
    let [r, g, b, a] = c.to_f32();
    Srgba::new(r, g, b, a)
}

/// Mélange `a` vers `b` (0 = `a`, 1 = `b`), opaque.
fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Rgba {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
        a: 255,
    }
}

/// Les fenêtres sont claires (fond lumineux) : COSMIC passe en thème clair pour que ses textes
/// restent lisibles (D4 et D5).
pub fn windows_are_light(look: &Look) -> bool {
    look.tokens.window_bg.with_alpha(255).luminance() > 0.5
}

/// Accent donné à COSMIC : celui de l'état avec FE5, sinon celui du style ou de l'utilisateur ;
/// remplacé par l'accent des fenêtres du style s'il ne se voit pas sur leur fond (blanc de D5 sur
/// fenêtres blanches).
pub fn cosmic_accent(look: &Look) -> Rgba {
    let wanted = match (look.frame, look.state_color) {
        (WindowFrame::StateTint, Some(c)) => c,
        _ => look.accent,
    };
    let bg = look.tokens.window_bg.with_alpha(255);
    if wanted.with_alpha(255).contrast(bg) >= 3.0 {
        wanted
    } else {
        look.tokens.window_accent
    }
}

/// Arrondis de COSMIC à partir de l'arrondi du style (16 px par défaut chez COSMIC pour « m »).
pub fn corner_radii(radius: u16) -> CornerRadii {
    let r = f32::from(radius);
    let all = |v: f32| [v; 4];
    CornerRadii {
        radius_0: all(0.0),
        radius_xs: all((r / 4.0).round()),
        radius_s: all((r / 2.0).round()),
        radius_m: all(r),
        radius_l: all((r * 1.5).round()),
        radius_xl: all((r * 2.0).max(32.0)),
    }
}

/// Le constructeur de thème de COSMIC pour ce style. `base` : celui de l'utilisateur, dont on
/// garde ce que le style ne règle pas (icônes, curseur, espacements, police à chasse fixe).
pub fn builder_for(look: &Look, base: ThemeBuilder) -> ThemeBuilder {
    let t = &look.tokens;
    let light = windows_are_light(look);
    let fresh = if light {
        ThemeBuilder::light()
    } else {
        ThemeBuilder::dark()
    };
    let accent = cosmic_accent(look);
    let mut bg = t.window_bg;
    if let (WindowFrame::StateTint, Some(c)) = (look.frame, look.state_color) {
        // FE5 : fond des apps légèrement teinté par l'état.
        bg = mix(bg.with_alpha(255), c, 0.12).with_alpha(t.window_bg.a);
    }
    let glass = look.frame == WindowFrame::Glass || t.blur;
    ThemeBuilder {
        palette: fresh.palette,
        corner_radii: corner_radii(look.radius),
        neutral_tint: Some(srgb(t.background)),
        bg_color: Some(srgba(bg)),
        accent: Some(srgb(accent)),
        active_hint: match look.frame {
            WindowFrame::Glass => 1,
            WindowFrame::Frameless | WindowFrame::Module => 2,
            WindowFrame::Cosmic | WindowFrame::StateTint => 3,
        },
        window_hint: Some(srgb(accent)),
        frosted_windows: look.frame == WindowFrame::Glass,
        frosted_system_interface: glass,
        frosted_panel: glass,
        frosted_applets: glass,
        font: FontConfig::new(t.body_family),
        // Curseurs du style (LNX-73), pour les COSMIC qui lisent ce réglage.
        cursor_theme: Some(crate::cursor::THEME.into()),
        ..base
    }
}

/// Ce qui a été écrit.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    pub light: bool,
    pub accent: Rgba,
    /// Vrai si les réglages de l'utilisateur viennent d'être sauvegardés (première fois).
    pub saved: bool,
}

fn config(config_home: &Path, id: &str, version: u64) -> Result<Config, String> {
    Config::with_custom_path(id, version, config_home.to_path_buf())
        .map_err(|e| format!("{id} : {e}"))
}

/// Écrit le thème de COSMIC pour `look` dans `config_home` (`~/.config`), comme
/// `cosmic-settings` : constructeur, thème construit, mode clair ou sombre. Sauvegarde d'abord
/// les réglages de l'utilisateur dans `backup` (une seule fois).
pub fn apply(look: &Look, config_home: &Path, backup: &Path) -> Result<Applied, String> {
    let saved = crate::snapshot::save(
        &config_home.join("cosmic"),
        backup,
        &crate::snapshot::COSMIC_IDS,
    )?;
    let light = windows_are_light(look);
    let (builder_id, theme_id) = if light {
        (LIGHT_THEME_BUILDER_ID, LIGHT_THEME_ID)
    } else {
        (DARK_THEME_BUILDER_ID, DARK_THEME_ID)
    };
    let builder_config = config(config_home, builder_id, ThemeBuilder::VERSION)?;
    // Réglages illisibles ou absents : les valeurs par défaut de COSMIC servent de base.
    let base = ThemeBuilder::get_entry(&builder_config).unwrap_or_else(|(_, b)| b);
    let builder = builder_for(look, base);
    builder
        .write_entry(&builder_config)
        .map_err(|e| format!("{builder_id} : {e}"))?;
    let theme: Theme = builder.build();
    theme
        .write_entry(&config(config_home, theme_id, Theme::VERSION)?)
        .map_err(|e| format!("{theme_id} : {e}"))?;
    let mode_config = config(
        config_home,
        "com.system76.CosmicTheme.Mode",
        ThemeMode::VERSION,
    )?;
    ThemeMode {
        is_dark: !light,
        auto_switch: false,
    }
    .write_entry(&mode_config)
    .map_err(|e| format!("mode : {e}"))?;
    Ok(Applied {
        light,
        accent: cosmic_accent(look),
        saved,
    })
}

/// Remet les réglages de COSMIC d'avant PHASMA. Renvoie faux s'il n'y avait rien à remettre.
pub fn restore(config_home: &Path, backup: &Path) -> Result<bool, String> {
    crate::snapshot::restore(&config_home.join("cosmic"), backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use phasma_core::style::{LauncherStyle, StyleSettings};

    fn look(style: LauncherStyle) -> Look {
        StyleSettings {
            style,
            ..StyleSettings::default()
        }
        .look()
    }

    #[test]
    fn each_style_maps_to_cosmic_settings() {
        let d1 = builder_for(&look(LauncherStyle::Matrix), ThemeBuilder::dark());
        assert_eq!(d1.accent, Some(srgb(Rgba::rgb(0xE5302A))));
        assert_eq!(d1.corner_radii.radius_m, [24.0; 4]);
        assert_eq!(d1.active_hint, 3, "FE1 : liseré de la fenêtre active");
        assert!(!d1.frosted_windows);
        assert!(d1.palette.is_dark());

        let d3 = builder_for(&look(LauncherStyle::Spectre), ThemeBuilder::dark());
        assert!(
            d3.frosted_windows && d3.frosted_panel,
            "FE3 : verre de COSMIC"
        );
        assert_eq!(d3.active_hint, 1);

        // D4 : fenêtres claires, COSMIC en thème clair.
        let d4 = builder_for(&look(LauncherStyle::Instrument), ThemeBuilder::dark());
        assert!(!d4.palette.is_dark());
        assert_eq!(d4.corner_radii.radius_m, [10.0; 4]);
        assert_eq!(d4.font.family, "Geist");

        // D5 : accent blanc invisible sur les fenêtres blanches → cobalt des fenêtres.
        let l5 = look(LauncherStyle::Index);
        assert!(windows_are_light(&l5));
        assert_eq!(cosmic_accent(&l5), Rgba::rgb(0x1238FF));
    }

    #[test]
    fn state_tint_and_user_settings_are_kept() {
        let mut base = ThemeBuilder::dark();
        base.icon_theme = "Papirus".into();
        base.gaps = (4, 12);
        let mut l = look(LauncherStyle::Strata);
        l.frame = WindowFrame::StateTint;
        l.state_color = Some(Rgba::rgb(0x2E7D32));
        let b = builder_for(&l, base);
        assert_eq!(
            b.accent,
            Some(srgb(Rgba::rgb(0x2E7D32))),
            "FE5 : couleur de l'état"
        );
        assert_eq!(b.window_hint, b.accent);
        assert_eq!(b.icon_theme, "Papirus", "réglage de l'utilisateur gardé");
        assert_eq!(b.gaps, (4, 12));
        // Sans FE5, la couleur de l'état ne remplace pas l'accent.
        l.frame = WindowFrame::Cosmic;
        assert_eq!(cosmic_accent(&l), Rgba::rgb(0xFF7A59));
    }

    #[test]
    fn apply_writes_cosmic_settings_and_restore_undoes_it() {
        let root = std::env::temp_dir().join(format!("phasma-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (home, backup) = (root.join("config"), root.join("state/cosmic-avant"));
        // Réglage de l'utilisateur d'avant PHASMA.
        let user = home.join("cosmic/com.system76.CosmicTheme.Dark.Builder/v2");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("icon_theme"), "\"Papirus\"").unwrap();

        let a = apply(&look(LauncherStyle::Instrument), &home, &backup).unwrap();
        assert!(a.light && a.saved);
        let mode =
            std::fs::read_to_string(home.join("cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"))
                .unwrap();
        assert_eq!(mode.trim(), "false");
        let cfg = config(&home, LIGHT_THEME_BUILDER_ID, ThemeBuilder::VERSION).unwrap();
        let written = ThemeBuilder::get_entry(&cfg).unwrap_or_else(|(_, b)| b);
        let bytes = |c: Srgb| [c.red, c.green, c.blue].map(|v| (v * 255.0).round() as u8);
        assert_eq!(written.accent.map(bytes), Some([0xFF, 0x5A, 0x1F]));
        let theme_cfg = config(&home, LIGHT_THEME_ID, Theme::VERSION).unwrap();
        let theme = Theme::get_entry(&theme_cfg).unwrap_or_else(|(_, t)| t);
        assert!(!theme.is_dark);
        assert_eq!(theme.corner_radii.radius_m, [10.0; 4]);

        // Deuxième style : la sauvegarde d'avant PHASMA reste.
        let b = apply(&look(LauncherStyle::Matrix), &home, &backup).unwrap();
        assert!(!b.light && !b.saved);

        assert!(restore(&home, &backup).unwrap());
        assert_eq!(
            std::fs::read_to_string(user.join("icon_theme")).unwrap(),
            "\"Papirus\""
        );
        assert_eq!(std::fs::read_dir(&user).unwrap().count(), 1, "rien d'autre");
        assert!(!home.join("cosmic/com.system76.CosmicTheme.Mode").exists());
        assert!(
            !home
                .join("cosmic/com.system76.CosmicTheme.Light.Builder")
                .exists()
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
