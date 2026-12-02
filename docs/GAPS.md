# Manques connus — PHASMA Linux

- **G-01** — Aucune interface graphique : `phasma-shell` n'est qu'un outil en ligne de commande (L3/L4).
- **G-02** — Image construite en CI (voir STATUS) mais jamais publiée ni démarrée : publication GHCR à la première fusion sur `dev`, puis paquet à passer en **public** (voir `image/README.md`). Démarrage réel (`bootc switch`) non testé.
- **G-06** — Mises à jour non vérifiées sur un vrai système : format exact de `bootc status --format=json` (`cachedUpdate`) à confirmer ; notification (`notify-send --action`) et `pkexec` à tester sous COSMIC. Démo manuelle : `sudo phasma-update set-mode prompt`, `sudo systemctl start phasma-update.service`, la notification doit apparaître si une image plus récente existe.
- **G-07** — Image non signée (cosign) : `bootc switch` ne vérifie pas encore la signature.
- **G-08** — Les Flatpak installés par l'utilisateur (`--user`) ne sont pas mis à jour par `phasma-update`.
- **G-03** — CI pas encore exécutée sur GitHub (première exécution sur la PR du socle).
- **G-04** — Le moteur de Screen States (activation, suspension, pages synthétiques) n'est pas porté ; seule l'évaluation d'une condition l'est (L5). Côté Android, la boucle d'évaluation est elle aussi encore un TODO.
- **G-09** — Le modèle MiDaS n'est pas téléchargé automatiquement : `phasma-shell depth` demande `--model <chemin>`. À faire au lot 2 : téléchargement au premier lancement dans `~/.cache/phasma/`, vérification SHA-256 (`MODEL_SHA256`).
- **G-10** — Pas encore de fond d'écran à l'écran : la surface layer-shell (sctk) et le rendu wgpu des couches sont au lot 2 de L3. Démo manuelle prévue : lancer `phasma-shell wallpaper <image>` sous COSMIC, bouger la souris sur le bureau, les couches doivent glisser.
- **G-11** — Couches découpées par quantiles (même surface par couche) : une partie d'un objet lointain peut tomber dans une couche proche quand la profondeur varie doucement (vu sur les montagnes de la scène de démo). À revoir sur de vraies photos, avec les retours de Timothe.
- **G-05** — Rien n'est vérifié sur un vrai bureau COSMIC : le conteneur de développement n'a pas Wayland.
