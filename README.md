# Combat D&D

Petit logiciel de bureau en Rust pour suivre les combats de Donjons & Dragons 5e.

## Fonctions

- Ordre d'initiative, tours et rounds ; les morts sont passés automatiquement
- Points de vie, PV temporaires, dégâts et soins (nombre ou dés, par exemple `2d6+3`)
- Ajout de groupes de monstres numérotés, avec PV tirés aux dés
- États avec durée, concentration (le DD du jet est rappelé), jets contre la mort
- Notes par combattant
- Annulation et sauvegarde automatique

## Installation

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

La sauvegarde se trouve dans `~/.local/share/combat-dnd/combat.json` sous Linux.
