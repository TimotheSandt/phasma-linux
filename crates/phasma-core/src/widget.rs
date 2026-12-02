//! Définition d'un widget JSON, au même format que l'app Android (`docs/exemples/widget-exemple.json`).
//!
//! Un widget exporté depuis Android doit pouvoir être importé tel quel sur Linux, et inversement.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::jsonpath;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetDefinition {
    pub id: String,
    pub label: String,
    pub api: ApiConfig,
    pub fields: Vec<FieldConfig>,
    #[serde(default)]
    pub layouts: Layouts,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiConfig {
    pub url: String,
    #[serde(default = "default_method")]
    pub method: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default = "default_polling")]
    pub polling_interval_sec: u64,
    #[serde(default)]
    pub event_interval_sec: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldConfig {
    pub id: String,
    pub json_path: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub style: Option<FieldStyle>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldStyle {
    #[serde(default)]
    pub font_size: Option<f32>,
    #[serde(default)]
    pub bold: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Layouts {
    #[serde(default)]
    pub compact: Vec<String>,
    #[serde(default)]
    pub full: Vec<String>,
}

fn default_method() -> String {
    "GET".into()
}

fn default_polling() -> u64 {
    900
}

/// URL absolue `http://` ou `https://` avec un hôte non vide (vérification syntaxique, sans réseau).
fn is_http_url_with_host(raw: &str) -> bool {
    url::Url::parse(raw).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| !h.is_empty())
    })
}

/// Intervalle de rafraîchissement minimal, en secondes (même borne que sur Android).
pub const MIN_POLLING_SEC: u64 = 60;

#[derive(Debug, Error, PartialEq)]
pub enum WidgetError {
    #[error("JSON de widget illisible : {0}")]
    Parse(String),
    #[error("Widget invalide : {0}")]
    Invalid(String),
}

impl WidgetDefinition {
    /// Lit et valide une définition.
    pub fn from_json(json: &str) -> Result<Self, WidgetError> {
        let def: Self =
            serde_json::from_str(json).map_err(|e| WidgetError::Parse(e.to_string()))?;
        def.validate()?;
        Ok(def)
    }

    /// Vérifie ce que serde ne peut pas vérifier seul.
    pub fn validate(&self) -> Result<(), WidgetError> {
        let invalid = |m: String| Err(WidgetError::Invalid(m));
        if self.id.trim().is_empty() {
            return invalid("l'id est vide".into());
        }
        if !is_http_url_with_host(&self.api.url) {
            return invalid(format!(
                "URL HTTP(S) invalide ou sans hôte : {}",
                self.api.url
            ));
        }
        if !matches!(self.api.method.as_str(), "GET" | "POST") {
            return invalid(format!("méthode non supportée : {}", self.api.method));
        }
        if self.api.polling_interval_sec < MIN_POLLING_SEC {
            return invalid(format!(
                "pollingIntervalSec {} < {MIN_POLLING_SEC}",
                self.api.polling_interval_sec
            ));
        }
        if self.fields.is_empty() {
            return invalid("aucun champ".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for f in &self.fields {
            if !seen.insert(f.id.as_str()) {
                return invalid(format!("champ en double : {}", f.id));
            }
            if let Err(e) = jsonpath::parse_path(&f.json_path) {
                return invalid(format!("champ {} : {e}", f.id));
            }
        }
        for id in self.layouts.compact.iter().chain(&self.layouts.full) {
            if !seen.contains(id.as_str()) {
                return invalid(format!("le layout cite un champ inconnu : {id}"));
            }
        }
        Ok(())
    }

    /// Lit chaque champ du widget dans une réponse d'API.
    pub fn extract(&self, response: &str) -> Result<jsonpath::Extraction, jsonpath::JsonPathError> {
        jsonpath::extract(
            response,
            self.fields
                .iter()
                .map(|f| (f.id.as_str(), f.json_path.as_str())),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal(extra: &str) -> String {
        format!(
            r#"{{"id":"w","label":"W","api":{{"url":"https://x.test"{extra}}},
                "fields":[{{"id":"a","jsonPath":"$.a"}}]}}"#
        )
    }

    #[test]
    fn defaults_match_android() {
        let w = WidgetDefinition::from_json(&minimal("")).unwrap();
        assert_eq!(w.api.method, "GET");
        assert_eq!(w.api.polling_interval_sec, 900);
        assert!(w.layouts.full.is_empty());
    }

    #[test]
    fn rejects_urls_without_host_or_http_scheme() {
        let with_url = |u: &str| {
            format!(
                r#"{{"id":"w","label":"W","api":{{"url":"{u}"}},"fields":[{{"id":"a","jsonPath":"$.a"}}]}}"#
            )
        };
        for bad in [
            "https://",
            "http://",
            "https:///chemin",
            "ftp://x.test",
            "x.test",
            "",
        ] {
            assert!(
                WidgetDefinition::from_json(&with_url(bad)).is_err(),
                "{bad} devrait être refusée"
            );
        }
        for good in [
            "https://x.test",
            "http://localhost:8080/api?q=1",
            "https://192.168.1.10/v1",
        ] {
            assert!(
                WidgetDefinition::from_json(&with_url(good)).is_ok(),
                "{good} devrait être acceptée"
            );
        }
    }

    #[test]
    fn rejects_too_frequent_polling() {
        let err = WidgetDefinition::from_json(&minimal(r#","pollingIntervalSec":5"#)).unwrap_err();
        assert!(matches!(err, WidgetError::Invalid(_)));
    }

    #[test]
    fn rejects_bad_path_and_unknown_layout_field() {
        let bad = r#"{"id":"w","label":"W","api":{"url":"https://x.test"},"fields":[{"id":"a","jsonPath":"a"}]}"#;
        assert!(WidgetDefinition::from_json(bad).is_err());
        let unk = r#"{"id":"w","label":"W","api":{"url":"https://x.test"},
            "fields":[{"id":"a","jsonPath":"$.a"}],"layouts":{"compact":["zz"]}}"#;
        assert!(WidgetDefinition::from_json(unk).is_err());
    }
}
