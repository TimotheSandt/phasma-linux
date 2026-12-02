# Image système PHASMA (jalon L2)

Image [bootc](https://bootc-dev.github.io/bootc/) basée sur Fedora COSMIC Atomic, avec les outils PHASMA.

## Construire
```bash
podman build -f image/Containerfile -t phasma-linux .   # depuis la racine du dépôt
```
La CI (`.github/workflows/image.yml`) la reconstruit chaque jour pour inclure les correctifs Fedora,
et la publie sur `ghcr.io/timothesandt/phasma-linux` (`latest` depuis `main`, `dev` depuis `dev`).

## Visibilité du paquet GHCR
GHCR crée le paquet en **privé** à sa première publication, même pour un dépôt public. Tant qu'il est privé,
`bootc switch` et les mises à jour échouent sans identifiant. Après la première publication (fusion sur `dev`) :
GitHub → Packages → `phasma-linux` → Package settings → Change visibility → **Public**. Vérification :
```bash
gh api /users/TimotheSandt/packages/container/phasma-linux --jq '{name, visibility}'   # attendu : "public"
```

## Installer sur une Fedora Atomic existante (avant l'ISO du jalon L6)
```bash
sudo bootc switch ghcr.io/timothesandt/phasma-linux:latest
systemctl reboot
```
Retour arrière : `sudo bootc rollback` puis redémarrer (ou choisir l'entrée précédente au démarrage).

## Mises à jour (LNX-12)
| Mode | Commande | Effet |
|---|---|---|
| Automatique (défaut) | `sudo phasma-update set-mode auto` | Toutes les 6 h : télécharge et prépare l'image, appliquée au redémarrage suivant. Flatpak système mis à jour. Jamais de redémarrage forcé. |
| Proposée | `sudo phasma-update set-mode prompt` | Vérifie seulement ; une notification propose « Mettre à jour » ou « Plus tard ». |
| Manuelle | `sudo phasma-update set-mode manual` | Rien d'automatique ; lancer `sudo phasma-update apply` soi-même. |

`phasma-update status` affiche le mode ; `phasma-update --dry-run <commande>` montre ce qui serait lancé.

## Contenu
- `Containerfile` : compilation Rust (étape `build`) puis image finale.
- `system_files/` : copié tel quel à la racine de l'image (unités systemd, polkit, valeurs par défaut).
