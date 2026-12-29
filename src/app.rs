//! Interface graphique.

use crate::{
    model::{
        CONDITIONS, Combat, Combatant, Condition, Dice, Kind, NewCombatant, SavedPlayer,
        save_player,
    },
    storage,
    updater::{self, Status, Updater},
};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, DragValue, Frame, Key, Layout, Modifiers, ProgressBar,
    RichText, ScrollArea, Stroke, TextEdit, Ui,
};
use std::{collections::HashMap, path::PathBuf};

const GOLD: Color32 = Color32::from_rgb(230, 180, 80);
const RED: Color32 = Color32::from_rgb(190, 60, 60);
const GREEN: Color32 = Color32::from_rgb(70, 145, 80);
const ORANGE: Color32 = Color32::from_rgb(190, 125, 40);
const BLUE: Color32 = Color32::from_rgb(110, 165, 230);
const UNDO_LIMIT: usize = 200;

/// Contenu du formulaire d'ajout.
struct Form {
    name: String,
    kind: Kind,
    initiative: String,
    init_mod: i32,
    hp: String,
    ac: i32,
    count: u32,
}

impl Default for Form {
    fn default() -> Self {
        Form {
            name: String::new(),
            kind: Kind::Enemy,
            initiative: String::new(),
            init_mod: 0,
            hp: "10".into(),
            ac: 12,
            count: 1,
        }
    }
}

impl Form {
    fn build(&self) -> Result<NewCombatant, &'static str> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Il faut un nom.");
        }
        let initiative = match self.initiative.trim() {
            "" => None,
            text => Some(
                text.parse()
                    .ok()
                    .filter(|n| (-99..=99).contains(n))
                    .ok_or("Initiative : un nombre, ou vide pour lancer le dé.")?,
            ),
        };
        Ok(NewCombatant {
            name: name.into(),
            kind: self.kind,
            initiative,
            init_mod: self.init_mod,
            hp: Dice::parse(&self.hp).ok_or("PV : un nombre ou des dés, par exemple 2d6+3.")?,
            ac: self.ac,
            count: self.count,
        })
    }
}

enum Action {
    Next,
    Undo,
    RollInitiative,
    NewEncounter,
    Damage(u64),
    Heal(u64),
    Remove(u64),
    /// Ajoute au combat les joueurs enregistrés à ces positions.
    AddPlayers(Vec<usize>),
}

pub struct App {
    combat: Combat,
    /// Dernier état enregistré ; sert à détecter les changements à annuler.
    committed: Combat,
    undo: Vec<Combat>,
    path: PathBuf,
    message: String,
    form: Form,
    amounts: HashMap<u64, String>,
    selected: Option<u64>,
    condition: String,
    condition_rounds: u32,
    confirm_new: bool,
    pub updater: Updater,
    players: Vec<SavedPlayer>,
    /// Derniers joueurs écrits sur le disque.
    saved_players: Vec<SavedPlayer>,
    players_path: PathBuf,
    new_player: SavedPlayer,
    show_players: bool,
}

fn blank_player() -> SavedPlayer {
    SavedPlayer {
        name: String::new(),
        ac: 12,
        hp_max: 10,
    }
}

impl App {
    pub fn new(path: PathBuf) -> Self {
        let (combat, mut message) = storage::load::<Combat>(&path);
        let players_path = path.with_file_name("joueurs.json");
        let (players, error) = storage::load::<Vec<SavedPlayer>>(&players_path);
        if !error.is_empty() {
            message = error;
        }
        App {
            committed: combat.clone(),
            combat,
            undo: Vec::new(),
            path,
            message,
            form: Form::default(),
            amounts: HashMap::new(),
            selected: None,
            condition: CONDITIONS[0].into(),
            condition_rounds: 0,
            confirm_new: false,
            updater: Updater::new(),
            saved_players: players.clone(),
            players,
            players_path,
            new_player: blank_player(),
            show_players: false,
        }
    }

    /// Enregistre l'état courant et le rend annulable, s'il a changé.
    fn commit(&mut self) {
        if self.combat == self.committed {
            return;
        }
        self.combat.sort();
        let previous = std::mem::replace(&mut self.committed, self.combat.clone());
        self.undo.push(previous);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.save();
    }

    fn save(&mut self) {
        if let Err(e) = storage::save(&self.path, &self.combat) {
            self.message = format!("Échec de la sauvegarde : {e}");
        }
    }

    fn commit_players(&mut self) {
        if self.players == self.saved_players {
            return;
        }
        // Mis à jour même en cas d'échec, pour ne pas réessayer à chaque image.
        self.saved_players = self.players.clone();
        if let Err(e) = storage::save(&self.players_path, &self.players) {
            self.message = format!("Échec de la sauvegarde des joueurs : {e}");
        }
    }

    fn players_window(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let mut open = self.show_players;
        egui::Window::new("Joueurs enregistrés")
            .open(&mut open)
            .collapsible(false)
            .default_width(460.0)
            .default_pos([210.0, 120.0])
            .show(ctx, |ui| {
                if self.players.is_empty() {
                    ui.label("Aucun joueur enregistré. Ajoute le premier ci-dessous.");
                }
                let mut delete = None;
                ScrollArea::vertical().max_height(350.0).show(ui, |ui| {
                    egui::Grid::new("players").show(ui, |ui| {
                        for (i, player) in self.players.iter_mut().enumerate() {
                            ui.push_id(i, |ui| player_fields(ui, player));
                            let present = self.combat.has_player(&player.name);
                            let label = if present {
                                "Dans le combat"
                            } else {
                                "Ajouter au combat"
                            };
                            let enabled = !present && !player.name.trim().is_empty();
                            if ui.add_enabled(enabled, Button::new(label)).clicked() {
                                actions.push(Action::AddPlayers(vec![i]));
                            }
                            if ui.button("Supprimer").clicked() {
                                delete = Some(i);
                            }
                            ui.end_row();
                        }
                    });
                });
                if let Some(i) = delete {
                    let player = self.players.remove(i);
                    self.message = format!("{} supprimé des joueurs enregistrés.", player.name);
                    // Permet de le remettre aussitôt en cas d'erreur.
                    self.new_player = player;
                }
                if !self.players.is_empty()
                    && ui.button("Ajouter tout le groupe au combat").clicked()
                {
                    actions.push(Action::AddPlayers((0..self.players.len()).collect()));
                }
                ui.separator();
                ui.strong("Nouveau joueur");
                ui.horizontal(|ui| {
                    let enter = player_fields(ui, &mut self.new_player);
                    if ui.button("Enregistrer").clicked() || enter {
                        self.new_player.name = self.new_player.name.trim().into();
                        if self.new_player.name.is_empty() {
                            self.message = "Il faut un nom.".into();
                        } else {
                            let player = std::mem::replace(&mut self.new_player, blank_player());
                            self.message = format!("{} enregistré.", player.name);
                            save_player(&mut self.players, player);
                        }
                    }
                });
            });
        self.show_players = open;
    }

    fn apply(&mut self, action: Action) {
        // Les modifications en cours deviennent une étape distincte.
        self.commit();
        match action {
            Action::Next => self.message = self.combat.next_turn(),
            Action::Undo => {
                if let Some(previous) = self.undo.pop() {
                    self.combat = previous;
                    self.committed = self.combat.clone();
                    self.message = "Annulé.".into();
                    self.save();
                }
            }
            Action::RollInitiative => {
                self.combat.roll_initiative();
                self.message = "Initiative lancée pour les alliés et les ennemis.".into();
            }
            Action::NewEncounter => {
                self.combat.new_encounter();
                self.message = "Nouveau combat : saisis l'initiative des joueurs.".into();
            }
            Action::Damage(id) | Action::Heal(id) => {
                let text = self.amounts.get(&id).map_or("", String::as_str);
                let Some(dice) = Dice::parse(text) else {
                    self.message = "Montant : un nombre ou des dés, par exemple 2d6+3.".into();
                    return;
                };
                let amount = dice.roll().max(0);
                self.message = if matches!(action, Action::Damage(_)) {
                    self.combat.damage(id, amount)
                } else {
                    self.combat.heal(id, amount)
                };
                self.amounts.remove(&id);
            }
            Action::AddPlayers(indices) => {
                let mut count = 0;
                for player in indices.iter().filter_map(|&i| self.players.get(i)) {
                    count += usize::from(self.combat.add_player(player));
                }
                self.message = match count {
                    0 => "Ces joueurs sont déjà dans le combat.".into(),
                    _ => format!("Joueurs ajoutés : {count}. Saisis leur initiative."),
                };
            }
            Action::Remove(id) => {
                self.combat.remove(id);
                self.message = "Combattant retiré (Ctrl+Z pour annuler).".into();
            }
        }
        self.commit();
    }

    fn toolbar(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        ui.horizontal_wrapped(|ui| {
            let started = self.combat.current.is_some();
            let finished = !started && self.combat.enemies_defeated();
            let title = if started {
                format!("Round {}", self.combat.round)
            } else if finished {
                "Combat terminé".into()
            } else {
                "Préparation".into()
            };
            ui.label(RichText::new(title).heading().color(GOLD).strong());
            let label = if started {
                "Tour suivant"
            } else {
                "Commencer le combat"
            };
            let any = !self.combat.combatants.is_empty();
            if ui
                .add_enabled(any && !finished, Button::new(RichText::new(label).strong()))
                .on_hover_text("Espace")
                .clicked()
            {
                actions.push(Action::Next);
            }
            if ui
                .add_enabled(!self.undo.is_empty(), Button::new("Annuler"))
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                actions.push(Action::Undo);
            }
            ui.separator();
            if ui
                .add_enabled(any && !started, Button::new("Lancer l'initiative"))
                .on_hover_text("Pour les alliés et les ennemis")
                .clicked()
            {
                actions.push(Action::RollInitiative);
            }
            if ui
                .add_enabled(any, Button::new("Nouveau combat"))
                .on_hover_text("Ne garde que les joueurs")
                .clicked()
            {
                self.confirm_new = true;
            }
            if ui
                .selectable_label(self.show_players, "Joueurs enregistrés")
                .clicked()
            {
                self.show_players = !self.show_players;
            }
        });
    }

    fn update_banner(&mut self, ui: &mut Ui) {
        self.updater.poll();
        if matches!(self.updater.status, Status::Quiet) {
            return;
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| match &self.updater.status {
            Status::Quiet => {}
            Status::DebReady { version, .. } => {
                ui.colored_label(GOLD, format!("La version {version} est disponible."));
                if ui
                    .button("Installer")
                    .on_hover_text("Ton mot de passe sera demandé")
                    .clicked()
                {
                    self.updater.install_deb(ui.ctx());
                }
            }
            Status::Installing => {
                ui.spinner();
                ui.label("Installation de la mise à jour…");
            }
            Status::Installed { version } => {
                ui.colored_label(GOLD, format!("La version {version} est installée."));
                if ui
                    .button("Redémarrer")
                    .on_hover_text("Le combat en cours est conservé")
                    .clicked()
                {
                    self.commit();
                    self.commit_players();
                    match self.updater.launch_new() {
                        Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                        Err(e) => self.message = format!("Redémarrage impossible : {e}"),
                    }
                }
            }
            Status::Failed(error) => {
                ui.colored_label(GOLD, error);
                ui.hyperlink_to("Télécharger à la main", updater::DOWNLOAD_PAGE);
                if ui.button("Fermer").clicked() {
                    self.updater.status = Status::Quiet;
                }
            }
        });
    }

    fn add_form(&mut self, ui: &mut Ui) {
        let mut submit = false;
        ui.horizontal_wrapped(|ui| {
            let form = &mut self.form;
            let name = ui.add(
                TextEdit::singleline(&mut form.name)
                    .hint_text("Nom")
                    .desired_width(140.0),
            );
            submit |= entered(ui, &name);
            ComboBox::from_id_salt("kind")
                .selected_text(form.kind.label())
                .width(80.0)
                .show_ui(ui, |ui| {
                    for kind in Kind::ALL {
                        ui.selectable_value(&mut form.kind, kind, kind.label());
                    }
                });
            ui.label("PV");
            let hp = ui
                .add(TextEdit::singleline(&mut form.hp).desired_width(60.0))
                .on_hover_text("Nombre ou dés, par exemple 2d6+3");
            submit |= entered(ui, &hp);
            ui.label("CA");
            ui.add(DragValue::new(&mut form.ac).range(0..=50));
            ui.label("Mod. initiative");
            ui.add(DragValue::new(&mut form.init_mod).range(-10..=30));
            ui.label("Initiative");
            let initiative = ui
                .add(
                    TextEdit::singleline(&mut form.initiative)
                        .hint_text("1d20")
                        .desired_width(45.0),
                )
                .on_hover_text("Vide : 1d20 + modificateur");
            submit |= entered(ui, &initiative);
            ui.label("Nombre");
            ui.add(DragValue::new(&mut form.count).range(1..=50));
            submit |= ui.button("Ajouter").clicked();
            if submit {
                name.request_focus();
            }
        });
        if submit {
            match self.form.build() {
                Ok(new) => {
                    self.commit();
                    self.message = format!("{} ajouté.", new.name);
                    self.combat.add(new);
                    self.commit();
                    self.form.name.clear();
                    self.form.initiative.clear();
                    self.form.count = 1;
                }
                Err(e) => self.message = e.into(),
            }
        }
    }

    fn list(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        if self.combat.combatants.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.heading("Aucun combattant");
                ui.label("Ajoute les joueurs et les monstres avec le formulaire ci-dessus.");
            });
        }
        let current = self.combat.current;
        for c in &mut self.combat.combatants {
            let active = current == Some(c.id);
            let mut frame = Frame::group(ui.style());
            if active {
                frame = frame
                    .stroke(Stroke::new(2.0, GOLD))
                    .fill(Color32::from_rgb(56, 48, 32));
            }
            let amount = self.amounts.entry(c.id).or_default();
            ui.push_id(c.id, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    row(ui, c, active, amount, &mut self.selected, actions);
                });
            });
        }
    }

    fn details(&mut self, ui: &mut Ui, id: u64, actions: &mut Vec<Action>) {
        let Some(c) = self.combat.get_mut(id) else {
            return;
        };
        ui.add_space(6.0);
        ui.add(TextEdit::singleline(&mut c.name).desired_width(f32::INFINITY));
        egui::Grid::new("stats").num_columns(2).show(ui, |ui| {
            ui.label("Type");
            ComboBox::from_id_salt("detail-kind")
                .selected_text(c.kind.label())
                .show_ui(ui, |ui| {
                    for kind in Kind::ALL {
                        ui.selectable_value(&mut c.kind, kind, kind.label());
                    }
                });
            ui.end_row();
            ui.label("Mod. initiative");
            ui.add(DragValue::new(&mut c.init_mod).range(-10..=30));
            ui.end_row();
            ui.label("PV");
            ui.add(DragValue::new(&mut c.hp).range(0..=9999));
            ui.end_row();
            ui.label("PV max");
            ui.add(DragValue::new(&mut c.hp_max).range(1..=9999));
            ui.end_row();
            ui.label("PV bonus");
            ui.add(DragValue::new(&mut c.hp_temp).range(0..=9999));
            ui.end_row();
            ui.label("CA");
            ui.add(DragValue::new(&mut c.ac).range(0..=50));
            ui.end_row();
        });
        ui.checkbox(&mut c.concentration, "Concentration");
        if c.kind == Kind::Player
            && !c.name.trim().is_empty()
            && ui
                .button("Enregistrer ce joueur")
                .on_hover_text("Garde son nom, sa CA et ses PV max pour les prochains combats")
                .clicked()
        {
            let player = SavedPlayer {
                name: c.name.trim().into(),
                ac: c.ac,
                hp_max: c.hp_max,
            };
            self.message = format!("{} enregistré.", player.name);
            save_player(&mut self.players, player);
        }

        ui.separator();
        ui.strong("États");
        c.conditions.retain_mut(|condition| {
            ui.horizontal(|ui| {
                let keep = !ui.small_button("X").on_hover_text("Retirer").clicked();
                ui.label(&condition.name);
                if let Some(rounds) = &mut condition.rounds {
                    ui.add(DragValue::new(rounds).range(1..=100).suffix(" tours"));
                }
                keep
            })
            .inner
        });
        ComboBox::from_id_salt("condition")
            .selected_text(&self.condition)
            .show_ui(ui, |ui| {
                for name in CONDITIONS {
                    ui.selectable_value(&mut self.condition, name.into(), name);
                }
            });
        ui.horizontal(|ui| {
            ui.label("Durée");
            ui.add(
                DragValue::new(&mut self.condition_rounds)
                    .range(0..=100)
                    .custom_formatter(|n, _| match n as u32 {
                        0 => "illimitée".into(),
                        n => format!("{n} tours"),
                    }),
            )
            .on_hover_text("Diminue à la fin de chaque tour du combattant");
            if ui.button("Ajouter").clicked() {
                c.conditions.retain(|x| x.name != self.condition);
                c.conditions.push(Condition {
                    name: self.condition.clone(),
                    rounds: (self.condition_rounds > 0).then_some(self.condition_rounds),
                });
            }
        });

        ui.separator();
        ui.strong("Notes");
        ui.add(
            TextEdit::multiline(&mut c.notes)
                .desired_width(f32::INFINITY)
                .desired_rows(5),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Fermer").clicked() {
                self.selected = None;
            }
            if ui.add(Button::new("Retirer du combat").fill(RED)).clicked() {
                actions.push(Action::Remove(id));
            }
        });
    }
}

/// Nom, CA et PV max ; renvoie vrai si Entrée a été pressée dans le nom.
fn player_fields(ui: &mut Ui, player: &mut SavedPlayer) -> bool {
    ui.horizontal(|ui| {
        let name = ui.add(
            TextEdit::singleline(&mut player.name)
                .hint_text("Nom")
                .desired_width(120.0),
        );
        ui.label("CA");
        ui.add(DragValue::new(&mut player.ac).range(0..=50));
        ui.label("PV max");
        ui.add(DragValue::new(&mut player.hp_max).range(1..=9999));
        entered(ui, &name)
    })
    .inner
}

/// Entrée a été pressée dans ce champ.
fn entered(ui: &Ui, response: &egui::Response) -> bool {
    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

fn row(
    ui: &mut Ui,
    c: &mut Combatant,
    active: bool,
    amount: &mut String,
    selected: &mut Option<u64>,
    actions: &mut Vec<Action>,
) {
    let dead = c.is_dead();
    ui.horizontal(|ui| {
        ui.label("Initiative");
        ui.add(DragValue::new(&mut c.initiative).range(-99..=99))
            .on_hover_text("Initiative");
        let color = match c.kind {
            Kind::Player => BLUE,
            Kind::Ally => Color32::from_rgb(120, 200, 130),
            Kind::Enemy => Color32::from_rgb(235, 125, 115),
        };
        let mut name = RichText::new(&c.name).size(17.0).color(color);
        if active {
            name = name.strong();
        }
        if dead {
            name = name.strikethrough().weak();
        }
        ui.label(name);
        ui.label(format!("CA {}", c.ac));
        ui.label("PV bonus");
        ui.add(DragValue::new(&mut c.hp_temp).range(0..=9999))
            .on_hover_text("Perdus en premier quand le combattant subit des dégâts");

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let open = *selected == Some(c.id);
            if ui.selectable_label(open, "Détails").clicked() {
                *selected = (!open).then_some(c.id);
            }
            if ui.add(Button::new("Soin").fill(GREEN)).clicked() {
                actions.push(Action::Heal(c.id));
            }
            let damage = ui.add(Button::new("Dégâts").fill(RED)).clicked();
            let field = ui
                .add(
                    TextEdit::singleline(amount)
                        .hint_text("0")
                        .desired_width(55.0),
                )
                .on_hover_text("Nombre ou dés. Entrée = dégâts");
            if damage || entered(ui, &field) {
                actions.push(Action::Damage(c.id));
            }
        });
    });

    let ratio = (c.hp as f32 / c.hp_max.max(1) as f32).clamp(0.0, 1.0);
    let mut text = format!("{} / {} PV", c.hp, c.hp_max);
    if c.hp_temp > 0 {
        text += &format!("  (+{} bonus)", c.hp_temp);
    }
    if dead {
        text += "  Mort";
    }
    let fill = match ratio {
        r if r > 0.5 => GREEN,
        r if r > 0.25 => ORANGE,
        _ => RED,
    };
    ui.add(
        ProgressBar::new(ratio)
            .fill(fill)
            .text(RichText::new(text).color(Color32::WHITE)),
    );

    if c.kind != Kind::Enemy && c.hp <= 0 && !dead {
        ui.horizontal(|ui| {
            ui.colored_label(
                GOLD,
                if c.is_dying() {
                    "Sauvegardes contre la mort"
                } else {
                    "Stabilisé"
                },
            );
            ui.label("réussites");
            ui.add(DragValue::new(&mut c.death_successes).range(0..=3));
            if ui.small_button("+1").clicked() {
                c.death_successes = (c.death_successes + 1).min(3);
            }
            ui.label("échecs");
            ui.push_id("failures", |ui| {
                ui.add(DragValue::new(&mut c.death_failures).range(0..=3));
                if ui.small_button("+1").clicked() {
                    c.death_failures = (c.death_failures + 1).min(3);
                }
            });
        });
    }
    if c.concentration || !c.conditions.is_empty() {
        ui.horizontal_wrapped(|ui| {
            if c.concentration {
                ui.colored_label(BLUE, "[Concentration]");
            }
            for condition in &c.conditions {
                let text = match condition.rounds {
                    Some(n) => format!("[{} : {n}]", condition.name),
                    None => format!("[{}]", condition.name),
                };
                ui.colored_label(GOLD, text);
            }
        });
    }
    if !c.notes.trim().is_empty() {
        ui.weak(c.notes.trim());
    }
}

impl App {
    fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut actions = Vec::new();
        // Les raccourcis ne doivent pas voler les touches d'un champ de texte.
        if ctx.memory(|m| m.focused().is_none()) && !self.confirm_new {
            ctx.input_mut(|i| {
                if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    actions.push(Action::Undo);
                }
                if i.consume_key(Modifiers::NONE, Key::Space) && !self.combat.combatants.is_empty()
                {
                    actions.push(Action::Next);
                }
            });
        }

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(6.0);
            self.toolbar(ui, &mut actions);
            ui.separator();
            self.add_form(ui);
            self.update_banner(ui);
            ui.add_space(6.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(&self.message).size(15.0));
            ui.add_space(4.0);
        });
        if self
            .combat
            .combatants
            .iter()
            .all(|c| Some(c.id) != self.selected)
        {
            self.selected = None;
        }
        if let Some(id) = self.selected {
            egui::Panel::right("details")
                .default_size(260.0)
                .show(ui, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.details(ui, id, &mut actions));
                });
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| self.list(ui, &mut actions));
        });

        if self.confirm_new {
            egui::Modal::new(egui::Id::unique("confirm")).show(&ctx, |ui| {
                ui.label("Retirer les alliés et les ennemis pour préparer un nouveau combat ?");
                ui.horizontal(|ui| {
                    if ui.button("Nouveau combat").clicked() {
                        actions.push(Action::NewEncounter);
                        self.confirm_new = false;
                    }
                    if ui.button("Garder ce combat").clicked() {
                        self.confirm_new = false;
                    }
                });
            });
        }

        self.players_window(&ctx, &mut actions);

        for action in actions {
            self.apply(action);
        }
        // Les saisies directes sont enregistrées une fois terminées.
        if !ctx.input(|i| i.pointer.any_down()) && ctx.memory(|m| m.focused().is_none()) {
            self.commit();
            self.commit_players();
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.commit();
        self.commit_players();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.show(ui));
        output.textures_delta.clear();
    }

    fn press(key: Key, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn keyboard_shortcuts_undo_and_autosave() {
        let dir = std::env::temp_dir().join(format!("combat-dnd-ui-{}", std::process::id()));
        let path = dir.join("combat.json");
        let ctx = egui::Context::default();
        let mut app = App::new(path.clone());
        app.form.name = "Orc".into();
        let new = app.form.build().unwrap();
        app.combat.add(new);
        frame(&ctx, &mut app, vec![]);
        assert_eq!(app.undo.len(), 1);

        frame(&ctx, &mut app, vec![press(Key::Space, Modifiers::NONE)]);
        assert_eq!(app.combat.round, 1);

        let id = app.combat.current.unwrap();
        app.selected = Some(id);
        app.amounts.insert(id, "4".into());
        app.apply(Action::Damage(id));
        frame(&ctx, &mut app, vec![]);
        assert_eq!(app.combat.combatants[0].hp, 6);
        assert_eq!(storage::load::<Combat>(&path).0, app.combat);

        frame(&ctx, &mut app, vec![press(Key::Z, Modifiers::COMMAND)]);
        assert_eq!(app.combat.combatants[0].hp, 10);
        assert_eq!(app.combat.round, 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn players_are_kept_between_sessions() {
        let dir = std::env::temp_dir().join(format!("combat-dnd-joueurs-{}", std::process::id()));
        let path = dir.join("combat.json");
        let ctx = egui::Context::default();
        let mut app = App::new(path.clone());
        app.show_players = true;
        for name in ["Lia", "Bram"] {
            let player = SavedPlayer {
                name: name.into(),
                ..blank_player()
            };
            save_player(&mut app.players, player);
        }
        frame(&ctx, &mut app, vec![]);

        let mut app = App::new(path);
        assert_eq!(app.players.len(), 2);
        app.apply(Action::AddPlayers(vec![0, 1]));
        app.apply(Action::AddPlayers(vec![0]));
        assert_eq!(app.combat.combatants.len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn form_rejects_bad_input() {
        let mut form = Form::default();
        assert!(form.build().is_err());
        form.name = "Orc".into();
        assert!(form.build().is_ok());
        form.initiative = "abc".into();
        assert!(form.build().is_err());
        form.initiative.clear();
        form.hp = "2d".into();
        assert!(form.build().is_err());
    }
}
