# CLAUDE.md

**PHASMA Linux** : version Linux de PHASMA (repo Android : `TimotheSandt/Phasma`). Deux parties dans ce dépôt :
- `crates/` : workspace Rust. `phasma-core` (logique pure : widgets JSON au format Android, JSONPath, conditions de Screen States) et `phasma-shell` (le shell COSMIC ; pour l'instant un outil en ligne de commande).
- `crates/phasma-update` : réglage des mises à jour de la distribution (auto / proposée / manuelle).
- `crates/phasma-depth` : fond parallax (profondeur MiDaS ONNX via tract, découpe en couches, calcul des décalages). Le modèle (66,8 Mo) n'est **jamais** versionné : `phasma-shell model` le télécharge dans `~/.cache/phasma/models` (SHA-256 vérifié).
- `crates/phasma-wallpaper` : le fond à l'écran (layer-shell + wgpu). Test sans écran : `scripts/test-fond-sway.sh` (paquets `sway grim mesa-vulkan-drivers`).
- `crates/phasma-net` : appels d'API des widgets (réseau local refusé sans accord, pas de redirection, aucun secret dans les messages).
- `crates/phasma-home` : la page d'accueil (libcosmic, layer-shell « bottom ») : apps de la page, changement de page, souris transmise au fond. Test sans écran : `scripts/test-accueil-sway.sh` (paquets `sway grim mesa-vulkan-drivers libxkbcommon-dev dbus systemd python3`).
- `crates/phasma-theme` : le style appliqué à COSMIC (thème, puis barre et dock), réglages d'avant gardés et remis à l'identique.
- `image/` : fichiers du système (`system_files/`), polices, logo du démarrage, posés par les paquets Debian (`packaging/deb/`, LNX-100). `packaging/apt/` : dépôt apt public `TimotheSandt/phasma-apt` (GitHub Pages), publié et signé par `apt.yml` au tag `v*` (LNX-103). `packaging/iso/` : ISO de Pop!_OS 26.04 avec PHASMA et sans Flatpak (LNX-102).

## À lire avant de travailler
1. `docs/STATUS.md` (ce qui est prouvé), `docs/GAPS.md`, `docs/QUESTIONS.md`.
2. `docs/MILESTONES.md` et `docs/FEATURES.md` (identifiants `LNX-xx`).
3. `docs/ARCHITECTURE.md` (crates, couches, choix de la base de distro).
4. `docs/VISION.md`. Contexte historique : docs « Desktop v1.0 » (concept CustomShell, Tauri) dans les fichiers du projet Claude, `knowledge/`. Ils ne font **pas** foi quand ils contredisent `docs/ARCHITECTURE.md`.

## Commandes (vérifiées le 2026-12-02, Linux, Rust 1.97 stable ; minimum 1.93 à cause de libcosmic)
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p phasma-shell -- check-widget crates/phasma-core/tests/fixtures/widget-exemple.json
cargo run -p phasma-shell -- check-widget crates/phasma-core/tests/fixtures/widget-exemple.json crates/phasma-core/tests/fixtures/widget-exemple-reponse.json   # 2e argument facultatif : une réponse d'API, affiche les valeurs lues
cargo run -p phasma-update -- --dry-run scheduled   # montre ce que ferait le minuteur
# Modèle : https://github.com/isl-org/MiDaS/releases/download/v2_1/model-small.onnx (SHA-256 dans midas.rs::MODEL_SHA256)
PHASMA_MIDAS_MODEL=/chemin/model-small.onnx cargo test -p phasma-depth real_model   # test avec le vrai modèle
cargo run --release -p phasma-shell -- depth crates/phasma-depth/tests/fixtures/scene.png --model /chemin/model-small.onnx --out /tmp/couches
cargo run --release -p phasma-shell -- wallpaper photo.jpg   # fond parallax (bureau Wayland ; télécharge le modèle au premier lancement)
cargo run -p phasma-shell -- apps cosmic   # apps installées (identifiant, nom), filtrées
cargo run -p phasma-shell -- pages add 2 com.system76.CosmicTerm && cargo run -p phasma-shell -- pages   # pages d'accueil (~/.config/phasma/pages.toml)
cargo run --release -p phasma-shell -- home   # page d'accueil (bureau Wayland), à lancer avec le fond
cargo run -p phasma-shell -- widget-add crates/phasma-core/tests/fixtures/widget-exemple.json && cargo run -p phasma-shell -- widget-test meteo-paris && cargo run -p phasma-shell -- pages widget 1 meteo-paris   # widget (réseau)
cargo run -p phasma-shell -- state-add etat.json && cargo run -p phasma-shell -- state activate <id> && cargo run -p phasma-shell -- states   # Screen States (format : docs/ARCHITECTURE.md)
cargo run -p phasma-shell -- style && cargo run -p phasma-shell -- style set style D1 && cargo run -p phasma-shell -- state style <id> D4   # styles du bureau (L7, ~/.config/phasma/style.toml) ; ATTENTION : met aussi COSMIC au style, thème et barre (cosmic off pour remettre)
cargo run -p phasma-theme --example planche_curseurs /tmp/curseurs.png   # curseurs CU1 à CU5 (LNX-73)
cargo run -p phasma-shell -- launcher   # lanceur PHASMA de l'accueil (touche Super) ; sans accueil : cosmic-launcher
cargo run -p phasma-shell -- applet   # pastille d'état (SS1) : lancée par cosmic-panel ; seule, s'ouvre en fenêtre
scripts/test-styles-sway.sh target/debug /tmp/styles   # styles sur sway sans écran (après cargo build --examples --bins)
scripts/test-lanceur-sway.sh target/debug /tmp/lanceur   # lanceur sur sway sans écran (wtype requis)
scripts/test-widgets-sway.sh target/debug <modèle.onnx> /tmp/widgets   # widgets WD1, WD2, WD4 sur sway (wtype, jq)
scripts/test-etats-sway.sh target/debug /tmp/etats   # Screen States SS3, PX3, SS4 sur sway (wtype, python3)
scripts/test-parallax-sway.sh target/debug <modèle.onnx> /tmp/parallax   # glissement du fond avec les pages et les états
scripts/test-veille-sway.sh target/debug <modèle.onnx> /tmp/veille   # veille VR2 (environ 3 min : deux attentes d'une minute)
scripts/test-demarrage.sh target/debug <modèle.onnx> /tmp/demarrage   # thème de démarrage VR3 (couches, script, installation)
scripts/test-animations-sway.sh target/debug /tmp/animations   # animations MB1 à MB5 ralenties, cadres FE2 et FE4 de l'éditeur
cargo run --release -p phasma-shell -- wallpaper-set photo.jpg && cargo run -p phasma-shell -- wallpaper-config   # choisit l'image (~/.config/phasma/wallpaper.toml), puis affiche les réglages retenus
cargo build --release -p phasma-shell -p phasma-wallpaper --examples --bins && scripts/test-fond-sway.sh target/release /chemin/model-small.onnx /tmp/fond
scripts/test-accueil-sway.sh target/release /chemin/model-small.onnx /tmp/accueil   # accueil : clic, molette, souris transmise au fond
packaging/deb/construire.sh /tmp/paquets   # paquets phasma, phasma-model, phasma-sans-flatpak (sur Ubuntu 26.04 ou Pop!_OS 26.04, ou dans docker run ubuntu:26.04)
scripts/test-deb.sh /tmp/paquets   # en root sur un Ubuntu 26.04 jetable : installation, mises à jour par apt, désinstallation
sudo packaging/iso/construire.sh pop-os_26.04.iso /tmp/paquets phasma-linux.iso   # ISO PHASMA (squashfs-tools, xorriso, réseau)
scripts/test-apt.sh /tmp/paquets   # dépôt apt : en root sur Ubuntu 26.04 jetable (docker run ubuntu:26.04)
scripts/test-iso-vm.sh phasma-linux.iso /tmp/iso   # démarre l'ISO dans une VM (KVM, OVMF)
gh workflow run iso.yml   # ISO d'installation en CI (artefact du run)
```

## Règles Git (méthode de Timothe, identiques au repo Android)
- `main` : versions validées, **réservée à Timothe**. L'IA ne la modifie jamais.
- `dev` : intégration, uniquement par PR. Un jalon vit sur `milestone/L<n>` (depuis `dev`) ; branches courtes `feat/`, `fix/`, `chore/`, `docs/` depuis le jalon, PR vers le jalon.
- L'IA fusionne vers `milestone/*` et `dev` quand la CI est verte et la revue Claude traitée, sauf si la PR `dev` → `main` du jalon précédent n'est pas fusionnée. Timothe ouvre/fusionne `dev` → `main` (merge commit) et pose le tag.
- Commits `type(ID): résumé` en français (`ID` = `LNX-xx` ou thème court). Interdits : push forcé, `--no-verify`, réécriture d'historique partagé, secrets, gros binaires (modèles ONNX, ISO).

## Revue de code
- Chaque PR vers `main`, `dev` ou `milestone/**` (hors brouillon) est revue par Claude : `.github/workflows/claude-review.yml` (action `anthropics/claude-code-action`, secret `CLAUDE_CODE_OAUTH_TOKEN`, abonnement de Timothe). CodeRabbit n'est plus utilisé.
- Les commentaires sont signés `claude-review[bot]` (app GitHub de Timothe : variable `CLAUDE_REVIEW_CLIENT_ID`, secret `CLAUDE_REVIEW_PRIVATE_KEY`), ou `github-actions[bot]` si l'app n'est pas configurée.
- La revue publie des commentaires en ligne et une synthèse « Revue Claude » (job `revue`). Attendre la fin de ce job et des jobs CI, puis un seul tri : corriger maintenant / jalon ultérieur / désaccord argumenté.
- `@claude` dans un commentaire de revue relance Claude sur la PR (job `mention`). Dans un commentaire de conversation, il ne répond qu'une fois le workflow présent sur `main` (limite GitHub : `issue_comment` lit `main`).

## Règles de travail
- Preuve avant case cochée : fichier + symbole + test ou commande de démo + résultat. Sinon « Partiel »/« Absent ».
- Aucun stub présenté comme fonctionnel : tout manque va dans `docs/GAPS.md`.
- `phasma-core` n'importe aucun crate graphique, Wayland ou réseau (testable partout). Le format des widgets et des Screen States reste **compatible avec l'app Android** : un changement de format se fait des deux côtés.
- Décision d'architecture imprévue : `docs/QUESTIONS.md` + demander à Timothe (seulement pour les choix importants).

## Terminé
`cargo fmt --check`, `clippy -D warnings` et `cargo test` passent en local et en CI ; tests ajoutés pour la logique pure ; ce qui exige un vrai bureau COSMIC (rendu, layer-shell) est noté dans GAPS avec la démo manuelle ; `STATUS.md`/`FEATURES.md` à jour.
