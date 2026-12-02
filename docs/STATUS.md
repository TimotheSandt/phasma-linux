# État prouvé — PHASMA Linux

Mis à jour le 2026-12-02.

| ID | Preuve |
|---|---|
| LNX-01 | `crates/phasma-core/src/widget.rs` (`WidgetDefinition::from_json`, `validate`) ; test `tests/android_compat.rs` charge le widget d'exemple du repo Android tel quel. |
| LNX-02 | `crates/phasma-core/src/jsonpath.rs` (`parse_path`, `read`, `extract`) ; 6 tests unitaires (clés, guillemets, index, jokers, `null`, erreurs). |
| LNX-03 | `crates/phasma-core/src/trigger.rs` (`evaluate_condition`) ; test `same_results_as_android`. |
| LNX-10 (build) | `image/Containerfile` construit en CI sur la PR #3 (run 46789416017, job `build`, ~6 min) : compilation Rust dans Fedora 44, base `quay.io/fedora-ostree-desktops/cosmic-atomic:44`, os-release renommé, `phasma-update.timer` et `phasma-update-notify.path` activés, `bootc container lint` : 14 contrôles passés, 1 ignoré. Publication et démarrage réel non vérifiés (G-02, G-06). |
| LNX-20 (calcul) | `crates/phasma-depth/src/parallax.rs` (`ParallaxConfig::offsets`, `normalize_pointer`, `Smoother`) ; 3 tests : le premier plan bouge le plus et à l'opposé du pointeur, lissage identique à 30 et 144 images/s. Rendu à l'écran absent (G-10). |
| LNX-21 | `crates/phasma-depth/src/midas.rs` (`Midas::load`, `estimate`, `upscale`) et `layers.rs` (`DepthMap`, `split_layers`, `push_pull_fill`) ; 11 tests, dont `real_model_sees_the_bottom_closer` avec le vrai `model-small.onnx` (SHA-256 vérifié) : bas de la scène 0,64, haut 0,05 (1 = proche). Démo : `phasma-shell depth crates/phasma-depth/tests/fixtures/scene.png --model model-small.onnx --out couches/` écrit `profondeur.png` et 4 couches en 0,7 s (build release) ; l'arbre et la balle sont vus comme les plus proches, et les couches décalées de ±24 px ne laissent aucun trou. |
| LNX-11/12 (logique) | `crates/phasma-update/src/lib.rs` (`Config::load`, `scheduled_plan`, `apply_plan`, `available_update`) ; 9 tests (modes, repli sur « proposée » si le fichier est cassé, jamais de `--apply` qui redémarre, détection d'une image disponible ou déjà préparée). Démo : `cargo run -p phasma-update -- --dry-run scheduled` affiche `bootc upgrade --quiet` puis `flatpak update --system --noninteractive -y`. |
| Revue de code | `.github/workflows/claude-review.yml` (revue Claude, remplace CodeRabbit) : sur la PR #5, runs 46801779779 et 46801963256 verts, deux synthèses « Revue Claude » publiées par `github-actions[bot]`. `@claude` (job `mention`) non vérifié. |

Démo : `cargo run -p phasma-shell -- check-widget crates/phasma-core/tests/fixtures/widget-exemple.json crates/phasma-core/tests/fixtures/widget-exemple-reponse.json` affiche `OK meteo-paris (Météo Paris), 3 champ(s)` puis les valeurs lues (`Température (°C) = 7.0`, `Vent (km/h) = 14.2`, `Mesure = 2026-12-02T09:00`).

Commandes vérifiées le 2026-12-02 (Rust 1.97) : `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (36 tests verts, dont le cas « fichier /etc illisible » ; le test du vrai modèle MiDaS tourne en CI avec `PHASMA_MIDAS_MODEL`).
