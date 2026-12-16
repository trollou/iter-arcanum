use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use arcanum_core::{
    Action, BasicColor, CardId, CardPlay, DieSetting, EnemyToken, Event, GameConfig, GameRunner,
    Hex, InProgress, PlayerId, PlayerView, UndoStatus, pending_decision, view,
};
use arcanum_i18n::Catalog;
use arcanum_persistance::scores::{
    Appended, Outcome, SCORES_FILE, ScoreRecord, ScoreRecordPlayer, append,
};
use arcanum_persistance::{
    GameId, LoadError, SaveEntry, SaveError, SaveGame, list, load, save, save_auto,
};
use jiff::ZonedDateTime;

use crate::departure::DepartureTracker;
use crate::dummy_turn::DummyTurnTracker;
use crate::explanation::EXPLANATIONS;
use crate::tutorial::{StepKind, TUTORIAL_SCRIPT, TutorialBubble, TutorialStep, TutorialTarget};
use crate::{Button, MenuEntry, MenuItem, shortcut_label};
use crate::{
    CardChoiceWindow, CombatChoice, CombatScreen, Command, Controls, DepartingEnemy, DiscardChoice,
    EndTurnChoice, FrameOutcome, GameScreen, HumanHandle, LoadWindow, ManaChoice, MenuBar,
    MenuState, Notice, OffersWindow, ScreenMode, ScreenPhase, SetDiceChoice, combat_screen,
    controls_screen, discard_window, dummy_discard_window, game_screen, human_player,
    load_window_screen, menu_bar, offers_window_in, run_frame, save_stem, saved_at,
    screen::artifact_enemy_toggles, screen::cancel_command, screen::cast_enemy_toggles,
    screen::display_name, screen::hero_of, screen::player_name, screen::reopen_score_button,
};
use hand_over::hand_over_screen;

mod duel_result;
mod hand_over;
mod screen;

/// Raccourcis clavier de la fin du tour (spec 016), traduits depuis les touches par l'application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    /// Fin : ouvrir le mode fin du tour.
    EndTurn,
    /// Entrée : finir le tour avec les cartes cochées, ou valider l'attaque ou la parade en cours
    /// (spec 031).
    Confirm,
    /// Échap : quitter le mode en cours, ou fermer la fenêtre de chargement.
    Cancel,
    /// Ctrl+Z : revenir en arrière (spec 024).
    Undo,
    /// Ctrl+S : sauvegarder.
    Save,
    /// Ctrl+O : ouvrir la fenêtre de chargement.
    OpenLoad,
    /// Ctrl+N : ouvrir la fenêtre de nouvelle partie (spec 065), traité par `ClientSession`.
    NewGame,
    /// O : ouvrir ou fermer la fenêtre Offres (spec 050).
    Offers,
    /// 1, 2, 3 : prendre l'action avancée de cette place pendant le choix (spec 050).
    Take(u8),
    /// I : interagir avec les habitants, quand le bouton est actif (spec 040).
    Interact,
    /// E : entrer dans le site d'aventure (ouvre la confirmation, spec 044).
    EnterSite,
    /// D : ouvrir ou fermer la fenêtre de la défausse (spec 073).
    Discard,
    /// Ctrl+Q : quitter le jeu (spec 074), traité par `ClientSession`.
    Quit,
    /// F11 : passer en plein écran ou en sortir (spec 074), traité par `ClientSession`.
    Fullscreen,
    /// Ctrl+, : ouvrir ou fermer la fenêtre des préférences (spec 080), traité par `ClientSession`.
    Preferences,
    /// ↑ et ↓ : cocher l'élément précédent ou suivant de la liste de l'écran de nouvelle partie
    /// (spec 078), traités par `ClientSession`.
    PreviousChoice,
    NextChoice,
    /// ← et → : passer à l'étape précédente ou suivante de l'écran de nouvelle partie (spec 078).
    PreviousStep,
    NextStep,
    /// Spec #192 (C18) : Espace, « Voir ma main » du bandeau de passage.
    RevealHand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Playing,
    Finished,
    Stopped,
}

/// Partie en cours vue par l'UI : la boucle, la poignée de l'humain et l'état d'avancement.
pub struct GameSession {
    runner: GameRunner,
    /// Spec #192 : une poignée par joueur humain, indice = `PlayerId`.
    humans: Vec<HumanHandle>,
    /// Spec #192 : le dernier joueur qui a demandé sa main (« Voir ma main ») ; pas sauvegardé.
    revealed: Option<PlayerId>,
    phase: Phase,
    /// Mode choix de la carte à défausser (spec 013) ou fin du tour (spec 016), propre à l'écran.
    mode: ScreenMode,
    /// Ennemis cochés et « Voir le plateau » pendant le combat (spec 031).
    combat: CombatChoice,
    /// Spec #228 (C28) : les unités de l'autre joueur cochées comme cibles des effets.
    duel_targets: Vec<arcanum_core::UnitCard>,
    /// Spec #252 (C26 à C29) : les résultats de combat entre joueurs pas encore vus ; jamais
    /// sauvegardés (L3).
    duel_results: Vec<duel_result::PendingResult>,
    /// Taille du journal déjà parcourue à la recherche d'un combat entre joueurs fini.
    duel_scanned: usize,
    /// Dossier des sauvegardes (spec 024) ; sans dossier, sauvegarder échoue proprement.
    saves_dir: Option<PathBuf>,
    /// Horloge du nom et du résumé des sauvegardes ; fixée par les tests.
    clock: fn() -> ZonedDateTime,
    notice: Option<Notice>,
    /// Fenêtre de chargement ouverte, avec les sauvegardes listées à l'ouverture.
    load_entries: Option<Vec<SaveEntry>>,
    /// Taille du journal à la dernière sauvegarde automatique : une seule par début de tour.
    autosaved_len: Option<usize>,
    /// Fenêtre de fin fermée par « Voir le plateau » (spec 063).
    score_closed: bool,
    /// Fenêtre Offres ouverte pour consultation (spec 050).
    offers_open: bool,
    /// Fenêtre de la défausse ouverte (spec 073).
    discard_open: bool,
    /// Spec 061 : la fenêtre de la défausse du fantôme, à la place de celle du joueur.
    dummy_discard_open: bool,
    /// Menu du site replié par le bouton bulle, jusqu'à la fin de l'interaction (spec 075, C30).
    site_menu_folded: bool,
    /// Taille du journal au dernier `Play` : les pas joués depuis forment le trajet (spec 075).
    walk_log_from: Option<usize>,
    /// Dernier déplacement de la figurine : son numéro et ses cases (spec 075, C35).
    walk: Option<(u64, Vec<Hex>)>,
    walk_count: u64,
    /// Spec #5 : la dernière disparition des ennemis vaincus.
    departure: DepartureTracker,
    /// Spec #21 : le dernier tour du joueur fantôme.
    dummy_turn: DummyTurnTracker,
    /// Change quand le journal est réécrit (retour en arrière, partie chargée) : le son ne
    /// rejoue pas les événements d'avant (spec 081, C7, C8).
    log_epoch: u64,
    /// Spec #74 : l'identifiant de la partie, écrit dans ses sauvegardes.
    game_id: GameId,
    /// Spec #74 : le temps passé dans la partie, fenêtre active, jusqu'à sa fin.
    played: Duration,
    /// Spec #74 : dossier du tableau des scores ; sans dossier, rien ne s'inscrit.
    scores_dir: Option<PathBuf>,
    /// Spec #74 : la fin de cette partie a été portée au tableau (ou l'a été déjà) dans cette
    /// session ; remis à faux au chargement.
    score_recorded: bool,
    /// Spec #156 : l'étape du tutoriel en cours, `None` hors tutoriel.
    tutorial: Option<usize>,
    /// Spec #156 : une action acceptée a été jouée à l'étape en cours (étape sans condition de fin).
    tutorial_played: bool,
    /// Spec #157 : les explications déjà comprises ; `None` hors explications.
    explanations: Option<Vec<&'static str>>,
    /// Spec #157 : l'explication affichée, pas encore comprise.
    explanation: Option<&'static str>,
    /// Spec #157 : taille du journal à la dernière recherche d'explication.
    explanation_checked: Option<usize>,
}

impl GameSession {
    /// Partie solo avec le joueur humain.
    pub fn new(config: GameConfig) -> Self {
        // Spec #192 : un joueur humain par héros, dans l'ordre du choix.
        let (seats, humans) = human_seats(config.heroes.len());
        Self::with_runner_players(GameRunner::new(config, seats), humans)
    }

    pub fn with_runner(runner: GameRunner, human: HumanHandle) -> Self {
        Self::with_runner_players(runner, vec![human])
    }

    /// Spec #192 : une partie dont chaque joueur a sa poignée humaine, dans l'ordre des héros.
    pub fn with_runner_players(runner: GameRunner, humans: Vec<HumanHandle>) -> Self {
        let runner_len = runner.log().len();
        let game_id = fresh_game_id(&runner);
        let mut session = Self {
            runner,
            humans,
            revealed: None,
            phase: Phase::Playing,
            mode: ScreenMode::Normal,
            combat: CombatChoice::default(),
            duel_targets: Vec::new(),
            duel_results: Vec::new(),
            duel_scanned: runner_len,
            saves_dir: None,
            clock: ZonedDateTime::now,
            notice: None,
            load_entries: None,
            autosaved_len: None,
            score_closed: false,
            offers_open: false,
            discard_open: false,
            dummy_discard_open: false,
            site_menu_folded: false,
            walk_log_from: None,
            walk: None,
            walk_count: 0,
            departure: DepartureTracker::from_log_len(runner_len),
            dummy_turn: DummyTurnTracker::from_log_len(runner_len),
            log_epoch: 0,
            game_id,
            played: Duration::ZERO,
            scores_dir: None,
            score_recorded: false,
            tutorial: None,
            tutorial_played: false,
            explanations: None,
            explanation: None,
            explanation_checked: None,
        };
        // Spec #252 (L3) : reprise avec un combat fini dans la vue.
        session.resume_duel_results();
        session
    }

    /// Spec #156 : la partie se joue en tutoriel, depuis la première étape (C8).
    pub fn with_tutorial(mut self) -> Self {
        self.tutorial = Some(0);
        self
    }

    /// Spec #157 : les explications actives, aucune encore vue, comme après « Terminer le
    /// tutoriel » (pour les tests et les parties préparées).
    pub fn with_explanations(mut self) -> Self {
        self.start_explanations(Vec::new());
        self
    }

    /// Spec #157 : active les explications, `seen` déjà comprises, et cherche la première.
    fn start_explanations(&mut self, seen: Vec<&'static str>) {
        self.explanations = Some(seen);
        self.explanation = None;
        self.refresh_explanation();
    }

    /// Spec #157 : coupe les explications (« Quitter le tutoriel »).
    fn stop_explanations(&mut self) {
        self.explanations = None;
        self.explanation = None;
    }

    /// Spec #157 : sans explication affichée, la première de la liste, pas encore comprise, dont
    /// la situation est vraie. Rien sur l'écran de fin (L3).
    fn refresh_explanation(&mut self) {
        // Partie chargée pas encore avancée : la recherche attend la décision (run_frame).
        if self.pending().is_none() {
            self.explanation_checked = None;
            return;
        }
        self.explanation_checked = Some(self.runner.log().len());
        if self.explanation.is_some() || self.phase != Phase::Playing {
            return;
        }
        let Some(seen) = &self.explanations else {
            return;
        };
        let view = self.view();
        if view.game_end.is_some() {
            return;
        }
        let legal = self.engine_legal_actions();
        self.explanation = EXPLANATIONS
            .iter()
            .find(|explanation| {
                !seen.contains(&explanation.id) && (explanation.applies)(&view, &legal)
            })
            .map(|explanation| explanation.id);
    }

    /// Spec #157 : « Compris » marque l'explication vue et cherche la suivante.
    fn understand_explanation(&mut self) {
        if let (Some(id), Some(seen)) = (self.explanation.take(), self.explanations.as_mut()) {
            seen.push(id);
        }
        self.refresh_explanation();
    }

    /// Spec #156 et #157 : une bulle du tutoriel ou une explication guide le joueur : ni retour
    /// en arrière, ni interaction reprise.
    fn guided(&self) -> bool {
        self.tutorial.is_some() || self.explanation.is_some()
    }

    /// Spec #157 : les explications déjà comprises, `None` hors explications.
    pub fn explanations(&self) -> Option<&[&'static str]> {
        self.explanations.as_deref()
    }

    /// Spec #157 : l'explication affichée, pas encore comprise.
    pub fn explanation(&self) -> Option<&'static str> {
        self.explanation
    }

    pub fn with_saves_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.saves_dir = dir;
        self
    }

    pub fn with_clock(mut self, clock: fn() -> ZonedDateTime) -> Self {
        self.clock = clock;
        self
    }

    /// Dossier du tableau des scores (spec #74) ; sans dossier, rien ne s'inscrit.
    pub fn with_scores_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.scores_dir = dir;
        self
    }

    /// Partie reprise d'une sauvegarde (spec 024), pour « Continuer » et « Charger… » de l'écran
    /// de nouvelle partie (spec 065).
    pub fn from_save(path: &Path) -> Result<Self, LoadError> {
        let resumed = resume(path)?;
        let mut session = Self::with_runner_players(resumed.runner, resumed.humans);
        session.autosaved_len = Some(session.runner.log().len());
        session.game_id = resumed.game_id;
        session.played = Duration::from_secs(resumed.played_seconds);
        session.tutorial = resumed.tutorial;
        if let Some(seen) = resumed.explained {
            session.start_explanations(seen);
        }
        Ok(session)
    }

    /// Spec #156 : l'étape du tutoriel en cours, `None` hors tutoriel.
    pub fn tutorial_step(&self) -> Option<usize> {
        self.tutorial
    }

    /// Spec #156 : avance tant que l'étape d'action en cours a fini (C12) ; une étape sans
    /// condition de fin finit après une action acceptée.
    fn advance_tutorial(&mut self) {
        while let Some(step) = self.tutorial() {
            let StepKind::Action { done, .. } = step.kind else {
                return;
            };
            let finished = match done {
                Some(done) => done(&self.view()),
                None => self.tutorial_played && self.pending().is_some(),
            };
            if !finished {
                return;
            }
            self.tutorial_played = false;
            self.tutorial = self.tutorial.map(|step| step + 1);
        }
    }

    /// Spec #156 : « Suivant » passe à l'étape suivante, « Terminer le tutoriel » en sort (C8,
    /// C18) ; sans effet pendant une étape d'action.
    fn tutorial_next(&mut self) {
        match self.tutorial().map(|step| step.kind) {
            Some(StepKind::Next) => {
                self.tutorial = self.tutorial.map(|step| step + 1);
                self.advance_tutorial();
            }
            // Spec #157, C1 : les explications prennent le relais.
            Some(StepKind::Finish) => {
                self.tutorial = None;
                self.start_explanations(Vec::new());
            }
            _ if self.explanation.is_some() => self.understand_explanation(),
            _ => {}
        }
    }

    /// Spec #156, C16 : pas de retour en arrière pendant le tutoriel ; les contrôles le grisent
    /// comme au début d'un tour.
    fn undo_status(&self) -> UndoStatus {
        if self.guided() {
            UndoStatus::NothingSinceTurnStart
        } else {
            self.runner.undo_status()
        }
    }

    /// Spec #156 : la bulle de l'étape en cours, `None` hors tutoriel.
    pub fn tutorial_bubble(&self, catalog: &Catalog) -> Option<TutorialBubble> {
        if let Some(id) = self.explanation {
            return Some(self.explanation_bubble(id, catalog));
        }
        let index = self.tutorial?;
        let step = TUTORIAL_SCRIPT.get(index)?;
        let next = match step.kind {
            StepKind::Next => Some("tutorial.next"),
            StepKind::Finish => Some("tutorial.finish"),
            StepKind::Action { .. } => None,
        };
        Some(TutorialBubble {
            progress: catalog.format(
                "tutorial.progress",
                &[
                    ("step", &(index + 1).to_string()),
                    ("count", &TUTORIAL_SCRIPT.len().to_string()),
                ],
            ),
            text: catalog.text(&format!("tutorial.step.{}", step.id)),
            next: next.map(|key| Button {
                label: catalog.text(key),
                command: Command::TutorialNext,
                shortcut: shortcut_label(Shortcut::Confirm, catalog),
            }),
            quit: quit_button(catalog),
            targets: self.tutorial_targets(step),
        })
    }

    /// Spec #157 : la bulle de l'explication `id`, avec « Compris ».
    fn explanation_bubble(&self, id: &str, catalog: &Catalog) -> TutorialBubble {
        TutorialBubble {
            progress: catalog.text("tutorial.explanation_title"),
            text: catalog.text(&format!("tutorial.explain.{id}")),
            next: Some(Button {
                label: catalog.text("tutorial.got_it"),
                command: Command::TutorialNext,
                shortcut: shortcut_label(Shortcut::Confirm, catalog),
            }),
            quit: quit_button(catalog),
            targets: crate::explanation::targets(id, &self.view()),
        }
    }

    /// Spec #156 : la cible suit la fenêtre de choix ouverte (le dé du mana, « Finir le tour »).
    fn tutorial_targets(&self, step: &TutorialStep) -> Vec<TutorialTarget> {
        match (&self.mode, step.kind) {
            (_, StepKind::Next | StepKind::Finish) | (ScreenMode::Normal, _) => {
                crate::tutorial::targets(step.id, &self.view())
            }
            (ScreenMode::EndingTurn(_), _) => vec![TutorialTarget::Button(Command::ConfirmEndTurn)],
            // 2.16 : la compétence encadrée, « Prendre » dans l'offre la confirme.
            (ScreenMode::ChoosingLevelSkill(_), _) => vec![TutorialTarget::LevelOffer],
            _ => vec![TutorialTarget::Button(Command::Play(0))],
        }
    }

    /// Spec #156 : l'étape du tutoriel en cours, du script.
    pub fn tutorial(&self) -> Option<&'static TutorialStep> {
        self.tutorial.and_then(|step| TUTORIAL_SCRIPT.get(step))
    }

    /// L'identifiant de la partie (spec #74).
    pub fn game_id(&self) -> &GameId {
        &self.game_id
    }

    /// Le temps de jeu en secondes (spec #74).
    pub fn played_seconds(&self) -> u64 {
        self.played.as_secs()
    }

    /// Le temps écoulé depuis l'image précédente, compté si la fenêtre était active ; plus rien
    /// après la fin de la partie (spec #74, C10 et C11).
    pub fn advance_play_time(&mut self, elapsed: Duration, focused: bool) {
        if focused && !self.is_finished() {
            self.played += elapsed;
        }
    }

    /// Numéro de version du journal : change à chaque retour en arrière ou chargement (spec 081).
    pub fn log_epoch(&self) -> u64 {
        self.log_epoch
    }

    /// La boucle de la partie, en lecture : sauvegardes et tests.
    pub fn runner(&self) -> &GameRunner {
        &self.runner
    }

    /// Configuration de départ, lue dans `GameStarted` : jamais affichée (spec 002, la graine).
    pub fn config(&self) -> Option<GameConfig> {
        started_config(&self.runner)
    }

    /// Spec #74 : la partie a tenté son inscription au tableau des scores.
    pub fn score_recorded(&self) -> bool {
        self.score_recorded
    }

    /// Partie terminée (spec 063), ou fin des manches.
    pub fn is_finished(&self) -> bool {
        self.phase == Phase::Finished || self.runner.state().game_end().is_some()
    }

    /// La fenêtre de nouvelle partie peut s'ouvrir : hors mode choix, comme Ctrl+S (spec 065, L4).
    pub fn can_open_new_game(&self) -> bool {
        !self.in_mode()
    }

    /// Le tour a avancé depuis la sauvegarde automatique : son journal est plus long qu'à son
    /// écriture (spec 074, Q1). Quitter ferait perdre ce qui a été joué depuis.
    pub fn advanced_since_autosave(&self) -> bool {
        self.autosaved_len
            .is_some_and(|len| self.runner.log().len() > len)
    }

    /// Message du panneau, posé par l'écran de nouvelle partie (`new_game.previous_saved`).
    pub fn set_notice(&mut self, notice: Notice) {
        self.notice = Some(notice);
    }

    /// Écrit une sauvegarde ordinaire, comme Ctrl+S, sans message : son nom, ou l'erreur.
    pub fn save_copy(&self) -> Result<String, SaveError> {
        let dir = self
            .saves_dir
            .clone()
            .ok_or_else(|| SaveError::Io("aucun dossier des sauvegardes".to_string()))?;
        let stem = save_stem(&(self.clock)());
        self.write(&dir, |dir, game| save(dir, &stem, game))
            .map(|path| file_stem(&path))
    }

    /// Avance pendant une image ; `true` s'il faut redemander une image.
    pub fn run_frame(&mut self) -> bool {
        if self.phase != Phase::Playing {
            self.record_score();
            return false;
        }
        // Spec #192 (C22) : le trajet et la disparition des ennemis suivent le joueur de l'écran.
        let player = self.screen_player();
        let state = self.runner.state();
        self.departure
            .note_board(self.runner.log().len(), || view(state, player));
        let again = match run_frame(&mut self.runner).outcome {
            FrameOutcome::Waiting => false,
            FrameOutcome::StepLimitReached => true,
            FrameOutcome::Finished => {
                self.phase = Phase::Finished;
                false
            }
            FrameOutcome::Error(_) => {
                self.phase = Phase::Stopped;
                false
            }
        };
        self.record_walk(player);
        self.note_duel_results(player);
        self.departure.scan(self.runner.log().entries(), player);
        self.dummy_turn.scan(self.runner.log().entries());
        // Avant la sauvegarde automatique : celle du début du tour porte la nouvelle étape.
        self.advance_tutorial();
        if self.explanation_checked != Some(self.runner.log().len()) {
            self.refresh_explanation();
        }
        self.autosave();
        self.record_score();
        again
    }

    /// Spec #74 : la partie finie avec un décompte s'inscrit au tableau des scores, une fois. Une
    /// partie déjà inscrite (même identifiant) n'ajoute rien.
    fn record_score(&mut self) {
        if self.score_recorded {
            return;
        }
        let Some(dir) = self.scores_dir.clone() else {
            return;
        };
        let ended_at = saved_at(&(self.clock)());
        let Some(record) =
            score_record(&self.view(), &self.game_id, ended_at, self.played_seconds())
        else {
            return;
        };
        self.score_recorded = true;
        let path = dir.join(SCORES_FILE);
        match append(&path, &record) {
            Ok(Appended::Added) => {
                log::info!(
                    "partie {} inscrite au tableau des scores",
                    record.game_id.as_str()
                );
            }
            Ok(Appended::AlreadyRecorded) => log::info!(
                "partie {} déjà inscrite au tableau des scores",
                record.game_id.as_str()
            ),
            Err(error) => {
                log::error!(
                    "inscription au tableau des scores impossible ({}) : {error}",
                    path.display()
                );
                self.notice = Some(Notice::ScoreNotRecorded);
            }
        }
    }

    /// Relève les pas de la figurine joués depuis le dernier `Play` (spec 075, C35).
    fn record_walk(&mut self, walker: PlayerId) {
        let Some(from) = self.walk_log_from else {
            return;
        };
        let entries = self.runner.log().entries();
        if entries.len() <= from {
            return;
        }
        self.walk_log_from = None;
        let mut path: Vec<Hex> = Vec::new();
        for entry in &entries[from..] {
            if let Event::HeroMoved {
                player, from, to, ..
            } = entry.event
                && player == walker
            {
                if path.is_empty() {
                    path.push(from);
                }
                path.push(to);
            }
        }
        if !path.is_empty() {
            self.walk_count += 1;
            self.walk = Some((self.walk_count, path));
        }
    }

    /// Sauvegarde automatique au début de chaque tour (spec 024, Q5) : le dernier point de
    /// non-retour a fermé le tour et rien n'a été joué depuis.
    fn autosave(&mut self) {
        if self.runner.undo_status() != UndoStatus::NothingSinceTurnStart {
            return;
        }
        let len = self.runner.log().len();
        if self.autosaved_len == Some(len) {
            return;
        }
        self.autosaved_len = Some(len);
        let Some(dir) = self.saves_dir.clone() else {
            return;
        };
        match self.write(&dir, save_auto) {
            Ok(_) => {
                if self.notice == Some(Notice::AutosaveFailed) {
                    self.notice = None;
                }
            }
            Err(error) => {
                log::error!("sauvegarde automatique impossible : {error}");
                self.notice = Some(Notice::AutosaveFailed);
            }
        }
    }

    /// Crée le dossier s'il manque, puis écrit la partie avec `writer`.
    fn write(
        &self,
        dir: &Path,
        writer: impl Fn(&Path, &SaveGame) -> Result<PathBuf, SaveError>,
    ) -> Result<PathBuf, SaveError> {
        fs::create_dir_all(dir).map_err(|error| SaveError::Io(error.to_string()))?;
        let game = SaveGame::from_runner(&self.runner, &saved_at(&(self.clock)()))?
            .with_game(self.game_id.clone(), self.played_seconds())
            .with_tutorial(self.tutorial)
            .with_explained(
                self.explanations
                    .as_ref()
                    .map(|seen| seen.iter().map(|id| id.to_string()).collect()),
            );
        writer(dir, &game)
    }

    fn save_game(&mut self) {
        self.notice = Some(match self.save_copy() {
            Ok(name) => Notice::Saved(name),
            Err(error) => {
                log::error!("sauvegarde impossible : {error}");
                Notice::SaveFailed
            }
        });
    }

    fn load_game(&mut self, index: usize) {
        let Some(entry) = self
            .load_entries
            .take()
            .and_then(|entries| entries.into_iter().nth(index))
        else {
            return;
        };
        match resume(&entry.path) {
            Ok(resumed) => {
                log::info!("partie chargée : {}", entry.path.display());
                self.autosaved_len = Some(resumed.runner.log().len());
                self.runner = resumed.runner;
                self.log_epoch += 1;
                self.humans = resumed.humans;
                self.revealed = None;
                self.game_id = resumed.game_id;
                self.played = Duration::from_secs(resumed.played_seconds);
                // Spec #156, L2 : le tutoriel suit sa partie.
                self.tutorial = resumed.tutorial;
                self.tutorial_played = false;
                self.stop_explanations();
                self.score_recorded = false;
                self.phase = Phase::Playing;
                self.mode = ScreenMode::Normal;
                self.notice = None;
                self.score_closed = false;
                self.offers_open = false;
                self.walk = None;
                self.walk_log_from = None;
                self.departure = DepartureTracker::from_log_len(self.runner.log().len());
                self.dummy_turn = DummyTurnTracker::from_log_len(self.runner.log().len());
                self.resume_duel_results();
                if let Some(seen) = resumed.explained {
                    self.start_explanations(seen);
                }
            }
            Err(error) => {
                log::error!(
                    "chargement impossible de {} : {error}",
                    entry.path.display()
                );
                self.notice = Some(Notice::LoadFailed);
            }
        }
    }

    /// Un mode de choix ou la fenêtre de chargement est ouvert : ni retour en arrière, ni
    /// sauvegarde, ni chargement (spec 024, L7).
    fn in_mode(&self) -> bool {
        self.mode != ScreenMode::Normal || self.load_entries.is_some()
    }

    /// Boutons Revenir en arrière, Sauvegarder, Charger… (spec 024).
    pub fn controls(&self, catalog: &Catalog) -> Controls {
        controls_screen(
            self.undo_status(),
            self.in_mode(),
            self.notice.as_ref(),
            catalog,
        )
    }

    /// La barre de menu (spec 074), sans fenêtre de nouvelle partie ni plein écran : la session
    /// du client y ajoute les siens.
    pub fn menu_bar(&self, catalog: &Catalog) -> MenuBar {
        self.menu_bar_with(MenuState::default(), catalog)
    }

    pub(crate) fn menu_bar_with(&self, state: MenuState, catalog: &Catalog) -> MenuBar {
        let mut bar = menu_bar(&self.view(), &self.controls(catalog), state, catalog);
        // Spec #156, C19 : « Quitter le tutoriel », après les commandes de la partie ; spec #157,
        // C4 : tant que les explications sont actives.
        if self.tutorial.is_some() || self.explanations.is_some() {
            let at = bar
                .items
                .iter()
                .position(|item| {
                    matches!(item, MenuItem::Entry(entry) if entry.command == Command::OpenNewGame)
                })
                .map_or(bar.items.len(), |index| index + 1);
            bar.items.insert(
                at,
                MenuItem::Entry(MenuEntry {
                    label: catalog.text("tutorial.quit"),
                    hint: None,
                    shortcut: None,
                    enabled: !state.new_game_open,
                    checked: None,
                    command: Command::QuitTutorial,
                }),
            );
        }
        bar
    }

    /// Fenêtre de chargement, si elle est ouverte.
    pub fn load_window(&self, catalog: &Catalog) -> Option<LoadWindow> {
        self.load_entries
            .as_ref()
            .map(|entries| load_window_screen(entries, catalog))
    }

    /// La fenêtre de la défausse, quand elle est ouverte et que la défausse a des cartes
    /// (spec 073, C35, C36).
    pub fn discard_window(&self, catalog: &Catalog) -> Option<CardChoiceWindow> {
        if self.dummy_discard_open {
            return dummy_discard_window(&self.view(), catalog);
        }
        if !self.discard_open {
            return None;
        }
        discard_window(&self.view(), catalog)
    }

    /// La fenêtre Offres, ouverte pour consultation (spec 050, spec #20).
    pub fn offers_window(&self, catalog: &Catalog) -> Option<OffersWindow> {
        let view = self.view();
        let legal = self.legal_actions();
        // Spec #20, C18 : seulement à la demande ; chaque choix de carte a sa fenêtre.
        self.offers_open
            .then(|| offers_window_in(&view, &legal, &self.mode, catalog))
    }

    /// Choix d'une action avancée en attente (spec 050), après ceux de l'artefact (spec 041) et du
    /// sort (spec 043).
    fn is_choosing_advanced_action(&self) -> bool {
        let view = self.view();
        view.advanced_action_choices > 0
            && view.drawn_artifacts.is_empty()
            && view.spell_choices == 0
            // Spec 051, C6 : la compétence du niveau d'abord.
            && view.skill_choice.is_empty()
    }

    /// Spec #20, C5 : la compétence encadrée, puis l'action avancée, légale une fois la
    /// compétence jouée ; rien si la compétence encadrée ne laisse pas prendre cette carte.
    fn take_level_reward(&mut self, card: CardId) {
        let ScreenMode::ChoosingLevelSkill(skill) = self.mode else {
            return;
        };
        let allowed = self
            .view()
            .skill_choice_cards
            .iter()
            .any(|(takeable, cards)| *takeable == skill && cards.contains(&card));
        let Some(index) = self
            .legal_actions()
            .iter()
            .position(|action| *action == Action::ChooseSkill { skill })
            .filter(|_| allowed)
        else {
            return;
        };
        self.command(Command::Play(index));
        self.run_frame();
        if let Some(index) = self
            .legal_actions()
            .iter()
            .position(|action| *action == Action::GainAdvancedAction { card })
        {
            self.command(Command::Play(index));
        }
    }

    /// Spec #20, C10 : pendant le choix d'une compétence de niveau pair, 1 à 3 prennent la carte de
    /// cette place si la compétence encadrée la laisse prendre ; les autres touches de jeu n'agissent
    /// pas.
    fn level_shortcut(&mut self, shortcut: Shortcut) {
        let Shortcut::Take(place) = shortcut else {
            return;
        };
        let card = self
            .view()
            .offers
            .get(&arcanum_core::Offer::AdvancedActions)
            .and_then(|offer| offer.get(usize::from(place).wrapping_sub(1)))
            .and_then(|card| card.deed());
        if let Some(card) = card {
            self.take_level_reward(card);
        }
    }

    /// Choix de l'unité de la récompense en attente (spec 045), après tous les autres choix de la
    /// fin du tour.
    fn is_choosing_unit_reward(&self) -> bool {
        let view = self.view();
        view.unit_choices > 0
            && view.drawn_artifacts.is_empty()
            && view.spell_choices == 0
            && view.advanced_action_choices == 0
    }

    /// Choix du sort de la récompense en attente, après celui de l'artefact (spec 043).
    fn is_choosing_spell(&self) -> bool {
        let view = self.view();
        view.spell_choices > 0 && view.drawn_artifacts.is_empty()
    }

    /// Choix de l'artefact de la récompense en attente (spec 041).
    fn is_choosing_artifact(&self) -> bool {
        !self.view().drawn_artifacts.is_empty()
    }

    /// Spec #277 (C19) : sans attaque en cours, déclare l'attaque contre `token` ; tant qu'aucune
    /// carte ni unité n'y est jouée, revient en arrière et déclare l'attaque avec ou sans lui.
    fn toggle_target(&mut self, token: EnemyToken) {
        let Some(combat) = self.view().combat.filter(|combat| !combat.ended) else {
            return;
        };
        let current = match &combat.in_progress {
            None => Vec::new(),
            Some(InProgress::Attack { targets, .. }) => targets.clone(),
            Some(_) => return,
        };
        // Dans l'ordre du combat, comme les déclarations du moteur.
        let wanted: Vec<EnemyToken> = combat
            .enemies
            .iter()
            .map(|enemy| enemy.token)
            .filter(|&each| (each == token) != current.contains(&each))
            .collect();
        if !current.is_empty() {
            self.command(Command::Undo);
            // La décision d'avant la déclaration est redemandée au joueur.
            self.run_frame();
            if self
                .view()
                .combat
                .is_some_and(|combat| combat.in_progress.is_some())
            {
                return;
            }
        }
        let declare = |targets: &[EnemyToken], legal: &[Action]| {
            legal.iter().position(
                |action| matches!(action, Action::DeclareAttack { targets: these } if these == targets),
            )
        };
        let legal = self.legal_actions();
        // Une déclaration refusée remet celle d'avant.
        let index = declare(&wanted, &legal).or_else(|| declare(&current, &legal));
        if let Some(index) = index.filter(|_| !wanted.is_empty()) {
            self.command(Command::Play(index));
        }
    }

    /// « Annuler » de l'attaque ou de la parade en cours, si elle ne suffit pas (spec 070).
    fn cancel_in_progress(&self) -> Option<Command> {
        let combat = self.view().combat.filter(|combat| !combat.ended)?;
        cancel_command(&combat, self.undo_status())
    }

    /// L'écran de combat, pendant un combat (spec 031). Pendant le choix d'Ailes de la nuit, les
    /// cases « cible » sont celles du sort (issue privée 258).
    pub fn combat_screen(&self, catalog: &Catalog) -> Option<CombatScreen> {
        let legal = self.shown_actions();
        let mut screen = combat_screen(
            &self.view(),
            &legal,
            &self.combat,
            self.undo_status(),
            catalog,
        )?;
        let mut toggles = cast_enemy_toggles(&legal, &self.mode, catalog);
        // Spec 055 : les ennemis de la Bannière de peur renforcée.
        toggles.extend(artifact_enemy_toggles(&legal, &self.mode, catalog));
        if !toggles.is_empty() {
            for enemy in &mut screen.enemies {
                enemy.target = toggles
                    .iter()
                    .find(|(token, _)| *token == enemy.token)
                    .map(|(_, toggle)| toggle.clone());
            }
        }
        Some(screen)
    }

    /// Actions légales offertes au joueur humain ; vide sans décision en attente. Pendant le
    /// tutoriel, seules celles qu'accepte l'étape en cours (spec #156, C9, C10).
    pub fn legal_actions(&self) -> Vec<Action> {
        // Spec #157, C6 : rien sous une explication.
        if self.explanation.is_some() {
            return Vec::new();
        }
        let legal = self.engine_legal_actions();
        match self.tutorial().map(|step| step.kind) {
            None => legal,
            Some(StepKind::Action { accepts, .. }) => {
                let view = self.view();
                legal
                    .into_iter()
                    .filter(|action| accepts(&view, action))
                    .collect()
            }
            Some(StepKind::Next | StepKind::Finish) => Vec::new(),
        }
    }

    /// Les actions dont l'écran se construit : sous une explication, celles du moteur, pour que la
    /// cible soit dessinée comme après « Compris » ; ses boutons n'agissent pas (spec #157, C6).
    /// Spec #228 (C28) : une action contre les unités cochées s'y montre comme l'action qu'elle
    /// enveloppe, à la même place.
    fn shown_actions(&self) -> Vec<Action> {
        let legal = if self.explanation.is_some() {
            self.engine_legal_actions()
        } else {
            self.legal_actions()
        };
        crate::duel_shown_actions(&legal, &self.duel_targets)
    }

    /// Spec #157, C6 : sous une explication, seules la bulle et les commandes qui ne jouent pas
    /// agissent (sauvegarde, chargement, consultation).
    fn blocked_by_explanation(&self, command: Command) -> bool {
        self.explanation.is_some()
            && !matches!(
                command,
                Command::TutorialNext
                    | Command::QuitTutorial
                    | Command::Save
                    | Command::OpenLoad
                    | Command::Load(_)
                    | Command::CloseLoad
                    | Command::OpenOffers
                    | Command::CloseOffers
                    | Command::OpenDiscard
                    | Command::CloseDiscard
                    | Command::ToggleCombatBoard
                    | Command::CloseScore
            )
    }

    /// Actions légales du moteur, sans le filtre du tutoriel.
    fn engine_legal_actions(&self) -> Vec<Action> {
        if self.hand_over().is_some() {
            return Vec::new();
        }
        match (self.phase, self.pending()) {
            (Phase::Playing, Some(request)) => request.legal_actions,
            _ => Vec::new(),
        }
    }

    /// Spec #192 : la poignée du joueur de l'écran.
    fn human(&self) -> Option<&HumanHandle> {
        self.humans.get(usize::from(self.screen_player().0))
    }

    /// La demande en cours adressée au joueur de l'écran.
    fn pending(&self) -> Option<crate::HumanRequest> {
        self.human().and_then(HumanHandle::pending)
    }

    /// La vue du joueur humain, jamais l'état complet.
    pub fn view(&self) -> PlayerView {
        view(self.runner.state(), self.screen_player())
    }

    /// Exécute le bouton cliqué.
    pub fn command(&mut self, command: Command) {
        // Fenêtre de chargement ouverte : seuls ses propres boutons agissent (L7).
        if self.load_entries.is_some() && !matches!(command, Command::Load(_) | Command::CloseLoad)
        {
            return;
        }
        if self.blocked_by_hand_over(command)
            || self.blocked_by_duel_result(command)
            || self.blocked_by_explanation(command)
        {
            return;
        }
        // Spec #277 (C29) : le bilan des coups reçus montre ce qui suit cette commande.
        self.combat.taken_from = Some(self.view().combat.map_or(0, |combat| combat.history.len()));
        // Spec 075, C30 : le menu du site se rouvre à l'interaction suivante.
        if self.view().interaction.is_none() {
            self.site_menu_folded = false;
        }
        match command {
            Command::Play(index) => {
                // Issue privée 247 : un sort lancé depuis l'offre referme la fenêtre Offres, même sans
                // passer par le bandeau du choix (un seul paiement).
                if matches!(
                    self.legal_actions().get(index),
                    Some(Action::PlayCard {
                        play: CardPlay::Cast {
                            from_offer: true,
                            ..
                        },
                        ..
                    })
                ) {
                    self.offers_open = false;
                }
                self.mode = ScreenMode::Normal;
                self.duel_targets.clear();
                if matches!(self.notice, Some(Notice::Saved(_))) {
                    self.notice = None;
                }
                // Spec #156 : l'index vise la liste filtrée ; le joueur humain attend celui du
                // moteur.
                let Some(index) = self.legal_actions().get(index).and_then(|action| {
                    self.engine_legal_actions()
                        .iter()
                        .position(|legal| legal == action)
                }) else {
                    return;
                };
                self.tutorial_played = self.tutorial.is_some();
                self.walk_log_from = Some(self.runner.log().len());
                if let Some(human) = self.human() {
                    human.submit(index);
                }
            }
            Command::Undo => {
                if !self.in_mode() && !self.guided() && self.runner.undo().is_ok() {
                    self.log_epoch += 1;
                    self.duel_targets.clear();
                    self.phase = Phase::Playing;
                    self.notice = None;
                    // L6 : la figurine est aussitôt sur sa case.
                    self.walk = None;
                    self.walk_log_from = None;
                    self.departure.undone(self.runner.log().len());
                    self.dummy_turn.undone(self.runner.log().len());
                }
            }
            Command::Save => {
                if !self.in_mode() {
                    self.save_game();
                }
            }
            Command::OpenLoad => {
                if !self.in_mode() {
                    self.load_entries =
                        Some(self.saves_dir.as_deref().map(list).unwrap_or_default());
                }
            }
            Command::Load(index) => self.load_game(index),
            Command::CloseLoad => self.load_entries = None,
            // Spec #277 (C19) : cliquer la carte d'un ennemi choisit les cibles de l'attaque.
            Command::ToggleTarget(token) => self.toggle_target(token),
            // Issue privée 258 : les cibles d'un sort se cochent une à une.
            Command::ToggleCastEnemy(enemy) => {
                if let ScreenMode::Casting(choice) = &mut self.mode {
                    choice.picks.enemies = toggled(choice.picks.enemies, enemy);
                }
            }
            // Spec #228 (C28) : les unités de l'autre joueur visées par les effets se cochent.
            Command::ToggleDuelTarget(unit) => toggle(&mut self.duel_targets, unit),
            Command::ToggleCastUnit(unit) => {
                if let ScreenMode::Casting(choice) = &mut self.mode {
                    choice.picks.units = toggled(choice.picks.units, unit);
                }
            }
            // Issue privée 307 : replier le menu d'une interaction où rien n'a été fait la reprend.
            Command::ToggleSiteMenu => {
                // Spec #156, C16 : pendant le tutoriel, replier ne reprend pas l'interaction.
                if !self.site_menu_folded
                    && !self.guided()
                    && self.runner.cancel_untouched_interaction()
                {
                    self.phase = Phase::Playing;
                    self.notice = None;
                } else {
                    self.site_menu_folded = !self.site_menu_folded;
                }
            }
            Command::CloseDuelResult => self.close_duel_result(),
            Command::ToggleCombatBoard => {
                self.combat.viewing_board = !self.combat.viewing_board;
            }
            // Spec 070 : revenir en arrière tant que la parade, ou l'attaque, est en cours.
            Command::CancelBlock | Command::CancelAttack if !self.guided() => {
                let block = command == Command::CancelBlock;
                while self
                    .view()
                    .combat
                    .and_then(|combat| combat.in_progress)
                    .is_some_and(|in_progress| {
                        matches!(in_progress, InProgress::Block { .. }) == block
                    })
                    && self.runner.undo().is_ok()
                {
                    self.phase = Phase::Playing;
                    self.notice = None;
                }
            }
            Command::CancelBlock | Command::CancelAttack => {}
            Command::TutorialNext => self.tutorial_next(),
            Command::QuitTutorial => {
                self.tutorial = None;
                self.stop_explanations();
            }
            Command::CloseScore => self.score_closed = true,
            Command::RevealHand => {
                if let Some(player) = self.hand_over() {
                    self.revealed = Some(player);
                }
            }
            // Fenêtre de nouvelle partie : traitée par `ClientSession` (spec 065).
            Command::OpenNewGame
            | Command::ChooseHero(_)
            | Command::SetPlayerCount(_)
            | Command::SelectPlayer(_)
            | Command::ChooseScenario(_)
            | Command::ChooseStep(_)
            | Command::ToggleDummy
            | Command::ToggleCooperativeAssault
            | Command::ToggleTutorial
            | Command::ChooseDummyHero(_)
            | Command::StartNewGame
            | Command::CancelNewGame
            | Command::ContinueGame => {}
            // Commandes de la fenêtre : traitées par `ClientSession` (spec 074).
            Command::Recenter
            | Command::ToggleFullscreen
            | Command::Quit
            | Command::ConfirmQuit
            | Command::CancelQuit
            | Command::OpenPreferences
            | Command::ClosePreferences
            | Command::OpenAbout
            | Command::CloseAbout
            | Command::OpenScores
            | Command::CloseScores
            | Command::SortScores(_)
            | Command::FilterScores(..)
            | Command::SetLanguage(_)
            | Command::SetFullscreenAtLaunch(_)
            | Command::SetAnimations(_)
            | Command::SetVolume(..)
            | Command::SaveVolumes => {}
            // Spec 060 : la tactique encadrée, les cartes et les dés cochés.
            Command::SelectTactic(tactic) => self.mode = ScreenMode::ChoosingTactic(tactic),
            // Spec #20 : la compétence encadrée n'est jouée qu'avec la carte (Q1).
            Command::SelectSkill(skill) => self.mode = ScreenMode::ChoosingLevelSkill(skill),
            Command::TakeLevelReward(card) => self.take_level_reward(card),
            Command::ToggleTacticCard(card) => {
                let mut picks = match &self.mode {
                    ScreenMode::PickingTacticCards(picks) => picks.clone(),
                    _ => Vec::new(),
                };
                toggle(&mut picks, card);
                self.mode = ScreenMode::PickingTacticCards(picks);
            }
            Command::OpenMidnightMeditation => {
                self.mode = ScreenMode::PickingTacticCards(Vec::new());
            }
            Command::OpenManaSearch => self.mode = ScreenMode::PickingTacticDice(Vec::new()),
            Command::ToggleTacticDie(die) => {
                let mut picks = match &self.mode {
                    ScreenMode::PickingTacticDice(picks) => picks.clone(),
                    _ => Vec::new(),
                };
                toggle(&mut picks, die);
                self.mode = ScreenMode::PickingTacticDice(picks);
            }
            Command::ReopenScore => self.score_closed = false,
            // Spec #20, C19 : pas pendant un choix de carte.
            Command::OpenOffers => {
                self.offers_open = !crate::screen::choosing_card(&self.view());
            }
            Command::CloseOffers => self.offers_open = false,
            // Spec 073 : la fenêtre de la défausse (étape 10).
            Command::OpenDiscard => {
                self.dummy_discard_open = false;
                self.discard_open = !self.view().discard.is_empty();
            }
            Command::CloseDiscard => {
                self.discard_open = false;
                self.dummy_discard_open = false;
            }
            Command::OpenDummyDiscard => {
                self.discard_open = false;
                self.dummy_discard_open = self
                    .view()
                    .dummy
                    .is_some_and(|dummy| !dummy.discard.is_empty());
            }
            // Spec 051, C22 : l'unité visée par Inspiration.
            Command::ChooseSkillUnit { skill, option } => {
                self.mode = ScreenMode::ChoosingSkillUnit { skill, option };
            }
            // Spec 058 : la cible d'une compétence.
            Command::ChooseSkillTarget(choice) => {
                self.mode = ScreenMode::ChoosingSkillTarget(choice);
            }
            Command::ChooseUnitAbility {
                unit,
                ability,
                option,
            } => {
                self.mode = ScreenMode::ChoosingUnitAbility {
                    unit,
                    ability,
                    option,
                };
            }
            Command::ChooseDisband(unit) => self.mode = ScreenMode::Disbanding(unit),
            Command::ChooseSpellMana(card) => {
                let buyable = self
                    .legal_actions()
                    .iter()
                    .any(|action| matches!(action, Action::BuySpell { card: c, .. } if *c == card));
                if buyable {
                    self.mode = ScreenMode::ChoosingSpellMana(card);
                }
            }
            Command::OpenAdventure => {
                if self.legal_actions().contains(&Action::EnterAdventureSite) {
                    self.mode = ScreenMode::ConfirmingAdventure;
                }
            }
            Command::OpenAltar => {
                let payable = self
                    .legal_actions()
                    .iter()
                    .any(|action| matches!(action, Action::PayAltarTribute { .. }));
                if payable {
                    self.mode = ScreenMode::PayingTribute;
                }
            }
            Command::ChooseGlade(glade) => {
                if let ScreenMode::EndingTurn(ending) = &mut self.mode {
                    ending.glade = Some(glade);
                }
            }
            Command::OpenBurn => {
                if self.legal_actions().contains(&Action::BurnMonastery) {
                    self.mode = ScreenMode::ConfirmingBurn;
                }
            }
            Command::ChooseDiscard { card, option } => {
                self.mode = ScreenMode::ChoosingDiscard(DiscardChoice { card, option });
            }
            Command::ChooseStrongDiscard { card, option } => {
                self.mode = ScreenMode::ChoosingStrongDiscard(DiscardChoice { card, option });
            }
            Command::ChooseMana {
                card,
                option,
                discard,
            } => {
                self.mode = ScreenMode::ChoosingMana(ManaChoice {
                    card,
                    option,
                    discard,
                });
            }
            Command::ChooseBasicMana { card, option } => {
                self.mode = ScreenMode::ChoosingBasicMana(ManaChoice {
                    card,
                    option,
                    discard: None,
                });
            }
            Command::ChooseReclaim(card) => {
                if let ScreenMode::EndingTurn(ending) = &mut self.mode {
                    ending.reclaim = card;
                }
            }
            Command::ChooseSetDice { card, option } => {
                self.mode = ScreenMode::SettingDice(SetDiceChoice {
                    card,
                    option,
                    settings: [None, None],
                    die: None,
                });
            }
            Command::PickSetDie(die) => {
                if let ScreenMode::SettingDice(choice) = &mut self.mode {
                    choice.die = Some(die);
                }
            }
            Command::PickSetColor(color) => {
                if let ScreenMode::SettingDice(choice) = &mut self.mode
                    && let Some(die) = choice.die.take()
                    && let Some(slot) = choice.settings.iter_mut().find(|slot| slot.is_none())
                {
                    *slot = Some(DieSetting { die, color });
                }
            }
            Command::ChooseSetDiceMana {
                card,
                option,
                set_dice,
            } => {
                self.mode = ScreenMode::ChoosingSetDiceMana(SetDiceChoice {
                    card,
                    option,
                    settings: set_dice,
                    die: None,
                });
            }
            Command::ChooseBoost(choice) => self.mode = ScreenMode::Boosting(choice),
            Command::ChooseGain(choice) => self.mode = ScreenMode::ChoosingGain(choice),
            Command::ChooseDie { card, option } => {
                self.mode = ScreenMode::ChoosingDie(DiscardChoice { card, option });
            }
            // Spec 054 : le bandeau du choix du sort, sous la fenêtre Offres refermée.
            Command::ChooseCast(choice) => {
                self.mode = ScreenMode::Casting(choice);
                if choice.from_offer {
                    self.offers_open = false;
                }
            }
            Command::ChooseDestination(choice) => {
                self.mode = ScreenMode::ChoosingDestination(choice);
            }
            // Spec 055 : les choix d'un artefact, l'unité d'une bannière, les bannières reprises.
            Command::ChooseArtifact(choice) => self.mode = ScreenMode::PlayingArtifact(choice),
            Command::AssignBanner(card) => self.mode = ScreenMode::AssigningBanner(card),
            Command::ChooseReclaimed(banners) => {
                self.mode = ScreenMode::ReclaimingBanners(banners);
            }
            // Spec 057 : l'ordre des cartes de Méditation, carte par carte.
            Command::PickMeditationCard(card) => {
                let mut picked = match &self.mode {
                    ScreenMode::Meditating(picked) => picked.clone(),
                    _ => Vec::new(),
                };
                match picked.iter().position(|&chosen| chosen == card) {
                    Some(index) => {
                        picked.remove(index);
                    }
                    None => picked.push(card),
                }
                self.mode = ScreenMode::Meditating(picked);
            }
            // Spec #197 (C32) : la fenêtre de proposition et sa répartition.
            Command::OpenCooperativeProposal => {
                if let Some(offer) = self.view().cooperative_assault_offer {
                    self.mode = ScreenMode::ProposingCooperativeAssault(
                        crate::CooperativeDraft::new(&offer),
                    );
                }
            }
            Command::ToggleCooperativeInvite(row) => {
                if let ScreenMode::ProposingCooperativeAssault(draft) = &mut self.mode {
                    draft.toggle(usize::from(row));
                }
            }
            Command::ChangeCooperativeCount { row, more } => {
                if let ScreenMode::ProposingCooperativeAssault(draft) = &mut self.mode {
                    draft.change(usize::from(row), more);
                }
            }
            Command::CancelChoice => self.mode = ScreenMode::Normal,
            Command::OpenEndTurn => {
                if self.can_end_turn() {
                    self.mode = ScreenMode::EndingTurn(EndTurnChoice::default());
                    // Main vide : rien à défausser, le tour se finit tout de suite (issue privée 25),
                    // sauf s'il reste des points de soin à dépenser : le bandeau le dit (spec #23,
                    // C11).
                    let healing_left = self
                        .legal_actions()
                        .iter()
                        .any(|action| matches!(action, Action::SpendHealing { .. }));
                    if self.view().hand.is_empty() && !healing_left {
                        self.command(Command::ConfirmEndTurn);
                    }
                }
            }
            Command::ToggleEndTurnDiscard(card) => {
                if let ScreenMode::EndingTurn(ending) = &mut self.mode {
                    match ending.discard.iter().position(|&held| held == card) {
                        Some(index) => {
                            ending.discard.remove(index);
                        }
                        None => ending.discard.push(card),
                    }
                }
            }
            Command::OpenAnnounce => {
                let legal = self.legal_actions();
                if legal.contains(&Action::AnnounceEndOfRound) && !self.view().hand.is_empty() {
                    self.mode = ScreenMode::ConfirmingEndOfRound;
                }
            }
            Command::ToggleSteadyTempo => {
                if let ScreenMode::EndingTurn(ending) = &mut self.mode {
                    ending.steady_tempo = Some(!ending.steady_tempo.unwrap_or(true));
                }
            }
            Command::ConfirmEndTurn => {
                if let ScreenMode::EndingTurn(ending) = &self.mode {
                    let action = ending.action(&self.view(), &self.legal_actions());
                    // « Finir le tour » inactif : rien ne part (MKUE p. 6, 5.a).
                    if let Some(index) = self
                        .legal_actions()
                        .iter()
                        .position(|legal| *legal == action)
                    {
                        self.command(Command::Play(index));
                    }
                }
            }
        }
    }

    /// Raccourci clavier, aiguillé vers la fenêtre ouverte : chargement, fin de partie, fenêtre de
    /// choix, défausse ou Offres, sinon le plateau.
    pub fn shortcut(&mut self, shortcut: Shortcut) {
        // La fenêtre de chargement passe avant tout : Échap la ferme, les autres touches attendent.
        if self.load_entries.is_some() {
            if shortcut == Shortcut::Cancel {
                self.command(Command::CloseLoad);
            }
            return;
        }
        // Spec #192 (C17, C18) : pendant le bandeau, Entrée montre la main ; seules les touches du
        // Menu agissent encore.
        if self.hand_over().is_some() {
            match shortcut {
                Shortcut::Confirm | Shortcut::RevealHand => self.command(Command::RevealHand),
                Shortcut::Save => self.command(Command::Save),
                Shortcut::OpenLoad => self.command(Command::OpenLoad),
                _ => {}
            }
            return;
        }
        // Spec #252 (C25, L4) : pendant le panneau de résultat, Entrée vaut « Continuer ».
        if self.shown_result().is_some() {
            match shortcut {
                Shortcut::Confirm => self.command(Command::CloseDuelResult),
                Shortcut::Undo => self.command(Command::Undo),
                Shortcut::Save => self.command(Command::Save),
                Shortcut::OpenLoad => self.command(Command::OpenLoad),
                _ => {}
            }
            return;
        }
        // Spec 063 : Échap ferme la fenêtre de fin, comme « Voir le plateau ».
        if shortcut == Shortcut::Cancel && !self.score_closed && self.view().final_score.is_some() {
            self.command(Command::CloseScore);
            return;
        }
        // Spec #156 : Entrée vaut « Suivant » ou « Terminer le tutoriel » de la bulle.
        if shortcut == Shortcut::Confirm
            && (self.explanation.is_some()
                || matches!(
                    self.tutorial().map(|step| step.kind),
                    Some(StepKind::Next | StepKind::Finish)
                ))
        {
            self.command(Command::TutorialNext);
            return;
        }
        // Pendant une fenêtre de choix, Annuler, Enregistrer, Charger et Nouvelle partie gardent
        // leur effet ; les autres touches vont à la fenêtre.
        let global = matches!(
            shortcut,
            Shortcut::Undo | Shortcut::Save | Shortcut::OpenLoad | Shortcut::NewGame
        );
        if !global && self.choice_window_shortcut(shortcut) {
            return;
        }
        if shortcut == Shortcut::Cancel && self.close_window() {
            return;
        }
        self.board_shortcut(shortcut);
    }

    /// Donne la touche à la fenêtre de choix ouverte, la plus prioritaire d'abord ; `false` s'il
    /// n'y en a pas.
    fn choice_window_shortcut(&mut self, shortcut: Shortcut) -> bool {
        if self.view().crystal_choices > 0 {
            self.crystal_shortcut(shortcut);
        } else if self.is_choosing_artifact() {
            // Spec 041 : 1 et 2 prennent un artefact tiré, dans l'ordre du tirage.
            if let Shortcut::Take(place) = shortcut {
                self.take_nth(place, |action| {
                    matches!(action, Action::TakeArtifact { .. })
                });
            }
        } else if self.is_choosing_spell() {
            // Spec 043 : 1, 2 et 3 prennent un sort de l'offre.
            if let Shortcut::Take(place) = shortcut {
                self.take_nth(place, |action| matches!(action, Action::TakeSpell { .. }));
            }
        } else if !self.view().skill_choice.is_empty() {
            // Spec #20 : la fenêtre du niveau pair.
            self.level_shortcut(shortcut);
        } else if self.is_choosing_advanced_action() {
            // Spec 050 : 1, 2 et 3 prennent une carte ; O, Échap, Fin et Entrée n'agissent pas.
            if let Shortcut::Take(place) = shortcut {
                self.take_nth(place, |action| {
                    matches!(action, Action::GainAdvancedAction { .. })
                });
            }
        } else if self.is_choosing_unit_reward() {
            self.unit_reward_shortcut(shortcut);
        } else if !self.view().tactic_choice.is_empty() {
            self.tactic_shortcut(shortcut);
        } else {
            return false;
        }
        true
    }

    /// Spec 044 : pendant le choix de la couleur du cristal, 1 à 4 choisissent rouge, bleu, blanc,
    /// vert ; les autres touches de jeu n'agissent pas.
    fn crystal_shortcut(&mut self, shortcut: Shortcut) {
        if let Shortcut::Take(place) = shortcut
            && let Some(&color) = BasicColor::ALL.get(usize::from(place).wrapping_sub(1))
            && let Some(index) = self
                .legal_actions()
                .iter()
                .position(|action| *action == Action::ChooseCrystalColor { color })
        {
            self.command(Command::Play(index));
        }
    }

    /// Spec 045 : pendant le choix de l'unité de récompense, 1, 2 et 3 prennent une unité de
    /// l'offre (ou ouvrent le choix de l'unité à renvoyer) ; Échap quitte ce choix-là.
    fn unit_reward_shortcut(&mut self, shortcut: Shortcut) {
        match shortcut {
            Shortcut::Take(place) => self.take_unit_reward(place),
            Shortcut::Cancel => self.command(Command::CancelChoice),
            _ => {}
        }
    }

    /// Échap ferme la fenêtre de la défausse (spec 073), puis celle des Offres (spec 050), avant
    /// tout mode ; `false` si aucune n'est ouverte.
    fn close_window(&mut self) -> bool {
        if self.discard_open || self.dummy_discard_open {
            self.command(Command::CloseDiscard);
        } else if self.offers_open {
            self.offers_open = false;
        } else {
            return false;
        }
        true
    }

    /// Une touche sur le plateau, sans fenêtre : Fin seulement hors des modes ; Entrée en mode fin
    /// du tour, ou hors des modes pour valider l'attaque ou la parade en cours.
    fn board_shortcut(&mut self, shortcut: Shortcut) {
        match (shortcut, &self.mode) {
            (Shortcut::Offers, ScreenMode::Normal) => self.offers_open = !self.offers_open,
            // Spec 073 : D ouvre et ferme la fenêtre de la défausse, hors des modes.
            (Shortcut::Discard, ScreenMode::Normal) => {
                if self.discard_open || self.dummy_discard_open {
                    self.command(Command::CloseDiscard);
                } else {
                    self.command(Command::OpenDiscard);
                }
            }
            (Shortcut::EndTurn, ScreenMode::Normal) => self.command(Command::OpenEndTurn),
            // Spec 040 : I, quand le bouton « Interagir avec les habitants » est actif.
            (Shortcut::Interact, ScreenMode::Normal) => {
                if let Some(index) = self
                    .legal_actions()
                    .iter()
                    .position(|action| *action == Action::Interact)
                {
                    self.command(Command::Play(index));
                }
            }
            // Spec 044 : E, quand le bouton « Entrer dans » est actif ; sur un autel, l'offrande
            // (spec 045 : une ruine a l'un ou l'autre).
            (Shortcut::EnterSite, ScreenMode::Normal) => {
                self.command(Command::OpenAdventure);
                self.command(Command::OpenAltar);
            }
            // Spec 045 : 1 à 9 choisissent le paiement de l'offrande.
            (Shortcut::Take(place), ScreenMode::PayingTribute) => {
                self.take_nth(place, |action| {
                    matches!(action, Action::PayAltarTribute { .. })
                });
            }
            (Shortcut::Confirm, ScreenMode::EndingTurn(_)) => self.command(Command::ConfirmEndTurn),
            // Spec 031, Q8 : Entrée valide l'attaque ou la parade en cours ; spec 070 : pas si elle
            // ne suffit pas.
            (Shortcut::Confirm, ScreenMode::Normal) => {
                if self.cancel_in_progress().is_some() {
                    return;
                }
                let legal = self.legal_actions();
                // Spec #252 (C2) : dans le combat entre joueurs, le bouton principal du bandeau.
                let duel = self.view().duel.and_then(|duel| {
                    crate::screen::duel_main_action(&duel, &legal)
                        .filter(|(_, enter)| *enter)
                        .and_then(|(wanted, _)| legal.iter().position(|action| *action == wanted))
                });
                if let Some(index) = duel {
                    self.command(Command::Play(index));
                } else if let Some(command) =
                    // Spec #277 (C16) : le bouton principal du combat contre les monstres.
                    crate::screen::primary_command(&self.view(), &legal, self.undo_status())
                {
                    self.command(command);
                }
            }
            // Spec 070 : Échap annule l'attaque ou la parade insuffisante.
            (Shortcut::Cancel, ScreenMode::Normal) if self.cancel_in_progress().is_some() => {
                if let Some(command) = self.cancel_in_progress() {
                    self.command(command);
                }
            }
            (Shortcut::Cancel, _) => self.command(Command::CancelChoice),
            (Shortcut::Undo, _) => self.command(Command::Undo),
            (Shortcut::Save, _) => self.command(Command::Save),
            (Shortcut::OpenLoad, _) => self.command(Command::OpenLoad),
            (
                Shortcut::EndTurn
                | Shortcut::Confirm
                | Shortcut::NewGame
                | Shortcut::Offers
                | Shortcut::Take(_)
                | Shortcut::Interact
                | Shortcut::EnterSite
                | Shortcut::Discard
                | Shortcut::Quit
                | Shortcut::Fullscreen
                | Shortcut::Preferences
                // Spec 078 : les flèches ne servent qu'à l'écran de nouvelle partie.
                | Shortcut::PreviousChoice
                | Shortcut::NextChoice
                | Shortcut::PreviousStep
                | Shortcut::RevealHand
                | Shortcut::NextStep,
                _,
            ) => {}
        }
    }

    /// Spec 060 : une touche pendant le choix de la tactique.
    fn tactic_shortcut(&mut self, shortcut: Shortcut) {
        let legal = self.legal_actions();
        match (shortcut, &self.mode) {
            (Shortcut::Take(place), _) => {
                if let Some(tactic) = self
                    .view()
                    .tactic_choice
                    .iter()
                    .find(|(tactic, _)| tactic.number() == place)
                    .map(|(tactic, _)| *tactic)
                    .filter(|&tactic| legal.contains(&Action::ChooseTactic { tactic }))
                {
                    self.command(Command::SelectTactic(tactic));
                }
            }
            (Shortcut::Confirm, ScreenMode::ChoosingTactic(tactic)) => {
                let wanted = Action::ChooseTactic { tactic: *tactic };
                if let Some(index) = legal.iter().position(|action| *action == wanted) {
                    self.command(Command::Play(index));
                }
            }
            _ => {}
        }
    }

    /// Joue la `place`-ième (à partir de 1) des actions légales qui vérifient `wanted`, s'il y en a
    /// autant.
    fn take_nth(&mut self, place: u8, wanted: fn(&Action) -> bool) {
        if let Some(index) = self
            .legal_actions()
            .iter()
            .enumerate()
            .filter(|(_, action)| wanted(action))
            .nth(usize::from(place).saturating_sub(1))
            .map(|(index, _)| index)
        {
            self.command(Command::Play(index));
        }
    }

    /// Prend la `place`-ième (à partir de 1) unité de l'offre proposée en récompense ; sans jeton
    /// libre, ouvre le choix de l'unité à renvoyer (spec 045, C39).
    fn take_unit_reward(&mut self, place: u8) {
        let legal = self.legal_actions();
        let mut offered = Vec::new();
        for action in &legal {
            if let Action::TakeUnitReward { unit, .. } = action
                && !offered.contains(unit)
            {
                offered.push(*unit);
            }
        }
        let Some(&unit) = offered.get(usize::from(place).wrapping_sub(1)) else {
            return;
        };
        let free = Action::TakeUnitReward {
            unit,
            disband: None,
        };
        match legal.iter().position(|action| *action == free) {
            Some(index) => self.command(Command::Play(index)),
            None => self.command(Command::ChooseDisband(unit)),
        }
    }

    fn can_end_turn(&self) -> bool {
        self.legal_actions()
            .iter()
            .any(|action| matches!(action, Action::EndTurn { .. }))
    }

    /// Mode choix de la carte à défausser en cours (Échap l'annule).
    pub fn is_choosing_discard(&self) -> bool {
        matches!(
            self.mode,
            ScreenMode::ChoosingDiscard(_) | ScreenMode::ChoosingStrongDiscard(_)
        )
    }

    /// Mode choix du mana en cours (Échap l'annule, specs 022 et 025).
    pub fn is_choosing_mana(&self) -> bool {
        matches!(
            self.mode,
            ScreenMode::ChoosingMana(_)
                | ScreenMode::ChoosingBasicMana(_)
                | ScreenMode::SettingDice(_)
                | ScreenMode::ChoosingSetDiceMana(_)
                | ScreenMode::Boosting(_)
                | ScreenMode::ChoosingSpellMana(_)
                | ScreenMode::ChoosingGain(_)
                | ScreenMode::ChoosingDie(_)
        )
    }

    /// Mode fin du tour en cours (Échap l'annule, Entrée le confirme).
    pub fn is_ending_turn(&self) -> bool {
        matches!(self.mode, ScreenMode::EndingTurn(_))
    }

    /// Confirmation de l'annonce de la fin de la manche en cours (Échap l'annule, spec 023).
    pub fn is_confirming_end_of_round(&self) -> bool {
        matches!(self.mode, ScreenMode::ConfirmingEndOfRound)
    }

    /// Le dernier déplacement de la figurine, que le plateau anime (spec 075, C35) : un numéro qui
    /// change à chaque déplacement, et les cases du trajet, de départ à arrivée. Absent après un
    /// retour en arrière ou un chargement (L6).
    pub fn last_walk(&self) -> Option<(u64, &[Hex])> {
        self.walk.as_ref().map(|(id, path)| (*id, path.as_slice()))
    }

    /// La dernière disparition (spec #5) : un numéro qui change à chaque combat, et les ennemis
    /// vaincus que le plateau montrait avant ce combat. Absente sans vaincu, après un retour en
    /// arrière, un chargement ou une nouvelle partie (C5, C7).
    pub fn last_departure(&self) -> Option<(u64, &[DepartingEnemy])> {
        self.departure.last()
    }

    /// Le dernier tour du joueur fantôme (spec #21, C8) : un numéro qui change à chaque tour, et le
    /// nombre de cartes retournées. Absent après un retour en arrière, un chargement ou une
    /// nouvelle partie (C9).
    pub fn last_dummy_turn(&self) -> Option<(u64, usize)> {
        self.dummy_turn.last()
    }

    /// Le plateau de jeu propose déplacements et explorations, sauf en mode fin du tour et une
    /// fois la partie finie (issue #15).
    pub fn board_shows_moves(&self) -> bool {
        !self.is_ending_turn() && !self.is_finished()
    }
}

/// La ligne du tableau des scores d'une partie finie avec un décompte (spec #74) ; `None` sinon
/// (bac à sable, Q1). Les joueurs humains de ce poste ont chacun une ligne (Q5), première place en
/// solo ; à plusieurs, leur nom, leur total et leur place (spec #192, C5).
fn score_record(
    view: &PlayerView,
    game_id: &GameId,
    ended_at: String,
    played_seconds: u64,
) -> Option<ScoreRecord> {
    view.game_end?;
    let scenario = view.scenario.as_ref()?.id();
    if let Some(standings) = &view.final_scores {
        // Spec #198 (C32) : en coopération, chacun à la place 1 avec le score d'équipe, l'issue
        // de la mission et le héros du fantôme.
        let team = standings.team.as_ref();
        let mut players = standing_lines(view, standings);
        if let Some(team) = team {
            for line in &mut players {
                line.rank = 1;
                line.total = team.total;
            }
        }
        return Some(ScoreRecord {
            game_id: game_id.clone(),
            ended_at,
            scenario,
            played_seconds,
            dummy_hero: team.and(view.dummy.as_ref()).map(|dummy| dummy.hero),
            outcome: team.map(|team| {
                if team.success {
                    Outcome::Accomplished
                } else {
                    Outcome::Failed
                }
            }),
            players,
        });
    }
    let score = view.final_score?;
    let hero = view.hero?;
    Some(ScoreRecord {
        game_id: game_id.clone(),
        ended_at,
        scenario,
        played_seconds,
        dummy_hero: view.dummy.as_ref().map(|dummy| dummy.hero),
        outcome: score.conquest.map(|conquest| {
            if conquest.all_conquered {
                Outcome::Accomplished
            } else {
                Outcome::Failed
            }
        }),
        players: vec![ScoreRecordPlayer {
            name: String::new(),
            hero,
            rank: 1,
            total: score.total(),
            score,
        }],
    })
}

/// Spec #192, C5 : une ligne par joueur, dans l'ordre du décompte ; sa place est 1 + le nombre de
/// joueurs au total strictement plus grand.
fn standing_lines(
    view: &PlayerView,
    standings: &arcanum_core::Standings,
) -> Vec<ScoreRecordPlayer> {
    standings
        .players
        .iter()
        .filter_map(|standing| {
            let hero = hero_of(view, standing.player)?;
            let ahead = standings
                .players
                .iter()
                .filter(|other| other.total > standing.total)
                .count();
            Some(ScoreRecordPlayer {
                name: player_name(view, standing.player).to_string(),
                hero,
                rank: u32::try_from(ahead).map_or(u32::MAX, |ahead| ahead + 1),
                total: standing.total,
                score: standing.score,
            })
        })
        .collect()
}

/// Une partie reprise d'une sauvegarde, avec son identifiant et son temps de jeu (spec #74).
struct Resumed {
    runner: GameRunner,
    humans: Vec<HumanHandle>,
    game_id: GameId,
    played_seconds: u64,
    tutorial: Option<usize>,
    /// Spec #157 : les explications comprises, identifiants inconnus écartés (C13).
    explained: Option<Vec<&'static str>>,
}

fn resume(path: &Path) -> Result<Resumed, LoadError> {
    let game = load(path)?;
    // Spec #192 : un joueur humain par héros de la partie sauvegardée.
    let (seats, humans) = human_seats(game.summary.heroes.len());
    let game_id = game.game_id();
    let played_seconds = game.played_seconds;
    let tutorial = game.tutorial;
    let explained = game.explained.as_ref().map(|ids| {
        ids.iter()
            .filter_map(|id| crate::explanation::explanation(id).map(|known| known.id))
            .collect()
    });
    let runner = game.resume(seats)?;
    Ok(Resumed {
        runner,
        humans,
        game_id,
        played_seconds,
        tutorial,
        explained,
    })
}

/// Spec #192 : `count` joueurs humains, leurs moitiés `Player` pour la boucle et leurs poignées.
fn human_seats(count: usize) -> (Vec<Box<dyn arcanum_core::Player>>, Vec<HumanHandle>) {
    (0..count.max(1))
        .map(|_| {
            let (player, human) = human_player();
            (Box::new(player) as Box<dyn arcanum_core::Player>, human)
        })
        .unzip()
}

/// « Quitter le tutoriel » de la bulle (specs #156 et #157).
fn quit_button(catalog: &Catalog) -> Button {
    Button {
        label: catalog.text("tutorial.quit"),
        command: Command::QuitTutorial,
        shortcut: None,
    }
}

fn started_config(runner: &GameRunner) -> Option<GameConfig> {
    runner
        .log()
        .entries()
        .iter()
        .find_map(|entry| match &entry.event {
            Event::GameStarted { config } => Some(config.clone()),
            _ => None,
        })
}

/// Un identifiant neuf pour la partie de `runner` (spec #74, C9) : l'horloge, la graine, et un
/// compteur du processus pour deux parties tirées dans la même nanoseconde.
fn fresh_game_id(runner: &GameRunner) -> GameId {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let seed = started_config(runner).map_or(0, |config| config.seed);
    GameId::fresh(nanos, seed, COUNTER.fetch_add(1, Ordering::Relaxed))
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `picks` avec `item` ajouté, ou retiré s'il y était (issue privée 258).
fn toggled<T: Copy + PartialEq>(picks: arcanum_core::Picks<T>, item: T) -> arcanum_core::Picks<T> {
    let mut items = picks.to_vec();
    match items.iter().position(|&picked| picked == item) {
        Some(index) => {
            items.remove(index);
        }
        None => items.push(item),
    }
    arcanum_core::Picks::of(&items)
}

/// Coche `item`, ou le décoche s'il l'était (spec 060).
fn toggle<T: PartialEq>(picks: &mut Vec<T>, item: T) {
    match picks.iter().position(|picked| *picked == item) {
        Some(at) => {
            picks.remove(at);
        }
        None => picks.push(item),
    }
}
