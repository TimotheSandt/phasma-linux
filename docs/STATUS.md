# État prouvé — PHASMA Linux

Mis à jour le 2026-12-02.

| ID | Preuve |
|---|---|
| LNX-01 | `crates/phasma-core/src/widget.rs` (`WidgetDefinition::from_json`, `validate`) ; test `tests/android_compat.rs` charge le widget d'exemple du repo Android tel quel. |
| LNX-02 | `crates/phasma-core/src/jsonpath.rs` (`parse_path`, `read`, `extract`) ; 6 tests unitaires (clés, guillemets, index, jokers, `null`, erreurs). |
| LNX-03 | `crates/phasma-core/src/trigger.rs` (`evaluate_condition`) ; test `same_results_as_android`, et `special_numbers_like_kotlin` (nombres spéciaux lus comme `toDoubleOrNull` en Kotlin). |
| LNX-04 | `.github/workflows/ci.yml` : `cargo fmt --check`, `clippy -D warnings`, `cargo test`, démo `check-widget` ; runs verts sur `milestone/L1` (46805144108 push, 46805150604 PR). |

Démo : `cargo run -p phasma-shell -- check-widget crates/phasma-core/tests/fixtures/widget-exemple.json crates/phasma-core/tests/fixtures/widget-exemple-reponse.json` affiche `OK meteo-paris (Météo Paris), 3 champ(s)` puis les valeurs lues (`Température (°C) = 7.0`, `Vent (km/h) = 14.2`, `Mesure = 2026-12-02T09:00`).

Commandes vérifiées le 2026-12-02 (Rust 1.97) : `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (13 tests verts).
