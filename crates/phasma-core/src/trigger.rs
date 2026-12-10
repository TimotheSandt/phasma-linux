//! Conditions de déclenchement des Screen States (port de `TriggerConditions` d'Android v0.10,
//! règles de sa Q-16) :
//! - `eq` : égalité exacte, sensible à la casse ;
//! - `gt` / `lt` : les deux côtés doivent être des nombres **finis** (point décimal, espaces autour
//!   ignorés) ; sinon la condition est **fausse** (avant la Q-16, une valeur non numérique valait 0) ;
//! - `contains` : sous-chaîne, casse ignorée ;
//! - valeur absente (pas encore de données, champ inconnu, `null` JSON) : faux pour tout opérateur ;
//! - opérateur inconnu : faux.
//!
//! Lecture des nombres comme `String.toDoubleOrNull()` de Kotlin : `NaN` et `Infinity` sont lus
//! (puis refusés car non finis), `inf` / `nan` ne sont pas des nombres. Écart connu sans usage
//! réel : Kotlin accepte aussi les suffixes Java (`1d`, `1f`) et l'hexadécimal (`0x1p3`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Operator {
    Eq,
    Gt,
    Lt,
    Contains,
}

impl Operator {
    /// Lit un opérateur au format Android (`"eq"`, `"gt"`, `"lt"`, `"contains"`).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "eq" => Some(Self::Eq),
            "gt" => Some(Self::Gt),
            "lt" => Some(Self::Lt),
            "contains" => Some(Self::Contains),
            _ => None,
        }
    }

    pub fn evaluate(self, actual: &str, expected: &str) -> bool {
        let num = |s: &str| kotlin_to_double(s).filter(|v| v.is_finite());
        let compare = |op: fn(f64, f64) -> bool| match (num(actual), num(expected)) {
            (Some(a), Some(b)) => op(a, b),
            _ => false,
        };
        match self {
            Self::Eq => actual == expected,
            Self::Gt => compare(|a, b| a > b),
            Self::Lt => compare(|a, b| a < b),
            Self::Contains => actual.to_lowercase().contains(&expected.to_lowercase()),
        }
    }
}

/// Lecture d'un nombre alignée sur `String.toDoubleOrNull()` (voir l'en-tête du module).
fn kotlin_to_double(s: &str) -> Option<f64> {
    // Comme `String.trim()` de Java : seulement les caractères jusqu'à U+0020.
    let t = s.trim_matches(|c| c <= ' ');
    let unsigned = t.strip_prefix(['+', '-']).unwrap_or(t);
    let special = unsigned.to_ascii_lowercase();
    if matches!(special.as_str(), "inf" | "infinity" | "nan")
        && !matches!(unsigned, "Infinity" | "NaN")
    {
        return None;
    }
    t.parse().ok()
}

/// Équivalent direct de la fonction Android : opérateur sous forme de texte.
pub fn evaluate_condition(operator: &str, actual: &str, expected: &str) -> bool {
    Operator::parse(operator).is_some_and(|op| op.evaluate(actual, expected))
}

/// Comme `TriggerConditions.evaluate` : une valeur absente (`None`) est fausse pour tout opérateur.
pub fn evaluate_value(operator: &str, actual: Option<&str>, expected: &str) -> bool {
    actual.is_some_and(|a| evaluate_condition(operator, a, expected))
}

#[cfg(test)]
mod tests {
    use super::{evaluate_condition as ev, evaluate_value, kotlin_to_double};

    #[test]
    fn numbers_are_trimmed_like_java() {
        // `String.trim()` de Java n'enlève que les caractères jusqu'à U+0020 (G-14).
        assert_eq!(kotlin_to_double(" \t5\n"), Some(5.0));
        assert_eq!(kotlin_to_double("\u{1f}5"), Some(5.0));
        assert_eq!(kotlin_to_double("\u{a0}5"), None, "espace insécable gardé");
        assert_eq!(kotlin_to_double("5\u{2003}"), None, "cadratin gardé");
    }

    // Mêmes cas que `TriggerConditionsTest` d'Android.
    #[test]
    fn eq_is_exact_and_case_sensitive() {
        assert!(ev("eq", "LIVE", "LIVE"));
        assert!(!ev("eq", "live", "LIVE"));
        assert!(!ev("eq", "1.0", "1"));
    }

    #[test]
    fn gt_and_lt_compare_numerically() {
        assert!(ev("gt", "10", "9.5"));
        assert!(!ev("gt", "9.5", "9.5"));
        assert!(ev("lt", "-2", "0"));
        assert!(!ev("lt", "3", "2"));
        assert!(ev("gt", " 12 ", "1e1"));
    }

    #[test]
    fn gt_and_lt_are_false_unless_both_sides_are_finite_numbers() {
        assert!(!ev("gt", "abc", "-1"));
        assert!(!ev("lt", "abc", "1"));
        assert!(!ev("gt", "5", "abc"));
        assert!(!ev("gt", "", "-1"));
        assert!(!ev("gt", "NaN", "-1"));
        assert!(!ev("gt", "Infinity", "1"));
        assert!(!ev("lt", "-Infinity", "1"));
        assert!(!ev("lt", "12,5", "13"));
        assert!(!ev("gt", "inf", "-1"), "pas un nombre en Kotlin");
    }

    #[test]
    fn contains_ignores_case_and_unknown_operators_are_false() {
        assert!(ev("contains", "Safety Car deployed", "safety car"));
        assert!(!ev("contains", "Green flag", "safety"));
        assert!(!ev("gte", "5", "1"));
        assert!(!ev("", "5", "5"));
    }

    #[test]
    fn missing_value_is_false_for_every_operator() {
        for op in ["eq", "gt", "lt", "contains"] {
            assert!(!evaluate_value(op, None, ""), "{op}");
        }
        assert!(evaluate_value("eq", Some("a"), "a"));
    }
}
