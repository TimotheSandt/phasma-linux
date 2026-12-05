//! Moteur des Screen States (LNX-40), porté de l'app Android (v0.10, `screenstates/`) :
//! - déclencheurs (`StateTrigger`) au même format JSON que `ScreenStateEntity.triggerJson` ;
//! - créneaux horaires (`Schedule::is_open`) ;
//! - signaux bruts et anti-rebond (`signal`, `TriggerDebouncer`) ;
//! - transitions pures (`reduce`, comme `ScreenStateMachine`) et décisions de l'évaluateur
//!   (`decide`, comme `TriggerDecider`).
//!
//! Pur : l'heure locale (jour et minute), l'instant (ms) et les valeurs des widgets sont donnés par
//! l'appelant. Les règles des conditions sont celles d'Android (Q-16) : voir
//! `crate::trigger::evaluate_value`.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::trigger::evaluate_value;

/// Jour de la semaine, noms anglais en capitales comme `java.time.DayOfWeek`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Monday => "MONDAY",
            Self::Tuesday => "TUESDAY",
            Self::Wednesday => "WEDNESDAY",
            Self::Thursday => "THURSDAY",
            Self::Friday => "FRIDAY",
            Self::Saturday => "SATURDAY",
            Self::Sunday => "SUNDAY",
        }
    }

    /// Lit un nom de jour, sans tenir compte de la casse (comme `valueOf(s.uppercase())`).
    pub fn parse(s: &str) -> Option<Self> {
        let up = s.to_uppercase();
        Self::ALL.into_iter().find(|d| d.name() == up)
    }

    /// Lundi = 0 … dimanche = 6.
    pub fn from_index(i: u32) -> Self {
        Self::ALL[(i % 7) as usize]
    }

    pub fn previous(self) -> Self {
        Self::from_index(self as u32 + 6)
    }
}

pub const MINUTES_PER_DAY: u16 = 24 * 60;

/// Créneau hebdomadaire : de `start` (inclus) à `end` (exclu), en minutes depuis minuit. Si
/// `end <= start`, le créneau passe minuit et finit le lendemain ; `start == end` : 24 h.
/// `days` : les jours où le créneau **commence**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSlot {
    pub days: BTreeSet<Weekday>,
    pub start: u16,
    pub end: u16,
}

/// Créneaux de la semaine (heure locale). Vide : jamais ouvert.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Schedule {
    pub slots: Vec<TimeSlot>,
}

impl Schedule {
    /// Ouvert le jour `day` à la minute `minute` (0..1440) ?
    pub fn is_open(&self, day: Weekday, minute: u16) -> bool {
        let yesterday = day.previous();
        self.slots.iter().any(|s| {
            if s.start == s.end {
                s.days.contains(&day)
            } else if s.start < s.end {
                s.days.contains(&day) && minute >= s.start && minute < s.end
            } else {
                // Passe minuit : le soir le jour de début, le matin le lendemain.
                (s.days.contains(&day) && minute >= s.start)
                    || (s.days.contains(&yesterday) && minute < s.end)
            }
        })
    }
}

impl Schedule {
    /// Plages ouvertes le jour `day`, en minutes `[début, fin)` dans la journée (0 à 1440),
    /// triées et fusionnées : la frise de l'éditeur. Un créneau qui passe minuit compte le soir
    /// de son jour et le matin du lendemain.
    pub fn day_segments(&self, day: Weekday) -> Vec<(u16, u16)> {
        let yesterday = day.previous();
        let mut parts: Vec<(u16, u16)> = Vec::new();
        for s in &self.slots {
            if s.start == s.end {
                if s.days.contains(&day) {
                    parts.push((0, MINUTES_PER_DAY));
                }
            } else if s.start < s.end {
                if s.days.contains(&day) {
                    parts.push((s.start, s.end));
                }
            } else {
                if s.days.contains(&day) {
                    parts.push((s.start, MINUTES_PER_DAY));
                }
                if s.days.contains(&yesterday) && s.end > 0 {
                    parts.push((0, s.end));
                }
            }
        }
        parts.sort_unstable();
        let mut out: Vec<(u16, u16)> = Vec::new();
        for (a, b) in parts {
            match out.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => out.push((a, b)),
            }
        }
        out
    }
}

/// Condition sur un champ d'un widget JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiCondition {
    pub widget_id: String,
    pub field: String,
    pub operator: String,
    pub value: String,
}

/// Ce qui active un Screen State.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateTrigger {
    /// Seul l'utilisateur l'active ou le désactive (aussi le sens de `{}`).
    Manual,
    Api(ApiCondition),
    Scheduled(Schedule),
    /// Le créneau ouvre une fenêtre, la condition confirme.
    Combined(Schedule, ApiCondition),
    /// JSON illisible : jamais évalué (comme `Manual`), gardé pour l'éditeur.
    Invalid(String),
}

/// Opérateurs des conditions (ceux d'Android).
pub const OPERATORS: [&str; 4] = ["eq", "gt", "lt", "contains"];

impl StateTrigger {
    pub fn is_automatic(&self) -> bool {
        matches!(self, Self::Api(_) | Self::Scheduled(_) | Self::Combined(..))
    }

    pub fn schedule(&self) -> Option<&Schedule> {
        match self {
            Self::Scheduled(s) | Self::Combined(s, _) => Some(s),
            _ => None,
        }
    }

    /// Lit le JSON d'Android (`{"type":"api","condition":{…}}`…). Toute erreur donne `Invalid`.
    pub fn decode(json: &str) -> Self {
        let text = if json.trim().is_empty() { "{}" } else { json };
        match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(obj)) => Self::from_object(&obj).unwrap_or_else(Self::Invalid),
            Ok(_) => Self::Invalid("not a JSON object".into()),
            Err(e) => Self::Invalid(e.to_string()),
        }
    }

    /// Lit un déclencheur déjà décodé en JSON.
    pub fn from_value(v: &Value) -> Self {
        match v {
            Value::Object(obj) => Self::from_object(obj).unwrap_or_else(Self::Invalid),
            _ => Self::Invalid("not a JSON object".into()),
        }
    }

    fn from_object(obj: &Map<String, Value>) -> Result<Self, String> {
        match obj.get("type").and_then(primitive_string) {
            None if obj.is_empty() => Ok(Self::Manual),
            None => Err("missing type".into()),
            Some(t) => match t.as_str() {
                "manual" => Ok(Self::Manual),
                "api" => Ok(Self::Api(condition(obj)?)),
                "schedule" => Ok(Self::Scheduled(schedule(obj)?)),
                "combined" => Ok(Self::Combined(schedule(obj)?, condition(obj)?)),
                other => Err(format!("unknown type: {other}")),
            },
        }
    }

    /// Forme JSON (même que `StateTriggerCodec.encode`). Un déclencheur invalide ne s'écrit pas.
    pub fn to_value(&self) -> Result<Value, String> {
        let mut o = Map::new();
        match self {
            Self::Manual => {
                o.insert("type".into(), "manual".into());
            }
            Self::Api(c) => {
                o.insert("type".into(), "api".into());
                o.insert("condition".into(), condition_value(c));
            }
            Self::Scheduled(s) => {
                o.insert("type".into(), "schedule".into());
                o.insert("slots".into(), schedule_value(s));
            }
            Self::Combined(s, c) => {
                o.insert("type".into(), "combined".into());
                o.insert("slots".into(), schedule_value(s));
                o.insert("condition".into(), condition_value(c));
            }
            Self::Invalid(r) => return Err(format!("cannot store an invalid trigger: {r}")),
        }
        Ok(Value::Object(o))
    }

    pub fn encode(&self) -> Result<String, String> {
        self.to_value().map(|v| v.to_string())
    }
}

/// Une chaîne JSON, ou un nombre ou un booléen lu comme texte (comme `asString` de Gson).
fn primitive_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn condition(obj: &Map<String, Value>) -> Result<ApiCondition, String> {
    let c = obj
        .get("condition")
        .and_then(Value::as_object)
        .ok_or("missing condition")?;
    let get = |k: &str| c.get(k).and_then(primitive_string);
    let operator = get("operator").ok_or("missing operator")?;
    if !OPERATORS.contains(&operator.as_str()) {
        return Err(format!("unsupported operator: {operator}"));
    }
    let non_blank = |k: &'static str| {
        get(k)
            .filter(|s| !s.trim().is_empty())
            .ok_or(format!("missing {k}"))
    };
    Ok(ApiCondition {
        widget_id: non_blank("widgetId")?,
        field: non_blank("field")?,
        operator,
        value: get("value").ok_or("missing value")?,
    })
}

/// Heure `HH:mm` en minutes depuis minuit (même règle que les créneaux d'Android).
pub fn parse_time(text: &str) -> Result<u16, String> {
    minutes(Some(text.to_owned()))
}

/// Minutes depuis minuit en `HH:mm` (forme des créneaux).
pub fn format_time(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60 % 24, minute % 60)
}

fn minutes(text: Option<String>) -> Result<u16, String> {
    let t = text.ok_or("missing time")?;
    let b = t.as_bytes();
    let ok = b.len() == 5 && b[2] == b':' && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit());
    if !ok {
        return Err(format!("time must be HH:mm: {t}"));
    }
    let h: u16 = t[..2]
        .parse()
        .map_err(|_| format!("time must be HH:mm: {t}"))?;
    let m: u16 = t[3..]
        .parse()
        .map_err(|_| format!("time must be HH:mm: {t}"))?;
    if h >= 24 || m >= 60 {
        return Err(format!("time out of range: {t}"));
    }
    Ok(h * 60 + m)
}

fn schedule(obj: &Map<String, Value>) -> Result<Schedule, String> {
    let slots = obj
        .get("slots")
        .and_then(Value::as_array)
        .ok_or("missing slots")?;
    let mut out = Vec::new();
    for e in slots {
        let slot = e.as_object().ok_or("slot is not an object")?;
        let days = slot
            .get("days")
            .and_then(Value::as_array)
            .ok_or("missing days")?;
        let mut set = BTreeSet::new();
        for d in days {
            let name = primitive_string(d).ok_or("day is not a string")?;
            set.insert(Weekday::parse(&name).ok_or(format!("unknown day: {name}"))?);
        }
        out.push(TimeSlot {
            days: set,
            start: minutes(slot.get("start").and_then(primitive_string))?,
            end: minutes(slot.get("end").and_then(primitive_string))?,
        });
    }
    Ok(Schedule { slots: out })
}

fn condition_value(c: &ApiCondition) -> Value {
    serde_json::json!({
        "widgetId": c.widget_id,
        "field": c.field,
        "operator": c.operator,
        "value": c.value,
    })
}

fn schedule_value(s: &Schedule) -> Value {
    let time = |m: u16| format!("{:02}:{:02}", m / 60, m % 60);
    Value::Array(
        s.slots
            .iter()
            .map(|slot| {
                serde_json::json!({
                    "days": slot.days.iter().map(|d| d.name()).collect::<Vec<_>>(),
                    "start": time(slot.start),
                    "end": time(slot.end),
                })
            })
            .collect(),
    )
}

/// Valeurs lues dans les widgets : id du widget → id du champ → valeur (`None` : JSON null).
pub type WidgetValues = HashMap<String, HashMap<String, Option<String>>>;

/// Une condition contre les valeurs de tous les widgets.
pub fn condition_met(c: &ApiCondition, values: &WidgetValues) -> bool {
    let actual = values
        .get(&c.widget_id)
        .and_then(|w| w.get(&c.field))
        .and_then(Option::as_deref);
    evaluate_value(&c.operator, actual, &c.value)
}

/// État brut d'un déclencheur : `met` pour tout le déclencheur, `window_open` pour son créneau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawSignal {
    pub met: bool,
    pub window_open: Option<bool>,
}

/// État brut (sans anti-rebond) au jour `day`, minute `minute` ; `None` pour un déclencheur que
/// l'évaluateur ignore (manuel, invalide).
pub fn signal(
    trigger: &StateTrigger,
    values: &WidgetValues,
    day: Weekday,
    minute: u16,
) -> Option<RawSignal> {
    match trigger {
        StateTrigger::Api(c) => Some(RawSignal {
            met: condition_met(c, values),
            window_open: None,
        }),
        StateTrigger::Scheduled(s) => {
            let open = s.is_open(day, minute);
            Some(RawSignal {
                met: open,
                window_open: Some(open),
            })
        }
        StateTrigger::Combined(s, c) => {
            let open = s.is_open(day, minute);
            Some(RawSignal {
                met: open && condition_met(c, values),
                window_open: Some(open),
            })
        }
        StateTrigger::Manual | StateTrigger::Invalid(_) => None,
    }
}

/// État d'un déclencheur après anti-rebond : `met` une fois la valeur brute tenue pendant le délai
/// (`None` jusque-là), `since` = depuis quand (ms), `window_open` = créneau brut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerSignal {
    pub met: Option<bool>,
    pub since: i64,
    pub window_open: Option<bool>,
}

struct Track {
    trigger: StateTrigger,
    raw: bool,
    raw_since: i64,
    stable: Option<bool>,
    stable_since: i64,
}

/// Anti-rebond : une valeur brute doit tenir `debounce_ms` avant de compter.
pub struct TriggerDebouncer {
    debounce_ms: i64,
    tracks: HashMap<String, Track>,
}

impl TriggerDebouncer {
    /// Délais d'Android : 30 s d'anti-rebond, réévaluation toutes les 30 s, 30 min de grâce avant
    /// de retirer un état suspendu dont l'évènement est fini.
    pub const DEBOUNCE_MS: i64 = 30_000;
    pub const TICK_MS: i64 = 30_000;
    pub const SUSPENDED_END_GRACE_MS: i64 = 30 * 60_000;

    pub fn new(debounce_ms: i64) -> Self {
        Self {
            debounce_ms,
            tracks: HashMap::new(),
        }
    }

    pub fn update(
        &mut self,
        state_id: &str,
        trigger: &StateTrigger,
        raw: Option<RawSignal>,
        now: i64,
    ) -> Option<TriggerSignal> {
        let Some(raw) = raw else {
            self.tracks.remove(state_id);
            return None;
        };
        // Un déclencheur modifié repart de zéro.
        if self
            .tracks
            .get(state_id)
            .is_some_and(|t| &t.trigger != trigger)
        {
            self.tracks.remove(state_id);
        }
        let track = self.tracks.entry(state_id.to_string()).or_insert(Track {
            trigger: trigger.clone(),
            raw: raw.met,
            raw_since: now,
            stable: None,
            stable_since: now,
        });
        if track.raw != raw.met {
            track.raw = raw.met;
            track.raw_since = now;
        }
        if track.stable != Some(track.raw) && now - track.raw_since >= self.debounce_ms {
            track.stable = Some(track.raw);
            track.stable_since = track.raw_since;
        }
        Some(TriggerSignal {
            met: track.stable,
            since: track.stable_since,
            window_open: raw.window_open,
        })
    }

    /// Oublie les états qui n'existent plus.
    pub fn retain(&mut self, ids: &BTreeSet<String>) {
        self.tracks.retain(|k, _| ids.contains(k));
    }
}

/// Qui a activé l'état courant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ActivationSource {
    /// L'utilisateur : l'évaluateur ne le remplace jamais.
    User,
    /// L'évaluateur : un déclencheur plus prioritaire peut le remplacer.
    Trigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeactivationReason {
    /// « Désactiver définitivement » : pas réactivé tant que la condition reste vraie.
    Manual,
    /// « Désactiver temporairement » : part dans la pile de gauche.
    Suspended,
    /// La condition n'est plus remplie (refusé si l'état ne suit pas son évènement).
    ConditionLost,
    /// L'état a été supprimé.
    StateRemoved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveState {
    pub state_id: String,
    pub source: ActivationSource,
    /// L'évaluateur le désactive quand son déclencheur s'arrête.
    pub ends_with_event: bool,
    pub activated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspendedState {
    pub state_id: String,
    pub suspended_at: i64,
    /// Faux pendant que l'évènement est interrompu ; son retour à vrai allume le badge.
    pub event_still_active: bool,
}

/// État du moteur. `suspended` : le plus ancien d'abord (le dernier est juste à gauche de
/// l'accueil). `dismissed` : états éteints par l'utilisateur pendant que leur déclencheur était
/// rempli ; pas réactivés tant qu'il ne redevient pas faux.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EngineState {
    pub active: Option<ActiveState>,
    pub suspended: Vec<SuspendedState>,
    pub dismissed: BTreeSet<String>,
}

impl EngineState {
    pub fn is_suspended(&self, id: &str) -> bool {
        self.suspended.iter().any(|s| s.state_id == id)
    }

    fn pushed(&self, id: &str, now: i64) -> Vec<SuspendedState> {
        let mut v: Vec<SuspendedState> = self
            .suspended
            .iter()
            .filter(|s| s.state_id != id)
            .cloned()
            .collect();
        v.push(SuspendedState {
            state_id: id.to_string(),
            suspended_at: now,
            event_still_active: true,
        });
        v
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineCommand {
    /// `ends_with_event` est ignoré pour un déclencheur (toujours vrai).
    Activate {
        state_id: String,
        source: ActivationSource,
        ends_with_event: bool,
    },
    Deactivate(DeactivationReason),
    SuspendActive,
    /// Depuis la page de gauche : l'état redevient actif ; l'actif courant est suspendu.
    Resume {
        state_id: String,
        ends_with_event: bool,
    },
    DismissSuspended(String),
    /// L'évènement d'un état suspendu est fini : sa page disparaît.
    EndSuspended(String),
    SetEventStillActive(String, bool),
    ClearDismissed(String),
    /// N'applique la commande que si l'actif est toujours `expected` (`None` : aucun).
    IfActive(Option<String>, Box<EngineCommand>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    NoActiveState,
    AlreadyActive,
    NotSuspended,
    UserActivationWins,
    StateSuspended,
    StateDismissed,
    StaleSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transition {
    Applied(EngineState),
    Unchanged,
    Rejected(Rejection),
}

/// Transitions pures du moteur. `now` : instant en ms.
pub fn reduce(state: &EngineState, command: &EngineCommand, now: i64) -> Transition {
    use EngineCommand as C;
    match command {
        C::Activate {
            state_id,
            source,
            ends_with_event,
        } => activate(state, state_id, *source, *ends_with_event, now),
        C::Deactivate(reason) => deactivate(state, *reason, now),
        C::SuspendActive => suspend_active(state, now),
        C::Resume {
            state_id,
            ends_with_event,
        } => resume(state, state_id, *ends_with_event, now),
        C::DismissSuspended(id) => remove_suspended(state, id, true),
        C::EndSuspended(id) => remove_suspended(state, id, false),
        C::SetEventStillActive(id, active) => set_event_still_active(state, id, *active),
        C::IfActive(expected, inner) => {
            if state.active.as_ref().map(|a| &a.state_id) != expected.as_ref() {
                Transition::Rejected(Rejection::StaleSnapshot)
            } else {
                reduce(state, inner, now)
            }
        }
        C::ClearDismissed(id) => {
            if state.dismissed.contains(id) {
                let mut s = state.clone();
                s.dismissed.remove(id);
                Transition::Applied(s)
            } else {
                Transition::Unchanged
            }
        }
    }
}

fn activate(
    state: &EngineState,
    id: &str,
    source: ActivationSource,
    ends_with_event: bool,
    now: i64,
) -> Transition {
    if state.active.as_ref().is_some_and(|a| a.state_id == id) {
        return Transition::Rejected(Rejection::AlreadyActive);
    }
    let by_trigger = source == ActivationSource::Trigger;
    if by_trigger {
        if state.dismissed.contains(id) {
            return Transition::Rejected(Rejection::StateDismissed);
        }
        if state.is_suspended(id) {
            return Transition::Rejected(Rejection::StateSuspended);
        }
        if state
            .active
            .as_ref()
            .is_some_and(|a| a.source == ActivationSource::User)
        {
            return Transition::Rejected(Rejection::UserActivationWins);
        }
    }
    // L'actif précédent est remplacé, pas suspendu. Une activation par l'utilisateur sort l'état
    // de la pile et lève son refus.
    let mut s = state.clone();
    s.active = Some(ActiveState {
        state_id: id.to_string(),
        source,
        ends_with_event: by_trigger || ends_with_event,
        activated_at: now,
    });
    if !by_trigger {
        s.suspended.retain(|e| e.state_id != id);
        s.dismissed.remove(id);
    }
    Transition::Applied(s)
}

fn deactivate(state: &EngineState, reason: DeactivationReason, now: i64) -> Transition {
    let Some(active) = &state.active else {
        return Transition::Rejected(Rejection::NoActiveState);
    };
    let mut s = state.clone();
    match reason {
        DeactivationReason::Suspended => return suspend_active(state, now),
        DeactivationReason::ConditionLost => {
            if !active.ends_with_event {
                return Transition::Rejected(Rejection::UserActivationWins);
            }
        }
        DeactivationReason::Manual => {
            s.dismissed.insert(active.state_id.clone());
        }
        DeactivationReason::StateRemoved => {}
    }
    s.active = None;
    Transition::Applied(s)
}

fn suspend_active(state: &EngineState, now: i64) -> Transition {
    let Some(active) = &state.active else {
        return Transition::Rejected(Rejection::NoActiveState);
    };
    let mut s = state.clone();
    s.suspended = state.pushed(&active.state_id, now);
    s.active = None;
    Transition::Applied(s)
}

fn resume(state: &EngineState, id: &str, ends_with_event: bool, now: i64) -> Transition {
    if !state.is_suspended(id) {
        return Transition::Rejected(Rejection::NotSuspended);
    }
    let mut remaining = state.clone();
    remaining.suspended.retain(|e| e.state_id != id);
    let stack = match &state.active {
        Some(a) => remaining.pushed(&a.state_id, now),
        None => remaining.suspended.clone(),
    };
    let mut dismissed = state.dismissed.clone();
    dismissed.remove(id);
    Transition::Applied(EngineState {
        active: Some(ActiveState {
            state_id: id.to_string(),
            source: ActivationSource::User,
            ends_with_event,
            activated_at: now,
        }),
        suspended: stack,
        dismissed,
    })
}

fn remove_suspended(state: &EngineState, id: &str, dismiss: bool) -> Transition {
    if !state.is_suspended(id) {
        return Transition::Rejected(Rejection::NotSuspended);
    }
    let mut s = state.clone();
    s.suspended.retain(|e| e.state_id != id);
    if dismiss {
        s.dismissed.insert(id.to_string());
    }
    Transition::Applied(s)
}

fn set_event_still_active(state: &EngineState, id: &str, active: bool) -> Transition {
    let Some(entry) = state.suspended.iter().find(|e| e.state_id == id) else {
        return Transition::Rejected(Rejection::NotSuspended);
    };
    if entry.event_still_active == active {
        return Transition::Unchanged;
    }
    let mut s = state.clone();
    for e in &mut s.suspended {
        if e.state_id == id {
            e.event_still_active = active;
        }
    }
    Transition::Applied(s)
}

/// Ce que l'évaluateur sait d'un état : identifiant, déclencheur, priorité.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateRule {
    pub id: String,
    pub trigger: StateTrigger,
    pub priority: i32,
}

/// Décisions de l'évaluateur, dans l'ordre. Chaque commande est revérifiée par `reduce` ; celles
/// qui changent l'actif sont dans `IfActive` (une action de l'utilisateur entre-temps gagne).
pub fn decide(
    states: &[StateRule],
    signals: &HashMap<String, TriggerSignal>,
    engine: &EngineState,
    now: i64,
    suspended_end_grace_ms: i64,
) -> Vec<EngineCommand> {
    use EngineCommand as C;
    let by_id: HashMap<&str, &StateRule> = states.iter().map(|s| (s.id.as_str(), s)).collect();
    let met = |id: &str| signals.get(id).and_then(|s| s.met);
    let mut commands = Vec::new();

    // 1. L'actif : supprimé, ou son évènement est fini.
    let mut active = engine.active.clone();
    if let Some(a) = &active {
        if !by_id.contains_key(a.state_id.as_str()) {
            commands.push(C::IfActive(
                Some(a.state_id.clone()),
                Box::new(C::Deactivate(DeactivationReason::StateRemoved)),
            ));
            active = None;
        } else if a.ends_with_event && met(&a.state_id) == Some(false) {
            commands.push(C::IfActive(
                Some(a.state_id.clone()),
                Box::new(C::Deactivate(DeactivationReason::ConditionLost)),
            ));
            active = None;
        }
    }

    // 2. Les refus sont levés quand le déclencheur n'est plus rempli (ou plus automatique).
    for id in &engine.dismissed {
        let gone = by_id
            .get(id.as_str())
            .is_none_or(|s| !s.trigger.is_automatic() || met(id) == Some(false));
        if gone {
            commands.push(C::ClearDismissed(id.clone()));
        }
    }

    // 3. Pile de gauche : évènement fini → retrait ; sinon suivre `event_still_active`.
    for entry in &engine.suspended {
        let Some(state) = by_id.get(entry.state_id.as_str()) else {
            commands.push(C::EndSuspended(entry.state_id.clone()));
            continue;
        };
        if !state.trigger.is_automatic() {
            continue;
        }
        let Some(signal) = signals.get(&entry.state_id) else {
            continue;
        };
        let ended = if state.trigger.schedule().is_some() {
            signal.window_open == Some(false)
        } else {
            signal.met == Some(false) && now - signal.since >= suspended_end_grace_ms
        };
        if ended {
            commands.push(C::EndSuspended(entry.state_id.clone()));
        } else if signal.met == Some(true) && !entry.event_still_active {
            commands.push(C::SetEventStillActive(entry.state_id.clone(), true));
        } else if signal.met == Some(false) && entry.event_still_active {
            commands.push(C::SetEventStillActive(entry.state_id.clone(), false));
        }
    }

    // 4. Activation automatique : le déclencheur rempli le plus prioritaire, sauf si
    // l'utilisateur a choisi l'actif.
    if active
        .as_ref()
        .is_none_or(|a| a.source == ActivationSource::Trigger)
    {
        let mut candidates: Vec<&StateRule> = states
            .iter()
            .filter(|s| s.trigger.is_automatic() && met(&s.id) == Some(true))
            .filter(|s| !engine.dismissed.contains(&s.id) && !engine.is_suspended(&s.id))
            .collect();
        candidates.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        if let Some(best) = candidates.first()
            && active.as_ref().map(|a| &a.state_id) != Some(&best.id)
        {
            let active_priority = active
                .as_ref()
                .and_then(|a| by_id.get(a.state_id.as_str()))
                .map(|s| s.priority);
            if active_priority.is_none_or(|p| best.priority > p) {
                commands.push(C::IfActive(
                    active.as_ref().map(|a| a.state_id.clone()),
                    Box::new(C::Activate {
                        state_id: best.id.clone(),
                        source: ActivationSource::Trigger,
                        ends_with_event: true,
                    }),
                ));
            }
        }
    }
    commands
}

/// Applique des commandes dans l'ordre ; renvoie le nouvel état et les refus (pour le journal).
pub fn apply_all(
    state: &EngineState,
    commands: &[EngineCommand],
    now: i64,
) -> (EngineState, Vec<(EngineCommand, Rejection)>) {
    let mut s = state.clone();
    let mut rejected = Vec::new();
    for c in commands {
        match reduce(&s, c, now) {
            Transition::Applied(next) => s = next,
            Transition::Unchanged => {}
            Transition::Rejected(r) => rejected.push((c.clone(), r)),
        }
    }
    (s, rejected)
}

/// Comment un état actif s'affiche (même valeurs qu'Android).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DisplayMode {
    /// L'état remplace les pages d'accueil.
    #[default]
    FullReplace,
    /// Une page de l'état s'ajoute à gauche, les pages d'accueil restent.
    OverlayLeft,
}

fn manual_trigger() -> Value {
    Value::Object(Map::new())
}

/// Un Screen State sur Linux : un fichier JSON par état
/// (`~/.config/phasma/states/<id>.json`). `trigger` a le format de `triggerJson` d'Android ;
/// `apps` et `widgets` remplissent la page de l'état (identifiants `.desktop` et de widgets).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenStateDef {
    pub id: String,
    pub name: String,
    #[serde(default = "manual_trigger")]
    pub trigger: Value,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub display_mode: DisplayMode,
    #[serde(default)]
    pub apps: Vec<String>,
    #[serde(default)]
    pub widgets: Vec<String>,
    /// Style imposé pendant l'état (nom d'Android, `LauncherStyle`), LNX-70. Gardé tel quel :
    /// un nom inconnu (style retiré plus tard) donne le style de l'utilisateur, comme sur Android.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher_style: Option<String>,
    /// Couleur de l'état en ARGB (`accentColor` d'Android) : bords teintés, pastille, teinte des
    /// fenêtres. Absente : l'accent du style retenu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<u32>,
}

impl ScreenStateDef {
    /// Lit un état ; refuse un id vide ou un nom vide. Un déclencheur illisible est gardé
    /// (`StateTrigger::Invalid`) : l'état reste activable à la main, comme sur Android.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let d: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if d.id.trim().is_empty() {
            return Err("id vide".into());
        }
        if d.name.trim().is_empty() {
            return Err("nom vide".into());
        }
        Ok(d)
    }

    pub fn trigger(&self) -> StateTrigger {
        StateTrigger::from_value(&self.trigger)
    }

    /// Style imposé, s'il est connu.
    pub fn launcher_style(&self) -> Option<crate::style::LauncherStyle> {
        self.launcher_style
            .as_deref()
            .and_then(crate::style::LauncherStyle::from_stored)
    }

    /// Couleur de l'état, opaque.
    pub fn accent(&self) -> Option<crate::style::Rgba> {
        self.accent_color
            .map(|argb| crate::style::Rgba::from_argb(argb).with_alpha(255))
    }

    pub fn rule(&self) -> StateRule {
        StateRule {
            id: self.id.clone(),
            trigger: self.trigger(),
            priority: self.priority,
        }
    }

    /// Widgets dont le déclencheur a besoin (à interroger même s'ils ne sont pas affichés).
    pub fn trigger_widget(&self) -> Option<String> {
        match self.trigger() {
            StateTrigger::Api(c) | StateTrigger::Combined(_, c) => Some(c.widget_id),
            _ => None,
        }
    }
}

/// Résumé lisible d'un déclencheur (ligne de commande, accueil).
pub fn describe(trigger: &StateTrigger) -> String {
    let cond = |c: &ApiCondition| format!("{}.{} {} {}", c.widget_id, c.field, c.operator, c.value);
    let time = |m: u16| format!("{:02}:{:02}", m / 60, m % 60);
    let sched = |s: &Schedule| {
        s.slots
            .iter()
            .map(|sl| {
                let days: Vec<&str> = sl.days.iter().map(|d| &d.name()[..3]).collect();
                format!("{} {}-{}", days.join(","), time(sl.start), time(sl.end))
            })
            .collect::<Vec<_>>()
            .join(" ; ")
    };
    match trigger {
        StateTrigger::Manual => "manuel".into(),
        StateTrigger::Api(c) => format!("si {}", cond(c)),
        StateTrigger::Scheduled(s) => format!("planning {}", sched(s)),
        StateTrigger::Combined(s, c) => format!("planning {} et si {}", sched(s), cond(c)),
        StateTrigger::Invalid(r) => format!("déclencheur illisible ({r})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_segments_for_the_timeline() {
        let slot = |days: &[Weekday], start: u16, end: u16| TimeSlot {
            days: days.iter().copied().collect(),
            start,
            end,
        };
        let s = Schedule {
            slots: vec![
                slot(&[Weekday::Monday], 8 * 60, 12 * 60),
                // Chevauche le premier : fusionné.
                slot(&[Weekday::Monday], 11 * 60, 13 * 60),
                // Passe minuit : lundi soir et mardi matin.
                slot(&[Weekday::Monday], 22 * 60, 2 * 60),
                // Toute la journée.
                slot(&[Weekday::Sunday], 0, 0),
            ],
        };
        assert_eq!(
            s.day_segments(Weekday::Monday),
            vec![(480, 780), (1320, 1440)]
        );
        assert_eq!(s.day_segments(Weekday::Tuesday), vec![(0, 120)]);
        assert_eq!(s.day_segments(Weekday::Sunday), vec![(0, 1440)]);
        assert!(s.day_segments(Weekday::Friday).is_empty());
        // La frise dit la même chose que l'évaluateur, minute par minute.
        for d in Weekday::ALL {
            let segs = s.day_segments(d);
            for m in 0..MINUTES_PER_DAY {
                let inside = segs.iter().any(|&(a, b)| m >= a && m < b);
                assert_eq!(inside, s.is_open(d, m), "{d:?} {m}");
            }
        }
        assert_eq!(parse_time("07:05"), Ok(425));
        assert!(parse_time("7:05").is_err());
        assert_eq!(format_time(425), "07:05");
    }
    use Weekday::*;

    fn slot(days: &[Weekday], start: u16, end: u16) -> TimeSlot {
        TimeSlot {
            days: days.iter().copied().collect(),
            start,
            end,
        }
    }

    #[test]
    fn codec_round_trip_and_android_examples() {
        for json in [
            r#"{"type":"manual"}"#,
            r#"{"type":"api","condition":{"widgetId":"w1","field":"status","operator":"eq","value":"active"}}"#,
            r#"{"type":"schedule","slots":[{"days":["MONDAY","SATURDAY","SUNDAY"],"start":"13:30","end":"16:00"}]}"#,
            r#"{"type":"combined","slots":[{"days":["FRIDAY"],"start":"22:00","end":"02:00"}],"condition":{"widgetId":"f1","field":"lap","operator":"gt","value":"3"}}"#,
        ] {
            let t = StateTrigger::decode(json);
            assert!(!matches!(t, StateTrigger::Invalid(_)), "{json} : {t:?}");
            assert_eq!(StateTrigger::decode(&t.encode().unwrap()), t, "{json}");
        }
        assert_eq!(StateTrigger::decode("{}"), StateTrigger::Manual);
        assert_eq!(StateTrigger::decode(""), StateTrigger::Manual);
        // Jours sans tenir compte de la casse, écrits en capitales dans l'ordre de la semaine.
        let t = StateTrigger::decode(
            r#"{"type":"schedule","slots":[{"days":["sunday","Monday"],"start":"08:00","end":"09:00"}]}"#,
        );
        assert!(
            t.encode()
                .unwrap()
                .contains(r#""days":["MONDAY","SUNDAY"]"#)
        );
    }

    #[test]
    fn invalid_triggers_are_kept_but_never_evaluated() {
        for bad in [
            "[]",
            "pas du json",
            r#"{"type":"meteo"}"#,
            r#"{"foo":1}"#,
            r#"{"type":"api"}"#,
            r#"{"type":"api","condition":{"widgetId":"w","field":"f","operator":"gte","value":"1"}}"#,
            r#"{"type":"api","condition":{"widgetId":" ","field":"f","operator":"eq","value":"1"}}"#,
            r#"{"type":"schedule","slots":[{"days":["MONDAY"],"start":"8:00","end":"09:00"}]}"#,
            r#"{"type":"schedule","slots":[{"days":["MONDAY"],"start":"24:00","end":"09:00"}]}"#,
            r#"{"type":"schedule","slots":[{"days":["LUNDI"],"start":"08:00","end":"09:00"}]}"#,
        ] {
            let t = StateTrigger::decode(bad);
            assert!(matches!(t, StateTrigger::Invalid(_)), "{bad} : {t:?}");
            assert!(!t.is_automatic());
            assert!(t.encode().is_err());
        }
    }

    #[test]
    fn slots_start_included_end_excluded_and_cross_midnight() {
        let s = Schedule {
            slots: vec![slot(&[Monday], 20 * 60, 22 * 60)],
        };
        assert!(!s.is_open(Monday, 20 * 60 - 1));
        assert!(s.is_open(Monday, 20 * 60));
        assert!(s.is_open(Monday, 22 * 60 - 1));
        assert!(!s.is_open(Monday, 22 * 60));
        assert!(!s.is_open(Tuesday, 21 * 60));
        let night = Schedule {
            slots: vec![slot(&[Friday], 22 * 60, 2 * 60)],
        };
        assert!(night.is_open(Friday, 23 * 60));
        assert!(night.is_open(Saturday, 60));
        assert!(!night.is_open(Saturday, 2 * 60));
        assert!(
            !night.is_open(Friday, 60),
            "le matin du vendredi vient du jeudi"
        );
        let all_day = Schedule {
            slots: vec![slot(&[Sunday], 9 * 60, 9 * 60)],
        };
        assert!(all_day.is_open(Sunday, 0) && all_day.is_open(Sunday, 1439));
        assert!(!all_day.is_open(Monday, 0));
        assert!(!Schedule::default().is_open(Monday, 0));
        assert_eq!(Monday.previous(), Sunday);
    }

    fn values(widget: &str, field: &str, v: Option<&str>) -> WidgetValues {
        let mut w = HashMap::new();
        w.insert(field.to_string(), v.map(String::from));
        let mut all = HashMap::new();
        all.insert(widget.to_string(), w);
        all
    }

    #[test]
    fn signals() {
        let cond = ApiCondition {
            widget_id: "f1".into(),
            field: "statut".into(),
            operator: "eq".into(),
            value: "live".into(),
        };
        let live = values("f1", "statut", Some("live"));
        let api = StateTrigger::Api(cond.clone());
        assert_eq!(
            signal(&api, &live, Monday, 0),
            Some(RawSignal {
                met: true,
                window_open: None
            })
        );
        assert!(
            !signal(&api, &values("f1", "statut", None), Monday, 0)
                .unwrap()
                .met
        );
        assert!(!signal(&api, &HashMap::new(), Monday, 0).unwrap().met);
        let sched = Schedule {
            slots: vec![slot(&[Sunday], 13 * 60, 16 * 60)],
        };
        let combined = StateTrigger::Combined(sched, cond);
        let closed = signal(&combined, &live, Sunday, 12 * 60).unwrap();
        assert_eq!((closed.met, closed.window_open), (false, Some(false)));
        let open = signal(&combined, &live, Sunday, 14 * 60).unwrap();
        assert_eq!((open.met, open.window_open), (true, Some(true)));
        assert_eq!(signal(&StateTrigger::Manual, &live, Sunday, 0), None);
    }

    #[test]
    fn debounce_waits_before_counting() {
        let t = StateTrigger::Api(ApiCondition {
            widget_id: "w".into(),
            field: "f".into(),
            operator: "eq".into(),
            value: "1".into(),
        });
        let on = Some(RawSignal {
            met: true,
            window_open: None,
        });
        let off = Some(RawSignal {
            met: false,
            window_open: None,
        });
        let mut d = TriggerDebouncer::new(30_000);
        assert_eq!(d.update("s", &t, on, 0).unwrap().met, None);
        assert_eq!(d.update("s", &t, on, 29_999).unwrap().met, None);
        let s = d.update("s", &t, on, 30_000).unwrap();
        assert_eq!((s.met, s.since), (Some(true), 0));
        // Un rebond court ne change rien.
        assert_eq!(d.update("s", &t, off, 40_000).unwrap().met, Some(true));
        assert_eq!(d.update("s", &t, on, 50_000).unwrap().met, Some(true));
        assert_eq!(d.update("s", &t, off, 60_000).unwrap().met, Some(true));
        let s = d.update("s", &t, off, 90_000).unwrap();
        assert_eq!((s.met, s.since), (Some(false), 60_000));
        // Déclencheur modifié : repart de zéro ; manuel : oublié.
        let t2 = StateTrigger::Scheduled(Schedule::default());
        assert_eq!(d.update("s", &t2, off, 91_000).unwrap().met, None);
        assert_eq!(d.update("s", &t2, None, 92_000), None);
    }

    fn act(id: &str, source: ActivationSource) -> EngineCommand {
        EngineCommand::Activate {
            state_id: id.into(),
            source,
            ends_with_event: false,
        }
    }

    fn applied(t: Transition) -> EngineState {
        match t {
            Transition::Applied(s) => s,
            other => panic!("attendu Applied, eu {other:?}"),
        }
    }

    #[test]
    fn machine_activation_rules() {
        use ActivationSource::*;
        let s0 = EngineState::default();
        let s1 = applied(reduce(&s0, &act("a", Trigger), 1));
        assert!(s1.active.as_ref().unwrap().ends_with_event);
        assert_eq!(
            reduce(&s1, &act("a", User), 2),
            Transition::Rejected(Rejection::AlreadyActive)
        );
        // Un déclencheur remplace un actif venu d'un déclencheur, pas celui de l'utilisateur.
        let s2 = applied(reduce(&s1, &act("b", Trigger), 2));
        assert_eq!(s2.active.as_ref().unwrap().state_id, "b");
        assert!(s2.suspended.is_empty(), "remplacé, pas suspendu");
        let s3 = applied(reduce(&s2, &act("c", User), 3));
        assert_eq!(
            reduce(&s3, &act("d", Trigger), 4),
            Transition::Rejected(Rejection::UserActivationWins)
        );
        assert_eq!(
            reduce(
                &s3,
                &EngineCommand::Deactivate(DeactivationReason::ConditionLost),
                4
            ),
            Transition::Rejected(Rejection::UserActivationWins)
        );
        // Désactivation définitive : refus mémorisé, levé par une activation de l'utilisateur.
        let s4 = applied(reduce(
            &s3,
            &EngineCommand::Deactivate(DeactivationReason::Manual),
            5,
        ));
        assert!(s4.active.is_none() && s4.dismissed.contains("c"));
        assert_eq!(
            reduce(&s4, &act("c", Trigger), 6),
            Transition::Rejected(Rejection::StateDismissed)
        );
        let s5 = applied(reduce(&s4, &act("c", User), 6));
        assert!(!s5.dismissed.contains("c"));
    }

    #[test]
    fn machine_suspend_and_resume() {
        use ActivationSource::*;
        let s = applied(reduce(&EngineState::default(), &act("a", Trigger), 1));
        let s = applied(reduce(&s, &EngineCommand::SuspendActive, 2));
        assert!(s.active.is_none());
        assert_eq!(s.suspended[0].state_id, "a");
        assert!(s.suspended[0].event_still_active);
        assert_eq!(
            reduce(&s, &act("a", Trigger), 3),
            Transition::Rejected(Rejection::StateSuspended)
        );
        let s = applied(reduce(&s, &act("b", User), 3));
        // Reprendre « a » suspend « b » (le plus récent est le dernier de la pile).
        let s = applied(reduce(
            &s,
            &EngineCommand::Resume {
                state_id: "a".into(),
                ends_with_event: true,
            },
            4,
        ));
        assert_eq!(s.active.as_ref().unwrap().state_id, "a");
        assert_eq!(s.active.as_ref().unwrap().source, User);
        assert_eq!(
            s.suspended
                .iter()
                .map(|e| e.state_id.as_str())
                .collect::<Vec<_>>(),
            ["b"]
        );
        assert_eq!(
            reduce(&s, &EngineCommand::SetEventStillActive("b".into(), true), 5),
            Transition::Unchanged
        );
        let s = applied(reduce(
            &s,
            &EngineCommand::SetEventStillActive("b".into(), false),
            5,
        ));
        assert!(!s.suspended[0].event_still_active);
        let s = applied(reduce(&s, &EngineCommand::DismissSuspended("b".into()), 6));
        assert!(s.suspended.is_empty() && s.dismissed.contains("b"));
        assert_eq!(
            reduce(&s, &EngineCommand::EndSuspended("b".into()), 7),
            Transition::Rejected(Rejection::NotSuspended)
        );
        // Instantané périmé.
        let stale = EngineCommand::IfActive(None, Box::new(act("z", Trigger)));
        assert_eq!(
            reduce(&s, &stale, 8),
            Transition::Rejected(Rejection::StaleSnapshot)
        );
    }

    fn rule(id: &str, trigger: StateTrigger, priority: i32) -> StateRule {
        StateRule {
            id: id.into(),
            trigger,
            priority,
        }
    }

    fn api() -> StateTrigger {
        StateTrigger::Api(ApiCondition {
            widget_id: "w".into(),
            field: "f".into(),
            operator: "eq".into(),
            value: "1".into(),
        })
    }

    fn sig(met: Option<bool>, since: i64, window: Option<bool>) -> TriggerSignal {
        TriggerSignal {
            met,
            since,
            window_open: window,
        }
    }

    #[test]
    fn decider_picks_the_highest_priority_and_respects_the_user() {
        let states = [
            rule("bas", api(), 1),
            rule("haut", api(), 5),
            rule("main", StateTrigger::Manual, 9),
        ];
        let mut signals = HashMap::new();
        signals.insert("bas".to_string(), sig(Some(true), 0, None));
        signals.insert("haut".to_string(), sig(Some(true), 0, None));
        let engine = EngineState::default();
        let cmds = decide(&states, &signals, &engine, 100, 1000);
        let (s, rejected) = apply_all(&engine, &cmds, 100);
        assert!(rejected.is_empty());
        assert_eq!(s.active.as_ref().unwrap().state_id, "haut");
        // Même priorité ou moins : on ne remplace pas l'actif.
        assert!(decide(&states, &signals, &s, 200, 1000).is_empty());
        // Fin de l'évènement : désactivé.
        signals.insert("haut".to_string(), sig(Some(false), 150, None));
        let (s2, _) = apply_all(&s, &decide(&states, &signals, &s, 300, 1000), 300);
        assert_eq!(
            s2.active.as_ref().unwrap().state_id,
            "bas",
            "puis le suivant prend la place"
        );
        // Choix de l'utilisateur : jamais remplacé par un déclencheur.
        let user = applied(reduce(
            &EngineState::default(),
            &act("main", ActivationSource::User),
            1,
        ));
        signals.insert("haut".to_string(), sig(Some(true), 0, None));
        assert!(decide(&states, &signals, &user, 400, 1000).is_empty());
        // État supprimé pendant qu'il est actif.
        let gone = applied(reduce(
            &EngineState::default(),
            &act("ancien", ActivationSource::Trigger),
            1,
        ));
        let (s3, _) = apply_all(&gone, &decide(&states, &signals, &gone, 500, 1000), 500);
        assert_eq!(s3.active.as_ref().unwrap().state_id, "haut");
    }

    #[test]
    fn decider_handles_dismissed_and_suspended_states() {
        let sched = StateTrigger::Scheduled(Schedule {
            slots: vec![slot(&[Monday], 0, 60)],
        });
        let states = [rule("api", api(), 1), rule("creneau", sched, 1)];
        let mut engine = EngineState::default();
        engine.dismissed.insert("api".into());
        engine.suspended.push(SuspendedState {
            state_id: "creneau".into(),
            suspended_at: 0,
            event_still_active: true,
        });
        let mut signals = HashMap::new();
        signals.insert("api".to_string(), sig(Some(true), 0, None));
        signals.insert("creneau".to_string(), sig(Some(false), 0, Some(true)));
        let cmds = decide(&states, &signals, &engine, 10, 1000);
        // Refus gardé (toujours rempli), suspendu : évènement interrompu mais créneau ouvert.
        assert_eq!(
            cmds,
            [EngineCommand::SetEventStillActive("creneau".into(), false)]
        );
        // Créneau fermé : la page disparaît ; condition fausse : refus levé.
        signals.insert("creneau".to_string(), sig(Some(false), 0, Some(false)));
        signals.insert("api".to_string(), sig(Some(false), 5, None));
        let cmds = decide(&states, &signals, &engine, 20, 1000);
        assert!(cmds.contains(&EngineCommand::EndSuspended("creneau".into())));
        assert!(cmds.contains(&EngineCommand::ClearDismissed("api".into())));
        // Suspendu sur un déclencheur d'API : retiré après la période de grâce seulement.
        let mut e2 = EngineState::default();
        e2.suspended.push(SuspendedState {
            state_id: "api".into(),
            suspended_at: 0,
            event_still_active: false,
        });
        assert!(decide(&states, &signals, &e2, 500, 1000).is_empty());
        assert_eq!(
            decide(&states, &signals, &e2, 1005, 1000),
            [EngineCommand::EndSuspended("api".into())]
        );
    }

    #[test]
    fn state_files() {
        let d = ScreenStateDef::from_json(
            r#"{"id":"course","name":"Course F1","priority":5,"displayMode":"OVERLAY_LEFT",
                "trigger":{"type":"combined","slots":[{"days":["SUNDAY"],"start":"13:30","end":"16:00"}],
                           "condition":{"widgetId":"f1","field":"statut","operator":"eq","value":"live"}},
                "apps":["f1tv"],"widgets":["f1"]}"#,
        )
        .unwrap();
        assert_eq!(d.display_mode, DisplayMode::OverlayLeft);
        assert!(d.trigger().is_automatic());
        assert_eq!(d.trigger_widget().as_deref(), Some("f1"));
        assert_eq!(d.rule().priority, 5);
        assert_eq!(
            describe(&d.trigger()),
            "planning SUN 13:30-16:00 et si f1.statut eq live"
        );
        let manual = ScreenStateDef::from_json(r#"{"id":"jeu","name":"Jeu"}"#).unwrap();
        assert_eq!(manual.trigger(), StateTrigger::Manual);
        assert_eq!(manual.display_mode, DisplayMode::FullReplace);
        // Déclencheur illisible : l'état reste, le déclencheur est ignoré.
        let bad =
            ScreenStateDef::from_json(r#"{"id":"x","name":"X","trigger":{"type":"?"}}"#).unwrap();
        assert!(matches!(bad.trigger(), StateTrigger::Invalid(_)));
        assert!(ScreenStateDef::from_json(r#"{"id":"","name":"X"}"#).is_err());
        assert!(ScreenStateDef::from_json(r#"{"id":"x","name":"X","couleur":1}"#).is_err());
    }

    #[test]
    fn engine_state_is_stored_as_json() {
        let s = applied(reduce(
            &EngineState::default(),
            &act("a", ActivationSource::User),
            7,
        ));
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains(r#""source":"USER""#), "{json}");
        assert_eq!(serde_json::from_str::<EngineState>(&json).unwrap(), s);
        assert_eq!(
            serde_json::from_str::<EngineState>("{}").unwrap(),
            EngineState::default()
        );
    }
}
