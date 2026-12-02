# Architecture — PHASMA Linux

## Choix techniques
| Sujet | Choix | Pourquoi |
|---|---|---|
| Langage | Rust (édition 2024) | Comme COSMIC ; déjà prévu par l'ancien concept Desktop. |
| Interface | libcosmic (iced) + surfaces layer-shell (`zwlr_layer_shell_v1`) | Rendu identique à COSMIC, fond et panneaux posés par le compositeur `cosmic-comp`. Remplace Tauri/WebView de l'ancien concept. |
| Rendu parallax | wgpu (shader) | GPU, une texture par couche de profondeur. |
| Profondeur IA | MiDaS au format ONNX via `ort` | Même modèle que sur Android ; téléchargé au premier lancement, jamais versionné. |
| Stockage | TOML (config) + SQLite (`rusqlite`) si besoin | Simple, lisible. |
| Distribution | Image bootc sur **Fedora COSMIC Atomic** (proposé, voir Q-01) | Mises à jour atomiques automatiques avec retour arrière. |

## Crates
- `phasma-core` : logique pure (widgets JSON, JSONPath, conditions, plus tard moteur de Screen States). **N'importe rien de graphique, de Wayland ni de réseau.**
- `phasma-shell` : binaire. Assemble l'interface (à venir) et les outils en ligne de commande.
- À venir : `phasma-depth` (ONNX, découpe en couches), `phasma-net` (appels d'API des widgets).

Règle de couches : `phasma-core` en bas, importé par tous, n'importe aucun autre crate du workspace.

## Distribution (proposition, en attente de validation)
- `image/Containerfile` : `FROM quay.io/fedora-ostree-desktops/cosmic-atomic:<version>` + paquet PHASMA + identité visuelle.
- GitHub Actions reconstruit l'image chaque jour (correctifs Fedora inclus) et la publie sur GHCR.
- Sur le PC : `bootc` télécharge la nouvelle image en arrière-plan et l'applique au redémarrage ; l'image précédente reste disponible pour revenir en arrière. Les apps Flatpak se mettent à jour seules.
- ISO d'installation produite par `bootc-image-builder` (jalon L6).
