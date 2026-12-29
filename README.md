# Combat D&D

Petit logiciel de bureau en Rust pour suivre les combats de Donjons & Dragons 5e.

## Fonctions

- Ordre d'initiative, tours et rounds ; les morts sont passés automatiquement
- Fin du combat à la fin du tour où le dernier ennemi est mort
- Joueurs enregistrés (nom, CA, PV max), à ajouter au combat en un clic
- Points de vie, PV bonus modifiables à tout moment, dégâts et soins (nombre ou dés, par exemple `2d6+3`)
- Ajout de groupes de monstres numérotés, avec PV tirés aux dés
- États avec durée, concentration (le DD du jet est rappelé), jets contre la mort
- Notes par combattant
- Annulation et sauvegarde automatique
- Mise à jour automatique au lancement

## Installation

Télécharge la [dernière version](https://github.com/simon-jf-diaz/combat-dnd/releases/latest) :

| Système | Avec installation | Portable, sans installation |
| --- | --- | --- |
| Windows 10/11 | `combat-dnd-…-windows-installeur.exe` | `combat-dnd-…-windows-portable.exe` |
| Linux | `combat-dnd-…-linux-amd64.deb` (Ubuntu 22.04+, Mint 21+, Debian 12+) | `combat-dnd-…-linux-portable.tar.gz` |

Sous Windows, SmartScreen peut afficher un avertissement car le programme n'est pas signé :
« Informations complémentaires », puis « Exécuter quand même ».

### Mises à jour

Au lancement, le logiciel cherche une nouvelle version sur GitHub. Sous Windows et en version
portable, elle s'installe seule et sert au démarrage suivant. Avec le paquet `.deb`, un bouton
« Installer » demande le mot de passe administrateur. Sans internet, le logiciel marche normalement.

### Depuis les sources

Une version compilée soi-même ne se met pas à jour automatiquement.

Il faut [Rust](https://rustup.rs), puis dans le dossier du projet :

```sh
cargo run --release
```

## Raccourcis

| Touche | Action |
| --- | --- |
| Espace | Tour suivant |
| Ctrl+Z | Annuler |
| Entrée dans le champ d'un combattant | Infliger les dégâts |

## Déroulement

1. Ajoute les joueurs et les monstres. Sans initiative saisie, le logiciel lance 1d20 + modificateur.
2. « Commencer le combat », puis « Tour suivant » à la fin de chaque tour.
3. « Nouveau combat » garde les joueurs et leurs PV, et retire les autres.

La durée d'un état diminue à la fin du tour du combattant concerné.

La sauvegarde se trouve dans `~/.local/share/combat-dnd/combat.json` sous Linux
et dans `%APPDATA%\combat-dnd\combat.json` sous Windows,
avec les joueurs enregistrés à côté, dans `joueurs.json`. Elle est conservée à la désinstallation.

## Publier une version

Changer `version` dans `Cargo.toml`, lancer `cargo check`, faire le commit, puis :

```sh
git tag v0.2.0
git push origin main v0.2.0
```

GitHub fabrique les fichiers et publie la version automatiquement.
