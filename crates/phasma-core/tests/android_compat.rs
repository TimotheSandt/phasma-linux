//! Un widget exporté depuis l'app Android se charge tel quel.

use phasma_core::widget::WidgetDefinition;

#[test]
fn android_example_widget_loads_and_extracts() {
    let json = include_str!("fixtures/widget-exemple.json");
    let w = WidgetDefinition::from_json(json).expect("le widget Android doit être valide");
    assert_eq!(w.id, "meteo-paris");
    assert_eq!(w.layouts.full, ["temperature", "vent", "heure"]);

    let response =
        r#"{"current":{"temperature_2m":7.0,"wind_speed_10m":14.2,"time":"2026-12-02T09:00"}}"#;
    let out = w.extract(response).unwrap();
    assert_eq!(out.values["temperature"].as_deref(), Some("7.0"));
    assert_eq!(out.values["vent"].as_deref(), Some("14.2"));
    assert!(out.invalid_paths.is_empty());
}
