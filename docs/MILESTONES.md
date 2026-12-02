# Jalons — PHASMA Linux

| Jalon | Contenu | État |
|---|---|---|
| L1 Socle | Dépôt, CI, docs, `phasma-core` (widgets JSON compatibles Android, JSONPath, conditions) | Fait (v0.1.0, 2026-12-02) |
| L2 Image minimale | Image bootc COSMIC Atomic + identité PHASMA, build quotidien en CI, mise à jour auto + retour arrière, réglage auto / proposée / manuelle | Fait côté code (image construite en CI ; démarrage et mises à jour sur une vraie machine à vérifier, G-02 et G-06) |
| L3 Fond parallax | Surface layer-shell, couches de profondeur (MiDaS ONNX), parallax souris | En cours (profondeur, couches et fond à l'écran faits ; lot 3 : réglages, cache, démarrage auto) |
| L4 Lanceur, pages et widgets | Grille d'apps (fichiers `.desktop`), plusieurs pages d'accueil avec des apps différentes, widgets JSON avec appels d'API | À faire |
| L5 Screen States | Moteur d'états, déclencheurs (API, planning, manuel), transitions | À faire |
| L6 ISO installable | ISO via bootc-image-builder, premier démarrage, doc d'installation | À faire |

L2 passe avant le shell graphique pour valider tôt la chaîne de mise à jour automatique.
