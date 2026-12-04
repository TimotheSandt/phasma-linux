//! Éditeur des Screen States (SS4, LNX-76) : une fenêtre, `phasma-shell states-editor`.
//! À gauche, les états installés ; à droite, celui qu'on modifie :
//! - « Quand » : à la main, au planning (créneaux : jours, début, fin), sur une condition d'un
//!   widget, ou les deux ; la frise de la semaine montre les heures où l'état démarre ;
//! - « Alors » : style imposé (D1 à D5 ou aucun), couleur, priorité, affichage ;
//! - un aperçu qui suit la saisie.
//!
//! Cadre (LNX-79) : la barre de titre de COSMIC, sauf avec FE2 (trois points en haut de la
//! colonne de gauche, titre dans la page) et FE4 (en-tête d'instrument en chasse fixe, filet
//! d'accent quand la fenêtre a le focus).
//!
//! L'enregistrement réécrit le fichier JSON de l'état en gardant ce que l'éditeur ne connaît
//! pas (`phasma_core::state_edit`) ; l'accueil relit le dossier dans les 2 s.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use cosmic::app::{Core, Task};
use cosmic::iced::{Alignment, Background, Border, Length, Size};
use cosmic::widget::{self, button, container, text, text_input};
use cosmic::{ApplicationExt, Element, iced};
use phasma_core::state_edit;
use phasma_core::states::{
    self, ApiCondition, DisplayMode, OPERATORS, Schedule, ScreenStateDef, StateTrigger, TimeSlot,
    Weekday, format_time, parse_time,
};
use phasma_core::style::{LauncherStyle, OwnHeader, Rgba, WindowFrame};

use crate::look;

/// Relit les états installés.
pub type LoadStatesFn = Arc<dyn Fn() -> Vec<ScreenStateDef> + Send + Sync>;
/// Texte du fichier d'un état installé (`None` : pas de fichier).
pub type ReadStateFn = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
/// Écrit le fichier d'un état : id, texte JSON.
pub type WriteStateFn = Arc<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>;
/// Supprime un état installé.
pub type RemoveStateFn = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// Ce que le shell donne à l'éditeur.
pub struct EditorFlags {
    pub load: LoadStatesFn,
    pub read: ReadStateFn,
    pub write: WriteStateFn,
    pub remove: RemoveStateFn,
    /// Accent du style de l'utilisateur : couleur d'un état qui n'a pas la sienne.
    pub accent: Rgba,
    /// État ouvert au démarrage (id), s'il existe.
    pub open: Option<String>,
    /// Cadre du style retenu (FE1 à FE5).
    pub frame: WindowFrame,
    /// Dossier des états, montré dans l'en-tête FE4.
    pub dir: PathBuf,
}

pub fn run(flags: EditorFlags) -> Result<(), String> {
    let settings = cosmic::app::Settings::default().size(Size::new(1040.0, 760.0));
    cosmic::app::run::<Editor>(settings, flags).map_err(|e| e.to_string())
}

/// Ce qui démarre l'état.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Manual,
    Schedule,
    Condition,
    Both,
}

impl When {
    const ALL: [Self; 4] = [Self::Manual, Self::Schedule, Self::Condition, Self::Both];

    fn label(self) -> &'static str {
        match self {
            Self::Manual => "À la main",
            Self::Schedule => "Planning",
            Self::Condition => "Condition",
            Self::Both => "Planning et condition",
        }
    }

    fn has_schedule(self) -> bool {
        matches!(self, Self::Schedule | Self::Both)
    }

    fn has_condition(self) -> bool {
        matches!(self, Self::Condition | Self::Both)
    }
}

/// Un créneau en cours de saisie (heures en texte `HH:MM`).
#[derive(Debug, Clone, PartialEq)]
pub struct SlotDraft {
    pub days: BTreeSet<Weekday>,
    pub start: String,
    pub end: String,
}

/// Un état en cours de modification : les champs tels que saisis, vérifiés à l'enregistrement.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// L'état d'origine : id, apps et widgets (non modifiés ici), déclencheur d'origine.
    pub base: ScreenStateDef,
    pub is_new: bool,
    pub name: String,
    pub when: When,
    /// Déclencheur illisible, gardé tel quel tant que « Quand » reste « À la main ».
    pub unreadable: Option<String>,
    pub slots: Vec<SlotDraft>,
    pub widget: String,
    pub field: String,
    pub operator: String,
    pub value: String,
    /// Nom stocké du style imposé (`MATRIX`…), `None` : celui de l'utilisateur.
    pub style: Option<String>,
    /// `#RRGGBB`, vide : l'accent du style.
    pub accent: String,
    pub priority: String,
    pub display: DisplayMode,
}

fn hex(c: Rgba) -> String {
    format!("#{:06X}", c.argb() & 0x00FF_FFFF)
}

impl Draft {
    pub fn from_def(d: &ScreenStateDef) -> Self {
        let mut out = Self {
            base: d.clone(),
            is_new: false,
            name: d.name.clone(),
            when: When::Manual,
            unreadable: None,
            slots: Vec::new(),
            widget: String::new(),
            field: String::new(),
            operator: "eq".into(),
            value: String::new(),
            style: d.launcher_style.clone(),
            accent: d.accent().map(hex).unwrap_or_default(),
            priority: d.priority.to_string(),
            display: d.display_mode,
        };
        let set_schedule = |s: &Schedule, out: &mut Self| {
            out.slots = s
                .slots
                .iter()
                .map(|sl| SlotDraft {
                    days: sl.days.clone(),
                    start: format_time(sl.start),
                    end: format_time(sl.end),
                })
                .collect();
        };
        let set_condition = |c: &ApiCondition, out: &mut Self| {
            out.widget = c.widget_id.clone();
            out.field = c.field.clone();
            out.operator = c.operator.clone();
            out.value = c.value.clone();
        };
        match d.trigger() {
            StateTrigger::Manual => {}
            StateTrigger::Api(c) => {
                out.when = When::Condition;
                set_condition(&c, &mut out);
            }
            StateTrigger::Scheduled(s) => {
                out.when = When::Schedule;
                set_schedule(&s, &mut out);
            }
            StateTrigger::Combined(s, c) => {
                out.when = When::Both;
                set_schedule(&s, &mut out);
                set_condition(&c, &mut out);
            }
            StateTrigger::Invalid(r) => out.unreadable = Some(r),
        }
        out
    }

    /// Un état neuf, activé à la main ; son id vient du nom à l'enregistrement.
    pub fn new_state() -> Self {
        let base = ScreenStateDef::from_json(r#"{"id":"nouveau","name":"Nouvel état"}"#)
            .expect("état neuf valide");
        Self {
            is_new: true,
            ..Self::from_def(&base)
        }
    }

    /// Créneaux saisis ; `strict` refuse un créneau incomplet (sinon il est sauté : la frise
    /// montre ce qui est déjà lisible pendant la saisie).
    fn schedule(&self, strict: bool) -> Result<Schedule, String> {
        let mut slots = Vec::new();
        for (i, s) in self.slots.iter().enumerate() {
            let parsed = (|| {
                if s.days.is_empty() {
                    return Err(format!("créneau {} : choisir au moins un jour", i + 1));
                }
                let time = |t: &str| {
                    parse_time(t.trim())
                        .map_err(|_| format!("créneau {} : heure « {t} », au format HH:MM", i + 1))
                };
                Ok(TimeSlot {
                    days: s.days.clone(),
                    start: time(&s.start)?,
                    end: time(&s.end)?,
                })
            })();
            match parsed {
                Ok(t) => slots.push(t),
                Err(e) if strict => return Err(e),
                Err(_) => {}
            }
        }
        if strict && slots.is_empty() {
            return Err("planning : ajouter au moins un créneau".into());
        }
        Ok(Schedule { slots })
    }

    fn condition(&self) -> Result<ApiCondition, String> {
        let need = |v: &str, what: &str| {
            let t = v.trim();
            if t.is_empty() {
                Err(format!("condition : {what} manquant"))
            } else {
                Ok(t.to_owned())
            }
        };
        if !OPERATORS.contains(&self.operator.as_str()) {
            return Err(format!(
                "condition : opérateur « {} » inconnu",
                self.operator
            ));
        }
        Ok(ApiCondition {
            widget_id: need(&self.widget, "widget")?,
            field: need(&self.field, "champ")?,
            operator: self.operator.clone(),
            value: self.value.clone(),
        })
    }

    /// Le déclencheur saisi.
    pub fn trigger(&self) -> Result<StateTrigger, String> {
        Ok(match self.when {
            When::Manual => StateTrigger::Manual,
            When::Schedule => StateTrigger::Scheduled(self.schedule(true)?),
            When::Condition => StateTrigger::Api(self.condition()?),
            When::Both => StateTrigger::Combined(self.schedule(true)?, self.condition()?),
        })
    }

    /// Planning lisible pour la frise (créneaux incomplets sautés), s'il y en a un.
    pub fn preview_schedule(&self) -> Option<Schedule> {
        self.when
            .has_schedule()
            .then(|| self.schedule(false).unwrap_or_default())
    }

    /// Couleur saisie, si elle est lisible.
    pub fn color(&self) -> Option<Rgba> {
        Rgba::parse(&self.accent).map(|c| c.with_alpha(255))
    }

    /// L'état à enregistrer (même id que `base`), ou ce qui ne va pas dans la saisie.
    pub fn to_def(&self) -> Result<ScreenStateDef, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("le nom est vide".into());
        }
        let priority: i32 = self
            .priority
            .trim()
            .parse()
            .map_err(|_| "priorité : un nombre entier".to_string())?;
        let accent_color = match self.accent.trim() {
            "" => None,
            t => Some(
                Rgba::parse(t)
                    .ok_or("couleur : au format #RRGGBB")?
                    .with_alpha(255)
                    .argb(),
            ),
        };
        let trigger = match (&self.unreadable, self.when) {
            (Some(_), When::Manual) => self.base.trigger.clone(),
            _ => self.trigger()?.to_value()?,
        };
        Ok(ScreenStateDef {
            name: name.to_owned(),
            trigger,
            priority,
            display_mode: self.display,
            launcher_style: self.style.clone(),
            accent_color,
            ..self.base.clone()
        })
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Select(String),
    /// Cadre FE2 et FE4 : déplacer, réduire, agrandir, fermer la fenêtre.
    WindowDrag,
    WindowMinimize,
    WindowMaximize,
    WindowClose,
    New,
    Name(String),
    When(When),
    Day(usize, Weekday),
    Start(usize, String),
    End(usize, String),
    AddSlot,
    RemoveSlot(usize),
    Widget(String),
    Field(String),
    Operator(&'static str),
    Value(String),
    Style(Option<LauncherStyle>),
    Accent(String),
    Priority(String),
    Display(DisplayMode),
    Save,
    Revert,
    Delete,
    ConfirmDelete(bool),
}

struct Editor {
    core: Core,
    flags: EditorFlags,
    states: Vec<ScreenStateDef>,
    draft: Option<Draft>,
    /// Message en bas du formulaire : (réussite, texte).
    status: Option<(bool, String)>,
    confirm_delete: bool,
}

const DAY_SHORT: [&str; 7] = ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"];
const PRESETS: [u32; 6] = [0xFF5A1F, 0x00C853, 0x2979FF, 0xAA00FF, 0xFFC400, 0xE91E63];

impl cosmic::Application for Editor {
    type Executor = cosmic::executor::Default;
    type Flags = EditorFlags;
    type Message = Message;

    const APP_ID: &'static str = "fr.phasma.StatesEditor";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, flags: EditorFlags) -> (Self, Task<Message>) {
        let states = sorted((flags.load)());
        let draft = flags
            .open
            .as_deref()
            .and_then(|id| states.iter().find(|d| d.id == id))
            .or(states.first())
            .map(Draft::from_def);
        let mut app = Self {
            core,
            flags,
            states,
            draft,
            status: None,
            confirm_delete: false,
        };
        app.set_header_title(TITLE.into());
        // FE2 et FE4 : l'éditeur dessine son propre en-tête.
        app.core.window.show_headerbar = app.flags.frame.own_header() == OwnHeader::Cosmic;
        (app, Task::none())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        if !matches!(message, Message::Delete | Message::ConfirmDelete(_)) {
            self.confirm_delete = false;
        }
        let window = self.core.main_window_id();
        match message {
            Message::WindowDrag => return self.core.drag(window),
            Message::WindowMinimize => return self.core.minimize(window),
            Message::WindowMaximize => return self.core.toggle_maximize(window),
            Message::WindowClose => {
                return window.map_or_else(Task::none, cosmic::iced::window::close);
            }
            Message::Select(id) => {
                if let Some(d) = self.states.iter().find(|d| d.id == id) {
                    self.draft = Some(Draft::from_def(d));
                    self.status = None;
                }
                return Task::none();
            }
            Message::New => {
                self.draft = Some(Draft::new_state());
                self.status = None;
                return Task::none();
            }
            Message::Save => {
                self.save();
                return Task::none();
            }
            Message::Revert => {
                if let Some(d) = &self.draft {
                    let id = d.base.id.clone();
                    let fresh = (!d.is_new)
                        .then(|| self.states.iter().find(|s| s.id == id))
                        .flatten();
                    self.draft = Some(fresh.map_or_else(Draft::new_state, Draft::from_def));
                    self.status = None;
                }
                return Task::none();
            }
            Message::Delete => {
                self.confirm_delete = true;
                return Task::none();
            }
            Message::ConfirmDelete(yes) => {
                self.confirm_delete = false;
                if yes {
                    self.delete();
                }
                return Task::none();
            }
            _ => {}
        }
        let Some(d) = self.draft.as_mut() else {
            return Task::none();
        };
        match message {
            Message::Name(v) => d.name = v,
            Message::When(w) => {
                d.when = w;
                if w.has_schedule() && d.slots.is_empty() {
                    d.slots.push(SlotDraft {
                        days: Weekday::ALL[..5].iter().copied().collect(),
                        start: "09:00".into(),
                        end: "17:00".into(),
                    });
                }
            }
            Message::Day(i, day) => {
                if let Some(s) = d.slots.get_mut(i)
                    && !s.days.remove(&day)
                {
                    s.days.insert(day);
                }
            }
            Message::Start(i, v) => {
                if let Some(s) = d.slots.get_mut(i) {
                    s.start = v;
                }
            }
            Message::End(i, v) => {
                if let Some(s) = d.slots.get_mut(i) {
                    s.end = v;
                }
            }
            Message::AddSlot => d.slots.push(SlotDraft {
                days: BTreeSet::new(),
                start: "09:00".into(),
                end: "12:00".into(),
            }),
            Message::RemoveSlot(i) => {
                if i < d.slots.len() {
                    d.slots.remove(i);
                }
            }
            Message::Widget(v) => d.widget = v,
            Message::Field(v) => d.field = v,
            Message::Operator(v) => d.operator = v.into(),
            Message::Value(v) => d.value = v,
            Message::Style(s) => d.style = s.map(|s| s.name().to_owned()),
            Message::Accent(v) => d.accent = v,
            Message::Priority(v) => d.priority = v,
            Message::Display(m) => d.display = m,
            _ => {}
        }
        self.status = None;
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let list = self.list();
        let form: Element<'_, Message> = match &self.draft {
            Some(d) => widget::column::with_children(vec![
                widget::scrollable(self.form(d)).height(Length::Fill).into(),
                widget::divider::horizontal::default().into(),
                self.actions(d),
            ])
            .into(),
            None => container(text("Aucun état : « + Nouvel état » pour en créer un."))
                .padding(24)
                .into(),
        };
        let header = self.flags.frame.own_header();
        let (list, form) = match header {
            OwnHeader::Dots => (
                widget::column::with_children(vec![self.dots(), list]).into(),
                widget::column::with_children(vec![
                    container(text(TITLE).size(28).font(cosmic::font::bold()))
                        .padding([20, 24, 4, 24])
                        .into(),
                    form,
                ])
                .into(),
            ),
            OwnHeader::Cosmic | OwnHeader::Module => (list, form),
        };
        let body = widget::row::with_children(vec![
            list,
            widget::divider::vertical::default().into(),
            form,
        ])
        .spacing(0)
        .height(Length::Fill);
        match header {
            OwnHeader::Module => {
                widget::column::with_children(vec![self.module_header(), body.into()]).into()
            }
            OwnHeader::Cosmic | OwnHeader::Dots => body.into(),
        }
    }
}

const TITLE: &str = "États de PHASMA";
/// Couleur des points et des signes de fenêtre qui ne sont pas « fermer ».
const MUTED: u32 = 0x8E8E8E;

impl Editor {
    /// FE2 : fermer (l'accent), réduire, agrandir, en trois points ; le reste de la bande
    /// déplace la fenêtre.
    fn dots(&self) -> Element<'_, Message> {
        let point = |c: Rgba, msg: Message| -> Element<'_, Message> {
            button::custom(dot(c, 12.0))
                .class(cosmic::theme::Button::Icon)
                .padding(3)
                .on_press(msg)
                .into()
        };
        let row = widget::row::with_children(vec![
            point(self.flags.accent, Message::WindowClose),
            point(Rgba::rgb(MUTED), Message::WindowMinimize),
            point(Rgba::rgb(MUTED), Message::WindowMaximize),
        ])
        .spacing(4);
        widget::mouse_area(
            container(row)
                .padding([12, 14, 4, 14])
                .width(Length::Fixed(260.0)),
        )
        .on_press(Message::WindowDrag)
        .on_double_click(Message::WindowMaximize)
        .into()
    }

    /// FE4 : numéro, titre et chemin en chasse fixe ; filet d'accent sous l'en-tête quand la
    /// fenêtre a le focus.
    fn module_header(&self) -> Element<'_, Message> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let line = phasma_core::style::module_header(1, "États", &self.flags.dir, home.as_deref());
        let sign = |mark: &'static str, msg: Message| -> Element<'_, Message> {
            button::custom(text(mark).size(14).font(cosmic::font::mono()))
                .class(cosmic::theme::Button::Text)
                .padding([2, 8])
                .on_press(msg)
                .into()
        };
        let bar = widget::row::with_children(vec![
            text(line)
                .size(13)
                .font(cosmic::font::mono())
                .width(Length::Fill)
                .into(),
            sign("—", Message::WindowMinimize),
            sign("□", Message::WindowMaximize),
            sign("×", Message::WindowClose),
        ])
        .spacing(4)
        .align_y(Alignment::Center);
        let focused = self.core.focused_window().is_some()
            && self.core.focused_window() == self.core.main_window_id();
        let rule = if focused {
            self.flags.accent
        } else {
            Rgba::rgb(MUTED).with_alpha(90)
        };
        widget::column::with_children(vec![
            widget::mouse_area(container(bar).padding([6, 8, 6, 14]).width(Length::Fill))
                .on_press(Message::WindowDrag)
                .on_double_click(Message::WindowMaximize)
                .into(),
            container(widget::Space::new())
                .width(Length::Fill)
                .height(Length::Fixed(2.0))
                .class(cosmic::theme::Container::custom(move |_| {
                    container::Style {
                        background: Some(Background::Color(look::color(rule))),
                        ..Default::default()
                    }
                }))
                .into(),
        ])
        .into()
    }
}

fn sorted(mut v: Vec<ScreenStateDef>) -> Vec<ScreenStateDef> {
    v.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    v
}

fn dot<'a>(c: Rgba, size: f32) -> Element<'a, Message> {
    container(widget::Space::new())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .class(cosmic::theme::Container::custom(move |_| {
            container::Style {
                background: Some(Background::Color(look::color(c))),
                border: Border {
                    radius: (size / 2.0).into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}

/// Un bouton d'un choix : mis en avant s'il est choisi.
fn choice<'a>(label: impl Into<String>, on: bool, msg: Message) -> Element<'a, Message> {
    let label: String = label.into();
    let b = if on {
        button::suggested(label)
    } else {
        button::standard(label)
    };
    b.on_press(msg).into()
}

fn heading<'a>(t: &'a str) -> Element<'a, Message> {
    text(t).size(18).font(cosmic::font::bold()).into()
}

fn labelled<'a>(label: &'a str, field: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    widget::row::with_children(vec![
        text(label).width(Length::Fixed(110.0)).into(),
        field.into(),
    ])
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

impl Editor {
    fn state_color(&self, d: &ScreenStateDef) -> Rgba {
        d.accent().unwrap_or(self.flags.accent)
    }

    fn list(&self) -> Element<'_, Message> {
        let selected = self
            .draft
            .as_ref()
            .filter(|d| !d.is_new)
            .map(|d| &d.base.id);
        let mut items: Vec<Element<'_, Message>> = vec![heading("États")];
        for d in &self.states {
            let row = widget::row::with_children(vec![
                dot(self.state_color(d), 10.0),
                text(d.name.as_str()).width(Length::Fill).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center);
            let class = if selected == Some(&d.id) {
                cosmic::theme::Button::Suggested
            } else {
                cosmic::theme::Button::Text
            };
            items.push(
                button::custom(row)
                    .class(class)
                    .width(Length::Fill)
                    .padding([6, 10])
                    .on_press(Message::Select(d.id.clone()))
                    .into(),
            );
        }
        items.push(widget::Space::new().height(8).into());
        items.push(
            button::standard("+ Nouvel état")
                .on_press(Message::New)
                .into(),
        );
        container(widget::scrollable(
            widget::column::with_children(items).spacing(4),
        ))
        .padding(16)
        .width(Length::Fixed(260.0))
        .height(Length::Fill)
        .into()
    }

    fn form<'a>(&'a self, d: &'a Draft) -> Element<'a, Message> {
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        parts.push(labelled(
            "Nom",
            text_input("Nom de l'état", d.name.as_str())
                .on_input(Message::Name)
                .width(Length::Fixed(360.0)),
        ));

        // Quand
        parts.push(heading("Quand"));
        let whens: Vec<Element<'a, Message>> = When::ALL
            .iter()
            .map(|w| choice(w.label(), d.when == *w, Message::When(*w)))
            .collect();
        parts.push(widget::row::with_children(whens).spacing(6).into());
        if let (Some(r), When::Manual) = (&d.unreadable, d.when) {
            parts.push(
                text(format!(
                    "Déclencheur illisible, gardé tel quel : {r}. Choisir un autre « Quand » le remplace."
                ))
                .size(12)
                .into(),
            );
        }
        if d.when.has_schedule() {
            for (i, s) in d.slots.iter().enumerate() {
                let mut row: Vec<Element<'a, Message>> = Weekday::ALL
                    .iter()
                    .zip(DAY_SHORT)
                    .map(|(day, short)| choice(short, s.days.contains(day), Message::Day(i, *day)))
                    .collect();
                row.push(widget::Space::new().width(8).into());
                row.push(
                    text_input("09:00", s.start.as_str())
                        .on_input(move |v| Message::Start(i, v))
                        .width(Length::Fixed(72.0))
                        .into(),
                );
                row.push(text("à").into());
                row.push(
                    text_input("17:00", s.end.as_str())
                        .on_input(move |v| Message::End(i, v))
                        .width(Length::Fixed(72.0))
                        .into(),
                );
                row.push(
                    button::destructive("Retirer")
                        .on_press(Message::RemoveSlot(i))
                        .into(),
                );
                parts.push(
                    widget::row::with_children(row)
                        .spacing(4)
                        .align_y(Alignment::Center)
                        .into(),
                );
            }
            parts.push(
                button::standard("+ Créneau")
                    .on_press(Message::AddSlot)
                    .into(),
            );
            parts.push(
                text("Une fin avant le début passe minuit ; début = fin : toute la journée.")
                    .size(12)
                    .into(),
            );
        }
        if d.when.has_condition() {
            parts.push(labelled(
                "Widget",
                text_input("id du widget", d.widget.as_str())
                    .on_input(Message::Widget)
                    .width(Length::Fixed(240.0)),
            ));
            parts.push(labelled(
                "Champ",
                text_input("id du champ", d.field.as_str())
                    .on_input(Message::Field)
                    .width(Length::Fixed(240.0)),
            ));
            let ops: Vec<Element<'a, Message>> = OPERATORS
                .iter()
                .map(|op| {
                    let label = match *op {
                        "eq" => "égal à",
                        "gt" => "plus grand que",
                        "lt" => "plus petit que",
                        _ => "contient",
                    };
                    choice(label, d.operator == *op, Message::Operator(op))
                })
                .collect();
            parts.push(labelled(
                "Opérateur",
                widget::row::with_children(ops).spacing(6),
            ));
            parts.push(labelled(
                "Valeur",
                text_input("valeur", d.value.as_str())
                    .on_input(Message::Value)
                    .width(Length::Fixed(240.0)),
            ));
        }
        let color = d.color().unwrap_or(self.flags.accent);
        if let Some(s) = d.preview_schedule() {
            parts.push(timeline(&s, color));
        }

        // Alors
        parts.push(heading("Alors"));
        let current = d.style.as_deref().and_then(LauncherStyle::from_stored);
        let mut styles: Vec<Element<'a, Message>> = vec![choice(
            "Celui de l'utilisateur",
            d.style.is_none(),
            Message::Style(None),
        )];
        for s in LauncherStyle::REDESIGN {
            let label = format!("{} {}", s.code().unwrap_or(""), s.label());
            styles.push(choice(label, current == Some(s), Message::Style(Some(s))));
        }
        parts.push(labelled(
            "Style",
            widget::row::with_children(styles)
                .spacing(6)
                .width(Length::Fill)
                .wrap()
                .vertical_spacing(6),
        ));
        let mut colors: Vec<Element<'a, Message>> = vec![
            text_input("#RRGGBB", d.accent.as_str())
                .on_input(Message::Accent)
                .width(Length::Fixed(110.0))
                .into(),
        ];
        for p in PRESETS {
            let c = Rgba::rgb(p);
            colors.push(
                button::custom(dot(c, 18.0))
                    .class(cosmic::theme::Button::Icon)
                    .padding(4)
                    .on_press(Message::Accent(hex(c)))
                    .into(),
            );
        }
        colors.push(
            button::text("Aucune")
                .on_press(Message::Accent(String::new()))
                .into(),
        );
        parts.push(labelled(
            "Couleur",
            widget::row::with_children(colors)
                .spacing(6)
                .align_y(Alignment::Center),
        ));
        parts.push(labelled(
            "Priorité",
            text_input("0", d.priority.as_str())
                .on_input(Message::Priority)
                .width(Length::Fixed(80.0)),
        ));
        parts.push(labelled(
            "Affichage",
            widget::row::with_children(vec![
                choice(
                    "Remplace l'accueil",
                    d.display == DisplayMode::FullReplace,
                    Message::Display(DisplayMode::FullReplace),
                ),
                choice(
                    "Page à gauche",
                    d.display == DisplayMode::OverlayLeft,
                    Message::Display(DisplayMode::OverlayLeft),
                ),
            ])
            .spacing(6),
        ));

        // Aperçu
        parts.push(heading("Aperçu"));
        parts.push(self.preview(d, color));

        container(widget::column::with_children(parts).spacing(14))
            .padding(24)
            .width(Length::Fill)
            .into()
    }

    /// Barre du bas, toujours visible : Enregistrer, Annuler, Supprimer, et le résultat.
    fn actions<'a>(&'a self, d: &'a Draft) -> Element<'a, Message> {
        let mut buttons: Vec<Element<'a, Message>> = vec![
            button::suggested("Enregistrer")
                .on_press(Message::Save)
                .into(),
            button::standard("Annuler les changements")
                .on_press(Message::Revert)
                .into(),
        ];
        if !d.is_new {
            if self.confirm_delete {
                buttons.push(
                    button::destructive("Supprimer pour de bon")
                        .on_press(Message::ConfirmDelete(true))
                        .into(),
                );
                buttons.push(
                    button::standard("Garder")
                        .on_press(Message::ConfirmDelete(false))
                        .into(),
                );
            } else {
                buttons.push(
                    button::destructive("Supprimer")
                        .on_press(Message::Delete)
                        .into(),
                );
            }
        }
        if let Some((ok, msg)) = &self.status {
            let mark = if *ok { "✓" } else { "✗" };
            buttons.push(widget::Space::new().width(8).into());
            buttons.push(text(format!("{mark} {msg}")).into());
        }
        container(
            widget::row::with_children(buttons)
                .spacing(8)
                .align_y(Alignment::Center),
        )
        .padding([12, 24])
        .width(Length::Fill)
        .into()
    }

    /// Ce que l'état fera, comme l'accueil et la pastille le montreront.
    fn preview<'a>(&'a self, d: &'a Draft, color: Rgba) -> Element<'a, Message> {
        let style = match d.style.as_deref() {
            None => "style de l'utilisateur".to_owned(),
            Some(name) => LauncherStyle::from_stored(name).map_or_else(
                || format!("style « {name} » inconnu (celui de l'utilisateur)"),
                |s| format!("style {} {}", s.code().unwrap_or(""), s.label()),
            ),
        };
        let display = match d.display {
            DisplayMode::FullReplace => "remplace les pages d'accueil",
            DisplayMode::OverlayLeft => "ajoute une page à gauche de l'accueil",
        };
        let when = match (&d.unreadable, d.when) {
            (Some(r), When::Manual) => format!("déclencheur illisible ({r})"),
            _ => d
                .trigger()
                .map_or_else(|e| format!("à compléter : {e}"), |t| states::describe(&t)),
        };
        let name = if d.name.trim().is_empty() {
            "(sans nom)"
        } else {
            d.name.as_str()
        };
        let lines = widget::column::with_children(vec![
            widget::row::with_children(vec![
                dot(color, 14.0),
                text(name).size(20).font(cosmic::font::bold()).into(),
            ])
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
            text(format!("Quand : {when}")).into(),
            text(format!(
                "Alors : {style}, {display}, priorité {}",
                d.priority.trim()
            ))
            .into(),
            text(format!(
                "Page de l'état : {} app(s), {} widget(s), gardés tels quels.",
                d.base.apps.len(),
                d.base.widgets.len()
            ))
            .size(12)
            .into(),
        ])
        .spacing(6);
        container(lines)
            .padding(16)
            .width(Length::Fill)
            .class(cosmic::theme::Container::custom(move |theme| {
                let base = theme.cosmic().bg_component_color();
                container::Style {
                    background: Some(Background::Color(base.into())),
                    border: Border {
                        color: look::color(color),
                        width: 3.0,
                        radius: 12.0.into(),
                    },
                    ..Default::default()
                }
            }))
            .into()
    }

    fn save(&mut self) {
        let Some(d) = &self.draft else { return };
        let result = (|| {
            let mut def = d.to_def()?;
            if d.is_new {
                def.id = state_edit::new_id(&def.name, |id| {
                    self.states.iter().any(|s| s.id == id) || (self.flags.read)(id).is_some()
                });
            }
            let old = if d.is_new {
                None
            } else {
                (self.flags.read)(&def.id)
            };
            let text = state_edit::rewrite(old.as_deref(), &def)?;
            (self.flags.write)(&def.id, &text)?;
            Ok::<_, String>(def.id)
        })();
        match result {
            Ok(id) => {
                self.states = sorted((self.flags.load)());
                self.draft = self.states.iter().find(|s| s.id == id).map(Draft::from_def);
                self.status = Some((true, format!("Enregistré ({id}.json)")));
            }
            Err(e) => self.status = Some((false, e)),
        }
    }

    fn delete(&mut self) {
        let Some(d) = &self.draft else { return };
        let id = d.base.id.clone();
        match (self.flags.remove)(&id) {
            Ok(()) => {
                self.states = sorted((self.flags.load)());
                self.draft = self.states.first().map(Draft::from_def);
                self.status = Some((true, format!("État « {id} » supprimé")));
            }
            Err(e) => self.status = Some((false, e)),
        }
    }
}

/// Frise de la semaine : une barre par jour, de 0 h à 24 h, les heures ouvertes en couleur.
fn timeline<'a>(s: &Schedule, color: Rgba) -> Element<'a, Message> {
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for (day, short) in Weekday::ALL.iter().zip(DAY_SHORT) {
        let mut cells: Vec<Element<'a, Message>> = Vec::new();
        let mut at = 0u16;
        let cell = |len: u16, on: bool| -> Element<'a, Message> {
            container(widget::Space::new())
                .width(Length::FillPortion(len))
                .height(Length::Fill)
                .class(cosmic::theme::Container::custom(move |_| {
                    container::Style {
                        background: on.then(|| Background::Color(look::color(color))),
                        ..Default::default()
                    }
                }))
                .into()
        };
        for (a, b) in s.day_segments(*day) {
            if a > at {
                cells.push(cell(a - at, false));
            }
            cells.push(cell(b - a, true));
            at = b;
        }
        if at < states::MINUTES_PER_DAY {
            cells.push(cell(states::MINUTES_PER_DAY - at, false));
        }
        let bar = container(widget::row::with_children(cells))
            .width(Length::Fill)
            .height(Length::Fixed(14.0))
            .class(cosmic::theme::Container::custom(|theme| container::Style {
                background: Some(Background::Color(
                    theme.cosmic().bg_component_color().into(),
                )),
                border: Border {
                    radius: 3.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }));
        rows.push(
            widget::row::with_children(vec![
                text(short).width(Length::Fixed(40.0)).into(),
                bar.into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
    }
    let hours = widget::row::with_children(
        ["0 h", "6 h", "12 h", "18 h", "24 h"]
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let t = text(*h).size(11);
                let align = if i == 4 {
                    iced::alignment::Horizontal::Right
                } else {
                    iced::alignment::Horizontal::Left
                };
                container(t)
                    .width(Length::FillPortion(if i == 4 { 1 } else { 4 }))
                    .align_x(align)
                    .into()
            })
            .collect::<Vec<_>>(),
    );
    rows.push(
        widget::row::with_children(vec![
            widget::Space::new().width(Length::Fixed(48.0)).into(),
            hours.into(),
        ])
        .into(),
    );
    widget::column::with_children(rows).spacing(4).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"{"id":"travail","name":"Travail","priority":3,
        "trigger":{"type":"combined","slots":[{"days":["MONDAY","FRIDAY"],"start":"08:30","end":"18:00"}],
        "condition":{"widgetId":"meteo","field":"temp","operator":"gt","value":"20"}},
        "launcherStyle":"INSTRUMENT","accentColor":4282339871,"apps":["a.desktop"]}"#;

    #[test]
    fn draft_round_trip_keeps_the_state() {
        let d = ScreenStateDef::from_json(FILE).unwrap();
        let draft = Draft::from_def(&d);
        assert_eq!(draft.when, When::Both);
        assert_eq!(draft.slots[0].start, "08:30");
        assert_eq!(draft.operator, "gt");
        assert_eq!(draft.accent, "#3F521F");
        assert_eq!(draft.to_def().unwrap(), d);
    }

    #[test]
    fn draft_edits_become_the_state() {
        let d = ScreenStateDef::from_json(FILE).unwrap();
        let mut draft = Draft::from_def(&d);
        draft.when = When::Schedule;
        draft.slots[0].days.insert(Weekday::Sunday);
        draft.slots[0].end = "02:00".into();
        draft.style = None;
        draft.accent = "#00c853".into();
        draft.priority = " 7 ".into();
        draft.display = DisplayMode::OverlayLeft;
        let out = draft.to_def().unwrap();
        assert_eq!(out.id, "travail");
        assert_eq!(out.apps, vec!["a.desktop".to_string()]);
        assert_eq!(out.priority, 7);
        assert_eq!(out.launcher_style, None);
        assert_eq!(out.accent_color, Some(0xFF00C853));
        assert_eq!(out.display_mode, DisplayMode::OverlayLeft);
        let StateTrigger::Scheduled(s) = out.trigger() else {
            panic!("planning attendu")
        };
        // Passe minuit : dimanche soir, et lundi matin.
        assert!(s.is_open(Weekday::Sunday, 23 * 60));
        assert!(s.is_open(Weekday::Monday, 60));
    }

    #[test]
    fn draft_errors_say_what_to_fix() {
        let mut draft = Draft::new_state();
        draft.name = " ".into();
        assert!(draft.to_def().unwrap_err().contains("nom"));
        draft.name = "Sport".into();
        draft.priority = "haute".into();
        assert!(draft.to_def().unwrap_err().contains("priorité"));
        draft.priority = "1".into();
        draft.accent = "vert".into();
        assert!(draft.to_def().unwrap_err().contains("couleur"));
        draft.accent.clear();
        draft.when = When::Schedule;
        assert!(draft.to_def().unwrap_err().contains("créneau"));
        draft.slots.push(SlotDraft {
            days: BTreeSet::new(),
            start: "9:00".into(),
            end: "10:00".into(),
        });
        assert!(draft.to_def().unwrap_err().contains("jour"));
        draft.slots[0].days.insert(Weekday::Monday);
        assert!(draft.to_def().unwrap_err().contains("HH:MM"));
        // La frise montre déjà ce qui est lisible : rien ici.
        assert_eq!(draft.preview_schedule(), Some(Schedule::default()));
        draft.slots[0].start = "09:00".into();
        assert!(draft.to_def().is_ok());
        draft.when = When::Condition;
        assert!(draft.to_def().unwrap_err().contains("widget"));
    }

    #[test]
    fn unreadable_trigger_is_kept_until_replaced() {
        let d = ScreenStateDef::from_json(r#"{"id":"x","name":"X","trigger":{"type":"lune"}}"#)
            .unwrap();
        let mut draft = Draft::from_def(&d);
        assert!(draft.unreadable.is_some());
        assert_eq!(draft.to_def().unwrap().trigger, d.trigger);
        draft.when = When::Manual;
        draft.unreadable = Some("x".into());
        draft.when = When::Condition;
        draft.widget = "w".into();
        draft.field = "f".into();
        assert_eq!(
            draft.to_def().unwrap().trigger(),
            StateTrigger::Api(ApiCondition {
                widget_id: "w".into(),
                field: "f".into(),
                operator: "eq".into(),
                value: String::new(),
            })
        );
    }
}
