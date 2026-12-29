//! Règles et état d'un combat, sans aucune dépendance à l'interface.

use serde::{Deserialize, Serialize};

pub const CONDITIONS: [&str; 15] = [
    "À terre",
    "Agrippé",
    "Assourdi",
    "Aveuglé",
    "Charmé",
    "Effrayé",
    "Empoisonné",
    "Entravé",
    "Épuisement",
    "Étourdi",
    "Inconscient",
    "Invisible",
    "Neutralisé",
    "Paralysé",
    "Pétrifié",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Player,
    Ally,
    Enemy,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Player, Kind::Ally, Kind::Enemy];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Player => "Joueur",
            Kind::Ally => "Allié",
            Kind::Enemy => "Ennemi",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub name: String,
    /// Tours restants ; `None` = jusqu'à retrait manuel.
    pub rounds: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Combatant {
    pub id: u64,
    pub name: String,
    pub kind: Kind,
    pub initiative: i32,
    pub init_mod: i32,
    pub hp: i32,
    pub hp_max: i32,
    pub hp_temp: i32,
    pub ac: i32,
    pub concentration: bool,
    pub conditions: Vec<Condition>,
    pub death_successes: u8,
    pub death_failures: u8,
    pub notes: String,
}

impl Combatant {
    pub fn is_dead(&self) -> bool {
        self.hp <= 0 && (self.kind == Kind::Enemy || self.death_failures >= 3)
    }

    /// À 0 PV mais pas mort : doit faire des jets de sauvegarde contre la mort.
    pub fn is_dying(&self) -> bool {
        self.hp <= 0 && !self.is_dead() && self.death_successes < 3
    }

    fn damage(&mut self, amount: i32) -> String {
        let absorbed = amount.min(self.hp_temp);
        self.hp_temp -= absorbed;
        let rest = amount - absorbed;
        let mut message = format!("{} subit {amount} dégâts.", self.name);

        if self.hp <= 0 {
            if self.kind != Kind::Enemy && rest > 0 {
                self.death_successes = 0;
                self.death_failures = if rest >= self.hp_max {
                    3
                } else {
                    (self.death_failures + 1).min(3)
                };
            }
        } else {
            let overflow = rest - self.hp;
            self.hp = (self.hp - rest).max(0);
            if self.hp == 0 && overflow >= self.hp_max {
                self.death_failures = 3;
            }
        }

        if self.is_dead() {
            self.concentration = false;
            message += " Mort !";
        } else if self.hp == 0 {
            self.concentration = false;
            message += " À 0 PV !";
        } else if self.concentration {
            let dc = (amount / 2).clamp(10, 30);
            message += &format!(" Concentration : JS Constitution DD {dc}.");
        }
        message
    }

    fn heal(&mut self, amount: i32) -> String {
        self.hp = (self.hp + amount).min(self.hp_max.max(self.hp));
        if self.hp > 0 {
            self.death_successes = 0;
            self.death_failures = 0;
        }
        format!("{} récupère {amount} PV.", self.name)
    }
}

/// Fiche d'un joueur, réutilisable d'un combat à l'autre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedPlayer {
    pub name: String,
    pub ac: i32,
    pub hp_max: i32,
}

/// Ajoute la fiche, ou remplace celle qui porte le même nom.
pub fn save_player(players: &mut Vec<SavedPlayer>, player: SavedPlayer) {
    match players.iter_mut().find(|p| p.name.trim() == player.name) {
        Some(existing) => *existing = player,
        None => players.push(player),
    }
}

/// Données saisies pour ajouter un ou plusieurs combattants.
pub struct NewCombatant {
    pub name: String,
    pub kind: Kind,
    /// `None` = lancer 1d20 + modificateur.
    pub initiative: Option<i32>,
    pub init_mod: i32,
    pub hp: Dice,
    pub ac: i32,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Combat {
    pub combatants: Vec<Combatant>,
    /// Combattant dont c'est le tour ; `None` tant que le combat n'a pas commencé.
    pub current: Option<u64>,
    pub round: u32,
    next_id: u64,
}

impl Combat {
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Combatant> {
        self.combatants.iter_mut().find(|c| c.id == id)
    }

    /// Initiative décroissante, puis modificateur, puis ordre d'ajout.
    pub fn sort(&mut self) {
        self.combatants
            .sort_by_key(|c| (-c.initiative, -c.init_mod, c.id));
    }

    pub fn add(&mut self, new: NewCombatant) {
        // Un seul jet pour tout un groupe de créatures identiques.
        let initiative = new.initiative.unwrap_or_else(|| roll_d20() + new.init_mod);
        // Continue la numérotation si « Gobelin 1 » existe déjà.
        let prefix = format!("{} ", new.name);
        let last = self
            .combatants
            .iter()
            .filter_map(|c| c.name.strip_prefix(&prefix)?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        for i in 1..=new.count {
            let hp = new.hp.roll().max(1);
            self.next_id += 1;
            self.combatants.push(Combatant {
                id: self.next_id,
                name: if new.count > 1 || last > 0 {
                    format!("{prefix}{}", last.saturating_add(i))
                } else {
                    new.name.clone()
                },
                kind: new.kind,
                initiative,
                init_mod: new.init_mod,
                hp,
                hp_max: hp,
                hp_temp: 0,
                ac: new.ac,
                concentration: false,
                conditions: Vec::new(),
                death_successes: 0,
                death_failures: 0,
                notes: String::new(),
            });
        }
        self.sort();
    }

    pub fn has_player(&self, name: &str) -> bool {
        self.combatants
            .iter()
            .any(|c| c.kind == Kind::Player && c.name.trim() == name.trim())
    }

    /// Ajoute un joueur enregistré avec tous ses PV, sauf s'il est déjà là.
    /// Son initiative reste à 0 : c'est lui qui lance le dé.
    pub fn add_player(&mut self, player: &SavedPlayer) -> bool {
        let name = player.name.trim();
        if name.is_empty() || self.has_player(name) {
            return false;
        }
        self.add(NewCombatant {
            name: name.into(),
            kind: Kind::Player,
            initiative: Some(0),
            init_mod: 0,
            hp: Dice::fixed(player.hp_max),
            ac: player.ac,
            count: 1,
        });
        true
    }

    pub fn remove(&mut self, id: u64) {
        let Some(index) = self.combatants.iter().position(|c| c.id == id) else {
            return;
        };
        self.combatants.remove(index);
        if self.current == Some(id) {
            self.current = None;
            self.go_to_next_alive(index);
        }
    }

    /// Donne la main au premier vivant à partir de `start`, en bouclant.
    fn go_to_next_alive(&mut self, start: usize) {
        let len = self.combatants.len();
        for i in start..start + len {
            let c = &self.combatants[i % len];
            if !c.is_dead() {
                self.current = Some(c.id);
                if i >= len {
                    self.round += 1;
                }
                return;
            }
        }
        // Plus personne en vie : le combat s'arrête.
        self.current = None;
        self.round = 0;
    }

    /// Il y a des ennemis et ils sont tous morts.
    pub fn enemies_defeated(&self) -> bool {
        let mut enemies = self
            .combatants
            .iter()
            .filter(|c| c.kind == Kind::Enemy)
            .peekable();
        enemies.peek().is_some() && enemies.all(Combatant::is_dead)
    }

    /// Commence le combat, ou termine le tour en cours et passe au suivant.
    pub fn next_turn(&mut self) -> String {
        self.sort();
        let position = self
            .current
            .and_then(|id| self.combatants.iter().position(|c| c.id == id));
        let mut message = String::new();
        match position {
            None if self.enemies_defeated() => {
                return "Tous les ennemis sont morts : ajoute des ennemis ou clique sur \
                        « Nouveau combat »."
                    .into();
            }
            None => {
                self.round = 1;
                self.go_to_next_alive(0);
            }
            Some(index) => {
                let c = &mut self.combatants[index];
                let mut expired = Vec::new();
                c.conditions.retain_mut(|condition| {
                    let Some(rounds) = &mut condition.rounds else {
                        return true;
                    };
                    *rounds = rounds.saturating_sub(1);
                    if *rounds == 0 {
                        expired.push(condition.name.clone());
                    }
                    *rounds > 0
                });
                if !expired.is_empty() {
                    message = format!("{} : fin de {}. ", c.name, expired.join(", "));
                }
                if self.enemies_defeated() {
                    message += &format!(
                        "Combat terminé au round {} : tous les ennemis sont morts !",
                        self.round
                    );
                    self.current = None;
                    self.round = 0;
                    return message;
                }
                self.go_to_next_alive(index + 1);
            }
        }
        let current = self.current;
        match self.combatants.iter().find(|c| Some(c.id) == current) {
            Some(c) => {
                message += &format!("Au tour de {}.", c.name);
                if c.is_dying() {
                    message += " Jet de sauvegarde contre la mort !";
                }
            }
            None => message += "Aucun combattant en vie.",
        }
        message
    }

    pub fn damage(&mut self, id: u64, amount: i32) -> String {
        self.get_mut(id)
            .map(|c| c.damage(amount))
            .unwrap_or_default()
    }

    pub fn heal(&mut self, id: u64, amount: i32) -> String {
        self.get_mut(id).map(|c| c.heal(amount)).unwrap_or_default()
    }

    /// Relance l'initiative de tous sauf les joueurs, qui lancent leurs dés.
    pub fn roll_initiative(&mut self) {
        for c in &mut self.combatants {
            if c.kind != Kind::Player {
                c.initiative = roll_d20() + c.init_mod;
            }
        }
        self.sort();
    }

    /// Prépare le combat suivant : seuls les joueurs restent, avec leurs PV.
    pub fn new_encounter(&mut self) {
        self.combatants.retain(|c| c.kind == Kind::Player);
        for c in &mut self.combatants {
            c.initiative = 0;
        }
        self.current = None;
        self.round = 0;
        self.sort();
    }
}

fn roll_d20() -> i32 {
    rand::random_range(1..=20)
}

/// Expression du type `15`, `2d6` ou `2d6+3`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dice {
    count: i32,
    sides: i32,
    bonus: i32,
}

impl Dice {
    pub fn fixed(value: i32) -> Dice {
        Dice {
            count: 0,
            sides: 1,
            bonus: value,
        }
    }

    pub fn parse(text: &str) -> Option<Dice> {
        const LIMIT: std::ops::RangeInclusive<i32> = 0..=9999;
        let number = |s: &str| s.parse::<i32>().ok().filter(|n| LIMIT.contains(n));
        let text: String = text
            .to_lowercase()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let Some((count, rest)) = text.split_once('d') else {
            return Some(Dice {
                count: 0,
                sides: 1,
                bonus: number(&text)?,
            });
        };
        let (sides, bonus) = if let Some((sides, bonus)) = rest.split_once('+') {
            (sides, number(bonus)?)
        } else if let Some((sides, bonus)) = rest.split_once('-') {
            (sides, -number(bonus)?)
        } else {
            (rest, 0)
        };
        let count = if count.is_empty() { 1 } else { number(count)? };
        let sides = number(sides)?;
        (count <= 100 && (1..=1000).contains(&sides)).then_some(Dice {
            count,
            sides,
            bonus,
        })
    }

    pub fn roll(self) -> i32 {
        (0..self.count)
            .map(|_| rand::random_range(1..=self.sides))
            .sum::<i32>()
            + self.bonus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combat(list: &[(&str, Kind, i32)]) -> Combat {
        let mut combat = Combat::default();
        for &(name, kind, initiative) in list {
            combat.add(NewCombatant {
                name: name.into(),
                kind,
                initiative: Some(initiative),
                init_mod: 0,
                hp: Dice::parse("10").unwrap(),
                ac: 12,
                count: 1,
            });
        }
        combat
    }

    fn id(combat: &Combat, name: &str) -> u64 {
        combat
            .combatants
            .iter()
            .find(|c| c.name == name)
            .unwrap()
            .id
    }

    fn current(combat: &Combat) -> &str {
        let c = combat
            .combatants
            .iter()
            .find(|c| Some(c.id) == combat.current);
        &c.unwrap().name
    }

    #[test]
    fn turn_order_skips_dead_and_counts_rounds() {
        let mut c = combat(&[
            ("Orc", Kind::Enemy, 12),
            ("Troll", Kind::Enemy, 1),
            ("Lia", Kind::Player, 18),
            ("Bram", Kind::Player, 5),
        ]);
        c.next_turn();
        assert_eq!((current(&c), c.round), ("Lia", 1));
        c.damage(id(&c, "Orc"), 10);
        c.next_turn();
        assert_eq!((current(&c), c.round), ("Bram", 1));
        c.next_turn();
        assert_eq!((current(&c), c.round), ("Troll", 1));
        c.next_turn();
        assert_eq!((current(&c), c.round), ("Lia", 2));
    }

    #[test]
    fn combat_ends_with_the_turn_when_all_enemies_are_dead() {
        let mut c = combat(&[
            ("Lia", Kind::Player, 18),
            ("Orc", Kind::Enemy, 12),
            ("Gobelin", Kind::Enemy, 5),
        ]);
        c.next_turn();
        c.damage(id(&c, "Orc"), 10);
        c.next_turn();
        assert_eq!(current(&c), "Gobelin");
        c.damage(id(&c, "Gobelin"), 10);
        assert!(c.current.is_some(), "le tour en cours continue");
        assert!(c.next_turn().contains("Combat terminé au round 1"));
        assert_eq!((c.current, c.round), (None, 0));
        // Un appui de trop sur Espace ne relance pas le combat.
        c.next_turn();
        assert_eq!(c.current, None);
    }

    #[test]
    fn combat_without_enemies_goes_on() {
        let mut c = combat(&[("Lia", Kind::Player, 18), ("Bram", Kind::Player, 5)]);
        c.next_turn();
        c.next_turn();
        assert_eq!(current(&c), "Bram");
    }

    #[test]
    fn removing_current_passes_the_turn() {
        let mut c = combat(&[("A", Kind::Player, 10), ("B", Kind::Player, 5)]);
        c.next_turn();
        c.next_turn();
        c.remove(id(&c, "B"));
        assert_eq!((current(&c), c.round), ("A", 2));
        c.remove(id(&c, "A"));
        assert_eq!((c.current, c.round), (None, 0));
    }

    #[test]
    fn everyone_dead_does_not_loop() {
        let mut c = combat(&[("Orc", Kind::Enemy, 10)]);
        c.next_turn();
        c.damage(id(&c, "Orc"), 50);
        c.next_turn();
        assert_eq!(c.current, None);
    }

    #[test]
    fn temporary_hp_absorb_first_and_concentration_is_checked() {
        let mut c = combat(&[("Lia", Kind::Player, 10)]);
        let lia = id(&c, "Lia");
        let l = c.get_mut(lia).unwrap();
        (l.hp_temp, l.concentration) = (5, true);
        assert!(c.damage(lia, 8).contains("DD 10"));
        let l = c.get_mut(lia).unwrap();
        assert_eq!((l.hp, l.hp_temp), (7, 0));
    }

    #[test]
    fn death_saves() {
        let mut c = combat(&[("Lia", Kind::Player, 10)]);
        let lia = id(&c, "Lia");
        c.damage(lia, 12);
        assert!(c.get_mut(lia).unwrap().is_dying());
        c.damage(lia, 1);
        assert_eq!(c.get_mut(lia).unwrap().death_failures, 1);
        c.heal(lia, 50);
        let l = c.get_mut(lia).unwrap();
        assert_eq!((l.hp, l.death_failures), (10, 0));
        // Dégâts massifs : l'excédent atteint le maximum de PV.
        c.damage(lia, 20);
        assert!(c.get_mut(lia).unwrap().is_dead());
    }

    #[test]
    fn timed_conditions_expire_at_end_of_own_turn() {
        let mut c = combat(&[("A", Kind::Player, 10), ("B", Kind::Player, 5)]);
        let a = id(&c, "A");
        c.get_mut(a).unwrap().conditions.push(Condition {
            name: "Aveuglé".into(),
            rounds: Some(2),
        });
        c.next_turn();
        c.next_turn();
        assert_eq!(c.get_mut(a).unwrap().conditions[0].rounds, Some(1));
        c.next_turn();
        assert!(c.next_turn().contains("fin de Aveuglé"));
        assert!(c.get_mut(a).unwrap().conditions.is_empty());
    }

    #[test]
    fn groups_are_numbered_and_share_initiative() {
        let mut c = Combat::default();
        for _ in 0..2 {
            c.add(NewCombatant {
                name: "Gobelin".into(),
                kind: Kind::Enemy,
                initiative: None,
                init_mod: 2,
                hp: Dice::parse("2d6").unwrap(),
                ac: 15,
                count: 2,
            });
        }
        for n in 1..=4 {
            id(&c, &format!("Gobelin {n}"));
        }
        let init = |n: &str| {
            c.combatants
                .iter()
                .find(|c| c.name == n)
                .unwrap()
                .initiative
        };
        assert_eq!(init("Gobelin 1"), init("Gobelin 2"));
    }

    #[test]
    fn new_encounter_keeps_players() {
        let mut c = combat(&[("Lia", Kind::Player, 10), ("Orc", Kind::Enemy, 5)]);
        c.next_turn();
        c.new_encounter();
        assert_eq!(c.combatants.len(), 1);
        assert_eq!((c.current, c.round), (None, 0));
    }

    #[test]
    fn saved_players() {
        let player = |name: &str, hp_max| SavedPlayer {
            name: name.into(),
            ac: 16,
            hp_max,
        };
        let mut players = Vec::new();
        save_player(&mut players, player("Lia", 20));
        save_player(&mut players, player("Bram", 30));
        save_player(&mut players, player("Lia", 24));
        assert_eq!(players, [player("Lia", 24), player("Bram", 30)]);

        let mut c = Combat::default();
        assert!(c.add_player(&players[0]));
        assert!(!c.add_player(&players[0]), "pas de doublon");
        assert!(!c.add_player(&player("  ", 10)));
        let l = &c.combatants[0];
        assert_eq!((l.hp, l.hp_max, l.ac, l.kind), (24, 24, 16, Kind::Player));
    }

    #[test]
    fn dice_expressions() {
        for _ in 0..100 {
            let n = Dice::parse("2d6 + 3").unwrap().roll();
            assert!((5..=15).contains(&n));
        }
        assert_eq!(Dice::parse("15").unwrap().roll(), 15);
        for bad in ["", "abc", "2d", "2d0", "-5", "999d6", "2d6+"] {
            assert_eq!(Dice::parse(bad), None, "{bad}");
        }
    }
}
