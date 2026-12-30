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

## Q-06 — Refonte de la direction artistique du bureau (2026-12-03, tranchée le soir même)
Même démarche que la refonte Android (Q-52 du dépôt Android) : un rapport d'options avec maquettes, sans rien coder avant le choix de Timothe. Rapport : artifact privé https://claude.ai/artifact/A1C6WdQeYizQbBAgrb4hUt, copie dans `docs/design/2026-12-03-refonte-da-bureau.html`.
- Repris d'Android sans revoter : les cinq styles D1 à D5 au choix de l'utilisateur (D5 en option), typos TY1-TY5, icônes IC1-IC2 (IC3-IC5 en option), widgets WS1-WS5, animations MO1-MO5, changements d'état TR1-TR4 ; un Screen State peut imposer son style ; logos LO6-LO10 communs aux deux plateformes.
- Options propres au bureau : BU1-BU5 (les styles sur le bureau), BA1-BA5 (barre et dock), FE1-FE5 (fenêtres), CU1-CU5 (curseurs), LA1-LA4 (lanceur), WD1-WD4 (place des widgets), SS1-SS4 (Screen States), VR1-VR3 (verrouillage, veille, démarrage), PX1-PX3 (parallax au changement d'espace : fond agrandi, couches qui glissent à des vitesses différentes), MB1-MB5 (animations).
- Conseil : D2 par défaut, BA1, FE1 + FE5, CU1, LA2, WD1, SS1 + SS2, PX1, VR2 (réglages de COSMIC et surfaces PHASMA seulement, sans modifier COSMIC).
- Point à trancher avec le choix : `VISION.md` met les curseurs et décorations de fenêtres personnalisés hors périmètre. Retenir CU, FE2 ou FE4 rouvre ce point. Les animations des fenêtres des autres apps et la mise en page de l'écran de verrouillage demanderaient de modifier COSMIC (cosmic-comp, cosmic-greeter).

**Réponse de Timothe (2026-12-03, 21:26 UTC)** :
- Oui : BU1, BU2, BA1, BA3, FE1, FE4, CU1, CU2, CU4, LA1, LA2, LA3, LA4, WD1, WD2, WD3, SS1, SS2, VR1, VR2, VR3, PX1, MB1, MB2, MB3, MB5, LO8.
- Bof : BA2, BA4, BA5, FE2, FE3, FE5, CU3, CU5, WD4, SS3, SS4, PX3, MB4, LO6, LO9, LO10.
- Non : PX2, LO7.
- Règle, comme sur Android : **tout ce qui est Oui ou Bof devient une option que l'utilisateur peut choisir** (Bof = Timothe l'aime moins, mais on le fait). Seuls PX2 et LO7 sont écartés. BU3 à BU5 n'ont pas reçu de vote : les styles D3 à D5 restent des options, comme sur Android.
- WD4 (tableau de bord) : mettre un fond derrière les widgets pour qu'ils restent lisibles par-dessus les fenêtres.
- MB4 (matrice) : c'est **la fenêtre elle-même** qui apparaît et disparaît en petits carrés, pas un rectangle à part.
- PX3 redéfini : de droite à gauche, on change de **page** à l'intérieur d'un Screen State ; de haut en bas, on change de **Screen State** parmi ceux qui sont actifs. Le parallax suit ces deux sens (PX1 à l'horizontale, couches verticales pour les états).
- Logo : LO8 retenu, mais à améliorer encore (vote commun avec Android). Choix fait côté Android le 2026-12-03 (21:50 UTC) : **M4**, le mot de LO10 avec le P de L8A, dont une partie du P reste cachée derrière la crête ; icône réduite **M2**. Retenu « pour l'instant ». SVG de référence : `docs/design/logo/` du dépôt Android (PR #116, branche `feat/logo-m4`, puis `milestone/refonte-da`) : `phasma-m4.svg` (fond sombre), `phasma-m4-fond-clair.svg`, `phasma-m4-mono.svg` (currentColor), `phasma-m2-icone.svg` (tuile #0B0D0E), `phasma-m2-mono.svg` (icônes symboliques) ; mot en contours, sans police ; encre #F4F4F4 (#141414 sur clair), crête #FF7A59 (#FF5A1F sur clair). Le bureau les reprend tels quels (barre et applets : `m2-mono` ; démarrage Plymouth : `m4` ; icône d'app et « À propos » : `m2-icone` ; curseur CU4 : forme de la crête), sans les redessiner.

## Q-07 — Ce qui demande de modifier COSMIC (2026-12-03, tranchée le 2026-12-04)
Plusieurs choix retenus en Q-06 ne se font pas avec les seuls réglages de COSMIC ni avec les surfaces de PHASMA :
- animations des fenêtres des autres apps (MB1, MB2, MB3, MB4 sur la fenêtre, MB5) : c'est `cosmic-comp` qui les dessine ; System76 les prévoit pour COSMIC Epoch 3, sans date ;
- écran de verrouillage et de connexion (VR1, partie connexion de VR3) : `cosmic-greeter` ;
- liseré irisé de FE3.
Options : (a) attendre Epoch 3 et ne régler que ce que COSMIC expose ; (b) proposer les changements à COSMIC en amont ; (c) maintenir nos propres correctifs de `cosmic-comp` / `cosmic-greeter` dans l'image (coût : rebâtir et suivre chaque version de COSMIC). Proposition : (a) puis (b), jamais (c) sans nouvelle décision.

**Réponse de Timothe (2026-12-04, 00:16 UTC)** : « attendre ». On attend COSMIC Epoch 3 et on propose nos changements en amont ; pas de correctifs maintenus dans l'image. D'ici là, ces animations s'appliquent aux surfaces de PHASMA (lanceur, widgets, annonces, nos apps) et la veille (VR2) et le démarrage Plymouth (VR3) se font sans toucher COSMIC.

## Q-08 — Lots de la refonte du bureau (jalon L7, 2026-12-03, accord le 2026-12-04)
Chaque lot = une PR vers `milestone/L7`. Accord de Timothe pour coder sans attendre L5/L6 sur `main` (2026-12-04, 00:17 UTC : « reprend donc a tout coder ») ; `milestone/L7` part donc de `milestone/L6`.
- **LNX-70** Styles D1 à D5 en jetons (même fichier de jetons qu'Android si possible : changement de format des deux côtés), choix du style, style imposé par un Screen State (BU).
- **LNX-71** Thème COSMIC piloté par le style et l'état : accent, arrondi, verre, liseré actif, fond des apps (FE1, FE3 sans liseré irisé, FE5), remis en partant.
- **LNX-72** Barre et dock : BA1 à BA5 par les réglages de COSMIC, applet « pastille d'état » (SS1), îlot (BA3) qui sert aussi d'annonce (SS2).
- **LNX-73** Curseurs CU1 à CU5 (thème XCursor livré dans l'image) ; changement par état à vérifier.
- **LNX-74** Lanceur PHASMA LA1 à LA4 à la place de celui de COSMIC dans l'image (comme Q-04).
- **LNX-75** Widgets : WD1 (entre les couches), WD2 (colonne), WD3 (grille actuelle), WD4 (tableau de bord, widgets sur fond).
- **LNX-76** Screen States au bureau : SS3 (bords teintés), SS4 (éditeur en fenêtre), navigation PX3 (pages à l'horizontale, états actifs à la verticale).
- **LNX-77** Parallax des espaces et des états : fond agrandi, couches à vitesses différentes (PX1, PX3).
- **LNX-78** Veille en courbes de niveau (VR2) et démarrage Plymouth (VR3, partie PHASMA).
- **LNX-79** Animations des surfaces PHASMA (MB1 à MB5) et cadre des apps PHASMA (FE2, FE4).
- Hors L7 (Q-07 : on attend COSMIC Epoch 3) : animations des fenêtres des autres apps, VR1, liseré irisé.

## Q-09 — Touche du tableau de bord WD4 (2026-12-04, ouverte)
Le rapport de DA met le tableau de bord sur Super + W. Dans COSMIC, Super + W montre déjà les espaces de travail. Codé comme le rapport : Super + W ouvre le tableau de bord (raccourci de l'utilisateur, qui passe devant celui du système), les espaces de travail restent accessibles par la barre. Autre choix possible : Super + D (libre dans COSMIC). À trancher par Timothe ; le changement tient en une ligne (`DASHBOARD_KEY`).

## Q-10 — Base de la distribution, deuxième choix : Pop!_OS 26.04 et apt (2026-12-10, tranchée)
Retours de Timothe sur l'ISO v0.6.0 (Fedora COSMIC Atomic) : enlever Flatpak. Il préfère apt avec Ubuntu, puis a confirmé « utilise Pop!_OS 26.04 » (base Ubuntu 26.04 LTS, COSMIC officiel). Remplace Q-01 à partir du jalon L10 : paquets `.deb` et méta-paquet `phasma-desktop`, dépôt apt signé publié par la CI, `unattended-upgrades` qui garde les modes auto / proposée / manuelle de `phasma-update`, ISO Pop!_OS remasterisée en CI sans Flatpak et testée dans une VM ; l'image bootc Fedora part ensuite. Perdu par rapport à Q-01 : le retour arrière atomique (Timeshift à voir plus tard).

## Q-11 — Ouvrir une app de l'accueil (2026-12-10, tranchée)
Retours de l'ISO : « on la sélectionne et on appuie sur Suppr, ou sinon on sélectionne et on glisse ». Un clic sélectionne donc l'app, comme sur un bureau (LNX-92). Timothe, le 2026-12-10 : le double clic lui va, et un simple clic sur une app déjà sélectionnée l'ouvre aussi. Entrée l'ouvre. Les apps des pages d'état s'ouvrent encore d'un clic.

## Q-12 — Où publier le dépôt apt de PHASMA (2026-12-17, tranchée le 2026-12-29)
Le dépôt `phasma-linux` est privé, et GitHub Pages n'est pas offert pour un dépôt privé sur le plan gratuit ; un PC installé doit pourtant télécharger les paquets sans compte. Options :
1. un petit dépôt public `phasma-apt` qui ne contient que les paquets construits et signés, publié par GitHub Pages (le code reste privé) ; **recommandée** ;
2. rendre `phasma-linux` public ;
3. un hébergement externe (par exemple Cloudflare R2, gratuit jusqu'à 10 Go, compte nécessaire).
**Décision de Timothe (2026-12-29)** : option 1, un dépôt public `phasma-apt` qui ne contient que les paquets signés ; le code reste privé. Fait dans LNX-103.
