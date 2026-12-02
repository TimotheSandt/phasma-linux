# Manques connus — PHASMA Linux

- **G-01** — Aucune interface graphique : `phasma-shell` n'est qu'un outil en ligne de commande (L3/L4).
- **G-02** — Image construite en CI (voir STATUS) mais jamais publiée ni démarrée : publication GHCR à la première fusion sur `dev`, puis paquet à passer en **public** (voir `image/README.md`). Démarrage réel (`bootc switch`) non testé.
- **G-06** — Mises à jour non vérifiées sur un vrai système : format exact de `bootc status --format=json` (`cachedUpdate`) à confirmer ; notification (`notify-send --action`) et `pkexec` à tester sous COSMIC. Démo manuelle : `sudo phasma-update set-mode prompt`, `sudo systemctl start phasma-update.service`, la notification doit apparaître si une image plus récente existe.
- **G-13** — Build quotidien de l'image : le déclencheur `schedule` de GitHub ne tourne que depuis `main`. Il construit les canaux `latest` (main) et `dev` (matrice), mais seulement une fois `image.yml` présent sur `main`, c'est-à-dire après la fusion de L2 dans `main`. Jamais encore exécuté.
- **G-07** — Image non signée (cosign) : `bootc switch` ne vérifie pas encore la signature.
- **G-08** — Les Flatpak installés par l'utilisateur (`--user`) ne sont pas mis à jour par `phasma-update`.
- **G-04** — Le moteur de Screen States (activation, suspension, pages synthétiques) n'est pas porté ; seule l'évaluation d'une condition l'est (L5). Côté Android, la boucle d'évaluation est elle aussi encore un TODO.
- **G-05** — Rien n'est vérifié sur un vrai bureau COSMIC : le conteneur de développement n'a pas Wayland.
- **G-12** — Widgets (L4) : la validation accepte tout hôte HTTP(S), y compris le réseau local et les IP privées, et rien n'empêche encore de journaliser `api.headers` (qui peuvent contenir des jetons). Sans effet tant qu'aucun appel réseau n'existe ; à traiter avec les appels d'API (filtrage ou confirmation pour les hôtes privés, en-têtes jamais écrits dans les journaux).
