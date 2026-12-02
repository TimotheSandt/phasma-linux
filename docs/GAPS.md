# Manques connus — PHASMA Linux

- **G-01** — Pas encore de lanceur ni de widgets à l'écran (L4) : seul le fond parallax (`phasma-shell wallpaper`) est graphique.
- **G-02** — Image construite en CI (voir STATUS) mais jamais publiée ni démarrée : publication GHCR à la première fusion sur `dev`, puis paquet à passer en **public** (voir `image/README.md`). Démarrage réel (`bootc switch`) non testé.
- **G-06** — Mises à jour non vérifiées sur un vrai système : format exact de `bootc status --format=json` (`cachedUpdate`) à confirmer ; notification (`notify-send --action`) et `pkexec` à tester sous COSMIC. Démo manuelle : `sudo phasma-update set-mode prompt`, `sudo systemctl start phasma-update.service`, la notification doit apparaître si une image plus récente existe.
- **G-07** — Image non signée (cosign) : `bootc switch` ne vérifie pas encore la signature.
- **G-08** — Les Flatpak installés par l'utilisateur (`--user`) ne sont pas mis à jour par `phasma-update`.
- **G-03** — CI pas encore exécutée sur GitHub (première exécution sur la PR du socle).
- **G-04** — Le moteur de Screen States (activation, suspension, pages synthétiques) n'est pas porté ; seule l'évaluation d'une condition l'est (L5). Côté Android, la boucle d'évaluation est elle aussi encore un TODO.
- **G-09** — Le téléchargement du modèle échoue dans le conteneur cloud de développement (son proxy présente un certificat que rustls refuse, même avec les certificats du système) ; il est vérifié en CI. Pas de barre de progression pendant le téléchargement (66,8 Mo).
- **G-10** — Fond parallax jamais vu sur un vrai bureau COSMIC. Démo manuelle : `phasma-shell wallpaper ~/Images/photo.jpg` dans une session COSMIC, bouger la souris sur le bureau vide : les couches doivent glisser, le premier plan plus que le fond ; passer sur une fenêtre : la scène revient doucement au centre. Il manque aussi : le lancement automatique à l'ouverture de session, le choix de l'image dans les réglages, un cache des couches (recalculées à chaque lancement, environ 1 s) et le suivi de l'échelle fractionnaire (seule l'échelle entière est gérée).
- **G-11** — Couches découpées par quantiles (même surface par couche) : une partie d'un objet lointain peut tomber dans une couche proche quand la profondeur varie doucement (vu sur les montagnes de la scène de démo). À revoir sur de vraies photos, avec les retours de Timothe.
- **G-05** — Rien n'est vérifié sur un vrai bureau COSMIC : le conteneur de développement n'a pas Wayland.
