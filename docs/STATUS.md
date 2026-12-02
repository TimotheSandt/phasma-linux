# État prouvé — PHASMA Linux

Mis à jour le 2026-12-02.

| ID | Preuve |
|---|---|
| LNX-01 | `crates/phasma-core/src/widget.rs` (`WidgetDefinition::from_json`, `validate`) ; test `tests/android_compat.rs` charge le widget d'exemple du repo Android tel quel. |
| LNX-02 | `crates/phasma-core/src/jsonpath.rs` (`parse_path`, `read`, `extract`) ; 6 tests unitaires (clés, guillemets, index, jokers, `null`, erreurs). |
| LNX-03 | `crates/phasma-core/src/trigger.rs` (`evaluate_condition`) ; test `same_results_as_android`. |
| LNX-10 (build) | `image/Containerfile` construit en CI sur la PR #3 (run 46789416017, job `build`, ~6 min) : compilation Rust dans Fedora 44, base `quay.io/fedora-ostree-desktops/cosmic-atomic:44`, os-release renommé, `phasma-update.timer` et `phasma-update-notify.path` activés, `bootc container lint` : 14 contrôles passés, 1 ignoré. Publication et démarrage réel non vérifiés (G-02, G-06). |
| LNX-11/12 (logique) | `crates/phasma-update/src/lib.rs` (`Config::load`, `scheduled_plan`, `apply_plan`, `available_update`) ; 9 tests (modes, repli sur « proposée » si le fichier est cassé, jamais de `--apply` qui redémarre, détection d'une image disponible ou déjà préparée). Démo : `cargo run -p phasma-update -- --dry-run scheduled` affiche `bootc upgrade --quiet` puis `flatpak update --system --noninteractive -y`. |
| Revue de code | `.github/workflows/claude-review.yml` (revue Claude, remplace CodeRabbit) : sur la PR #5, runs 46801779779 et 46801963256 verts, deux synthèses « Revue Claude » publiées par `github-actions[bot]`. `@claude` (job `mention`) non vérifié. |

Démo : `cargo run -p phasma-shell -- check-widget crates/phasma-core/tests/fixtures/widget-exemple.json crates/phasma-core/tests/fixtures/widget-exemple-reponse.json` affiche `OK meteo-paris (Météo Paris), 3 champ(s)` puis les valeurs lues (`Température (°C) = 7.0`, `Vent (km/h) = 14.2`, `Mesure = 2026-12-02T09:00`).

Commandes vérifiées le 2026-12-02 (Rust 1.97) : `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (21 tests verts, dont le cas « fichier /etc illisible »).
