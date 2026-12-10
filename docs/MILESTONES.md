# Jalons — PHASMA Linux

| Jalon | Contenu | État |
|---|---|---|
| L1 Socle | Dépôt, CI, docs, `phasma-core` (widgets JSON compatibles Android, JSONPath, conditions) | Fait (v0.1.0, 2026-12-02) |
| L2 Image minimale | Image bootc COSMIC Atomic + identité PHASMA, build quotidien en CI, mise à jour auto + retour arrière, réglage auto / proposée / manuelle | Publié (v0.2.0, 2026-12-02 ; image publique sur GHCR ; démarrage et mises à jour sur une vraie machine à vérifier, G-02 et G-06) |
| L3 Fond parallax | Surface layer-shell, couches de profondeur (MiDaS ONNX), parallax souris | Fait côté code, dans `dev` (vu sur un vrai bureau COSMIC, échelle 150 % gérée ; parallax à la souris via l'accueil de L4) ; en attente de `main` (v0.3.0) |
| L4 Lanceur, pages et widgets | Grille d'apps (fichiers `.desktop`), plusieurs pages d'accueil avec des apps différentes, widgets JSON avec appels d'API, page d'accueil qui transmet la souris au fond | Fait côté code (accueil libcosmic sur chaque écran, apps différentes par page modifiables à la souris, widgets avec appels d'API, souris transmise au fond, accueil à la place des icônes de COSMIC dans l'image ; vérifié sous sway en CI, pas encore utilisé sur un vrai COSMIC : G-15) |
| L5 Screen States | Moteur d'états, déclencheurs (API, planning, manuel), transitions | Fait côté code (moteur porté d'Android avec les mêmes règles et le même JSON de déclencheur ; états installés en ligne de commande, évalués et affichés par l'accueil ; vérifié sous sway en CI ; pas d'éditeur graphique ni de fond par état : G-04) |
| L6 ISO installable | ISO via bootc-image-builder, premier démarrage, doc d'installation | Fait côté code (ISO construite en CI, installateur interactif vérifié dans une VM ; installation complète et vrai PC à faire : G-16) |
| L7 Refonte de la DA | Styles D1 à D5 et options du rapport (Q-06) au choix, style par Screen State, thème COSMIC, barre et dock, curseurs, lanceur, widgets, signaux des états, parallax des pages et des états, veille, démarrage, animations (lots LNX-70 à LNX-79, Q-08) | Fait côté code (lots LNX-70 à LNX-79, PR #40 à #49, sur `milestone/L7`, partie de `milestone/L6` ; vérifié sous sway en CI, rien encore vu sur un vrai COSMIC : G-17 à G-26 ; Q-09 ouverte) |
| L8 Points de revue reportés | Corrections reportées des revues de L4 à L7 (G-14, G-21, G-25, G-26) : lanceur (LNX-80), veille et animations (LNX-81), cœur et mises à jour (LNX-82), CI (LNX-83) | En cours (depuis le 2026-12-10, sur `milestone/L8`, partie de `milestone/L7`) |
| L9 Accueil revu après l'ISO | Retours du test de l'ISO du 2026-12-10 : pages en option et coupées par défaut (LNX-90), ajout d'une app depuis le lanceur sans bouton « Apps » (LNX-91), édition directe : sélection, Suppr, clic droit, sans bouton « Modifier » (LNX-92), glisser une app et bord de l'écran tenu pour changer de page (LNX-93) | En cours (depuis le 2026-12-10, sur `milestone/L9`, partie de `milestone/L8`) |
| L10 Base Pop!_OS 26.04 | Q-10 : paquets `.deb` et méta-paquet `phasma-desktop`, dépôt apt signé publié par la CI, `unattended-upgrades` piloté par `phasma-update`, ISO Pop!_OS remasterisée sans Flatpak et testée en VM, retrait de l'image bootc Fedora | À faire (après L9) |

« Fait côté code » : tout le contenu du jalon est écrit et testé (CI, sway sans écran), mais n'a pas encore été vérifié sur un vrai bureau COSMIC ; les fonctionnalités restent donc « Partiel » dans FEATURES tant que cette preuve manque.

L2 passe avant le shell graphique pour valider tôt la chaîne de mise à jour automatique.
