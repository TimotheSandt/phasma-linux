# Système PHASMA (Pop!_OS 26.04)

Depuis le jalon L10 (Q-10), PHASMA est un ensemble de paquets Debian pour **Pop!_OS 26.04**, et
une ISO d'installation : celle de Pop!_OS, avec PHASMA et sans Flatpak. Ce dossier contient les
fichiers posés par le paquet `phasma`.

## Contenu
- `system_files/` : copié tel quel à la racine par le paquet (unités systemd, polkit, réglages
  par défaut, réglages d'apt, thème Plymouth, lancement du fond, bureau PHASMA).
- `fonts.sha256` et `fetch-fonts.sh` : polices des styles (SIL OFL 1.1), téléchargées et vérifiées
  par empreinte à la construction du paquet.
- `plymouth/phasma-m4.svg` : logo du démarrage, rendu en PNG à la construction du paquet.

## Paquets (LNX-100)
```bash
packaging/deb/construire.sh paquets   # sur Ubuntu 26.04 ou Pop!_OS 26.04 (cargo, dpkg-dev, librsvg2-bin)
sudo apt install ./paquets/phasma-model_*_all.deb ./paquets/phasma_*_amd64.deb
```
- `phasma` : bureau PHASMA (fond parallax, accueil, lanceur, Screen States, veille, démarrage,
  mises à jour). L'accueil prend la place des icônes du bureau de COSMIC ; pour revenir au bureau
  d'origine : créer `~/.config/phasma/bureau-cosmic` puis rouvrir la session. Désinstaller
  `phasma` rend tout comme avant.
- `phasma-model` : modèle de profondeur MiDaS (fond parallax et démarrage).
- `phasma-sans-flatpak` : retire Flatpak en tenant lieu de lui pour `pop-desktop` (utilisé par l'ISO).

## Installer avec l'ISO (LNX-102)
La CI (`.github/workflows/iso.yml`) construit l'ISO à chaque tag `v*`, ou à la main (Actions →
« ISO d'installation » → Run workflow). Elle se télécharge dans les artefacts du run
(`phasma-linux-iso`, gardés 30 jours) avec son empreinte SHA-256.

1. Vérifier l'empreinte : `sha256sum -c phasma-linux.iso.sha256`.
2. Copier l'ISO sur une clé USB (tout son contenu est effacé), par exemple avec Popsicle, ou
   `sudo dd if=phasma-linux.iso of=/dev/sdX bs=4M status=progress oflag=sync` en vérifiant bien
   `/dev/sdX` (`lsblk`).
3. Démarrer le PC sur la clé (menu de démarrage du firmware), puis suivre l'installateur de
   Pop!_OS : langue, clavier, disque, compte. Rien n'est effacé sans votre choix.
4. Au redémarrage : session COSMIC avec le fond parallax et l'accueil PHASMA.

## Mises à jour (LNX-12, par apt depuis LNX-101)
| Mode | Commande | Effet |
|---|---|---|
| Automatique (défaut) | `sudo phasma-update set-mode auto` | Toutes les 6 h : `apt-get update` puis `unattended-upgrade` (tous les dépôts configurés, sans retirer de paquet). Jamais de redémarrage forcé. |
| Proposée | `sudo phasma-update set-mode prompt` | Vérifie seulement ; une notification propose « Mettre à jour » ou « Plus tard ». |
| Manuelle | `sudo phasma-update set-mode manual` | Rien d'automatique ; lancer `sudo phasma-update apply` soi-même. |

`phasma-update status` affiche le mode ; `phasma-update --dry-run <commande>` montre ce qui serait lancé.
