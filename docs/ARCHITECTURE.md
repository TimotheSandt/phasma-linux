# Architecture — PHASMA Linux

## Choix techniques
| Sujet | Choix | Pourquoi |
|---|---|---|
| Langage | Rust (édition 2024) | Comme COSMIC ; déjà prévu par l'ancien concept Desktop. |
| Interface | libcosmic (iced) + surfaces layer-shell (`zwlr_layer_shell_v1`) | Rendu identique à COSMIC, fond et panneaux posés par le compositeur `cosmic-comp`. Remplace Tauri/WebView de l'ancien concept. |
| Rendu parallax | Surface layer-shell (smithay-client-toolkit) + wgpu | GPU, une texture par couche de profondeur, posée en arrière-plan par `cosmic-comp`. |
| Profondeur IA | MiDaS v2.1 small au format ONNX via `tract` (pur Rust) | Même modèle que sur Android ; téléchargé au premier lancement, jamais versionné. `tract` plutôt que `ort` : aucune bibliothèque native à embarquer dans l'image, 0,7 s par image en release (calcul fait une seule fois par fond d'écran). |
| Stockage | TOML (config) + SQLite (`rusqlite`) si besoin | Simple, lisible. |
| Distribution | Image bootc sur **Fedora COSMIC Atomic** (validé le 2026-12-02) | Mises à jour atomiques automatiques avec retour arrière. |

## Pages d'accueil (LNX-32)
Le bureau PHASMA a **plusieurs pages**, comme l'écran d'accueil Android : chaque page a ses propres apps et widgets, et on passe de l'une à l'autre par glissement ou raccourci. C'est distinct des bureaux virtuels de COSMIC (qui regroupent des fenêtres) : une page change ce qui est posé sur le fond, pas les fenêtres ouvertes. Les Screen States suspendus prennent des pages à gauche de la page d'accueil, comme sur Android.

## Crates
- `phasma-core` : logique pure (widgets JSON, JSONPath, conditions, plus tard moteur de Screen States). **N'importe rien de graphique, de Wayland ni de réseau.**
- `phasma-update` : politique de mise à jour (modes, plan d'actions, lecture de `bootc status`) et binaire `phasma-update`.
- `phasma-shell` : binaire. Assemble l'interface (à venir) et les outils en ligne de commande.
- `phasma-depth` : estimation de profondeur MiDaS (fonctionnalité `midas`, tract), téléchargement vérifié du modèle (fonctionnalité `download`), découpe en couches avec remplissage de l'arrière-plan, calcul du parallax. Aucune dépendance Wayland : testable partout.
- `phasma-wallpaper` : le fond d'écran à l'écran (smithay-client-toolkit + wgpu). Seul crate du workspace autorisé à contenir du code `unsafe` (`unsafe_code = "deny"` au lieu de `forbid`), pour un seul bloc commenté : donner la surface Wayland à wgpu.
- `phasma-home` : la page d'accueil (libcosmic). Une surface layer-shell « bottom » par écran, transparente, au-dessus du fond. Reçoit les apps et les pages du shell (pas de lecture de fichiers elle-même), et transmet le pointeur au fond.
- `phasma-theme` (L7) : le style appliqué à COSMIC par ses propres réglages (`~/.config/cosmic/com.system76.CosmicTheme.*`, plus tard la barre et le dock), avec les types de `cosmic-theme` à la révision de libcosmic. Les réglages d'avant PHASMA sont copiés dans `~/.local/state/phasma/cosmic-avant` avant la première écriture et remis à l'identique avec `style set cosmic off`. Aucune modification de COSMIC (Q-07).
- `phasma-net` : appels d'API des widgets (ureq, certificats du système), avec les garde-fous de G-12 : réseau local refusé sans accord, pas de redirection, délais et taille bornés, aucun secret dans les messages. Le choix « réseau local autorisé » est propre à la machine (`~/.config/phasma/widgets.toml`), hors du format JSON partagé avec Android.

## Accueil et fond : qui reçoit la souris (L4)
Sous COSMIC, la surface posée au-dessus du fond sur la couche « bottom » reçoit toute la souris du bureau (c'est le cas des icônes de cosmic-files, puis de l'accueil PHASMA). Le fond (couche « background ») ne la voit donc jamais. L'accueil envoie la position du pointeur au fond par un socket Unix datagramme, `$XDG_RUNTIME_DIR/phasma-pointer.sock`, au format texte de `phasma_core::pointer` (`P <écran> x y largeur hauteur`, `L <écran>`, et `V <écran> x y` pour la page montrée, LNX-77 : l'accueil l'envoie à chaque changement de page, et toutes les 2 s au cas où le fond a redémarré ; le fond fait glisser ses couches vers cette place, le premier plan le plus, avec une marge agrandie d'autant). Le fond garde aussi le pointeur direct (compositeurs sans couche au-dessus, comme sway nu). Deux processus séparés : le fond peut redémarrer sans l'accueil, et inversement.

Règle de couches : `phasma-core` en bas, importé par tous, n'importe aucun autre crate du workspace.

## Fond parallax (L3)
1. Au choix d'un fond : MiDaS estime la profondeur (1 = proche), l'image est découpée en N couches (4 par défaut). Chaque couche est opaque sur sa zone et sur tout ce qui est devant, avec des couleurs reconstruites (« push-pull ») : quand une couche glisse, on voit un arrière-plan plausible et jamais de trou. Résultat mis en cache, le calcul n'est pas refait à chaque démarrage.
2. Au rendu : chaque couche est décalée à l'opposé du pointeur, d'autant plus qu'elle est proche (24 px au premier plan, 15 % de ça pour le fond), avec un lissage exponentiel indépendant de la fréquence d'images. L'image est agrandie de la marge maximale pour qu'aucun bord ne soit visible.
3. Contrainte Wayland : un fond d'écran ne reçoit la position du pointeur que quand celui-ci est sur le bureau (aucune fenêtre dessus). Ailleurs, la scène revient doucement au centre. C'est le comportement attendu d'un fond animé sous Wayland ; l'accéléromètre d'un portable est une autre source possible.

## Distribution (validée par Timothe le 2026-12-02)
- `image/Containerfile` : `FROM quay.io/fedora-ostree-desktops/cosmic-atomic:<version>` + paquet PHASMA + identité visuelle.
- GitHub Actions reconstruit l'image chaque jour (correctifs Fedora inclus) et la publie sur GHCR.
- Réglage des mises à jour (LNX-12), demandé par Timothe :
  - **Automatique** (défaut) : `phasma-update.timer` (toutes les 6 h) lance `bootc upgrade` : l'image est téléchargée et préparée, appliquée au redémarrage suivant. Jamais de redémarrage forcé (le minuteur bootc d'origine, qui redémarre, est désactivé).
  - **Proposée** : le même minuteur lance seulement `bootc upgrade --check` ; si une image plus récente existe, il écrit `/run/phasma/update-available`, que surveille le service utilisateur `phasma-update-notify.path`. La notification propose « Mettre à jour » (via `pkexec phasma-update apply`) ou « Plus tard ».
  - **Manuelle** : aucune vérification automatique, l'utilisateur lance la mise à jour lui-même.
- Sur le PC : `bootc` télécharge la nouvelle image en arrière-plan et l'applique au redémarrage ; l'image précédente reste disponible pour revenir en arrière. Les apps Flatpak se mettent à jour seules.
- ISO d'installation produite par `bootc-image-builder` (jalon L6).

## Screen States (L5)
Moteur porté d'Android (`phasma_core::states`, mêmes règles que `screenstates/` d'Android v0.10). Un état par fichier `~/.config/phasma/states/<id>.json` :
```json
{"id": "course", "name": "Course F1", "priority": 5, "displayMode": "OVERLAY_LEFT",
 "trigger": {"type": "combined",
             "slots": [{"days": ["SUNDAY"], "start": "13:30", "end": "16:00"}],
             "condition": {"widgetId": "f1", "field": "statut", "operator": "eq", "value": "live"}},
 "apps": ["f1tv"], "widgets": ["f1"]}
```
`trigger` a exactement le format de `ScreenStateEntity.triggerJson` d'Android (`manual`, `api`, `schedule`, `combined` ; `{}` = manuel). `widgetId` et `field` désignent un widget installé et l'`id` d'un de ses champs. L'état du moteur (actif, pile des états en pause, refus) est dans `$XDG_STATE_HOME/phasma/screen-states.json`. L'accueil évalue les déclencheurs (anti-rebond 30 s, toutes les 30 s et à chaque donnée) et applique les décisions ; `phasma-shell state …` agit comme l'utilisateur.

## Styles du bureau (L7, refonte de la DA)
Choix de Timothe dans `QUESTIONS.md` Q-06 ; rapport : `docs/design/2026-12-03-refonte-da-bureau.html`.
- `phasma_core::style` (LNX-70) : les styles d'Android (`LauncherStyle`, mêmes noms stockés : `MATRIX`, `STRATA`, `SPECTRE`, `INSTRUMENT`, `INDEX`, plus `GLASSY` et `OPAQUE`), et pour chacun ses jetons (`StyleTokens` : couleurs, arrondi, polices TY1 à TY5, barre, cadre des fenêtres, curseur, lanceur, widgets, animations), repris du rapport. Les options du rapport sont des énumérations dont le code (`BA3`, `FE2`, `CU4`…) est aussi la forme stockée.
- Choix de l'utilisateur : `~/.config/phasma/style.toml` (`StyleSettings`, sinon `/usr/share/phasma/style.toml`, sinon D2). Chaque réglage absent prend la valeur du style. Tout ce qui est Oui ou Bof dans Q-06 est un choix offert.
- Style imposé par un Screen State : `launcherStyle` dans le JSON de l'état (nom d'Android) et `accentColor` (ARGB, comme `ScreenStateEntity`). Règle d'Android T-110 : un autre style apporte tout son aspect (accent, arrondi, police, cadre, curseur, cartes, animations) ; l'organisation (place de la barre, lanceur, place des widgets, signaux) reste celle de l'utilisateur. `StyleSettings::look_for(état actif)` donne le `Look` résolu.
- L'accueil relit `style.toml` toutes les 2 s et recalcule le `Look` à chaque changement d'état ; un fichier cassé est signalé et le dernier style valide reste.
- Thème de COSMIC (LNX-71, `phasma-theme`) : à chaque nouveau `Look`, l'accueil écrit le thème (constructeur, thème construit, mode clair ou sombre) comme le fait `cosmic-settings` ; les apps de COSMIC le relisent seules. Fenêtres claires (D4, D5) : thème clair. FE5 : accent et fond des apps teintés par l'état.
- Curseurs (LNX-73, `phasma-theme::cursor`) : au même moment, le thème XCursor `phasma-curseur` est réécrit (forme CU du style, accent du `Look`) et le thème `default` de l'utilisateur en hérite ; une variable `XCURSOR_THEME` de la session passe avant.
- Lanceur (LNX-74) : l'accueil écoute `$XDG_RUNTIME_DIR/phasma-lanceur.sock` ; `phasma-shell launcher` y envoie « basculer » (sinon lance `cosmic-launcher`). Le style règle l'action `Launcher` des raccourcis de COSMIC (touche Super) sur cette commande (`phasma-theme::shortcuts`). Le lanceur est une surface `overlay` plein écran de l'accueil, avec le clavier, dans la disposition LA du `Look`.
- Widgets (LNX-75) : la place vient du `Look` (WD1 à WD3). WD1 : une surface `bottom` transparente sans entrée par écran (cartes à `Page::spots`), les poignées de déplacement sont sur la surface de l'accueil. WD2 : une surface `top` ancrée à droite avec zone exclusive. WD4 : `phasma-shell dashboard` envoie « tableau » sur le socket du lanceur ; surface `overlay` avec le clavier. Super + W est un raccourci `custom` de COSMIC écrit par `phasma-theme::shortcuts`.
- Screen States au bureau (LNX-76) : SS3, une surface `overlay` sans entrée par écran, bordée de la couleur de l'état actif (`app/edges.rs`). PX3 (réglage `parallax`) : la molette horizontale tourne les pages de l'accueil, la verticale passe aux pages des états actif et en pause (`model::spaces_position`) ; PX1 garde la file unique. L'éditeur SS4 (`phasma_home::editor`, fenêtre `fr.phasma.StatesEditor`, `phasma-shell states-editor`) réécrit le JSON d'un état par `phasma_core::state_edit::rewrite`, qui ne touche que les clés qu'il édite ; l'accueil relit le dossier des états.
- Veille (LNX-78, VR2) : le fond écrit au lancement les contours de ses couches (`phasma_depth::contours::contour_mask`, PNG en niveaux de gris, `$XDG_RUNTIME_DIR/phasma-veille.png`, écrit puis renommé). L'accueil attend l'inactivité sur sa propre connexion Wayland (`ext-idle-notify-v1`, délai `sleep_after` du style, `app/sleep.rs`) et pose alors une surface `overlay` noire par écran : contours teintés (`Look::sleep_ink`) et heure. Le retour du compositeur, la souris ou une touche la referment ; `phasma-shell sleep` (« veille » sur la socket du lanceur) la montre tout de suite.
- Démarrage (LNX-78, VR3) : thème Plymouth `script` dans `image/system_files/usr/share/plymouth/themes/phasma`. L'image le complète à sa construction (logo M4 rendu par `rsvg-convert`, trois couches du fond par défaut par `phasma-shell boot-theme`), le met par défaut et refait l'initramfs. Rien dans COSMIC n'est touché (Q-07).
- Animations (LNX-79, MB1 à MB5) : courbes pures dans `phasma_core::motion` (`frame` : opacité, décalage vertical, carrés de MB4, à un instant de l'ouverture ou de la fermeture). L'accueil (`app/motion.rs`) anime ses propres surfaces : lanceur, tableau de bord, annonce, surfaces de widgets (ouverture seulement). La veille n'est pas animée : elle redessine une grande image, et un fondu la ralentissait trop (plus de 2 s pour paraître sous sway en debug). L'horloge part quand la surface est montrée (`Opened`), et une fermeture garde la surface jusqu'à la fin de l'animation. L'opacité passe par un `Look` fondu (`Look::faded`) que les vues lisent par `vlook()` (la surface en cours de dessin est notée dans `viewing`) ; le décalage par un `pin` sur toute la surface ; les carrés par un canvas posé sur le panneau. Images à 16 ms tant qu'une animation tourne, rien sinon. `PHASMA_MOTION_SCALE` (1 à 20) ralentit tout. Les fenêtres des autres apps gardent les animations de COSMIC (Q-07).
- Cadre des apps PHASMA (LNX-79, FE2 et FE4) : l'éditeur des états cache la barre de titre de COSMIC (`show_headerbar`) et dessine la sienne (`phasma_core::style::OwnHeader`) : FE2, trois points en haut de la colonne de gauche (fermer en accent, réduire, agrandir ; la bande déplace la fenêtre) et le titre dans la page ; FE4, une ligne en chasse fixe `01 · ÉTATS · ~/.config/phasma/states` (`module_header`), ses signes de fenêtre et un filet d'accent quand la fenêtre a le focus. FE1, FE3, FE5 : la barre de COSMIC, réglée par le thème.
- Barre et dock (LNX-72, `phasma-theme::panel`) : même moment, mêmes clés que `cosmic-panel-config` (bord, îlot, masquage, fond, opacité, arrondi, applets, panneaux présents). Avec SS1, la pastille `fr.phasma.StateApplet` (`phasma-shell applet`, applet libcosmic lancé par cosmic-panel) se met en tête de l'aile droite ; elle lit et écrit le même état du moteur que l'accueil. Avec SS2, l'accueil annonce un état qui démarre de lui-même par une surface `overlay` en haut de l'écran actif (6 s, Annuler).
