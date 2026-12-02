//! Lecture des valeurs d'un widget dans une réponse d'API (port de `JsonPathExtractor.kt`, T-38 Android).
//!
//! Sous-ensemble JSONPath accepté, identique à la version Android :
//!  - `$` racine, `.nom` clé d'objet, `['nom']` ou `["nom"]` clé entre guillemets (clés avec points,
//!    espaces ou crochets ; la clé ne peut pas contenir son propre guillemet),
//!  - `[N]` index de tableau (à partir de 0),
//!  - `[*]` (ou `.*`) chaque élément d'un tableau, ou chaque valeur d'un objet.
//!
//! Les valeurs sont rendues en texte : chaînes telles quelles, nombres dans leur notation d'origine
//! (`1.50` reste `1.50`), booléens en `true` / `false`, objets et tableaux en JSON compact. `null` JSON
//! et clé absente donnent `None`. Un chemin avec `[*]` renvoie les valeurs trouvées jointes par `", "`
//! (les `null` sont ignorés), ou `None` si rien ne correspond.

use std::collections::BTreeMap;

use serde_json::Value;
use thiserror::Error;

/// Un pas du chemin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Key(String),
    Index(usize),
    Wildcard,
}

/// Erreurs de chemin ou de JSON.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum JsonPathError {
    #[error("Le chemin doit commencer par '$' : {0}")]
    MissingRoot(String),
    #[error("Clé vide à la position {pos} : {path}")]
    EmptyKey { pos: usize, path: String },
    #[error("{expected} manquant après la position {pos} : {path}")]
    Missing {
        expected: String,
        pos: usize,
        path: String,
    },
    #[error("Sélecteur non supporté [{selector}] à la position {pos} : {path}")]
    Unsupported {
        selector: String,
        pos: usize,
        path: String,
    },
    #[error("Caractère inattendu '{ch}' à la position {pos} : {path}")]
    Unexpected { ch: char, pos: usize, path: String },
    #[error("La réponse n'est pas du JSON valide : {0}")]
    InvalidJson(String),
}

/// Résultat de [`extract`] : une valeur par id de champ, et les champs dont le chemin est invalide.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Extraction {
    pub values: BTreeMap<String, Option<String>>,
    pub invalid_paths: BTreeMap<String, String>,
}

/// Analyse un chemin. Les positions sont comptées en caractères, comme sur Android.
pub fn parse_path(path: &str) -> Result<Vec<Segment>, JsonPathError> {
    let p: Vec<char> = path.trim().chars().collect();
    let owned = || path.to_string();
    if p.first() != Some(&'$') {
        return Err(JsonPathError::MissingRoot(owned()));
    }
    let text = |a: usize, b: usize| p[a..b].iter().collect::<String>();
    let mut segments = Vec::new();
    let mut i = 1;
    while i < p.len() {
        match p[i] {
            '.' => {
                let start = i + 1;
                let mut end = start;
                while end < p.len() && p[end] != '.' && p[end] != '[' {
                    end += 1;
                }
                if end == start {
                    return Err(JsonPathError::EmptyKey {
                        pos: start,
                        path: owned(),
                    });
                }
                let name = text(start, end);
                segments.push(if name == "*" {
                    Segment::Wildcard
                } else {
                    Segment::Key(name)
                });
                i = end;
            }
            '[' => {
                let mut j = i + 1;
                while j < p.len() && p[j] == ' ' {
                    j += 1;
                }
                match p.get(j).copied().filter(|c| *c == '\'' || *c == '"') {
                    Some(quote) => {
                        let end_quote =
                            (j + 1..p.len()).find(|&k| p[k] == quote).ok_or_else(|| {
                                JsonPathError::Missing {
                                    expected: quote.to_string(),
                                    pos: j,
                                    path: owned(),
                                }
                            })?;
                        let mut close = end_quote + 1;
                        while close < p.len() && p[close] == ' ' {
                            close += 1;
                        }
                        if p.get(close) != Some(&']') {
                            return Err(JsonPathError::Missing {
                                expected: "']'".into(),
                                pos: end_quote,
                                path: owned(),
                            });
                        }
                        segments.push(Segment::Key(text(j + 1, end_quote)));
                        i = close + 1;
                    }
                    None => {
                        let close = (i + 1..p.len()).find(|&k| p[k] == ']').ok_or_else(|| {
                            JsonPathError::Missing {
                                expected: "']'".into(),
                                pos: i,
                                path: owned(),
                            }
                        })?;
                        let inner = text(i + 1, close);
                        let inner = inner.trim();
                        if inner == "*" {
                            segments.push(Segment::Wildcard);
                        } else {
                            let index =
                                inner
                                    .parse::<usize>()
                                    .map_err(|_| JsonPathError::Unsupported {
                                        selector: inner.to_string(),
                                        pos: i,
                                        path: owned(),
                                    })?;
                            segments.push(Segment::Index(index));
                        }
                        i = close + 1;
                    }
                }
            }
            ch => {
                return Err(JsonPathError::Unexpected {
                    ch,
                    pos: i,
                    path: owned(),
                });
            }
        }
    }
    Ok(segments)
}

/// Analyse `json` en refusant tout ce qui n'est pas du JSON strict.
pub fn parse_json(json: &str) -> Result<Value, JsonPathError> {
    serde_json::from_str(json).map_err(|e| JsonPathError::InvalidJson(e.to_string()))
}

/// Lit un chemin dans un document JSON déjà analysé.
pub fn read_value(root: &Value, segments: &[Segment]) -> Option<String> {
    let mut current: Vec<&Value> = vec![root];
    for segment in segments {
        current = current
            .into_iter()
            .flat_map(|v| -> Vec<&Value> {
                match segment {
                    Segment::Key(k) => v.as_object().and_then(|o| o.get(k)).into_iter().collect(),
                    Segment::Index(n) => v.as_array().and_then(|a| a.get(*n)).into_iter().collect(),
                    Segment::Wildcard => match v {
                        Value::Array(a) => a.iter().collect(),
                        Value::Object(o) => o.values().collect(),
                        _ => Vec::new(),
                    },
                }
            })
            .collect();
    }
    let matches: Vec<&Value> = current.into_iter().filter(|v| !v.is_null()).collect();
    let wildcard = segments.contains(&Segment::Wildcard);
    match (matches.as_slice(), wildcard) {
        ([], _) => None,
        (m, true) => Some(m.iter().map(|v| to_text(v)).collect::<Vec<_>>().join(", ")),
        ([single], false) => Some(to_text(single)),
        // Sans joker, un chemin ne peut désigner qu'une valeur.
        (_, false) => None,
    }
}

/// Lit un chemin dans `json`.
pub fn read(json: &str, path: &str) -> Result<Option<String>, JsonPathError> {
    Ok(read_value(&parse_json(json)?, &parse_path(path)?))
}

/// Analyse `json` une fois et lit chaque champ `(id, chemin)`.
pub fn extract<'a>(
    json: &str,
    fields: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<Extraction, JsonPathError> {
    let root = parse_json(json)?;
    let mut out = Extraction::default();
    for (id, path) in fields {
        match parse_path(path) {
            Ok(segments) => {
                out.values
                    .insert(id.to_string(), read_value(&root, &segments));
            }
            Err(e) => {
                out.invalid_paths.insert(id.to_string(), e.to_string());
                out.values.insert(id.to_string(), None);
            }
        }
    }
    Ok(out)
}

fn to_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r#"{"current":{"temperature_2m":12.50,"ok":true,"time":"2026-12-02T10:00"},
        "list":[{"n":1},{"n":null},{"n":3}],"a.b":{"c d":"x"},"nul":null}"#;

    #[test]
    fn reads_keys_numbers_and_booleans_like_android() {
        assert_eq!(
            read(DOC, "$.current.temperature_2m").unwrap().as_deref(),
            Some("12.50")
        );
        assert_eq!(read(DOC, "$.current.ok").unwrap().as_deref(), Some("true"));
        assert_eq!(
            read(DOC, "$.current.time").unwrap().as_deref(),
            Some("2026-12-02T10:00")
        );
    }

    #[test]
    fn quoted_keys_indexes_and_wildcards() {
        assert_eq!(
            read(DOC, "$['a.b'][\"c d\"]").unwrap().as_deref(),
            Some("x")
        );
        assert_eq!(read(DOC, "$.list[2].n").unwrap().as_deref(), Some("3"));
        assert_eq!(read(DOC, "$.list[*].n").unwrap().as_deref(), Some("1, 3"));
        assert_eq!(read(DOC, "$.list.*.n").unwrap().as_deref(), Some("1, 3"));
        assert_eq!(
            read(DOC, "$.list[0]").unwrap().as_deref(),
            Some(r#"{"n":1}"#)
        );
    }

    #[test]
    fn missing_and_null_give_none() {
        assert_eq!(read(DOC, "$.nope").unwrap(), None);
        assert_eq!(read(DOC, "$.nul").unwrap(), None);
        assert_eq!(read(DOC, "$.list[9]").unwrap(), None);
        assert_eq!(read(DOC, "$.list[*].zzz").unwrap(), None);
    }

    #[test]
    fn invalid_paths_are_reported() {
        assert!(matches!(
            parse_path("current"),
            Err(JsonPathError::MissingRoot(_))
        ));
        assert!(matches!(
            parse_path("$..x"),
            Err(JsonPathError::EmptyKey { .. })
        ));
        assert!(matches!(
            parse_path("$[-1]"),
            Err(JsonPathError::Unsupported { .. })
        ));
        assert!(matches!(
            parse_path("$['x'"),
            Err(JsonPathError::Missing { .. })
        ));
        assert!(matches!(
            parse_path("$x"),
            Err(JsonPathError::Unexpected { .. })
        ));
    }

    #[test]
    fn non_json_is_rejected() {
        assert!(matches!(
            read("<html>", "$"),
            Err(JsonPathError::InvalidJson(_))
        ));
    }

    #[test]
    fn extract_keeps_going_after_a_bad_path() {
        let out = extract(DOC, [("t", "$.current.temperature_2m"), ("bad", "nope")]).unwrap();
        assert_eq!(out.values["t"].as_deref(), Some("12.50"));
        assert_eq!(out.values["bad"], None);
        assert!(out.invalid_paths.contains_key("bad"));
    }
}
