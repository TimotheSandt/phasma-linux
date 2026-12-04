# PHASMA Linux

Version Linux de [PHASMA](https://github.com/TimotheSandt/Phasma) : un shell pour le bureau COSMIC
(fond d'écran découpé en couches de profondeur par IA et animé en parallax, lanceur, widgets
branchés sur des API, Screen States), puis une distribution dédiée qui se met à jour toute seule.

État : L1 (socle) publié en v0.1.0, L2 (image système et mises à jour) en v0.2.0 ; L3 (fond parallax) dans `dev`, en attente de `main` (v0.3.0) ; L4 (accueil, pages, widgets), L5 (Screen States), L6 (ISO d'installation) et L7 (refonte de la direction artistique) terminés côté code sur leurs branches de jalon. Voir [`docs/STATUS.md`](docs/STATUS.md) et [`docs/MILESTONES.md`](docs/MILESTONES.md).

```bash
cargo test --workspace
cargo run -p phasma-shell -- check-widget crates/phasma-core/tests/fixtures/widget-exemple.json crates/phasma-core/tests/fixtures/widget-exemple-reponse.json
```
