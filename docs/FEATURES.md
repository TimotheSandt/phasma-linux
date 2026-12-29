# Fonctionnalités — PHASMA Linux

| ID | Fonctionnalité | Jalon | État |
|---|---|---|---|
| LNX-01 | Widgets JSON au format Android (lecture + validation) | L1 | Fait |
| LNX-02 | Extraction JSONPath (même sous-ensemble qu'Android) | L1 | Fait |
| LNX-03 | Conditions de déclenchement (`eq`, `gt`, `lt`, `contains`) | L1 | Fait |
| LNX-04 | CI : format, clippy, tests | L1 | Fait |
| LNX-10 | Image bootc COSMIC Atomic + build quotidien | L2 | Partiel (construite en CI et publiée sur GHCR, publique ; build quotidien et démarrage réel pas encore vus) |
| LNX-11 | Mises à jour automatiques + retour arrière | L2 | Partiel (logique testée, pas vérifiée sur un vrai système ; le retour arrière est celui de bootc, `bootc rollback` ou l'entrée précédente au démarrage, sans code PHASMA) |
| LNX-12 | Réglage des mises à jour : automatiques / proposées (notification, l'utilisateur accepte) / manuelles | L2 | Partiel (logique testée, pas vérifiée sur un vrai système) |
| LNX-20 | Fond parallax layer-shell | L3 | Partiel (affiché sur un vrai bureau COSMIC, échelle 150 % gérée ; parallax vérifié sous sway en CI ; sur COSMIC, la souris est captée par les icônes du bureau, à régler en L4 : G-10) |
| LNX-21 | Découpe en couches MiDaS (ONNX) | L3 | Fait (profondeur et couches vérifiées avec le vrai modèle, modèle téléchargé et vérifié au premier lancement) |
| LNX-22 | Fond au quotidien : choix de l'image, cache de la profondeur, démarrage à l'ouverture de session | L3 | Partiel (réglages et cache vérifiés en CI ; démarrage automatique écrit, jamais vu sur un vrai bureau COSMIC) |
| LNX-30 | Lanceur d'apps | L4 | Partiel (page d'accueil `phasma-shell home` : icônes de la page, clic qui lance, vérifié sous sway ; sur COSMIC, affichée mais pas encore utilisée en vrai ni intégrée à l'image) |
| LNX-31 | Widgets affichés + appels d'API | L4 | Partiel (widgets au format Android installés, posés sur une page et rafraîchis par l'accueil, vérifié sous sway ; pas d'éditeur, pas de mode « événement » ; pas encore vu sur COSMIC) |
| LNX-32 | Plusieurs pages d'accueil, chacune avec ses propres apps et widgets (comme sur Android, en plus des bureaux virtuels) | L4 | Partiel (pages affichées par l'accueil, molette et points pour changer de page ; apps ajoutées, retirées, déplacées et pages ajoutées ou retirées à la souris, vérifié sous sway ; widgets posés en ligne de commande ; pas encore utilisé sur un vrai COSMIC) |
| LNX-40 | Moteur de Screen States | L5 | Partiel (moteur porté d'Android, états installés en ligne de commande, évalués en continu par l'accueil et affichés : remplacement de l'accueil, page de gauche, pause et reprise ; vérifié sous sway, pas encore sur un vrai COSMIC ; pas d'éditeur graphique) |
| LNX-50 | ISO installable | L6 | Partiel (ISO construite en CI et démarrée dans une VM jusqu'à l'installateur interactif ; installation complète et vrai PC pas encore faits) |
| LNX-70 | Styles D1 à D5 au choix (jetons repris d'Android et du rapport), réglages un par un, style imposé par un Screen State | L7 | Partiel (styles, réglages et style par état dans `phasma_core::style`, commandes `style` et `state style`, accueil dessiné au style retenu, vérifié sous sway en CI ; polices livrées dans l'image mais l'image n'est pas encore reconstruite ; pas encore vu sur un vrai COSMIC) |
| LNX-71 | Thème COSMIC piloté par le style et l'état (accent, arrondi, verre, liseré, fond des apps), remis en partant | L7 | Partiel (réglages de COSMIC écrits comme `cosmic-settings` et remis à l'identique, vérifié dans un dossier temporaire et sous sway ; pas encore vu sur un vrai COSMIC) |
| LNX-72 | Barre et dock BA1 à BA5, pastille d'état SS1, îlot et annonce SS2 | L7 | Partiel (réglages de cosmic-panel écrits et remis, annonce et pastille vues sous sway ; pas encore vu dans le vrai cosmic-panel, liste de la pastille non testée au clic) |
| LNX-73 | Curseurs CU1 à CU5 (thèmes XCursor livrés dans l'image) | L7 | Partiel (thème XCursor écrit et relu par le lecteur des compositeurs, vérifié sous sway ; pas encore vu à l'écran sous COSMIC) |
| LNX-74 | Lanceur PHASMA LA1 à LA4 | L7 | Partiel (lanceur de l'accueil sur la touche Super, LA1 à LA4, testé au clavier et à la souris sous sway ; pas encore vu sous COSMIC) |
| LNX-75 | Widgets WD1 (entre les couches), WD2 (colonne), WD3 (grille), WD4 (tableau de bord) | L7 | Partiel (WD1 libres déplaçables à la souris, WD2 colonne qui réserve sa place, WD3, WD4 sur Super + W, testés sous sway ; le premier plan du fond devant les widgets avec WS5 manque, G-22 ; pas encore vu sous COSMIC) |
| LNX-76 | Screen States au bureau : bords teintés SS3, éditeur SS4, navigation PX3 | L7 | Partiel (SS3, PX3 et l'éditeur SS4 testés sous sway ; pas encore vus sous COSMIC, G-23) |
| LNX-77 | Parallax des pages et des états (fond agrandi, couches à vitesses différentes) | L7 | Partiel (PX1, PX3 et MB5 testés sous sway ; pas encore vu sous COSMIC, G-24) |
| LNX-78 | Veille en courbes de niveau VR2, démarrage Plymouth VR3 | L7 | Partiel (veille testée sous sway, à la demande et après une minute sans activité ; thème Plymouth installé dans l'image mais jamais vu au démarrage, G-25) |
| LNX-79 | Animations des surfaces PHASMA MB1 à MB5, cadre des apps PHASMA FE2 et FE4 | L7 | Partiel (ouverture et fermeture du lanceur et du tableau de bord, et cadres de l'éditeur, testés sous sway ; pas encore vus sous COSMIC, G-26) |
| LNX-90 | Pages d'accueil en option, coupées par défaut : la page d'accueil seule, les Screen States jouent le rôle des autres (retours de l'ISO) | L9 | Partiel (`paged` dans `pages.toml`, `phasma-shell pages on|off`, testé sous sway ; pas encore vu sous COSMIC) |
| LNX-91 | Ajouter une app à l'accueil depuis la liste des apps du lanceur (clic droit), sur la page montrée ; plus de bouton « Apps » (retours de l'ISO) | L9 | Partiel (testé sous sway ; pas encore vu sous COSMIC ; pas d'équivalent au clavier) |
| LNX-92 | Édition directe de l'accueil comme un bureau : un clic sélectionne une app, un clic sur l'app sélectionnée (donc le double clic) ou Entrée l'ouvre, Suppr la retire, clic droit pour son menu (ouvrir, retirer, changer de page) ou celui du fond (ajouter des apps, modifier l'accueil, pages) ; plus de bouton « Modifier » | L9 | Partiel (testé sous sway ; pas encore vu sous COSMIC ; glisser-déposer au lot LNX-93) |
| LNX-93 | Glisser une app pour la ranger, la poser sur un autre écran, ou la tenir au bord de l'écran pour changer de page (attente plus longue avec plusieurs écrans) | L9 | Partiel (testé sous sway sur un écran ; pas encore vu sous COSMIC ni sur deux écrans) |
