//! Pastille d'état dans la barre de COSMIC (SS1, LNX-72) : un applet de `cosmic-panel` qui
//! montre l'état actif (point de sa couleur et nom) et ouvre la liste des états : l'actif (pause,
//! désactiver), ceux en pause (reprendre, retirer) et les autres (activer).

use std::time::Duration;

use cosmic::app::{Core, Task};
use cosmic::iced::window::Id;
use cosmic::iced::{Alignment, Background, Border, Length, Rectangle, Subscription};
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget::{self, button, container, text};
use cosmic::{Element, iced};
use phasma_core::states::{
    self, ActivationSource, DeactivationReason, EngineCommand, EngineState, ScreenStateDef,
    Transition,
};
use phasma_core::style::StyleSettings;

use crate::look;
use crate::{ReloadEngineFn, ReloadStatesFn, ReloadStyleFn, SaveEngineFn};

/// Ce que le shell donne à l'applet.
pub struct AppletFlags {
    pub states: Vec<ScreenStateDef>,
    pub engine: EngineState,
    pub save_engine: SaveEngineFn,
    pub reload_engine: ReloadEngineFn,
    pub reload_states: ReloadStatesFn,
    pub style: StyleSettings,
    pub reload_style: ReloadStyleFn,
}

pub fn run(flags: AppletFlags) -> Result<(), String> {
    cosmic::applet::run::<StateApplet>(flags).map_err(|e| e.to_string())
}

struct StateApplet {
    core: Core,
    popup: Option<Id>,
    flags: AppletFlags,
    error: Option<String>,
}

#[derive(Debug, Clone)]
enum Message {
    PopupClosed(Id),
    Surface(cosmic::surface::Action<Message>),
    Cmd(EngineCommand),
    Tick,
}

/// Ligne de la liste : ce que l'utilisateur peut faire d'un état.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Active(String),
    Suspended(String),
    Available(String),
}

/// Lignes de la liste, dans l'ordre : l'actif, ceux en pause (le plus récent d'abord), les
/// autres par priorité décroissante puis par nom.
pub fn rows(states: &[ScreenStateDef], engine: &EngineState) -> Vec<Row> {
    let known = |id: &str| states.iter().any(|d| d.id == id);
    let mut out = Vec::new();
    if let Some(a) = engine.active.as_ref().filter(|a| known(&a.state_id)) {
        out.push(Row::Active(a.state_id.clone()));
    }
    out.extend(
        engine
            .suspended
            .iter()
            .rev()
            .filter(|s| known(&s.state_id))
            .map(|s| Row::Suspended(s.state_id.clone())),
    );
    let mut others: Vec<&ScreenStateDef> = states
        .iter()
        .filter(|d| {
            engine.active.as_ref().is_none_or(|a| a.state_id != d.id) && !engine.is_suspended(&d.id)
        })
        .collect();
    others.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.name.cmp(&b.name)));
    out.extend(others.into_iter().map(|d| Row::Available(d.id.clone())));
    out
}

/// Applique une commande de la liste à l'état du moteur et l'enregistre ; renvoie l'erreur à
/// montrer, s'il y en a une. L'état est d'abord relu sur disque : l'accueil ou
/// `phasma-shell state …` a pu le changer depuis la dernière relecture (toutes les 2 s), et la
/// commande ne doit pas écraser ce changement.
fn run_command(
    engine: &mut EngineState,
    reload: &ReloadEngineFn,
    save: &SaveEngineFn,
    cmd: &EngineCommand,
    now: i64,
) -> Option<String> {
    if let Some(fresh) = reload() {
        *engine = fresh;
    }
    match states::reduce(engine, cmd, now) {
        Transition::Applied(next) => match save(&next) {
            Ok(()) => {
                *engine = next;
                None
            }
            Err(e) => Some(format!("non enregistré : {e}")),
        },
        Transition::Unchanged => None,
        Transition::Rejected(r) => Some(format!("refusé : {r:?}")),
    }
}

impl StateApplet {
    fn state(&self, id: &str) -> Option<&ScreenStateDef> {
        self.flags.states.iter().find(|d| d.id == id)
    }

    fn command(&mut self, cmd: &EngineCommand) {
        let flags = &mut self.flags;
        self.error = run_command(
            &mut flags.engine,
            &flags.reload_engine,
            &flags.save_engine,
            cmd,
            crate::app::epoch_ms(),
        );
    }

    fn list(&self) -> Element<'_, Message> {
        let look = self.flags.style.look_for(phasma_core::style::shown_state(
            &self.flags.engine,
            &self.flags.states,
        ));
        let mut col = widget::column::with_capacity(8)
            .spacing(8)
            .padding(12)
            .push(
                text("Screen States")
                    .size(16)
                    .font(look::display_font(look.typeface, true)),
            );
        let all = rows(&self.flags.states, &self.flags.engine);
        if all.is_empty() {
            col = col.push(text("Aucun état installé (phasma-shell state-add)").size(13));
        }
        for row in all {
            let (id, status, buttons): (&str, &str, Vec<Element<'_, Message>>) = match &row {
                Row::Active(id) => (
                    id,
                    "actif",
                    vec![
                        button::standard("Pause")
                            .on_press(Message::Cmd(EngineCommand::SuspendActive))
                            .into(),
                        button::destructive("Désactiver")
                            .on_press(Message::Cmd(EngineCommand::Deactivate(
                                DeactivationReason::Manual,
                            )))
                            .into(),
                    ],
                ),
                Row::Suspended(id) => {
                    let auto = self.state(id).is_some_and(|d| d.trigger().is_automatic());
                    (
                        id,
                        "en pause",
                        vec![
                            button::suggested("Reprendre")
                                .on_press(Message::Cmd(EngineCommand::Resume {
                                    state_id: id.clone(),
                                    ends_with_event: auto,
                                }))
                                .into(),
                            button::standard("Retirer")
                                .on_press(Message::Cmd(EngineCommand::DismissSuspended(id.clone())))
                                .into(),
                        ],
                    )
                }
                Row::Available(id) => (
                    id,
                    "",
                    vec![
                        button::standard("Activer")
                            .on_press(Message::Cmd(EngineCommand::Activate {
                                state_id: id.clone(),
                                source: ActivationSource::User,
                                ends_with_event: false,
                            }))
                            .into(),
                    ],
                ),
            };
            let Some(d) = self.state(id) else { continue };
            let color = d.accent().unwrap_or_else(|| {
                StyleSettings {
                    style: d.launcher_style().unwrap_or(self.flags.style.style),
                    ..self.flags.style.clone()
                }
                .look()
                .accent
            });
            let mut name = widget::column::with_capacity(2).push(text(d.name.clone()).size(14));
            if !status.is_empty() {
                name = name.push(text(status).size(11));
            }
            col = col.push(
                widget::row::with_children(
                    [dot(color, 10.0), name.width(Length::Fill).into()]
                        .into_iter()
                        .chain(buttons)
                        .collect::<Vec<_>>(),
                )
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        if let Some(e) = &self.error {
            col = col.push(text(e.clone()).size(11));
        }
        container(col).width(Length::Fixed(380.0)).into()
    }
}

/// Point de couleur.
fn dot<'a>(c: phasma_core::style::Rgba, size: f32) -> Element<'a, Message> {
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

impl cosmic::Application for StateApplet {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = AppletFlags;
    type Message = Message;
    const APP_ID: &'static str = "fr.phasma.StateApplet";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, flags: AppletFlags) -> (Self, Task<Message>) {
        (
            Self {
                core,
                popup: None,
                flags,
                error: None,
            },
            Task::none(),
        )
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::time::every(Duration::from_secs(2)).map(|_| Message::Tick)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
            }
            Message::Surface(a) => return cosmic::task::message(cosmic::Action::Surface(a)),
            Message::Cmd(cmd) => self.command(&cmd),
            Message::Tick => {
                if let Some(s) = (self.flags.reload_states)() {
                    self.flags.states = s;
                }
                if let Some(e) = (self.flags.reload_engine)() {
                    self.flags.engine = e;
                }
                if let Some(s) = (self.flags.reload_style)() {
                    self.flags.style = s;
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let shown = phasma_core::style::shown_state(&self.flags.engine, &self.flags.states);
        let look = self.flags.style.look_for(shown);
        let label = shown.map_or_else(|| "PHASMA".to_string(), |d| d.name.clone());
        let color = look.state_color.unwrap_or(look.accent);
        let content =
            widget::row::with_children(vec![dot(color, 8.0), text(label).size(13).into()])
                .spacing(6)
                .align_y(Alignment::Center);
        let have_popup = self.popup;
        let btn = button::custom(content)
            .class(cosmic::theme::Button::AppletIcon)
            .padding([4, 10])
            .on_press_with_rectangle(move |offset, bounds| {
                if let Some(id) = have_popup {
                    return Message::Surface(destroy_popup(id));
                }
                Message::Surface(app_popup::<StateApplet>(
                    |_| Default::default(),
                    move |state: &mut StateApplet| {
                        let new_id = Id::unique();
                        state.popup = Some(new_id);
                        let mut settings = state.core.applet.get_popup_settings(
                            state.core.main_window_id().unwrap_or(Id::NONE),
                            new_id,
                            None,
                            None,
                            None,
                        );
                        settings.positioner.anchor_rect = Rectangle {
                            x: (bounds.x - offset.x) as i32,
                            y: (bounds.y - offset.y) as i32,
                            width: bounds.width as i32,
                            height: bounds.height as i32,
                        };
                        settings
                    },
                    Some(Box::new(|state: &StateApplet| {
                        Element::from(state.core.applet.popup_container(state.list()))
                            .map(cosmic::Action::App)
                    })),
                ))
            });
        self.core.applet.autosize_window(btn).into()
    }

    fn view_window(&self, _id: Id) -> Element<'_, Message> {
        widget::Space::new().into()
    }

    fn style(&self) -> Option<iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(id: &str, priority: i32) -> ScreenStateDef {
        ScreenStateDef::from_json(&format!(
            r#"{{"id":"{id}","name":"{id}","priority":{priority}}}"#
        ))
        .unwrap()
    }

    #[test]
    fn list_order() {
        let states = vec![
            def("b", 1),
            def("a", 1),
            def("haut", 9),
            def("actif", 0),
            def("pause", 0),
        ];
        let mut engine = EngineState::default();
        for cmd in [
            EngineCommand::Activate {
                state_id: "pause".into(),
                source: ActivationSource::User,
                ends_with_event: false,
            },
            EngineCommand::SuspendActive,
            EngineCommand::Activate {
                state_id: "actif".into(),
                source: ActivationSource::User,
                ends_with_event: false,
            },
        ] {
            if let Transition::Applied(e) = states::reduce(&engine, &cmd, 1) {
                engine = e;
            }
        }
        assert_eq!(
            rows(&states, &engine),
            vec![
                Row::Active("actif".into()),
                Row::Suspended("pause".into()),
                Row::Available("haut".into()),
                Row::Available("a".into()),
                Row::Available("b".into()),
            ]
        );
        assert_eq!(rows(&[], &engine), vec![], "état inconnu : rien");
    }
    #[test]
    fn command_starts_from_the_engine_on_disk() {
        use std::sync::{Arc, Mutex};
        // Sur disque, « b » vient d'être activé par l'accueil ; l'applet ne l'a pas encore relu.
        let activate = |id: &str| EngineCommand::Activate {
            state_id: id.into(),
            source: ActivationSource::User,
            ends_with_event: false,
        };
        let Transition::Applied(on_disk) =
            states::reduce(&EngineState::default(), &activate("b"), 1)
        else {
            panic!()
        };
        let disk = Arc::new(Mutex::new(Some(on_disk)));
        let d = Arc::clone(&disk);
        let reload: ReloadEngineFn = Arc::new(move || d.lock().unwrap().take());
        let saved = Arc::new(Mutex::new(None));
        let s = Arc::clone(&saved);
        let save: SaveEngineFn = Arc::new(move |e| {
            *s.lock().unwrap() = Some(e.clone());
            Ok(())
        });
        let mut stale = EngineState::default();
        // Pause depuis la pastille : elle porte sur « b », pas sur l'état périmé (aucun actif).
        let err = run_command(&mut stale, &reload, &save, &EngineCommand::SuspendActive, 2);
        assert_eq!(err, None);
        let written = saved.lock().unwrap().clone().expect("écrit");
        assert!(written.is_suspended("b"), "{written:?}");
        assert_eq!(stale, written);
    }
}
