//! The window: games and status at the top, one tab per kind of wish, messages at the bottom.

use crate::config::{self, Config};
use crate::icons::Icons;
use crate::mods::{self, ModState};
use crate::monster_pictures::MonsterPictures;
use crate::session::{Event, Session};
use crate::steam;
use crate::tabs::{bag::BagTab, effects::EffectsTab, items::ItemsTab, kits::KitsTab, monsters::MonstersTab, travel::TravelTab};
use crate::update::APP;
use crate::world::add_spot;
use egui::{Color32, RichText};
use sas_parser::Game;
use sas_ui::{StyleWindow, Theme, ThemeEditorState, UPDATES, UpdateSettings, Updates, show_theme_window};
use std::path::PathBuf;

const GOOD: Color32 = Color32::from_rgb(90, 190, 90);
/// How often to look whether BepInEx or the mod were installed in the meantime, in seconds.
const MOD_CHECK: f64 = 2.0;
/// Space the buttons on the right of the top bar need. With less they get their own row, so they never cover the status.
const RIGHT_WIDTH: f32 = 480.0;
/// How long an answer of the game stays, in seconds.
const ANSWER_TIME: f64 = 10.0;

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    #[default]
    Items,
    Bag,
    Kits,
    Monsters,
    Effects,
    Travel,
}

const TABS: [(Tab, &str); 6] = [(Tab::Items, "Items"), (Tab::Bag, "Bag"), (Tab::Kits, "Kits"), (Tab::Monsters, "Monsters"), (Tab::Effects, "Effects"), (Tab::Travel, "Travel")];

pub struct CommanderApp {
    config: Config,
    game: Game,
    /// Folder of the open game, when it is there.
    folder: Option<PathBuf>,
    session: Session,
    icons: Icons,
    monster_pictures: MonsterPictures,
    tab: Tab,
    items: ItemsTab,
    bag: BagTab,
    kits: KitsTab,
    monsters: MonstersTab,
    effects: EffectsTab,
    travel: TravelTab,
    /// The last answer of the game and until when it is shown.
    answer: Option<(bool, String, f64)>,
    installed: ModState,
    next_mod_check: f64,
    updates: Updates,
    /// What went wrong. Every line stays until the user closes it.
    problems: Vec<String>,
    /// Good news, shown until it is closed.
    note: Option<String>,
    theme: Theme,
    theme_open: bool,
    theme_editor: ThemeEditorState,
    style_window: StyleWindow,
    /// The look changed, but the user still holds the mouse button, for example on a slider.
    look_unsaved: bool,
}

impl CommanderApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (mut config, problem) = Config::load(config::folder());
        for (game, folder) in steam::find_games() {
            if config.game_folder(game).is_none_or(|old| steam::find_game_in(old).is_none_or(|(found, _)| found != game)) {
                config.set_game_folder(game, folder);
            }
        }
        if let Some(theme) = &config.theme {
            theme.apply(&cc.egui_ctx);
        }
        let game = if config.sas1_open { Game::Sas1 } else { Game::Sas2 };
        let updates = Updates::new(APP, config.last_version.as_deref());
        let mut app = Self {
            theme: config.theme.clone().unwrap_or_else(Theme::dark),
            config,
            game,
            folder: None,
            session: Session::new(game, None, || {}),
            icons: Icons::default(),
            monster_pictures: MonsterPictures::default(),
            tab: Tab::default(),
            items: ItemsTab::default(),
            bag: BagTab::default(),
            kits: KitsTab::default(),
            monsters: MonstersTab::default(),
            effects: EffectsTab::default(),
            travel: TravelTab::default(),
            answer: None,
            installed: ModState::default(),
            next_mod_check: 0.0,
            updates,
            problems: problem.into_iter().collect(),
            note: None,
            theme_open: false,
            theme_editor: ThemeEditorState::default(),
            style_window: StyleWindow::default(),
            look_unsaved: false,
        };
        app.open_game(game, &cc.egui_ctx);
        app
    }

    fn open_game(&mut self, game: Game, ctx: &egui::Context) {
        self.game = game;
        self.config.sas1_open = game == Game::Sas1;
        self.save_config();
        self.update_mods();
        // A game can be on a drive that is not connected right now.
        self.folder = self.config.game_folder(game).filter(|folder| folder.is_dir()).cloned();
        self.check_mod();
        self.icons = self.folder.as_ref().map(|folder| Icons::load(game, folder, ctx)).unwrap_or_default();
        self.monster_pictures = self.folder.as_ref().map(|folder| MonsterPictures::load(game, folder, ctx)).unwrap_or_default();
        let wake = ctx.clone();
        self.session = Session::new(game, self.folder.as_deref().map(mods::config_folder), move || wake.request_repaint());
        self.answer = None;
        // Choices, searches and categories in the tabs belong to the last game.
        self.items = ItemsTab::default();
        self.bag = BagTab::default();
        self.kits = KitsTab::default();
        self.monsters = MonstersTab::default();
        self.travel = TravelTab::default();
    }

    /// See whether the mod of the open game is there.
    fn check_mod(&mut self) {
        self.installed = self.folder.as_ref().map(|folder| mods::state(folder, self.game)).unwrap_or_default();
    }

    /// Update old mods in both games.
    fn update_mods(&mut self) {
        let (mut updated, mut errors) = (Vec::new(), Vec::new());
        for game in [Game::Sas1, Game::Sas2] {
            let Some(folder) = self.config.game_folder(game) else {
                continue;
            };
            if mods::state(folder, game) != ModState::Old {
                continue;
            }
            match mods::install(folder, game) {
                Ok(()) => updated.push(game.label()),
                Err(error) => errors.push(error),
            }
        }
        errors.into_iter().for_each(|error| self.complain(error));
        if !updated.is_empty() {
            self.note = Some(format!("Updated the mod for {} to version {}. If the game is running, restart it.", updated.join(" and "), mods::VERSION));
        }
    }

    fn install_mod(&mut self) {
        let Some(folder) = &self.folder else {
            return;
        };
        match mods::install(folder, self.game) {
            Ok(()) => {
                self.note = Some(format!("Installed the mod for {}, version {}. If the game is running, restart it.", self.game.label(), mods::VERSION));
                self.installed = ModState::Ready;
            }
            Err(error) => self.complain(error),
        }
    }

    fn save_config(&mut self) {
        if let Err(error) = self.config.save() {
            self.complain(error);
        }
    }

    fn complain(&mut self, problem: String) {
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    fn read_game(&mut self, now: f64) {
        for event in self.session.read() {
            match event {
                Event::Answer { ok, text } => self.answer = Some((ok, text, now + ANSWER_TIME)),
                Event::Problem(text) => self.complain(text),
                // The choices are positions in lists that are different now.
                Event::NewCatalog => self.items.forget(),
                Event::OtherPlayer => self.bag.forget(),
                Event::Spot(spot) => {
                    add_spot(self.config.spots(self.game), spot);
                    self.save_config();
                }
            }
        }
    }

    fn status(&self, visuals: &egui::Visuals) -> (Color32, String) {
        let warn = visuals.warn_fg_color;
        let connected = self.session.connected();
        let running = self.session.mod_version();
        let mine = mods::numbers(mods::VERSION);
        if self.folder.is_none() {
            return (warn, "The game was not found".into());
        }
        if !connected {
            return match self.installed {
                ModState::NoBepInEx => (warn, "This game needs BepInEx first".into()),
                ModState::Missing => (warn, "The mod is not installed".into()),
                ModState::Old => (warn, "The mod is old".into()),
                ModState::Newer => (warn, "The mod is newer than this app. Update Commander".into()),
                ModState::Ready => (visuals.weak_text_color(), "Game not running".into()),
            };
        }
        if running > mine {
            return (warn, "The mod is newer than this app. Update Commander".into());
        }
        if !running.is_empty() && running < mine {
            // Windows doesn't let anyone replace the mod of a running game.
            let what = if self.installed == ModState::Old { "Close the game, so the mod can be updated" } else { "Restart the game to use the updated mod" };
            return (warn, what.into());
        }
        match (self.session.why_not(), self.session.player()) {
            (Some(reason), _) => (warn, reason.into()),
            (None, Some(_)) if self.session.state.players.len() > 1 => (GOOD, "Give to".into()),
            (None, Some(player)) => (GOOD, format!("Playing as {}", player.name)),
            (None, None) => (GOOD, "Connected".into()),
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let fits = ui.horizontal(|ui| {
            for game in [Game::Sas1, Game::Sas2] {
                if ui.selectable_label(self.game == game, game.label()).clicked() && self.game != game {
                    self.open_game(game, ui.ctx());
                }
            }
            ui.separator();
            let (color, status) = self.status(ui.visuals());
            ui.label(RichText::new(status).color(color));
            self.player_choice(ui);
            if !self.session.connected() {
                match self.installed {
                    ModState::NoBepInEx => {
                        let page = mods::bepinex_page(self.game);
                        if ui.button("Get BepInEx").on_hover_text(format!("Opens {page}")).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(page));
                        }
                    }
                    ModState::Missing if ui.button("Install mod").clicked() => self.install_mod(),
                    ModState::Old if ui.button("Update mod").clicked() => self.install_mod(),
                    _ => {}
                }
            }
            let fits = ui.available_width() >= RIGHT_WIDTH;
            if fits {
                self.right_buttons(ui);
            }
            fits
        });
        if !fits.inner {
            ui.horizontal(|ui| self.right_buttons(ui));
        }
    }

    /// With two players on one PC, everything goes to the one chosen here.
    fn player_choice(&mut self, ui: &mut egui::Ui) {
        if self.session.state.players.len() < 2 {
            return;
        }
        let chosen = self.session.player().map(|player| player.id);
        for player in self.session.state.players.clone() {
            if ui.selectable_label(chosen == Some(player.id), &player.name).clicked() {
                self.session.choose_player(player.id);
            }
        }
    }

    fn right_buttons(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Style").clicked() {
                self.style_window.open = true;
            }
            if ui.button("Theme").clicked() {
                self.theme_open = true;
            }
            if ui.button("Game folder...").clicked() {
                self.choose_folder(ui.ctx());
            }
            self.updates.buttons(ui);
            if UPDATES {
                ui.menu_button("Updates", |ui| {
                    if Updates::checkboxes(ui, &mut self.config.check_updates, &mut self.config.install_updates) {
                        self.save_config();
                    }
                });
            }
        });
    }

    fn choose_folder(&mut self, ctx: &egui::Context) {
        let Some(folder) = rfd::FileDialog::new().set_title("Choose a game folder").pick_folder() else {
            return;
        };
        match steam::find_game_in(&folder) {
            Some((game, folder)) => {
                self.config.set_game_folder(game, folder);
                self.open_game(game, ctx);
            }
            None => self.complain("This folder does not contain one of the games".to_string()),
        }
    }

    fn bottom(&mut self, ui: &mut egui::Ui) {
        self.problems.retain(|problem| {
            let row = ui.horizontal_wrapped(|ui| {
                ui.colored_label(ui.visuals().error_fg_color, problem);
                ui.small_button("Close").clicked()
            });
            !row.inner
        });
        let now = ui.input(|i| i.time);
        match &self.answer {
            Some((ok, text, until)) if now < *until => {
                ui.colored_label(if *ok { GOOD } else { ui.visuals().warn_fg_color }, text);
                ui.ctx().request_repaint_after_secs((until - now) as f32);
            }
            _ => self.answer = None,
        }
        if let Some(note) = self.note.clone() {
            ui.horizontal(|ui| {
                ui.label(note);
                if ui.small_button("Close").clicked() {
                    self.note = None;
                }
            });
        }
        egui::CollapsingHeader::new(format!("Log ({})", self.session.log.len())).id_salt("log").show(ui, |ui| {
            if ui.small_button("Clear").clicked() {
                self.session.log.clear();
            }
            egui::ScrollArea::vertical().max_height(160.0).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
                for line in &self.session.log {
                    ui.monospace(line);
                }
            });
        });
    }
}

impl eframe::App for CommanderApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = ui.input(|i| i.time);
        self.read_game(now);
        self.icons.update();
        self.monster_pictures.update();
        if matches!(self.installed, ModState::NoBepInEx | ModState::Missing) && now >= self.next_mod_check {
            self.next_mod_check = now + MOD_CHECK;
            self.check_mod();
        }
        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("bottom").show(ui, |ui| self.bottom(ui));
        let settings = UpdateSettings {
            check: &mut self.config.check_updates,
            install: &mut self.config.install_updates,
            last_version: &mut self.config.last_version,
        };
        if self.updates.show(ui.ctx(), settings, false) {
            self.save_config();
        }
        egui::CentralPanel::default().show(ui, |ui| {
            if self.folder.is_none() {
                ui.centered_and_justified(|ui| ui.label(format!("{} was not found. Choose its folder at the top right.", self.game.label())));
                return;
            }
            ui.horizontal(|ui| {
                for (tab, name) in TABS {
                    ui.selectable_value(&mut self.tab, tab, RichText::new(name).size(15.0));
                }
            });
            ui.separator();
            let style = &self.config.style;
            match self.tab {
                Tab::Items => self.items.ui(ui, &mut self.session, &self.icons, &style.items),
                Tab::Bag => self.bag.ui(ui, &mut self.session, &self.icons, &style.items),
                Tab::Kits => self.kits.ui(ui, &mut self.session, &self.icons, &style.items),
                Tab::Monsters => self.monsters.ui(ui, &mut self.session, &mut self.monster_pictures, style.monsters()),
                Tab::Effects => self.effects.ui(ui, &mut self.session),
                Tab::Travel => {
                    if self.travel.ui(ui, &mut self.session, self.config.spots(self.game)) {
                        self.save_config();
                    }
                }
            }
        });
        let response = show_theme_window(ui.ctx(), &mut self.theme_open, &mut self.theme, &mut self.theme_editor);
        if response.reset_default {
            self.config.theme = None;
            Theme::reset_context(ui.ctx());
        } else if response.changed {
            self.config.theme = Some(self.theme.clone());
            self.theme.apply(ui.ctx());
        }
        let new_style = self.style_window.show(ui.ctx(), &mut self.config.style);
        self.look_unsaved |= response.reset_default || response.changed || new_style;
        if self.look_unsaved && !ui.ctx().egui_is_using_pointer() {
            self.look_unsaved = false;
            self.save_config();
        }
    }
}
