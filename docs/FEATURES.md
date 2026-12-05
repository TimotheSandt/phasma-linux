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
