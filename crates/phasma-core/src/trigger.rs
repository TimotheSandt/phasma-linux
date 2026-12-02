//! Conditions de déclenchement des Screen States (port de `ScreenStateTriggerEvaluator.evaluateCondition`).
//!
//! Même comportement que sur Android : `gt` / `lt` lisent les deux valeurs comme des nombres et
//! prennent 0 si la lecture échoue ; `contains` ignore la casse ; un opérateur inconnu est faux.
//!
//! Lecture des nombres : comme `String.toDoubleOrNull()` de Kotlin pour les valeurs spéciales,
//! seules les écritures `NaN` et `Infinity` (avec signe éventuel) sont acceptées ; `inf`, `nan`,
//! `infinity` (acceptées par Rust) valent 0. Écart connu et sans usage réel : Kotlin accepte aussi
//! les suffixes Java (`1d`, `1f`) et l'hexadécimal (`0x1p3`), pas ce port.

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
        let num = |s: &str| kotlin_to_double(s).unwrap_or(0.0);
        match self {
            Self::Eq => actual == expected,
            Self::Gt => num(actual) > num(expected),
            Self::Lt => num(actual) < num(expected),
            Self::Contains => actual.to_lowercase().contains(&expected.to_lowercase()),
        }
    }
}

/// Lecture d'un nombre alignée sur `String.toDoubleOrNull()` (voir l'en-tête du module).
fn kotlin_to_double(s: &str) -> Option<f64> {
    let t = s.trim();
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

#[cfg(test)]
mod tests {
    use super::evaluate_condition as ev;

    #[test]
    fn same_results_as_android() {
        assert!(ev("eq", "rain", "rain"));
        assert!(!ev("eq", "Rain", "rain"));
        assert!(ev("gt", "12.5", "10"));
        assert!(!ev("gt", "abc", "0")); // abc -> 0, 0 > 0 faux
        assert!(ev("lt", "abc", "1"));
        assert!(ev("contains", "Orage violent", "ORAGE"));
        assert!(!ev("between", "1", "2"));
    }

    #[test]
    fn special_numbers_like_kotlin() {
        // Kotlin : "Infinity" et "NaN" sont des nombres, "inf" / "nan" non (→ 0).
        assert!(ev("gt", "Infinity", "10"));
        assert!(ev("lt", "-Infinity", "-10"));
        assert!(!ev("gt", "NaN", "0") && !ev("lt", "NaN", "0"));
        assert!(!ev("gt", "inf", "0")); // inf → 0, 0 > 0 faux
        assert!(ev("lt", "nan", "1")); // nan → 0
        assert!(ev("gt", " 12.5 ", "10")); // espaces ignorés, comme Java
        assert!(!ev("gt", "12,5", "10")); // virgule décimale : pas un nombre (→ 0)
    }
}
