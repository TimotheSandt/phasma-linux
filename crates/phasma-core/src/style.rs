//! Styles du bureau (LNX-70, refonte de la DA, Q-06) : les cinq styles D1 à D5 d'Android et ce
//! que chacun apporte au bureau (couleurs, arrondi, polices, barre, fenêtres, curseur, lanceur,
//! widgets, animations), les choix de l'utilisateur (`~/.config/phasma/style.toml`) et le style
//! qu'un Screen State peut imposer.
//!
//! Les noms des styles et des polices sont ceux de l'app Android (`LauncherStyle`,
//! `PhasmaTypeface`), pour qu'un Screen State garde le même `launcherStyle` des deux côtés.
//! Règle commune (Android T-110) : un état qui impose un autre style apporte tout son aspect
//! (accent, arrondi, police, et sur le bureau : barre, cadre des fenêtres, curseur, animations) ;
//! les choix d'organisation de l'utilisateur (place de la barre, lanceur, widgets, signaux des
//! états) restent les siens.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Couleur sRGB avec transparence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(hex: u32) -> Self {
        Self {
            r: (hex >> 16) as u8,
            g: (hex >> 8) as u8,
            b: hex as u8,
            a: 255,
        }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// ARGB sur 32 bits, comme `accentColor` d'Android.
    pub const fn from_argb(argb: u32) -> Self {
        Self::rgb(argb).with_alpha((argb >> 24) as u8)
    }

    pub const fn argb(self) -> u32 {
        (self.a as u32) << 24 | (self.r as u32) << 16 | (self.g as u32) << 8 | self.b as u32
    }

    /// Composantes entre 0 et 1.
    pub fn to_f32(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a].map(|c| f32::from(c) / 255.0)
    }

    /// `#RRGGBB` ou `#AARRGGBB` (forme d'Android).
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim().strip_prefix('#')?;
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let v = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            6 => Some(Self::rgb(v)),
            8 => Some(Self::from_argb(v)),
            _ => None,
        }
    }

    /// Luminance relative (WCAG).
    pub fn luminance(self) -> f64 {
        let lin = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    /// Contraste WCAG entre deux couleurs opaques (1 à 21).
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            write!(f, "#{:08X}", self.argb())
        }
    }
}

impl Serialize for Rgba {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Self::parse(&text).ok_or_else(|| {
            serde::de::Error::custom(format!("couleur « {text} » : #RRGGBB ou #AARRGGBB"))
        })
    }
}

/// Les styles, mêmes noms qu'Android. D1 à D5 sont ceux de la refonte ; `GLASSY` et `OPAQUE`,
/// plus anciens, restent lisibles pour qu'un état venu d'Android ne perde pas son style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LauncherStyle {
    /// D1 « Matrice » : noir, police à points, accent rouge.
    Matrix,
    /// D2 « Strates » : vert-gris translucide, police arrondie, accent corail (conseillé).
    Strata,
    /// D3 « Spectre » : verre dépoli, serif fine, accent glacier.
    Spectre,
    /// D4 « Instrument » : clair, police technique, orange signal.
    Instrument,
    /// D5 « Index » : aplats cobalt, accent blanc, une seule police compacte.
    Index,
    /// Verre dépoli (avant la refonte).
    Glassy,
    /// Surfaces sombres opaques (avant la refonte).
    Opaque,
}

impl LauncherStyle {
    /// Les cinq styles de la refonte, dans l'ordre D1 à D5.
    pub const REDESIGN: [Self; 5] = [
        Self::Matrix,
        Self::Strata,
        Self::Spectre,
        Self::Instrument,
        Self::Index,
    ];
    pub const ALL: [Self; 7] = [
        Self::Matrix,
        Self::Strata,
        Self::Spectre,
        Self::Instrument,
        Self::Index,
        Self::Glassy,
        Self::Opaque,
    ];
    /// Style par défaut du bureau : D2, le conseil de Q-06.
    pub const DEFAULT: Self = Self::Strata;

    /// Nom stocké (celui d'Android).
    pub fn name(self) -> &'static str {
        match self {
            Self::Matrix => "MATRIX",
            Self::Strata => "STRATA",
            Self::Spectre => "SPECTRE",
            Self::Instrument => "INSTRUMENT",
            Self::Index => "INDEX",
            Self::Glassy => "GLASSY",
            Self::Opaque => "OPAQUE",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Matrix => "Matrice",
            Self::Strata => "Strates",
            Self::Spectre => "Spectre",
            Self::Instrument => "Instrument",
            Self::Index => "Index",
            Self::Glassy => "Verre dépoli",
            Self::Opaque => "Opaque",
        }
    }

    /// Code de la refonte (`D1` à `D5`), s'il y en a un.
    pub fn code(self) -> Option<&'static str> {
        match self {
            Self::Matrix => Some("D1"),
            Self::Strata => Some("D2"),
            Self::Spectre => Some("D3"),
            Self::Instrument => Some("D4"),
            Self::Index => Some("D5"),
            Self::Glassy | Self::Opaque => None,
        }
    }

    /// Nom stocké exact (forme d'Android) ; un nom inconnu donne `None`.
    pub fn from_stored(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Ce que tape l'utilisateur : `D2`, `strata`, `Strates`… (casse ignorée).
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        Self::ALL.into_iter().find(|s| {
            s.name().eq_ignore_ascii_case(t)
                || s.label().to_lowercase() == t.to_lowercase()
                || s.code().is_some_and(|c| c.eq_ignore_ascii_case(t))
        })
    }

    /// Tout ce que le style apporte au bureau.
    pub fn tokens(self) -> StyleTokens {
        tokens(self)
    }
}

/// Polices des horloges, grands chiffres et titres (TY1 à TY5 d'Android), avec leur police de
/// légende. Toutes sous licence SIL OFL 1.1, livrées dans l'image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Typeface {
    /// TY1 : Doto (points), légendes Space Mono en capitales.
    Dots,
    /// TY2 : Unbounded, légendes Inter Tight.
    Rounded,
    /// TY3 : Instrument Serif, légendes Inter Tight.
    Serif,
    /// TY4 : Geist, légendes Geist Mono en capitales.
    Technical,
    /// TY5 : Inter Tight seule, en graisses fortes.
    Tight,
    /// Police du système.
    System,
}

impl Typeface {
    pub const ALL: [Self; 6] = [
        Self::Dots,
        Self::Rounded,
        Self::Serif,
        Self::Technical,
        Self::Tight,
        Self::System,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dots => "DOTS",
            Self::Rounded => "ROUNDED",
            Self::Serif => "SERIF",
            Self::Technical => "TECHNICAL",
            Self::Tight => "TIGHT",
            Self::System => "SYSTEM",
        }
    }

    /// Famille des titres et de l'horloge (`None` : police du système).
    pub fn display_family(self) -> Option<&'static str> {
        match self {
            Self::Dots => Some("Doto"),
            Self::Rounded => Some("Unbounded"),
            Self::Serif => Some("Instrument Serif"),
            Self::Technical => Some("Geist"),
            Self::Tight => Some("Inter Tight"),
            Self::System => None,
        }
    }

    /// Famille des légendes.
    pub fn caption_family(self) -> Option<&'static str> {
        match self {
            Self::Dots => Some("Space Mono"),
            Self::Rounded | Self::Serif | Self::Tight => Some("Inter Tight"),
            Self::Technical => Some("Geist Mono"),
            Self::System => None,
        }
    }

    /// Légendes en capitales.
    pub fn caps_captions(self) -> bool {
        matches!(self, Self::Dots | Self::Technical)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        Self::ALL.into_iter().find(|s| {
            s.name().eq_ignore_ascii_case(t)
                || s.display_family()
                    .is_some_and(|f| f.eq_ignore_ascii_case(t))
        })
    }
}

macro_rules! coded_enum {
    ($(#[$doc:meta])* $name:ident { $($(#[$vdoc:meta])* $variant:ident = $code:literal, $label:literal;)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($(#[$vdoc])* $variant,)+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// Code du rapport de la refonte (`BA1`, `FE2`…), aussi la forme stockée.
            pub fn code(self) -> &'static str {
                match self { $(Self::$variant => $code,)+ }
            }

            pub fn label(self) -> &'static str {
                match self { $(Self::$variant => $label,)+ }
            }

            /// Code (casse ignorée).
            pub fn parse(text: &str) -> Option<Self> {
                let t = text.trim();
                Self::ALL.iter().copied().find(|v| v.code().eq_ignore_ascii_case(t))
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.code())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                Self::parse(&text).ok_or_else(|| {
                    let codes: Vec<&str> = Self::ALL.iter().map(|v| v.code()).collect();
                    serde::de::Error::custom(format!("« {text} » : {}", codes.join(", ")))
                })
            }
        }
    };
}

coded_enum! {
    /// Place de la barre et du dock (BA1 à BA5).
    BarLayout {
        /// Barre fine en haut, dock flottant en bas (le schéma de COSMIC).
        TopAndDock = "BA1", "Barre en haut, dock flottant";
        /// Une seule barre en bas.
        SingleBottom = "BA2", "Une seule barre en bas";
        /// Pas de barre : un îlot au centre en haut, le dock en bas.
        Island = "BA3", "Îlot en haut";
        /// Dock vertical à gauche, barre fine en haut.
        SideDock = "BA4", "Dock sur le côté";
        /// Barre et dock cachés, qui apparaissent au bord de l'écran.
        Hidden = "BA5", "Rien en permanence";
    }
}

/// Aspect de la barre (propre à chaque style, pas de code dans le rapport).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarLook {
    /// Pleine, couleur du fond du style.
    Solid,
    /// Transparente, posée sur le fond.
    Clear,
    /// Verre dépoli.
    Glass,
    /// Modules séparés par des filets.
    Module,
    /// Couleur de l'état.
    Color,
}

coded_enum! {
    /// Cadre des fenêtres (FE1 à FE5).
    WindowFrame {
        /// La fenêtre de COSMIC réglée par le style.
        Cosmic = "FE1", "COSMIC soigné";
        /// Cadre sans barre de titre (apps de PHASMA seulement).
        Frameless = "FE2", "Cadre sans barre de titre";
        /// Verre dépoli de COSMIC sur toute la fenêtre.
        Glass = "FE3", "Verre";
        /// En-tête d'instrument (en entier dans les apps de PHASMA).
        Module = "FE4", "Module";
        /// Teinte du Screen State en cours.
        StateTint = "FE5", "Teinte de l'état";
    }
}

/// En-tête des fenêtres des apps de PHASMA (LNX-79).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnHeader {
    /// La barre de titre de COSMIC (FE1, FE3, FE5 : réglées par le thème).
    Cosmic,
    /// FE2 : pas de barre ; trois points en haut de la colonne de gauche, le titre dans la page.
    Dots,
    /// FE4 : en-tête d'instrument, numéro, titre et chemin en chasse fixe, filet d'accent.
    Module,
}

impl WindowFrame {
    pub fn own_header(self) -> OwnHeader {
        match self {
            Self::Frameless => OwnHeader::Dots,
            Self::Module => OwnHeader::Module,
            Self::Cosmic | Self::Glass | Self::StateTint => OwnHeader::Cosmic,
        }
    }
}

/// Ligne de l'en-tête FE4 : `01 · ÉTATS · ~/.config/phasma/states` (le dossier personnel
/// abrégé en `~`).
pub fn module_header(
    index: u8,
    title: &str,
    path: &std::path::Path,
    home: Option<&std::path::Path>,
) -> String {
    let shown = match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    };
    format!("{index:02} · {} · {shown}", title.to_uppercase())
}

coded_enum! {
    /// Curseurs (CU1 à CU5), un thème XCursor chacun.
    CursorStyle {
        Arrow = "CU1", "Flèche nette";
        Dots = "CU2", "À points";
        Ring = "CU3", "Point et anneau";
        Ridge = "CU4", "Flèche à crête";
        Reticle = "CU5", "Réticule";
    }
}

coded_enum! {
    /// Lanceur (LA1 à LA4).
    LauncherLayout {
        Grid = "LA1", "Grille plein écran";
        Palette = "LA2", "Palette, la recherche d'abord";
        Index = "LA3", "Index typographique";
        BarMenu = "LA4", "Menu de la barre";
    }
}

coded_enum! {
    /// Place des widgets sur le bureau (WD1 à WD3 ; le tableau de bord WD4 s'y ajoute).
    WidgetPlacement {
        /// Libres, le premier plan du fond passe devant eux.
        BetweenLayers = "WD1", "Libres, entre les couches";
        /// Colonne rangée sur le bord droit.
        Column = "WD2", "Colonne à droite";
        /// Sur la grille des pages, avec les apps (L4).
        Grid = "WD3", "Sur la grille des pages";
    }
}

coded_enum! {
    /// Navigation entre les pages et les Screen States, et sens du parallax qui la suit (PX1,
    /// PX3 ; PX2 écarté par Timothe en Q-06).
    Parallax {
        /// Tout à l'horizontale : les états à gauche de l'accueil, les pages à droite.
        Slide = "PX1", "Couches qui glissent";
        /// Pages à l'horizontale, Screen States actifs à la verticale (Q-06, redéfini).
        Spaces = "PX3", "Pages à l'horizontale, états à la verticale";
    }
}

coded_enum! {
    /// Aspect des cartes de widget (WS1 à WS5, comme Android).
    WidgetLook {
        /// Carte pleine.
        Card = "WS1", "Carte pleine";
        /// Verre.
        Glass = "WS2", "Verre";
        /// Module à filets.
        Module = "WS3", "Module";
        /// Plat, sans fond.
        Flat = "WS4", "Plat";
        /// Glissé dans le fond, sans cadre.
        Embedded = "WS5", "Dans le fond";
    }
}

coded_enum! {
    /// Signaux d'un Screen State au bureau (SS1 à SS3 ; l'éditeur SS4 est une app).
    StateSignal {
        /// Pastille dans la barre.
        Pill = "SS1", "Pastille dans la barre";
        /// Annonce à la bascule, avec Annuler.
        Announce = "SS2", "Annonce à la bascule";
        /// Liseré de la couleur de l'état autour de l'écran.
        Edges = "SS3", "Bords teintés";
    }
}

coded_enum! {
    /// Animations des surfaces de PHASMA (MB1 à MB5).
    Motion {
        Spring = "MB1", "Ressort";
        FromDock = "MB2", "Montée depuis le dock";
        Rise = "MB3", "Apparition";
        Matrix = "MB4", "Matrice";
        Sober = "MB5", "Sobre";
    }
}

/// Tout ce qu'un style apporte au bureau (valeurs du rapport de la refonte).
#[derive(Debug, Clone, PartialEq)]
pub struct StyleTokens {
    pub style: LauncherStyle,
    /// Thème clair (D4) : COSMIC passe en mode clair.
    pub light: bool,
    pub accent: Rgba,
    /// Texte sur l'accent.
    pub on_accent: Rgba,
    /// Fond du bureau et des surfaces pleines.
    pub background: Rgba,
    /// Surfaces (cartes, barre) : peuvent être translucides.
    pub surface: Rgba,
    pub ink: Rgba,
    pub muted: Rgba,
    pub line: Rgba,
    /// Fenêtres : fond, texte, en-tête.
    pub window_bg: Rgba,
    pub window_ink: Rgba,
    pub window_header: Rgba,
    /// Accent dans les fenêtres, quand celui du style ne se voit pas sur leur fond (D5).
    pub window_accent: Rgba,
    /// Arrondi des surfaces (px logiques).
    pub radius: u16,
    pub typeface: Typeface,
    /// Police du texte courant (interface de COSMIC et de PHASMA).
    pub body_family: &'static str,
    /// Verre dépoli derrière les surfaces.
    pub blur: bool,
    pub bar: BarLayout,
    pub bar_look: BarLook,
    pub frame: WindowFrame,
    pub cursor: CursorStyle,
    pub launcher: LauncherLayout,
    pub widgets: WidgetPlacement,
    pub widget_look: WidgetLook,
    pub motion: Motion,
}

fn tokens(style: LauncherStyle) -> StyleTokens {
    use LauncherStyle as S;
    let c = Rgba::rgb;
    match style {
        S::Matrix | S::Opaque => StyleTokens {
            style,
            light: false,
            accent: c(0xE5302A),
            on_accent: c(0xFFFFFF),
            background: c(0x000000),
            surface: c(0x161616),
            ink: c(0xF4F4F4),
            muted: c(0x8E8E8E),
            line: c(0x2B2B2B),
            window_bg: c(0x0B0B0B),
            window_ink: c(0xF4F4F4),
            window_header: c(0x000000),
            window_accent: c(0xE5302A),
            radius: 24,
            typeface: Typeface::Dots,
            body_family: "Inter",
            blur: false,
            bar: BarLayout::TopAndDock,
            bar_look: BarLook::Solid,
            frame: WindowFrame::Cosmic,
            cursor: CursorStyle::Dots,
            launcher: LauncherLayout::Palette,
            widgets: WidgetPlacement::Grid,
            widget_look: WidgetLook::Card,
            motion: Motion::Matrix,
        },
        S::Strata => StyleTokens {
            style,
            light: false,
            accent: c(0xFF7A59),
            on_accent: c(0x111111),
            background: c(0x0E1513),
            surface: c(0x0C1411).with_alpha(189),
            ink: c(0xEAF2EE),
            muted: c(0x93AAA0),
            line: c(0x2A3B35),
            window_bg: c(0x111A17),
            window_ink: c(0xEAF2EE),
            window_header: c(0x16221E),
            window_accent: c(0xFF7A59),
            radius: 18,
            typeface: Typeface::Rounded,
            body_family: "Inter",
            blur: false,
            bar: BarLayout::TopAndDock,
            bar_look: BarLook::Clear,
            frame: WindowFrame::Frameless,
            cursor: CursorStyle::Ridge,
            launcher: LauncherLayout::Palette,
            widgets: WidgetPlacement::BetweenLayers,
            widget_look: WidgetLook::Embedded,
            motion: Motion::Spring,
        },
        S::Spectre | S::Glassy => StyleTokens {
            style,
            light: false,
            accent: c(0x9FE3FF),
            on_accent: c(0x0A0B12),
            background: c(0x090B12),
            surface: c(0xFFFFFF).with_alpha(26),
            ink: c(0xEEF0FF),
            muted: c(0x9AA1BD),
            line: c(0x2A3045),
            window_bg: c(0x101422).with_alpha(204),
            window_ink: c(0xEEF0FF),
            window_header: c(0xFFFFFF).with_alpha(13),
            window_accent: c(0x9FE3FF),
            radius: 26,
            typeface: Typeface::Serif,
            body_family: "Inter",
            blur: true,
            bar: BarLayout::Island,
            bar_look: BarLook::Glass,
            frame: WindowFrame::Glass,
            cursor: CursorStyle::Ring,
            launcher: LauncherLayout::Palette,
            widgets: WidgetPlacement::Grid,
            widget_look: WidgetLook::Glass,
            motion: Motion::Rise,
        },
        S::Instrument => StyleTokens {
            style,
            light: true,
            accent: c(0xFF5A1F),
            on_accent: c(0x111111),
            background: c(0xE6E4DF),
            surface: c(0xF4F3F0),
            ink: c(0x141414),
            muted: c(0x5C5B57),
            line: c(0xCBC8C1),
            window_bg: c(0xF4F3F0),
            window_ink: c(0x141414),
            window_header: c(0xECEAE5),
            window_accent: c(0xFF5A1F),
            radius: 10,
            typeface: Typeface::Technical,
            body_family: "Geist",
            blur: false,
            bar: BarLayout::TopAndDock,
            bar_look: BarLook::Module,
            frame: WindowFrame::Module,
            cursor: CursorStyle::Reticle,
            launcher: LauncherLayout::Palette,
            widgets: WidgetPlacement::Grid,
            widget_look: WidgetLook::Module,
            motion: Motion::Sober,
        },
        S::Index => StyleTokens {
            style,
            light: false,
            accent: c(0xFFFFFF),
            on_accent: c(0x1238FF),
            background: c(0x1238FF),
            surface: c(0x000014).with_alpha(56),
            ink: c(0xFFFFFF),
            muted: c(0xC7D0FF),
            line: c(0x5872FF),
            window_bg: c(0xFFFFFF),
            window_ink: c(0x0B1A8A),
            window_header: c(0xFFFFFF),
            window_accent: c(0x1238FF),
            radius: 14,
            typeface: Typeface::Tight,
            body_family: "Inter Tight",
            blur: false,
            bar: BarLayout::SingleBottom,
            bar_look: BarLook::Color,
            frame: WindowFrame::StateTint,
            cursor: CursorStyle::Arrow,
            launcher: LauncherLayout::Index,
            widgets: WidgetPlacement::Grid,
            widget_look: WidgetLook::Flat,
            motion: Motion::FromDock,
        },
    }
}

/// Minutes avant la veille acceptées (VR2), 0 à part (veille coupée).
pub const SLEEP_RANGE: std::ops::RangeInclusive<u16> = 1..=240;

/// Arrondi accepté (px), comme Android (`MIN_RADIUS_DP`..`MAX_RADIUS_DP`).
pub const RADIUS_RANGE: std::ops::RangeInclusive<u16> = 0..=32;

/// Choix de l'utilisateur (`~/.config/phasma/style.toml`). Chaque réglage absent prend la
/// valeur du style. `cosmic` : appliquer aussi le style à COSMIC (thème, barre, dock, curseur),
/// en gardant de quoi tout remettre (LNX-71).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StyleSettings {
    pub style: LauncherStyle,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typeface: Option<Typeface>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar: Option<BarLayout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<WindowFrame>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<CursorStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launcher: Option<LauncherLayout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widgets: Option<WidgetPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widget_look: Option<WidgetLook>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallax: Option<Parallax>,
    /// Signaux d'un état actif (SS1 à SS3). Par défaut : pastille et annonce (conseil de Q-06).
    pub signals: Vec<StateSignal>,
    /// Tableau de bord (WD4, Super + W).
    pub dashboard: bool,
    /// Réduire les animations : MB5 partout, parallax sans glissement.
    pub reduce_motion: bool,
    /// Veille en courbes de niveau (VR2) après ce nombre de minutes sans activité ; 0 : jamais.
    pub sleep_after: u16,
    /// Appliquer le style à COSMIC.
    pub cosmic: bool,
}

impl Default for StyleSettings {
    fn default() -> Self {
        Self {
            style: LauncherStyle::DEFAULT,
            accent: None,
            radius: None,
            typeface: None,
            bar: None,
            frame: None,
            cursor: None,
            launcher: None,
            widgets: None,
            widget_look: None,
            motion: None,
            parallax: None,
            signals: vec![StateSignal::Pill, StateSignal::Announce],
            dashboard: true,
            reduce_motion: false,
            sleep_after: 5,
            cosmic: true,
        }
    }
}

/// Style retenu, tout résolu : ce que dessinent l'accueil et ce que reçoit COSMIC.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub tokens: StyleTokens,
    pub accent: Rgba,
    pub radius: u16,
    pub typeface: Typeface,
    pub bar: BarLayout,
    pub frame: WindowFrame,
    pub cursor: CursorStyle,
    pub launcher: LauncherLayout,
    pub widgets: WidgetPlacement,
    pub widget_look: WidgetLook,
    pub motion: Motion,
    pub parallax: Parallax,
    pub signals: Vec<StateSignal>,
    pub dashboard: bool,
    /// Minutes sans activité avant la veille (VR2), `None` si elle est coupée.
    pub sleep_after: Option<u16>,
    /// Couleur de l'état actif (bords teintés, teinte des fenêtres, pastille), s'il y en a un.
    pub state_color: Option<Rgba>,
    /// Nom de l'état actif, pour la pastille et la teinte des fenêtres.
    pub state_name: Option<String>,
    /// Opacité des surfaces dessinées avec ce style, 1 hors animation (MB1 à MB5, LNX-79).
    pub opacity: f32,
}

impl Rgba {
    /// La même couleur, `factor` fois plus transparente (0 à 1).
    pub fn faded(self, factor: f32) -> Self {
        let a = (f32::from(self.a) * factor.clamp(0.0, 1.0)).round() as u8;
        self.with_alpha(a)
    }
}

impl Look {
    /// Le même style vu à travers une animation : toutes ses couleurs `opacity` fois plus
    /// transparentes (LNX-79).
    pub fn faded(&self, opacity: f32) -> Self {
        let o = opacity.clamp(0.0, 1.0);
        let mut out = self.clone();
        let t = &mut out.tokens;
        for c in [
            &mut t.accent,
            &mut t.on_accent,
            &mut t.background,
            &mut t.surface,
            &mut t.ink,
            &mut t.muted,
            &mut t.line,
        ] {
            *c = c.faded(o);
        }
        out.accent = out.accent.faded(o);
        out.state_color = out.state_color.map(|c| c.faded(o));
        out.opacity = self.opacity * o;
        out
    }

    /// Couleur des courbes de niveau et de l'heure de la veille (VR2) : l'accent, sauf pour les
    /// styles dont l'accent ne se voit pas sur du noir (D4, D5), dessinés en blanc cassé.
    pub fn sleep_ink(&self) -> Rgba {
        match self.tokens.style {
            LauncherStyle::Instrument | LauncherStyle::Index => Rgba::rgb(0xEDEDED),
            _ => self.accent,
        }
    }
}

impl StyleSettings {
    /// Réglages vus pendant un Screen State qui impose `state_style` (règle d'Android T-110) :
    /// `None` ou le même style gardent tout ; un autre style apporte son accent, son arrondi, sa
    /// police, son cadre, son curseur, ses cartes de widget et ses animations. Restent ceux de
    /// l'utilisateur : place de la barre, lanceur, place des widgets, navigation (PX), signaux,
    /// tableau de bord.
    pub fn for_state(&self, state_style: Option<LauncherStyle>) -> Self {
        match state_style {
            Some(s) if s != self.style => Self {
                style: s,
                accent: None,
                radius: None,
                typeface: None,
                frame: None,
                cursor: None,
                widget_look: None,
                motion: None,
                ..self.clone()
            },
            _ => self.clone(),
        }
    }

    /// Tout résolu, sans état actif.
    pub fn look(&self) -> Look {
        let t = self.style.tokens();
        let motion = if self.reduce_motion {
            Motion::Sober
        } else {
            self.motion.unwrap_or(t.motion)
        };
        Look {
            accent: self.accent.unwrap_or(t.accent),
            radius: self
                .radius
                .unwrap_or(t.radius)
                .clamp(*RADIUS_RANGE.start(), *RADIUS_RANGE.end()),
            typeface: self.typeface.unwrap_or(t.typeface),
            bar: self.bar.unwrap_or(t.bar),
            frame: self.frame.unwrap_or(t.frame),
            cursor: self.cursor.unwrap_or(t.cursor),
            launcher: self.launcher.unwrap_or(t.launcher),
            widgets: self.widgets.unwrap_or(t.widgets),
            widget_look: self.widget_look.unwrap_or(t.widget_look),
            motion,
            parallax: self.parallax.unwrap_or(Parallax::Slide),
            signals: self.signals.clone(),
            dashboard: self.dashboard,
            sleep_after: (self.sleep_after > 0).then_some(self.sleep_after.min(*SLEEP_RANGE.end())),
            state_color: None,
            state_name: None,
            opacity: 1.0,
            tokens: t,
        }
    }

    /// Style retenu pendant un état : son style imposé, sa couleur (son `accentColor`, sinon
    /// l'accent du style retenu) et son nom.
    pub fn look_for(&self, state: Option<&crate::states::ScreenStateDef>) -> Look {
        let Some(d) = state else {
            return self.look();
        };
        let mut look = self.for_state(d.launcher_style()).look();
        look.state_color = Some(d.accent().unwrap_or(look.accent));
        look.state_name = Some(d.name.clone());
        look
    }
}

/// L'état dont le style s'applique : l'état actif, s'il est installé.
pub fn shown_state<'a>(
    engine: &crate::states::EngineState,
    states: &'a [crate::states::ScreenStateDef],
) -> Option<&'a crate::states::ScreenStateDef> {
    let active = engine.active.as_ref()?;
    states.iter().find(|d| d.id == active.state_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::states::{ActivationSource, EngineCommand, EngineState, ScreenStateDef, reduce};

    #[test]
    fn colors_parse_like_android() {
        assert_eq!(Rgba::parse("#FF7A59"), Some(Rgba::rgb(0xFF7A59)));
        assert_eq!(
            Rgba::parse("#80FF7A59"),
            Some(Rgba::rgb(0xFF7A59).with_alpha(0x80))
        );
        assert_eq!(Rgba::parse("FF7A59"), None);
        assert_eq!(Rgba::parse("#FF7A5"), None);
        assert_eq!(Rgba::parse("#GG7A59"), None);
        assert_eq!(Rgba::rgb(0xFF7A59).to_string(), "#FF7A59");
        assert_eq!(Rgba::from_argb(0xFFBB_86FC).to_string(), "#BB86FC");
        assert_eq!(Rgba::from_argb(0x80BB_86FC).to_string(), "#80BB86FC");
        assert!((Rgba::rgb(0xFFFFFF).contrast(Rgba::rgb(0)) - 21.0).abs() < 1e-9);
    }

    #[test]
    fn styles_have_android_names_and_codes() {
        for s in LauncherStyle::ALL {
            assert_eq!(LauncherStyle::from_stored(s.name()), Some(s));
            let json = serde_json::to_string(&s).unwrap();
            assert_eq!(json, format!("\"{}\"", s.name()));
        }
        assert_eq!(LauncherStyle::parse("d4"), Some(LauncherStyle::Instrument));
        assert_eq!(LauncherStyle::parse("strates"), Some(LauncherStyle::Strata));
        assert_eq!(
            LauncherStyle::parse("SPECTRE"),
            Some(LauncherStyle::Spectre)
        );
        assert_eq!(LauncherStyle::parse("D6"), None);
        assert_eq!(
            LauncherStyle::from_stored("strata"),
            None,
            "forme stockée exacte"
        );
        // Mêmes accents et arrondis qu'Android (`LauncherStyle.defaults`).
        let a = |s: LauncherStyle| (s.tokens().accent.to_string(), s.tokens().radius);
        assert_eq!(a(LauncherStyle::Matrix), ("#E5302A".into(), 24));
        assert_eq!(a(LauncherStyle::Strata), ("#FF7A59".into(), 18));
        assert_eq!(a(LauncherStyle::Spectre), ("#9FE3FF".into(), 26));
        assert_eq!(a(LauncherStyle::Instrument), ("#FF5A1F".into(), 10));
        assert_eq!(a(LauncherStyle::Index), ("#FFFFFF".into(), 14));
    }

    #[test]
    fn styles_bring_the_report_choices() {
        let t = |s: LauncherStyle| s.tokens();
        assert_eq!(t(LauncherStyle::Matrix).cursor, CursorStyle::Dots);
        assert_eq!(t(LauncherStyle::Strata).frame, WindowFrame::Frameless);
        assert_eq!(
            t(LauncherStyle::Strata).widgets,
            WidgetPlacement::BetweenLayers
        );
        assert_eq!(t(LauncherStyle::Spectre).bar, BarLayout::Island);
        assert!(t(LauncherStyle::Instrument).light);
        assert_eq!(t(LauncherStyle::Index).bar, BarLayout::SingleBottom);
        assert_eq!(t(LauncherStyle::Index).launcher, LauncherLayout::Index);
    }

    #[test]
    fn text_stays_readable_on_every_style() {
        // Tout texte ≥ 4,5:1 (WCAG AA, exigence d'Android pour les widgets, T-112), sur le
        // fond et dans les fenêtres. Le blanc sur le cobalt de D5 fait 6,9:1.
        for s in LauncherStyle::ALL {
            let t = s.tokens();
            assert!(t.ink.contrast(t.background) >= 4.5, "{s:?} encre");
            assert!(t.muted.contrast(t.background) >= 4.5, "{s:?} secondaire");
            let bg = t.window_bg.with_alpha(255);
            assert!(t.window_ink.contrast(bg) >= 4.5, "{s:?} fenêtre");
            // Boutons et pastilles : 3:1 (composants d'interface, WCAG 1.4.11).
            assert!(t.on_accent.contrast(t.accent) >= 3.0, "{s:?} sur l'accent");
        }
    }

    #[test]
    fn codes_are_the_stored_form() {
        assert_eq!(BarLayout::parse("ba3"), Some(BarLayout::Island));
        assert_eq!(
            serde_json::to_string(&WindowFrame::Module).unwrap(),
            "\"FE4\""
        );
        assert_eq!(
            serde_json::from_str::<CursorStyle>("\"CU4\"").unwrap(),
            CursorStyle::Ridge
        );
        let err = serde_json::from_str::<Motion>("\"MB9\"").unwrap_err();
        assert!(err.to_string().contains("MB1, MB2"), "{err}");
        assert_eq!(BarLayout::ALL.len(), 5);
        assert_eq!(LauncherLayout::ALL.len(), 4);
    }

    #[test]
    fn user_choices_override_the_style() {
        let s = StyleSettings {
            style: LauncherStyle::Matrix,
            accent: Some(Rgba::rgb(0x64B5F6)),
            radius: Some(40),
            cursor: Some(CursorStyle::Arrow),
            bar: Some(BarLayout::Hidden),
            ..StyleSettings::default()
        };
        let l = s.look();
        assert_eq!(l.accent, Rgba::rgb(0x64B5F6));
        assert_eq!(l.radius, 32, "arrondi borné comme sur Android");
        assert_eq!(l.cursor, CursorStyle::Arrow);
        assert_eq!(l.bar, BarLayout::Hidden);
        assert_eq!(l.typeface, Typeface::Dots, "police du style");
        assert_eq!(l.motion, Motion::Matrix);
        let calm = StyleSettings {
            reduce_motion: true,
            motion: Some(Motion::Spring),
            ..s
        };
        assert_eq!(calm.look().motion, Motion::Sober);
    }

    #[test]
    fn phasma_windows_draw_their_own_header_for_fe2_and_fe4() {
        assert_eq!(WindowFrame::Frameless.own_header(), OwnHeader::Dots);
        assert_eq!(WindowFrame::Module.own_header(), OwnHeader::Module);
        for f in [
            WindowFrame::Cosmic,
            WindowFrame::Glass,
            WindowFrame::StateTint,
        ] {
            assert_eq!(f.own_header(), OwnHeader::Cosmic);
        }
        let home = std::path::Path::new("/home/ana");
        let p = std::path::Path::new("/home/ana/.config/phasma/states");
        assert_eq!(
            module_header(1, "États", p, Some(home)),
            "01 · ÉTATS · ~/.config/phasma/states"
        );
        assert_eq!(module_header(12, "x", home, Some(home)), "12 · X · ~");
        assert_eq!(
            module_header(3, "États", std::path::Path::new("/etc/phasma"), Some(home)),
            "03 · ÉTATS · /etc/phasma"
        );
        assert_eq!(
            module_header(3, "a", p, None),
            "03 · A · /home/ana/.config/phasma/states"
        );
    }

    #[test]
    fn faded_look_scales_every_color_alpha() {
        let look = StyleSettings::default().look();
        assert_eq!(look.opacity, 1.0);
        let half = look.faded(0.5);
        assert_eq!(half.opacity, 0.5);
        assert_eq!(half.tokens.ink.a, 128);
        assert_eq!(half.tokens.ink.with_alpha(255), look.tokens.ink);
        assert_eq!(half.accent.a, 128);
        assert_eq!(half.tokens.background.a, 128);
        // Fondu d'un fondu : les facteurs se multiplient ; hors bornes, ramené entre 0 et 1.
        assert_eq!(half.faded(0.5).opacity, 0.25);
        assert_eq!(look.faded(2.0), look);
        assert_eq!(look.faded(-1.0).tokens.ink.a, 0);
        assert_eq!(Rgba::rgb(0x102030).with_alpha(200).faded(0.5).a, 100);
    }

    #[test]
    fn sleep_after_minutes_or_never() {
        let mut s = StyleSettings::default();
        assert_eq!(s.look().sleep_after, Some(5));
        s.sleep_after = 0;
        assert_eq!(s.look().sleep_after, None);
        s.sleep_after = 9999;
        assert_eq!(s.look().sleep_after, Some(240), "borné");
        s.style = LauncherStyle::Strata;
        assert_eq!(s.look().sleep_ink(), s.look().accent);
        s.style = LauncherStyle::Instrument;
        assert_eq!(s.look().sleep_ink(), Rgba::rgb(0xEDEDED));
    }

    #[test]
    fn a_state_brings_its_whole_look_but_not_the_layout() {
        let user = StyleSettings {
            style: LauncherStyle::Strata,
            accent: Some(Rgba::rgb(0x81C784)),
            cursor: Some(CursorStyle::Arrow),
            bar: Some(BarLayout::SideDock),
            launcher: Some(LauncherLayout::Grid),
            ..StyleSettings::default()
        };
        assert_eq!(user.for_state(None), user);
        assert_eq!(user.for_state(Some(LauncherStyle::Strata)), user);
        let course = user.for_state(Some(LauncherStyle::Matrix)).look();
        assert_eq!(course.tokens.style, LauncherStyle::Matrix);
        assert_eq!(course.accent, Rgba::rgb(0xE5302A));
        assert_eq!(course.cursor, CursorStyle::Dots);
        assert_eq!(course.bar, BarLayout::SideDock, "organisation gardée");
        assert_eq!(course.launcher, LauncherLayout::Grid);
    }

    #[test]
    fn look_follows_the_active_state() {
        let states = vec![
            ScreenStateDef::from_json(
                r#"{"id":"travail","name":"Travail","launcherStyle":"INSTRUMENT"}"#,
            )
            .unwrap(),
            ScreenStateDef::from_json(
                r#"{"id":"f1","name":"Course F1","launcherStyle":"MATRIX","accentColor":4294901760}"#,
            )
            .unwrap(),
            ScreenStateDef::from_json(r#"{"id":"nuit","name":"Nuit","launcherStyle":"D9"}"#)
                .unwrap(),
        ];
        let user = StyleSettings::default();
        let engine = EngineState::default();
        assert_eq!(shown_state(&engine, &states), None);
        let on = |id: &str| match reduce(
            &engine,
            &EngineCommand::Activate {
                state_id: id.into(),
                source: ActivationSource::User,
                ends_with_event: false,
            },
            1,
        ) {
            crate::states::Transition::Applied(e) => e,
            other => panic!("{other:?}"),
        };
        let travail = user.look_for(shown_state(&on("travail"), &states));
        assert_eq!(travail.tokens.style, LauncherStyle::Instrument);
        assert_eq!(travail.state_color, Some(Rgba::rgb(0xFF5A1F)));
        assert_eq!(travail.state_name.as_deref(), Some("Travail"));
        let f1 = user.look_for(shown_state(&on("f1"), &states));
        assert_eq!(
            f1.state_color,
            Some(Rgba::rgb(0xFF0000)),
            "accentColor de l'état"
        );
        // Style inconnu : le style de l'utilisateur, comme sur Android.
        let nuit = user.look_for(shown_state(&on("nuit"), &states));
        assert_eq!(nuit.tokens.style, LauncherStyle::Strata);
        assert_eq!(user.look_for(None), user.look());
    }
}
