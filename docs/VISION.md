# Vision — PHASMA Linux

Même promesse que PHASMA Android, sur un PC : chaque surface devient une interface vivante.
- **Fond d'écran en profondeur** : une image découpée en couches par IA (MiDaS), animée en parallax selon la souris (et l'accéléromètre sur les portables qui en ont un).
- **Lanceur** et **widgets** branchés sur des API, au même format JSON que sur Android (un widget s'importe d'une plateforme à l'autre).
- **Screen States** : l'interface bascule toute seule dans des états visuels complets selon des données temps réel, un planning ou l'utilisateur.

## But final : une distribution PHASMA
Un système installable dont le bureau est COSMIC (celui de Pop!_OS) avec le shell PHASMA, et qui **reçoit les mises à jour de sécurité sans aucune intervention**, avec retour arrière automatique si une mise à jour casse quelque chose.

## Étapes
1. L'app d'abord : le shell tourne sur n'importe quel bureau COSMIC existant (le Pop!_OS de Timothe).
2. Puis l'image système qui l'embarque, construite et mise à jour par la CI.

## Hors périmètre pour l'instant
Windows, macOS, remplacement du compositeur. Depuis la refonte DA (Q-06, 2026-12-03), les curseurs (thème livré dans l'image) et le cadre des apps de PHASMA entrent dans le périmètre ; les fenêtres des autres apps gardent le dessin de COSMIC, réglé par son thème (voir Q-07).
