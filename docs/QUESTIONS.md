# Questions ouvertes — PHASMA Linux

## Q-01 — Base de la distribution (2026-12-02, tranchée)
Timothe a validé Fedora COSMIC Atomic, avec un réglage auto / proposée / manuelle (LNX-12). Proposition retenue : Fedora COSMIC Atomic (image bootc, mises à jour atomiques automatiques avec retour arrière, même bureau COSMIC que Pop!_OS). Alternative : remasteriser Pop!_OS / Ubuntu 24.04 LTS + `unattended-upgrades` (pas de retour arrière, ISO à refaire nous-mêmes).

## Q-02 — Visibilité du dépôt et de l'image (2026-12-02, tranchée)
Timothe a créé le dépôt en **public** : minutes GitHub Actions illimitées et image GHCR téléchargeable sans identifiant par les PC. Conséquence : aucun secret ni donnée personnelle dans le dépôt.
Attention : un dépôt public ne rend pas forcément le **paquet GHCR** public. À la première publication de l'image (L2), vérifier sa visibilité dans les réglages du paquet et la passer en public si besoin ; sinon les PC ne peuvent pas télécharger les mises à jour sans jeton.

## Q-03 — Licence (2026-12-02, ouverte)
Le dépôt est public mais sans licence : par défaut, tous droits réservés (personne ne peut réutiliser le code). Les crates déclarent `LicenseRef-Proprietary` en attendant. À choisir si Timothe veut ouvrir le code (MIT/Apache-2.0, GPL-3.0 comme COSMIC…).

## Q-04 — L'accueil PHASMA remplace les icônes du bureau de COSMIC (2026-12-02, choix par défaut)
L'accueil (apps par page, comme sur Android) et les icônes du bureau de `cosmic-files-applet` ne peuvent pas coexister : les deux couvrent l'écran sur la même couche et un seul reçoit la souris. Choix par défaut, comme un lanceur Android remplace l'écran d'accueil : dans l'image PHASMA, l'accueil prend la place des icônes de cosmic-files (fichiers du dossier Bureau, Corbeille), et le service « Afficher dans le dossier » est gardé. Retour possible au bureau d'origine : créer `~/.config/phasma/bureau-cosmic` puis rouvrir la session (fait dans l'image, `image/system_files/usr/libexec/phasma/bureau`). À dire si Timothe préfère garder les icônes du dossier Bureau (on pourrait alors les afficher dans une page PHASMA).

## Q-05 — Interface de l'accueil : libcosmic (2026-12-02, choix par défaut)
ARCHITECTURE prévoyait libcosmic : retenu pour l'accueil (rendu et thème COSMIC, échelle fractionnaire, texte et icônes du thème gérés). Coût : dépendance git (`pop-os/libcosmic`, figée par `Cargo.lock`), Rust 1.93 minimum, 1 min 20 de compilation en plus, `libxkbcommon` à l'exécution. Le fond reste en smithay-client-toolkit + wgpu (déjà prouvé), dans un processus à part.

## Q-06 — Refonte de la direction artistique du bureau (2026-12-03, ouverte)
Même démarche que la refonte Android (Q-52 du dépôt Android) : un rapport d'options avec maquettes, sans rien coder avant le choix de Timothe. Rapport : artifact privé https://claude.ai/artifact/A1C6WdQeYizQbBAgrb4hUt, copie dans `docs/design/2026-12-03-refonte-da-bureau.html`.
- Repris d'Android sans revoter : les cinq styles D1 à D5 au choix de l'utilisateur (D5 en option), typos TY1-TY5, icônes IC1-IC2 (IC3-IC5 en option), widgets WS1-WS5, animations MO1-MO5, changements d'état TR1-TR4 ; un Screen State peut imposer son style ; logos LO6-LO10 communs aux deux plateformes.
- Options propres au bureau : BU1-BU5 (les styles sur le bureau), BA1-BA5 (barre et dock), FE1-FE5 (fenêtres), CU1-CU5 (curseurs), LA1-LA4 (lanceur), WD1-WD4 (place des widgets), SS1-SS4 (Screen States), VR1-VR3 (verrouillage, veille, démarrage), PX1-PX3 (parallax au changement d'espace : fond agrandi, couches qui glissent à des vitesses différentes), MB1-MB5 (animations).
- Conseil : D2 par défaut, BA1, FE1 + FE5, CU1, LA2, WD1, SS1 + SS2, PX1, VR2 (réglages de COSMIC et surfaces PHASMA seulement, sans modifier COSMIC).
- Point à trancher avec le choix : `VISION.md` met les curseurs et décorations de fenêtres personnalisés hors périmètre. Retenir CU, FE2 ou FE4 rouvre ce point. Les animations des fenêtres des autres apps et la mise en page de l'écran de verrouillage demanderaient de modifier COSMIC (cosmic-comp, cosmic-greeter).
