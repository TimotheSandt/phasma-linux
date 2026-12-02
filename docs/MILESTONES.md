# Jalons — PHASMA Linux

| Jalon | Contenu | État |
|---|---|---|
| L1 Socle | Dépôt, CI, docs, `phasma-core` (widgets JSON compatibles Android, JSONPath, conditions) | Fait (v0.1.0, 2026-12-02) |
| L2 Image minimale | Image bootc COSMIC Atomic + identité PHASMA, build quotidien en CI, mise à jour auto + retour arrière, réglage auto / proposée / manuelle | Publié (v0.2.0, 2026-12-02 ; image publique sur GHCR ; démarrage et mises à jour sur une vraie machine à vérifier, G-02 et G-06) |
| L3 Fond parallax | Surface layer-shell, couches de profondeur (MiDaS ONNX), parallax souris | Fait côté code (vu sur un vrai bureau COSMIC, échelle 150 % gérée ; sur COSMIC la souris est captée par les icônes du bureau : parallax relié à la page d'accueil en L4, G-10 ; démarrage automatique à vérifier) |
| L4 Lanceur, pages et widgets | Grille d'apps (fichiers `.desktop`), plusieurs pages d'accueil avec des apps différentes, widgets JSON avec appels d'API, page d'accueil qui transmet la souris au fond | En cours |
| L5 Screen States | Moteur d'états, déclencheurs (API, planning, manuel), transitions | À faire |
| L6 ISO installable | ISO via bootc-image-builder, premier démarrage, doc d'installation | À faire |

L2 passe avant le shell graphique pour valider tôt la chaîne de mise à jour automatique.
