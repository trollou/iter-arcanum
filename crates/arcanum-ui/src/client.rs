//! Session du client (spec 065) : l'écran de nouvelle partie seul au lancement, ou une partie en
//! cours avec éventuellement la fenêtre de nouvelle partie par-dessus.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use arcanum_audio::{Outcome, SoundCategory, SoundSituation};
use arcanum_core::{EnemyToken, GameConfig, Hero, PlayerEvent, PlayerId, ScenarioId, filter_event};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::preferences::{Preferences, Volumes, save as save_preferences_file};
use arcanum_persistance::scores::SCORES_FILE;
use arcanum_persistance::{SaveEntry, SaveError, SaveSummary, list, load, save};
use jiff::ZonedDateTime;

use crate::new_game::{
    MAX_PLAYERS, NAME_MAX_CHARS, PlayerEntry, SEED_MAX_CHARS, active_players, count_allowed,
    dummy_hero, first_free_hero, form_config, form_of, selected_player, several_only,
    tutorial_applies,
};
use crate::screen::ScoresBrowser;
use crate::{
    Button, Command, GameScreen, GameSession, LanguageChoices, LoadWindow, MenuBar, MenuState,
    NewGameContext, NewGameForm, NewGameScreen, NewGameStep, Notice, PreferencesWindow,
    ScoresWindow, Shortcut, combat_outcome, damage_waiting, load_window_screen, new_game_screen,
    parse_seed, preferences_window, save_stem, shortcut_label, situation_of,
};

/// Graine d'une partie au hasard : les 64 bits de poids faible des nanosecondes de l'horloge
/// (spec 002). Jamais affichée.
pub fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64)
}

/// Ce que la session demande à la fenêtre (spec 074) : l'application vide la file à chaque image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowRequest {
    /// Recadrer le plateau de jeu sur la partie.
    Recenter,
    /// Passer en plein écran (`true`) ou en sortir.
    Fullscreen(bool),
    /// Fermer la fenêtre, sans rien écrire (Q1).
    Close,
    /// Recharger le catalogue de cette langue et redonner le titre de la fenêtre (spec 080).
    Language(Language),
    /// Spec 081 : les volumes de la session, à passer au lecteur.
    Volumes(Volumes),
    /// Spec 081 : l'échantillon d'un type de son (curseur tenu), ou son arrêt (`None`).
    Preview(Option<SoundCategory>),
}

/// Confirmation de Quitter quand le tour a avancé depuis la sauvegarde automatique (Q1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuitWindow {
    pub title: String,
    pub text: String,
    /// « Quitter » : au clic seulement, la perte est sans retour (issue #512).
    pub quit: Button,
    /// « Annuler » (Échap).
    pub cancel: Button,
}

/// La sauvegarde automatique trouvée au lancement, si sa partie n'est pas terminée (C15).
#[derive(Clone, Debug)]
struct Autosave {
    path: PathBuf,
    summary: SaveSummary,
}

/// Où en est le son dans le journal de la partie (spec 081) : la partie et la version de son
/// journal, et le nombre d'événements déjà entendus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HeardCursor {
    generation: u64,
    epoch: u64,
    len: usize,
}

/// L'application vue par l'UI : une partie ou aucune, et la fenêtre de nouvelle partie.
pub struct ClientSession {
    game: Option<GameSession>,
    /// Fenêtre de nouvelle partie ouverte, avec ce qui y est coché et saisi. Toujours ouverte
    /// sans partie.
    form: Option<NewGameForm>,
    /// Échec affiché dans la fenêtre : sauvegarde de la partie abandonnée (L2, `save.failed`)
    /// ou chargement au lancement (`load.failed`, spec 024).
    notice: Option<&'static str>,
    /// Fenêtre de chargement ouverte depuis l'écran de lancement (C17).
    launch_load: Option<Vec<SaveEntry>>,
    autosave: Option<Autosave>,
    saves_dir: Option<PathBuf>,
    /// Dossier du tableau des scores (spec #74), donné à chaque partie.
    scores_dir: Option<PathBuf>,
    clock: fn() -> ZonedDateTime,
    seed_source: fn() -> u64,
    /// Spec #200 (C25, C29) : « Ordinateur 1 » à « Ordinateur 4 » dans la langue affichée, donnés
    /// au lancement aux ordinateurs sans nom.
    ai_names: Vec<String>,
    /// Issue #311 : le ralenti des captures, posé sur chaque partie.
    ai_slow_motion: f64,
    /// Change à chaque partie lancée ou chargée : l'application recadre alors le plateau de jeu.
    generation: u64,
    /// La fenêtre est en plein écran, d'après elle (C11).
    fullscreen: bool,
    /// Demandes à transmettre à la fenêtre (spec 074).
    requests: Vec<WindowRequest>,
    /// Confirmation de Quitter ouverte (Q1).
    quit_confirm: bool,
    /// Fermeture décidée : la demande du système qui suit passe sans confirmation.
    closing: bool,
    /// Préférences du joueur (spec 080) et le fichier où les écrire ; sans fichier, elles valent
    /// pour la session seulement (L2).
    preferences: Preferences,
    preferences_path: Option<PathBuf>,
    /// Langues proposées par la fenêtre des préférences.
    languages: LanguageChoices,
    /// Fenêtre des préférences ouverte.
    preferences_open: bool,
    /// Spec #33 : la fenêtre « À propos » ouverte ; jamais en même temps que les préférences (C7).
    about_open: bool,
    /// Le dernier enregistrement des préférences a échoué (C21).
    preferences_not_saved: bool,
    /// Spec #74 : le tableau des scores, son tri et ses filtres.
    scores: ScoresBrowser,
    /// Spec 081 : les événements déjà entendus, et si la partie suivante s'entend depuis son
    /// début (partie neuve) plutôt que depuis la fin de son journal (partie chargée).
    heard: HeardCursor,
    hear_from_start: bool,
    /// Spec 081 : le curseur de volume tenu, dont l'échantillon joue.
    previewing: Option<SoundCategory>,
    /// Spec 081 : le lecteur audio a trouvé une sortie (sinon le jeu reste muet, L1).
    audio_output: bool,
}

impl ClientSession {
    /// Au lancement : l'écran de nouvelle partie, avec « Continuer » si la sauvegarde
    /// automatique contient une partie non terminée (Q1).
    pub fn launch(saves_dir: Option<PathBuf>) -> Self {
        let last = saves_dir.as_deref().and_then(readable_autosave);
        // Spec 078, Q1 : scénario et héros de la dernière partie, terminée ou non (C16) ; le
        // fantôme repart de son défaut (spec 061, C41).
        let form = last
            .as_ref()
            .and_then(|(_, _, _, config)| config.as_ref())
            .map_or_else(NewGameForm::default, form_of);
        let autosave = last
            .filter(|(_, _, finished, _)| !finished)
            .map(|(path, summary, _, _)| Autosave { path, summary });
        Self {
            game: None,
            form: Some(form),
            notice: None,
            launch_load: None,
            autosave,
            saves_dir,
            scores_dir: None,
            clock: ZonedDateTime::now,
            seed_source: clock_seed,
            ai_names: Vec::new(),
            ai_slow_motion: 1.0,
            generation: 0,
            fullscreen: false,
            requests: Vec::new(),
            quit_confirm: false,
            closing: false,
            preferences: Preferences::default(),
            preferences_path: None,
            languages: LanguageChoices::default(),
            preferences_open: false,
            about_open: false,
            preferences_not_saved: false,
            scores: ScoresBrowser::default(),
            heard: HeardCursor::default(),
            hear_from_start: false,
            previewing: None,
            audio_output: true,
        }
    }

    /// Spec 081 : le résultat de la création du lecteur audio, pour la fenêtre (C23, L1).
    pub fn with_audio_output(mut self, available: bool) -> Self {
        self.audio_output = available;
        self
    }

    /// Les préférences lues au lancement, leur fichier et les langues proposées (spec 080).
    pub fn with_preferences(
        mut self,
        preferences: Preferences,
        path: Option<PathBuf>,
        languages: LanguageChoices,
    ) -> Self {
        self.preferences = preferences;
        self.preferences_path = path;
        self.languages = languages;
        self
    }

    /// Les préférences de la session.
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    /// La fenêtre des préférences, si elle est ouverte (C15).
    pub fn preferences_window(&self, catalog: &Catalog) -> Option<PreferencesWindow> {
        self.preferences_open.then(|| {
            preferences_window(
                &self.preferences,
                &self.languages,
                self.preferences_not_saved,
                self.audio_output,
                catalog,
            )
        })
    }

    /// La fenêtre « À propos », si elle est ouverte (spec #33, C4).
    pub fn about_window(&self, catalog: &Catalog) -> Option<crate::AboutWindow> {
        self.about_open.then(|| crate::about_window(catalog))
    }

    /// Spec #74 : la fenêtre du tableau des scores, si elle est ouverte.
    pub fn scores_window(&self, catalog: &Catalog) -> Option<ScoresWindow> {
        self.scores.window(catalog, &(self.clock)())
    }

    /// Le fichier des scores, s'il y a un dossier des scores.
    fn scores_path(&self) -> Option<PathBuf> {
        self.scores_dir.as_ref().map(|dir| dir.join(SCORES_FILE))
    }

    /// Commandes du tableau des scores ; `true` si traitée.
    fn scores_command(&mut self, command: Command) -> bool {
        match command {
            Command::OpenScores => {
                let path = self.scores_path();
                self.scores.toggle(path.as_deref());
            }
            Command::CloseScores => self.scores.close(),
            Command::SortScores(column) => self.scores.sort_by(column),
            Command::FilterScores(column, choice) => self.scores.filter(column, choice),
            Command::ToggleScoreDetail(game) => self.scores.toggle_detail(game),
            _ => return false,
        }
        true
    }

    /// L'une des deux fenêtres de la session (préférences, « À propos ») est ouverte : la partie
    /// et l'écran de lancement n'agissent pas (spec 080 L4, spec #33 C6).
    fn dialog_open(&self) -> bool {
        self.preferences_open || self.about_open
    }

    /// Commandes de la fenêtre des préférences ; `true` si traitée.
    fn preferences_command(&mut self, command: Command) -> bool {
        match command {
            Command::OpenPreferences => {
                self.preferences_open = !self.preferences_open;
                self.about_open = false;
            }
            Command::ClosePreferences => self.preferences_open = false,
            Command::SetLanguage(choice) => {
                let Some(language) = self.languages.language_of(choice) else {
                    return true;
                };
                // Le choix du joueur, tel quel ; « Langue du système » s'écrit `null` (C18).
                self.preferences.language = choice.map(|_| language.0.clone());
                self.requests.push(WindowRequest::Language(language));
                self.save_preferences();
            }
            Command::SetFullscreenAtLaunch(on) => {
                self.preferences.fullscreen_at_launch = on;
                self.save_preferences();
            }
            Command::SetAnimations(on) => {
                self.preferences.animations = on;
                self.apply_ai_pace();
                self.save_preferences();
            }
            Command::SetAiSpeed(speed) => {
                self.preferences.ai_speed = speed;
                self.apply_ai_pace();
                self.save_preferences();
            }
            // Spec #313 (C15, C17) : la pause suit la case dès maintenant.
            Command::SetAiTurnPause(on) => {
                self.preferences.ai_turn_pause = on;
                self.apply_ai_pace();
                self.save_preferences();
            }
            Command::SetVolume(category, volume) => {
                let volumes = &mut self.preferences.volumes;
                let slot = match category {
                    SoundCategory::Master => &mut volumes.master,
                    SoundCategory::Music => &mut volumes.music,
                    SoundCategory::Ambience => &mut volumes.ambience,
                    SoundCategory::Effects => &mut volumes.effects,
                };
                *slot = volume;
                self.requests.push(WindowRequest::Volumes(*volumes));
                // L'échantillon une seule fois par glissé (C21).
                if self.previewing.is_none() {
                    self.previewing = Some(category);
                    self.requests.push(WindowRequest::Preview(Some(category)));
                }
            }
            // Écart assumé avec la spec 080 : le fichier n'est écrit qu'au lâcher du curseur.
            Command::SaveVolumes => {
                self.save_preferences();
                if self.previewing.take().is_some() {
                    self.requests.push(WindowRequest::Preview(None));
                }
            }
            _ => return false,
        }
        true
    }

    /// Écrit le fichier des préférences ; un échec reste pour la session et s'affiche (C21, L2).
    fn save_preferences(&mut self) {
        let result = match &self.preferences_path {
            None => Err("aucun dossier de configuration".to_owned()),
            Some(path) => save_preferences_file(path, &self.preferences)
                .map_err(|error| format!("{} : {error}", path.display())),
        };
        match result {
            Ok(()) => self.preferences_not_saved = false,
            Err(cause) => {
                log::error!("préférences non enregistrées : {cause}");
                self.preferences_not_saved = true;
            }
        }
    }

    pub fn with_clock(mut self, clock: fn() -> ZonedDateTime) -> Self {
        self.clock = clock;
        self
    }

    /// Spec #200 (C29) : les noms par défaut des ordinateurs, dans la langue du catalogue affiché ;
    /// redonnés à chaque changement de langue.
    pub fn set_ai_names(&mut self, catalog: &Catalog) {
        self.ai_names = (0..crate::MAX_PLAYERS)
            .map(|index| crate::new_game::default_ai_name(index, catalog))
            .collect();
    }

    /// Source de la graine d'une partie au hasard ; fixée par les tests.
    pub fn with_seed_source(mut self, seed_source: fn() -> u64) -> Self {
        self.seed_source = seed_source;
        self
    }

    /// Une partie déjà en cours (tests, parties préparées), fenêtre fermée.
    pub fn with_game(mut self, game: GameSession) -> Self {
        self.set_game(game);
        self
    }

    /// Spec #74 : le dossier du tableau des scores, donné à chaque partie.
    pub fn with_scores_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.scores_dir = dir;
        self
    }

    /// Spec #74 : le temps passé depuis l'image précédente, pour le temps de jeu de la partie.
    pub fn advance_play_time(&mut self, elapsed: std::time::Duration, focused: bool) {
        if let Some(game) = self.game.as_mut() {
            game.advance_play_time(elapsed, focused);
        }
    }

    pub fn game(&self) -> Option<&GameSession> {
        self.game.as_ref()
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Change à chaque partie mise à l'écran, nouvelle, reprise ou chargée par-dessus une autre, mais
    /// pas au retour en arrière : les horloges des figurines repartent alors (spec #523, L2).
    pub fn shown_game(&self) -> (u64, u64) {
        (self.generation, self.game().map_or(0, GameSession::loads))
    }

    /// Texte du champ de la graine, fenêtre ouverte.
    pub fn seed_text(&self) -> Option<&str> {
        self.form.as_ref().map(|form| form.seed.as_str())
    }

    /// Saisie dans le champ de la graine, coupée à 20 caractères (L7).
    /// Le formulaire de nouvelle partie, quand l'écran est ouvert.
    pub fn form(&self) -> Option<&NewGameForm> {
        self.form.as_ref()
    }

    /// Spec #192 : le champ du nom du joueur `index` (C10 : 20 caractères au plus).
    pub fn set_player_name(&mut self, index: usize, text: &str) {
        if let Some(player) = self
            .form
            .as_mut()
            .and_then(|form| form.players.get_mut(index))
        {
            player.name = text.chars().take(NAME_MAX_CHARS).collect();
        }
    }

    pub fn set_seed_text(&mut self, text: &str) {
        if let Some(form) = &mut self.form {
            form.seed = text.chars().take(SEED_MAX_CHARS).collect();
        }
    }

    /// L'écran de la partie en cours ; la fenêtre de fin s'efface devant la fenêtre de nouvelle
    /// partie ouverte depuis elle (C14), pour ne pas la recouvrir.
    pub fn game_screen(&self, catalog: &Catalog) -> Option<GameScreen> {
        let mut screen = self.game.as_ref()?.screen(catalog);
        if self.form.is_some() {
            screen.score_window = None;
        }
        Some(screen)
    }

    /// L'état de la fenêtre, donné par l'application à chaque image (C11).
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    /// Les demandes à la fenêtre, retirées de la file.
    pub fn take_window_requests(&mut self) -> Vec<WindowRequest> {
        std::mem::take(&mut self.requests)
    }

    /// La croix de la fenêtre (C16) : `true` si elle peut se fermer, sinon la confirmation
    /// s'ouvre et la fermeture est à annuler.
    pub fn window_close_requested(&mut self) -> bool {
        if self.closing || !self.needs_quit_confirmation() {
            return true;
        }
        self.quit_confirm = true;
        false
    }

    /// La confirmation de Quitter, si elle est ouverte.
    pub fn quit_window(&self, catalog: &Catalog) -> Option<QuitWindow> {
        self.quit_confirm.then(|| QuitWindow {
            title: catalog.text("quit.confirm.title"),
            text: catalog.text("quit.confirm.text"),
            quit: Button {
                label: catalog.text("quit.confirm.quit"),
                command: Command::ConfirmQuit,
                shortcut: None,
            },
            cancel: Button {
                label: catalog.text("quit.confirm.cancel"),
                command: Command::CancelQuit,
                shortcut: shortcut_label(Shortcut::Cancel, catalog),
            },
        })
    }

    /// Quitter perdrait ce qui a été joué depuis la sauvegarde automatique, seule reprise par
    /// « Continuer » (Q1) ; une partie terminée n'a plus rien à perdre (C15).
    fn needs_quit_confirmation(&self) -> bool {
        self.game
            .as_ref()
            .is_some_and(|game| !game.is_finished() && game.advanced_since_autosave())
    }

    /// Quitter (C13, C14) : la confirmation d'abord si le tour a avancé.
    fn quit(&mut self) {
        if self.needs_quit_confirmation() {
            self.quit_confirm = true;
        } else {
            self.close();
        }
    }

    /// Ferme sans rien écrire (Q1).
    fn close(&mut self) {
        self.quit_confirm = false;
        self.closing = true;
        self.requests.push(WindowRequest::Close);
    }

    /// Commandes de la fenêtre et de la confirmation de Quitter ; `true` si traitée.
    fn window_command(&mut self, command: Command) -> bool {
        // L4 : la confirmation ouverte, seuls ses boutons agissent.
        if self.quit_confirm {
            match command {
                Command::ConfirmQuit => self.close(),
                Command::CancelQuit => self.quit_confirm = false,
                _ => {}
            }
            return true;
        }
        if self.preferences_command(command) || self.scores_command(command) {
            return true;
        }
        match command {
            Command::Recenter => self.requests.push(WindowRequest::Recenter),
            Command::ToggleFullscreen => {
                self.requests
                    .push(WindowRequest::Fullscreen(!self.fullscreen));
            }
            Command::Quit => self.quit(),
            // Spec #33 C5, C7 : bascule comme les préférences, et ferme celles-ci.
            Command::OpenAbout => {
                self.about_open = !self.about_open;
                self.preferences_open = false;
            }
            Command::CloseAbout => self.about_open = false,
            _ => return false,
        }
        true
    }

    /// La barre de menu de la partie en cours (spec 074) ; aucune au lancement (Q5).
    pub fn menu_bar(&self, catalog: &Catalog) -> Option<MenuBar> {
        let state = MenuState {
            new_game_open: self.form.is_some(),
            fullscreen: self.fullscreen,
        };
        Some(self.game.as_ref()?.menu_bar_with(state, catalog))
    }

    /// L'écran de nouvelle partie, s'il est ouvert et répond (pas de fenêtre de chargement
    /// par-dessus).
    pub fn new_game_screen(&self, catalog: &Catalog) -> Option<NewGameScreen> {
        if self.launch_load.is_some() {
            return None;
        }
        self.form_screen(catalog)
    }

    /// L'écran de nouvelle partie à dessiner, et s'il répond : la fenêtre de chargement ouverte
    /// depuis lui le laisse dessiné derrière elle (spec 078, L2).
    pub fn new_game_page(&self, catalog: &Catalog) -> Option<(NewGameScreen, bool)> {
        Some((self.form_screen(catalog)?, self.launch_load.is_none()))
    }

    fn form_screen(&self, catalog: &Catalog) -> Option<NewGameScreen> {
        let form = self.form.as_ref()?;
        let context = match &self.game {
            None => NewGameContext::Launch {
                autosave: self.autosave.as_ref().map(|auto| auto.summary.clone()),
            },
            Some(game) => NewGameContext::InGame {
                finished: game.is_finished(),
            },
        };
        let mut screen = new_game_screen(form, &context, catalog);
        screen.notice = self.notice.map(|key| catalog.text(key));
        Some(screen)
    }

    /// Fenêtre de chargement : celle du lancement, ou celle de la partie (spec 024).
    pub fn load_window(&self, catalog: &Catalog) -> Option<LoadWindow> {
        match (&self.launch_load, &self.game) {
            (Some(entries), _) => Some(load_window_screen(entries, catalog)),
            (None, Some(game)) => game.load_window(catalog),
            (None, None) => None,
        }
    }

    /// Spec 081 : les événements filtrés pour le joueur apparus depuis le dernier appel. Une
    /// partie chargée, un retour en arrière, ne rejouent rien (C6 à C9).
    pub fn take_heard_events(&mut self) -> Vec<PlayerEvent> {
        let Some(game) = &self.game else {
            return Vec::new();
        };
        // Spec #192 (C22) : filtrés pour le joueur de l'écran.
        let listener = game.screen_player();
        let entries = game.runner().log().entries();
        let now = HeardCursor {
            generation: self.generation,
            epoch: game.log_epoch(),
            len: entries.len(),
        };
        let from = if now.generation != self.heard.generation {
            // Une autre partie : neuve, entendue depuis son début ; chargée, rien d'ancien.
            if std::mem::take(&mut self.hear_from_start) {
                0
            } else {
                now.len
            }
        } else if now.epoch != self.heard.epoch || now.len < self.heard.len {
            now.len
        } else {
            self.heard.len
        };
        self.heard = now;
        entries[from..]
            .iter()
            .map(|entry| filter_event(&entry.event, listener))
            .collect()
    }

    /// Spec #192 (C22) : le joueur dont l'écran montre la vue ; `PlayerId::SOLO` sans partie.
    pub fn screen_player(&self) -> PlayerId {
        self.game
            .as_ref()
            .map_or(PlayerId::SOLO, GameSession::screen_player)
    }

    /// Spec 081 : la situation sonore de l'écran (C10, C11).
    pub fn sound_situation(&self) -> SoundSituation {
        let view = self.game.as_ref().map(GameSession::view);
        let duel = self
            .game
            .as_ref()
            .is_some_and(GameSession::duel_screen_shown);
        situation_of(view.as_ref(), self.form.is_some(), duel)
    }

    /// Spec #252 (C34) : plusieurs humains devant l'écran, pour le jingle de fin d'un combat entre
    /// joueurs.
    pub fn shared_screen(&self) -> bool {
        self.game.as_ref().is_some_and(GameSession::shared_screen)
    }

    /// Issue #209 : l'issue du combat de la vue, pour le jingle de fin de combat.
    pub fn combat_outcome(&self) -> Outcome {
        let view = self.game.as_ref().map(GameSession::view);
        combat_outcome(view.as_ref())
    }

    /// Spec #277 (C32) : l'ennemi dont les dégâts attendent d'être assignés.
    pub fn damage_waiting(&self) -> Option<EnemyToken> {
        let view = self.game.as_ref().map(GameSession::view);
        damage_waiting(view.as_ref())
    }

    /// Avance la partie en cours pendant une image ; `true` s'il faut redemander une image.
    pub fn run_frame(&mut self) -> bool {
        let Some(game) = self.game.as_mut() else {
            return false;
        };
        let recorded = game.score_recorded();
        let again = game.run_frame();
        // L1 : la fenêtre ouverte montre la partie qui vient de s'inscrire.
        if !recorded && game.score_recorded() && self.scores.is_open() {
            let path = self.scores_path();
            self.scores.reload(path.as_deref());
        }
        again
    }

    pub fn command(&mut self, command: Command) {
        // Spec 080, L4 : la fenêtre des préférences ouverte, la partie et l'écran de lancement
        // n'agissent pas.
        if self.window_command(command) || self.dialog_open() {
            return;
        }
        if self.launch_load.is_some() {
            self.launch_load_command(command);
            return;
        }
        if self.form.is_some() {
            self.form_command(command);
            return;
        }
        if command == Command::OpenNewGame {
            self.open_new_game();
            return;
        }
        if let Some(game) = &mut self.game {
            game.command(command);
        }
    }

    pub fn shortcut(&mut self, shortcut: Shortcut) {
        // Ctrl+Q et F11 agissent partout, lancement compris (Q5) ; la confirmation de Quitter
        // retient les touches (L4) et seul Échap y répond : Entrée ne doit rien perdre.
        let window = match (self.quit_confirm, shortcut) {
            (true, Shortcut::Cancel) => Some(Command::CancelQuit),
            (true, _) => return,
            (false, Shortcut::Quit) => Some(Command::Quit),
            (false, Shortcut::Fullscreen) => Some(Command::ToggleFullscreen),
            (false, Shortcut::Preferences) => Some(Command::OpenPreferences),
            // Spec 080 : Échap ferme la fenêtre des préférences avant toute autre (C22).
            (false, Shortcut::Cancel) if self.preferences_open => Some(Command::ClosePreferences),
            (false, Shortcut::Cancel) if self.about_open => Some(Command::CloseAbout),
            // Spec #74 C25 : le tableau des scores, par-dessus la partie ou le lancement.
            (false, Shortcut::Cancel) if self.scores.is_open() => Some(Command::CloseScores),
            (false, _) => None,
        };
        if let Some(command) = window {
            self.window_command(command);
            return;
        }
        // L4 : les autres touches ne jouent pas derrière les préférences ni « À propos ».
        if self.dialog_open() {
            return;
        }
        if self.launch_load.is_some() {
            if shortcut == Shortcut::Cancel {
                self.launch_load = None;
            }
            return;
        }
        if let Some(form) = &self.form {
            let step = form.step;
            match shortcut {
                Shortcut::PreviousChoice => self.move_choice(-1),
                Shortcut::NextChoice => self.move_choice(1),
                Shortcut::PreviousStep => self.form_command(Command::ChooseStep(previous(step))),
                Shortcut::NextStep => self.form_command(Command::ChooseStep(next(step))),
                Shortcut::Confirm => self.form_command(Command::StartNewGame),
                Shortcut::Cancel => self.form_command(Command::CancelNewGame),
                // Spec #192 (C9) : 1 à 4 sélectionnent le joueur de l'étape Héros.
                Shortcut::Take(n) if step == NewGameStep::Hero => {
                    self.form_command(Command::SelectPlayer(usize::from(n).saturating_sub(1)));
                }
                // Au lancement, Ctrl+O fait comme « Charger… » (spec 024).
                Shortcut::OpenLoad => self.form_command(Command::OpenLoad),
                _ => {}
            }
            return;
        }
        if shortcut == Shortcut::NewGame {
            self.open_new_game();
            return;
        }
        if let Some(game) = &mut self.game {
            game.shortcut(shortcut);
        }
    }

    /// Ctrl+N ou « Nouvelle partie… » : hors mode choix (L4), pré-remplie avec la partie en
    /// cours, graine vide (C11).
    fn open_new_game(&mut self) {
        let Some(game) = &self.game else {
            return;
        };
        if !game.can_open_new_game() {
            return;
        }
        self.form = Some(
            game.config()
                .as_ref()
                .map_or_else(NewGameForm::default, form_of),
        );
        self.notice = None;
    }

    fn form_command(&mut self, command: Command) {
        let Some(form) = &mut self.form else {
            return;
        };
        match command {
            Command::ChooseHero(hero) => {
                choose_hero(form, hero);
                // Spec 061, C41 : le héros du fantôme n'est jamais celui du joueur.
                form.dummy_hero = dummy_hero(form);
            }
            Command::SetPlayerCount(count) => set_player_count(form, count),
            Command::SetSeat(index, seat) => crate::new_game::set_seat(form, index, seat),
            Command::SetAiLevel(index, level) => crate::new_game::set_ai_level(form, index, level),
            Command::SelectPlayer(index) if index < active_players(form).len() => {
                form.selected_player = index;
            }
            Command::ToggleDummy => form.dummy = !form.dummy,
            Command::ToggleTutorial => form.tutorial = !form.tutorial,
            Command::ToggleCooperativeAssault => {
                form.cooperative_assault = !form.cooperative_assault;
            }
            Command::ToggleInteractions => form.interactions = !form.interactions,
            Command::ToggleEpic => form.epic = !form.epic,
            Command::SetCityLevelChange(change) => form.city_level_change = change,
            Command::ToggleRandomCities => form.random_cities = !form.random_cities,
            Command::ToggleMegapolis => form.megapolis = !form.megapolis,
            Command::SetMegapolisLevel(level) => form.megapolis_level = Some(level),
            Command::ChooseDummyHero(choice) => form.dummy_hero = choice,
            Command::ChooseScenario(scenario) => choose_scenario(form, scenario),
            Command::ChooseStep(step) => form.step = step,
            Command::StartNewGame => self.start(),
            // L3 : au lancement, il n'y a pas de partie où revenir.
            Command::CancelNewGame if self.game.is_some() => {
                self.form = None;
                self.notice = None;
            }
            Command::ContinueGame if self.game.is_none() => self.continue_autosave(),
            // L5 : « Charger… » ferme la fenêtre de nouvelle partie.
            Command::OpenLoad if self.game.is_none() => {
                self.launch_load = Some(self.saves_dir.as_deref().map(list).unwrap_or_default());
            }
            _ => {}
        }
    }

    /// ↑ ou ↓ : coche l'élément voisin de la liste de l'étape, sans boucler (C18).
    fn move_choice(&mut self, offset: isize) {
        let Some(form) = &mut self.form else {
            return;
        };
        let neighbour =
            |index: Option<usize>| index.and_then(|index| index.checked_add_signed(offset));
        match form.step {
            NewGameStep::Scenario => {
                let index = ScenarioId::ALL.iter().position(|s| *s == form.scenario);
                if let Some(&scenario) = neighbour(index).and_then(|i| ScenarioId::ALL.get(i)) {
                    choose_scenario(form, scenario);
                }
            }
            NewGameStep::Hero => {
                let index = Hero::ALL.iter().position(|h| *h == form.hero());
                if let Some(&hero) = neighbour(index).and_then(|i| Hero::ALL.get(i)) {
                    choose_hero(form, hero);
                }
            }
            NewGameStep::Players | NewGameStep::Options => {}
        }
    }

    fn launch_load_command(&mut self, command: Command) {
        match command {
            Command::CloseLoad => self.launch_load = None,
            Command::Load(index) => {
                let entry = self
                    .launch_load
                    .take()
                    .and_then(|entries| entries.into_iter().nth(index));
                if let Some(entry) = entry {
                    self.load_from(&entry.path);
                }
            }
            _ => {}
        }
    }

    /// « Commencer » : sauvegarde d'abord la partie qu'on abandonnerait (Q2), puis lance la
    /// partie du formulaire.
    fn start(&mut self) {
        let Some(form) = self.form.clone() else {
            return;
        };
        // Spec #156, C3 : le tutoriel ignore la graine saisie.
        let tutorial = tutorial_applies(&form);
        let seed = match parse_seed(&form.seed) {
            Ok(seed) => seed,
            Err(_) if tutorial => None,
            Err(_) => return,
        };
        let previous = match self.keep_previous_game() {
            Ok(previous) => previous,
            Err(error) => {
                log::error!("sauvegarde de la partie abandonnée impossible : {error}");
                self.notice = Some("save.failed");
                return;
            }
        };
        let mut config = form_config(&form, seed.unwrap_or_else(self.seed_source));
        crate::new_game::name_ai_seats_with(&mut config, &self.ai_names);
        let mut game = GameSession::new(config);
        if tutorial {
            game = game.with_tutorial();
        }
        if let Some(name) = previous {
            game.set_notice(Notice::PreviousSaved(name));
        }
        self.set_game(game);
        self.hear_from_start = true;
    }

    /// Sauvegarde ce que la nouvelle partie ferait perdre : la partie en cours non terminée
    /// (C13), ou au lancement la partie non terminée de la sauvegarde automatique (C18), que le
    /// premier tour de la nouvelle partie va remplacer. Sans dossier, rien (L1). Rend le nom de
    /// la sauvegarde d'une partie abandonnée.
    fn keep_previous_game(&self) -> Result<Option<String>, SaveError> {
        let Some(dir) = &self.saves_dir else {
            return Ok(None);
        };
        match &self.game {
            Some(game) if !game.is_finished() => game.save_copy().map(Some),
            Some(_) => Ok(None),
            None => {
                if let Some(autosave) = &self.autosave {
                    let game =
                        load(&autosave.path).map_err(|error| SaveError::Io(error.to_string()))?;
                    fs::create_dir_all(dir).map_err(|error| SaveError::Io(error.to_string()))?;
                    save(dir, &save_stem(&(self.clock)()), &game)?;
                }
                Ok(None)
            }
        }
    }

    fn continue_autosave(&mut self) {
        if let Some(path) = self.autosave.as_ref().map(|auto| auto.path.clone()) {
            self.load_from(&path);
        }
    }

    /// Ouvre une partie préparée au lancement ; sans elle, l'écran de nouvelle partie le dit
    /// (issue #348).
    pub fn open_at_launch(mut self, path: Option<&Path>) -> Self {
        match path {
            Some(path) => self.load_from(path),
            None => self.notice = Some("load.failed"),
        }
        self
    }

    /// Charge une sauvegarde ; en cas d'échec, l'écran de nouvelle partie reste (spec 024).
    fn load_from(&mut self, path: &Path) {
        match GameSession::from_save(path) {
            Ok(game) => {
                log::info!("partie chargée : {}", path.display());
                self.set_game(game);
            }
            Err(error) => {
                log::error!("chargement impossible de {} : {error}", path.display());
                self.notice = Some("load.failed");
            }
        }
    }

    /// Spec #200 (C19) : la partie en cours suit la préférence « Animations » et la vitesse de
    /// l'ordinateur.
    fn ai_pace(&self) -> crate::AiPace {
        crate::AiPace {
            animations: self.preferences.animations,
            speed: self.preferences.ai_speed,
            pause: self.preferences.ai_turn_pause,
        }
    }

    fn apply_ai_pace(&mut self) {
        let pace = self.ai_pace();
        if let Some(game) = self.game.as_mut() {
            game.set_ai_pace(pace);
        }
    }

    /// Issue #311 : le ralenti des captures, appliqué aussi à la cadence de l'ordinateur.
    pub fn set_ai_slow_motion(&mut self, scale: f64) {
        self.ai_slow_motion = scale;
        if let Some(game) = self.game.as_mut() {
            game.set_ai_slow_motion(scale);
        }
    }

    fn set_game(&mut self, game: GameSession) {
        let pace = self.ai_pace();
        self.game = Some(
            game.with_ai_pace(pace)
                .with_ai_slow_motion(self.ai_slow_motion)
                .with_saves_dir(self.saves_dir.clone())
                .with_scores_dir(self.scores_dir.clone())
                .with_clock(self.clock),
        );
        self.form = None;
        self.notice = None;
        self.launch_load = None;
        self.autosave = None;
        self.generation += 1;
    }
}

/// La sauvegarde automatique de `dir`, si elle se relit : son chemin, son résumé, et si sa
/// partie est terminée.
fn readable_autosave(dir: &Path) -> Option<(PathBuf, SaveSummary, bool, Option<GameConfig>)> {
    let entry = list(dir).into_iter().find(SaveEntry::is_auto)?;
    let summary = entry.summary.ok()?;
    let game = GameSession::from_save(&entry.path).ok()?;
    Some((entry.path, summary, game.is_finished(), game.config()))
}

/// L'étape d'avant ou d'après, sans boucler (C18).
/// Spec #192 (C8, L1) : 1 à 4 lignes ; une ligne ajoutée prend le premier héros libre, la
/// dernière s'en va quand on en retire une.
/// Spec #193 (C26) : un scénario de 2 à 4 joueurs choisi seul passe à deux, le second avec le
/// premier héros libre.
fn choose_scenario(form: &mut NewGameForm, scenario: ScenarioId) {
    form.scenario = scenario;
    if several_only(form) && form.players.len() < 2 {
        set_player_count(form, 2);
    }
    // Spec #198 (C33) : une coopération à 4 passe à 3.
    if !count_allowed(form, form.players.len()) && form.players.len() > 3 {
        set_player_count(form, 3);
    }
}

/// Spec #192 (L2, issue #364) : donne `hero` au joueur sélectionné ; s'il est à un autre, les deux
/// joueurs échangent leurs héros. Cherche aussi dans les lignes mises de côté par un scénario solo
/// (L1), pour qu'elles ne reviennent pas avec un héros en double.
fn choose_hero(form: &mut NewGameForm, hero: Hero) {
    let selected = selected_player(form);
    let previous = form.hero();
    if let Some(other) = form.players.iter_mut().find(|player| player.hero == hero) {
        other.hero = previous;
    }
    if let Some(player) = form.players.get_mut(selected) {
        player.hero = hero;
    }
}

fn set_player_count(form: &mut NewGameForm, count: usize) {
    if !(1..=MAX_PLAYERS).contains(&count)
        || active_players(form).len() < form.players.len()
        || !count_allowed(form, count)
    {
        return;
    }
    form.players.truncate(count);
    while form.players.len() < count {
        let Some(hero) = first_free_hero(&form.players) else {
            return;
        };
        form.players.push(PlayerEntry::new(hero));
    }
    form.selected_player = form.selected_player.min(count - 1);
    // Spec #200 (L2) : il reste au moins un humain.
    crate::new_game::keep_one_human(form);
}

fn previous(step: NewGameStep) -> NewGameStep {
    match step {
        NewGameStep::Scenario | NewGameStep::Players => NewGameStep::Scenario,
        NewGameStep::Hero => NewGameStep::Players,
        NewGameStep::Options => NewGameStep::Hero,
    }
}

fn next(step: NewGameStep) -> NewGameStep {
    match step {
        NewGameStep::Scenario => NewGameStep::Players,
        NewGameStep::Players => NewGameStep::Hero,
        NewGameStep::Hero | NewGameStep::Options => NewGameStep::Options,
    }
}
