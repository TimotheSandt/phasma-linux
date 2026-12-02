# Manques connus — PHASMA Linux

- **G-01** — Aucune interface graphique : `phasma-shell` n'est qu'un outil en ligne de commande (L3/L4).
- **G-02** — Pas d'image système : `image/` ne contient qu'un README (L2).
- **G-04** — Le moteur de Screen States (activation, suspension, pages synthétiques) n'est pas porté ; seule l'évaluation d'une condition l'est (L5). Côté Android, la boucle d'évaluation est elle aussi encore un TODO.
- **G-05** — Rien n'est vérifié sur un vrai bureau COSMIC : le conteneur de développement n'a pas Wayland.
- **G-12** — Widgets (L4) : la validation accepte tout hôte HTTP(S), y compris le réseau local et les IP privées, et rien n'empêche encore de journaliser `api.headers` (qui peuvent contenir des jetons). Sans effet tant qu'aucun appel réseau n'existe ; à traiter avec les appels d'API (filtrage ou confirmation pour les hôtes privés, en-têtes jamais écrits dans les journaux).
