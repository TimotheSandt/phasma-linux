# Architecture — PHASMA Linux

## Choix techniques
| Sujet | Choix | Pourquoi |
|---|---|---|
| Langage | Rust (édition 2024) | Comme COSMIC ; déjà prévu par l'ancien concept Desktop. |
| Interface | libcosmic (iced) + surfaces layer-shell (`zwlr_layer_shell_v1`) | Rendu identique à COSMIC, fond et panneaux posés par le compositeur `cosmic-comp`. Remplace Tauri/WebView de l'ancien concept. |
| Rendu parallax | wgpu (shader) | GPU, une texture par couche de profondeur. |
| Profondeur IA | MiDaS au format ONNX via `ort` | Même modèle que sur Android ; téléchargé au premier lancement, jamais versionné. |
| Stockage | TOML (config) + SQLite (`rusqlite`) si besoin | Simple, lisible. |
| Distribution | Image bootc sur **Fedora COSMIC Atomic** (validé le 2026-12-02) | Mises à jour atomiques automatiques avec retour arrière. |

## Pages d'accueil (LNX-32)
Le bureau PHASMA a **plusieurs pages**, comme l'écran d'accueil Android : chaque page a ses propres apps et widgets, et on passe de l'une à l'autre par glissement ou raccourci. C'est distinct des bureaux virtuels de COSMIC (qui regroupent des fenêtres) : une page change ce qui est posé sur le fond, pas les fenêtres ouvertes. Les Screen States suspendus prennent des pages à gauche de la page d'accueil, comme sur Android.

## Crates
- `phasma-core` : logique pure (widgets JSON, JSONPath, conditions, plus tard moteur de Screen States). **N'importe rien de graphique, de Wayland ni de réseau.**
- `phasma-update` : politique de mise à jour (modes, plan d'actions, lecture de `bootc status`) et binaire `phasma-update`.
- `phasma-shell` : binaire. Assemble l'interface (à venir) et les outils en ligne de commande.
- À venir : `phasma-depth` (ONNX, découpe en couches), `phasma-net` (appels d'API des widgets).

Règle de couches : `phasma-core` en bas, importé par tous, n'importe aucun autre crate du workspace.

## Distribution (validée par Timothe le 2026-12-02)
- `image/Containerfile` : `FROM quay.io/fedora-ostree-desktops/cosmic-atomic:<version>` + paquet PHASMA + identité visuelle.
- GitHub Actions reconstruit l'image chaque jour (correctifs Fedora inclus) et la publie sur GHCR.
- Réglage des mises à jour (LNX-12), demandé par Timothe :
  - **Automatique** (défaut) : `phasma-update.timer` (toutes les 6 h) lance `bootc upgrade` : l'image est téléchargée et préparée, appliquée au redémarrage suivant. Jamais de redémarrage forcé (le minuteur bootc d'origine, qui redémarre, est désactivé).
  - **Proposée** : le même minuteur lance seulement `bootc upgrade --check` ; si une image plus récente existe, il écrit `/run/phasma/update-available`, que surveille le service utilisateur `phasma-update-notify.path`. La notification propose « Mettre à jour » (via `pkexec phasma-update apply`) ou « Plus tard ».
  - **Manuelle** : aucune vérification automatique, l'utilisateur lance la mise à jour lui-même.
- Sur le PC : `bootc` télécharge la nouvelle image en arrière-plan et l'applique au redémarrage ; l'image précédente reste disponible pour revenir en arrière. Les apps Flatpak se mettent à jour seules.
- ISO d'installation produite par `bootc-image-builder` (jalon L6).
