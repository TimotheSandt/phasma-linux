//! Conditions de déclenchement des Screen States (port de `ScreenStateTriggerEvaluator.evaluateCondition`).
//!
//! Même comportement que sur Android : `gt` / `lt` lisent les deux valeurs comme des nombres et
//! prennent 0 si la lecture échoue ; `contains` ignore la casse ; un opérateur inconnu est faux.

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
        let num = |s: &str| s.trim().parse::<f64>().unwrap_or(0.0);
        match self {
            Self::Eq => actual == expected,
            Self::Gt => num(actual) > num(expected),
            Self::Lt => num(actual) < num(expected),
            Self::Contains => actual.to_lowercase().contains(&expected.to_lowercase()),
        }
    }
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
}
