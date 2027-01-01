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
    Appended, CityLevelRecord, Outcome, SCORES_FILE, ScoreRecord, ScoreRecordPlayer, append,
};
use arcanum_persistance::{
    GameId, LoadError, SaveEntry, SaveError, SaveGame, list, load, save, save_auto,
};
use jiff::ZonedDateTime;

use crate::departure::DepartureTracker;
use crate::dummy_turn::DummyTurnTracker;
use crate::explanation::EXPLANATIONS;
use crate::screen::{ChoiceKind, OpenChoice, open_choice};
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
use ai::{AiGate, SeatHandle};
use hand_over::hand_over_screen;

mod ai;
mod consultation;
mod duel_result;
mod hand_over;
mod recruit;
mod screen;
mod shortcuts;

use consultation::Moment;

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
    /// Spec #192, #200 : une poignée par joueur humain, ou un siège automatique ; indice =
    /// `PlayerId`.
    seats: Vec<SeatHandle>,
    /// Spec #200 : la barrière des coups de l'ordinateur (C14).
    ai_gate: std::rc::Rc<AiGate>,
    /// Spec #200 (C14) : le temps qui reste avant le coup suivant de l'ordinateur.
    ai_hold: Duration,
    /// Spec #200 (C20) : l'ordinateur dont le tour se joue sans animation.
    hurried: Option<PlayerId>,
    /// Spec #313 : l'ordinateur dont la pause de fin de tour est en cours ; pas sauvegardée.
    ai_pause: Option<PlayerId>,
    /// Spec #206 (C62) : les mains montrées ce tour que le lanceur a déjà vues ; pas sauvegardé.
    hands_seen: usize,
    /// Spec #313 : le journal lu jusqu'ici pour trouver la fin d'un tour d'ordinateur.
    ai_pause_scanned: usize,
    /// Spec #200 (C22) : depuis combien de temps l'ordinateur doit répondre.
    ai_waiting: Duration,
    /// Spec #200 (C19) : la préférence « Animations » et la vitesse de l'ordinateur.
    ai_pace: crate::AiPace,
    /// Issue #311 : le ralenti des captures (`ARCANUM_ANIMATION_SCALE`), sur la cadence aussi.
    ai_slow_motion: f64,
    /// Spec #200 (C15 à C18) : son côté public avant son coup en cours.
    ai_before: Option<arcanum_core::OpponentView>,
    /// Spec #200 (C15 à C19) : les animations de son dernier coup.
    ai_move: Option<crate::AiMoveRecord>,
    ai_move_count: u64,
    /// Spec #200 : l'ordinateur vient de jouer un coup, à animer après le relevé de l'image.
    ai_moved: bool,
    /// Spec #200 (C20) : le départ des ennemis d'un tour accéléré, que le plateau n'anime pas.
    ai_quiet_departure: Option<u64>,
    /// Spec #200 (C11) : le dernier humain montré, joueur de l'écran pendant que l'ordinateur
    /// décide.
    last_human: PlayerId,
    /// Spec #192 : le dernier joueur qui a demandé sa main (« Voir ma main ») ; pas sauvegardé.
    revealed: Option<PlayerId>,
    phase: Phase,
    /// Mode choix de la carte à défausser (spec 013) ou fin du tour (spec 016), propre à l'écran.
    mode: ScreenMode,
    /// Spec #369 : la place de la carte encadrée dans la fenêtre de choix ouverte, que « Valider »
    /// prend. Hors de `mode`, qu'un effet « gagner » occupe déjà.
    framed_card: Option<usize>,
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
    /// Spec #313 (C19) : la défausse d'un autre joueur, à la place de celle du joueur.
    player_discard_open: Option<PlayerId>,
    /// Spec #313 (C21) : la fenêtre du tour précédent d'un autre joueur.
    previous_turn_open: Option<PlayerId>,
    /// Menu du site replié par le bouton bulle, jusqu'à la fin de l'interaction (spec 075, C30).
    site_menu_folded: bool,
    /// Spec #355 : le lieu dont la liste des unités recrutables est ouverte, et le joueur de
    /// l'écran qui l'a ouverte.
    recruit_open: Option<(PlayerId, Hex)>,
    /// Taille du journal au dernier `Play` : les pas joués depuis forment le trajet (spec 075).
    walk_log_from: Option<usize>,
    /// Une parade vient d'être validée : si tout est paré, on passe aussitôt à l'attaque.
    chain_to_attack: bool,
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
    /// Spec #523 (L2) : les parties chargées par-dessus celle-ci.
    loads: u64,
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
        // Spec #192, #200 : un joueur par héros, dans l'ordre du choix, humain ou ordinateur.
        let (players, seats, gate) = ai::seats_for(Some(&config), 0);
        Self::with_runner_seats(GameRunner::new(config, players), seats, gate)
    }

    pub fn with_runner(runner: GameRunner, human: HumanHandle) -> Self {
        Self::with_runner_players(runner, vec![human])
    }

    /// Spec #192 : une partie dont chaque joueur a sa poignée humaine, dans l'ordre des héros.
    pub fn with_runner_players(runner: GameRunner, humans: Vec<HumanHandle>) -> Self {
        let seats = humans.into_iter().map(SeatHandle::Human).collect();
        Self::with_runner_seats(runner, seats, std::rc::Rc::default())
    }

    /// Spec #200 : une partie dont chaque joueur est humain ou ordinateur.
    fn with_runner_seats(
        runner: GameRunner,
        seats: Vec<SeatHandle>,
        ai_gate: std::rc::Rc<AiGate>,
    ) -> Self {
        let runner_len = runner.log().len();
        let game_id = fresh_game_id(&runner);
        let mut session = Self {
            runner,
            seats,
            ai_gate,
            ai_hold: Duration::ZERO,
            hurried: None,
            ai_pause: None,
            hands_seen: 0,
            ai_pause_scanned: runner_len,
            ai_waiting: Duration::ZERO,
            ai_pace: crate::AiPace::default(),
            ai_slow_motion: 1.0,
            ai_before: None,
            ai_move: None,
            ai_move_count: 0,
            ai_moved: false,
            ai_quiet_departure: None,
            last_human: PlayerId::SOLO,
            revealed: None,
            phase: Phase::Playing,
            mode: ScreenMode::Normal,
            framed_card: None,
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
            player_discard_open: None,
            previous_turn_open: None,
            site_menu_folded: false,
            recruit_open: None,
            walk_log_from: None,
            chain_to_attack: false,
            walk: None,
            walk_count: 0,
            departure: DepartureTracker::from_log_len(runner_len),
            dummy_turn: DummyTurnTracker::from_log_len(runner_len),
            log_epoch: 0,
            loads: 0,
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
        // Spec #200 (C11) : au départ, le premier siège humain.
        session.last_human = (0..session.seats.len())
            .filter_map(|i| u8::try_from(i).ok().map(PlayerId))
            .find(|&player| session.is_human(player))
            .unwrap_or(PlayerId::SOLO);
        session.note_screen_human();
        // Spec #252 (L3) : reprise avec un combat fini dans la vue.
        session.resume_duel_results();
        session
    }

    /// Spec #200 : une partie reprise d'un journal posé, chaque siège joué comme le dit sa
    /// configuration (humain ou ordinateur).
    pub fn from_log(
        log: arcanum_core::EventLog,
        rng_positions: arcanum_core::RngPositions,
    ) -> Result<Self, arcanum_core::ResumeError> {
        let config = log.entries().first().and_then(|entry| match &entry.event {
            Event::GameStarted { config } => Some(config.clone()),
            _ => None,
        });
        let (players, seats, gate) = ai::seats_for(config.as_ref(), log.len() as u64);
        let runner = GameRunner::resume(log, rng_positions, players)?;
        Ok(Self::with_runner_seats(runner, seats, gate))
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
        let mut session = Self::with_runner_seats(resumed.runner, resumed.seats, resumed.gate);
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

    /// Spec #156 : « Suivant » passe à l'étape suivante, « Compris » en sort (C8,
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
            self.ai_undo_status(self.runner.undo_status())
        }
    }

    /// Spec #156 : la bulle de l'étape en cours, `None` hors tutoriel.
    pub fn tutorial_bubble(&self, catalog: &Catalog) -> Option<TutorialBubble> {
        if let Some(id) = self.explanation {
            return Some(self.explanation_bubble(id, catalog));
        }
        let index = self.tutorial?;
        let step = TUTORIAL_SCRIPT.get(index)?;
        // La bulle de la fenêtre de choix ouverte, ou celle de l'étape.
        let stage = match (&self.mode, step.id) {
            (ScreenMode::Normal, _) => 0,
            (ScreenMode::ChoosingLevelSkill(_), _) if self.validate_command().is_some() => 2,
            _ => 1,
        }
        .min(step.windows.len());
        let id = match stage {
            0 => step.id,
            stage => step.windows[stage - 1],
        };
        let next = match step.kind {
            StepKind::Next => Some("tutorial.next"),
            StepKind::Finish => Some("tutorial.finish"),
            StepKind::Action { .. } => None,
        };
        Some(TutorialBubble {
            progress: catalog.format(
                "tutorial.progress",
                &[
                    (
                        "step",
                        &(crate::tutorial::bubbles_before(index) + stage + 1).to_string(),
                    ),
                    (
                        "count",
                        &crate::tutorial::bubbles_before(TUTORIAL_SCRIPT.len()).to_string(),
                    ),
                ],
            ),
            text: catalog.text(&format!("tutorial.step.{id}")),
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
            // 2.16 : la compétence encadrée, puis une carte de l'offre, puis « Valider » (spec #369,
            // C24).
            (ScreenMode::ChoosingLevelSkill(_), _) => {
                vec![
                    self.validate_command()
                        .map_or(TutorialTarget::LevelOffer, TutorialTarget::Button),
                ]
            }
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
        // Spec #200 (C14) : les animations de l'ordinateur avancent, fenêtre active ou non.
        self.advance_ai_time(elapsed);
    }

    /// Numéro de version du journal : change à chaque retour en arrière ou chargement (spec 081).
    pub fn log_epoch(&self) -> u64 {
        self.log_epoch
    }

    /// Nombre de parties chargées par-dessus celle-ci (spec #523, L2).
    pub fn loads(&self) -> u64 {
        self.loads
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
        // Spec #200 (C17) : le combat de l'ordinateur dont c'est le tour efface ses vaincus.
        let fighter = self.ai_on_turn().unwrap_or(player);
        let state = self.runner.state();
        self.departure
            .note_board(self.runner.log().len(), || view(state, player));
        let departure_before = self.departure.last().map(|(id, _)| id);
        self.before_ai_frame();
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
        self.after_ai_frame();
        // Spec #200 : l'ordinateur qui décide ou attend la fin d'une animation redemande une image.
        let again = again || (self.phase == Phase::Playing && self.deciding_ai().is_some());
        self.chain_attack_after_block();
        self.record_walk(player);
        self.note_duel_results(player);
        self.departure.scan(self.runner.log().entries(), fighter);
        self.record_ai_move(departure_before);
        self.note_ai_pause();
        self.note_shown_hands();
        self.close_lost_recruit_list();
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

    /// Une parade validée qui laisse tous les ennemis parés enchaîne sur la phase d'attaque : le
    /// bouton « Passer à l'attaque » n'a pas à s'ajouter à « Valider la parade ».
    fn chain_attack_after_block(&mut self) {
        if !std::mem::take(&mut self.chain_to_attack) {
            return;
        }
        let legal = self.legal_actions();
        if let Some(command) =
            crate::screen::to_attack_command(&self.view(), &legal, self.undo_status())
        {
            self.command(command);
        }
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
            .with_tutorial(self.tutorial().map(|step| step.id.to_string()))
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
                self.loads += 1;
                self.seats = resumed.seats;
                self.ai_gate = resumed.gate;
                self.ai_hold = Duration::ZERO;
                self.hurried = None;
                // Spec #313 (C13) : la partie chargée reprend sans pause.
                self.ai_pause = None;
                self.ai_pause_scanned = self.runner.log().len();
                self.ai_before = None;
                self.ai_move = None;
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
                self.recruit_open = None;
                self.walk = None;
                self.walk_log_from = None;
                self.departure = DepartureTracker::from_log_len(self.runner.log().len());
                self.dummy_turn = DummyTurnTracker::from_log_len(self.runner.log().len());
                self.last_human = PlayerId::SOLO;
                self.note_screen_human();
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
        if let Some(player) = self.player_discard_open {
            return crate::screen::player_discard_window(&self.view(), player, catalog);
        }
        if self.dummy_discard_open {
            return dummy_discard_window(&self.view(), catalog);
        }
        if !self.discard_open {
            return None;
        }
        discard_window(&self.view(), catalog)
    }

    /// Spec #313 (C21) : la fenêtre du tour précédent d'un autre joueur, quand elle est ouverte.
    pub fn previous_turn_window(&self, catalog: &Catalog) -> Option<crate::PreviousTurnWindow> {
        let player = self.previous_turn_open?;
        crate::screen::previous_turn_window(&self.view(), player, catalog)
    }

    /// Spec 061, spec #313 (L7) : une seule fenêtre de pile à la fois.
    fn close_piles(&mut self) {
        self.discard_open = false;
        self.dummy_discard_open = false;
        self.player_discard_open = None;
        self.previous_turn_open = None;
    }

    /// La fenêtre Offres, ouverte pour consultation (spec 050, spec #20).
    pub fn offers_window(&self, catalog: &Catalog) -> Option<OffersWindow> {
        let view = self.view();
        let legal = self.legal_actions();
        // Spec #20, C18 : seulement à la demande ; chaque choix de carte a sa fenêtre.
        self.offers_shown()
            .then(|| offers_window_in(&view, &legal, &self.mode, catalog))
    }

    /// Issue #391 : ouverte, mais effacée le temps de choisir l'unité à renvoyer, dont elle
    /// couvrirait la consigne et les boutons ; « Annuler » la rend.
    fn offers_shown(&self) -> bool {
        self.offers_open && !matches!(self.mode, ScreenMode::Disbanding(_))
    }

    /// Spec #369 : la fenêtre de choix d'une carte ouverte, s'il y en a une.
    fn open_choice(&self) -> Option<OpenChoice> {
        open_choice(&self.view(), &self.legal_actions(), &self.mode)
    }

    /// Spec #369 : ce que « Valider » joue : la carte encadrée si elle est encore prenable (L6), ou
    /// la compétence seule, offre d'actions avancées vide.
    fn validate_command(&self) -> Option<Command> {
        self.open_choice()?.validates(self.framed_card)
    }

    /// Spec #369 : la carte encadrée après `command` : une carte refusée laisse l'encadré en place,
    /// une autre compétence le garde si elle permet la carte (C17).
    fn frame_card(&mut self, command: Command) {
        match command {
            Command::SelectCard(place) => {
                // Issue #377 : l'unité dont on choisit le renvoi est déjà encadrée.
                let takeable = self.open_choice().is_some_and(|choice| {
                    choice.command_of(place).is_some()
                        && choice.disbanding_place(&self.mode) != Some(place)
                });
                if takeable {
                    self.framed_card = Some(place);
                    // Spec 045, C39 : une autre unité que celle dont on choisissait le renvoi.
                    if matches!(self.mode, ScreenMode::Disbanding(_)) {
                        self.mode = ScreenMode::Normal;
                    }
                }
            }
            Command::SelectSkill(_) => {
                let kept = self.open_choice().zip(self.framed_card);
                self.framed_card = kept
                    .filter(|(choice, place)| choice.command_of(*place).is_some())
                    .map(|(_, place)| place);
            }
            _ => {}
        }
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
        self.explanation.is_some() && !Moment::Explanation.allows(command)
    }

    /// Actions légales du moteur, sans le filtre du tutoriel.
    fn engine_legal_actions(&self) -> Vec<Action> {
        if self.hand_over().is_some() || self.ai_pause.is_some() {
            return Vec::new();
        }
        match (self.phase, self.pending()) {
            (Phase::Playing, Some(request)) => request.legal_actions,
            _ => Vec::new(),
        }
    }

    /// Spec #192 : la poignée du joueur de l'écran.
    fn human(&self) -> Option<&HumanHandle> {
        self.human_of(self.screen_player())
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
            || self.blocked_by_ai_pause(command)
            || self.blocked_by_duel_result(command)
            || self.blocked_by_explanation(command)
        {
            return;
        }
        // Spec #369 : l'encadré ne survit qu'à ses deux gestes.
        if !matches!(command, Command::SelectCard(_) | Command::SelectSkill(_)) {
            self.framed_card = None;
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
                let resolves_block =
                    matches!(self.legal_actions().get(index), Some(Action::ResolveBlock));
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
                self.chain_to_attack = resolves_block;
                self.walk_log_from = Some(self.runner.log().len());
                if let Some(human) = self.human() {
                    human.submit(index);
                }
            }
            Command::Undo => {
                if !self.in_mode()
                    && self.undo_status() == UndoStatus::Possible
                    && self.runner.undo().is_ok()
                {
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
            Command::ToggleRecruitPlace(hex) => self.toggle_recruit_place(hex),
            Command::CloseRecruitPlace => self.recruit_open = None,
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
            Command::CloseShownHands => {
                self.hands_seen = self.runner.state().shown_hands().len();
            }
            Command::HurryAi => self.hurry_ai(),
            Command::EndAiPause => self.ai_pause = None,
            Command::RevealHand => {
                if let Some(player) = self.hand_over() {
                    // Spec #313 (C12, QS1) : « Voir ma main » termine aussi la pause.
                    self.ai_pause = None;
                    self.revealed = Some(player);
                }
            }
            // Fenêtre de nouvelle partie : traitée par `ClientSession` (spec 065).
            Command::OpenNewGame
            | Command::ChooseHero(_)
            | Command::SetPlayerCount(_)
            | Command::SelectPlayer(_)
            | Command::SetSeat(..)
            | Command::SetAiLevel(..)
            | Command::ChooseScenario(_)
            | Command::ChooseStep(_)
            | Command::ToggleDummy
            | Command::ToggleCooperativeAssault
            | Command::ToggleInteractions
            | Command::SetCityLevelChange(_)
            | Command::ToggleMegapolis
            | Command::SetMegapolisLevel(_)
            | Command::ToggleRandomCities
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
            | Command::ToggleScoreDetail(_)
            | Command::SetLanguage(_)
            | Command::SetFullscreenAtLaunch(_)
            | Command::SetAnimations(_)
            | Command::SetAiSpeed(_)
            | Command::SetAiTurnPause(_)
            | Command::SetVolume(..)
            | Command::SaveVolumes => {}
            // Spec 060 : la tactique encadrée, les cartes et les dés cochés.
            Command::SelectTactic(tactic) => self.mode = ScreenMode::ChoosingTactic(tactic),
            // Spec #20 : la compétence encadrée n'est jouée qu'avec la carte (Q1).
            Command::SelectSkill(skill) => {
                self.mode = ScreenMode::ChoosingLevelSkill(skill);
                self.frame_card(command);
            }
            Command::SelectCard(_) => self.frame_card(command),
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
            Command::CloseOffers => {
                self.offers_open = false;
                // Issue #430 : le jeton pris sur une carte de l'offre ne reste pas en attente.
                if matches!(self.mode, ScreenMode::PickingToken { .. }) {
                    self.mode = ScreenMode::Normal;
                }
            }
            // Spec 073 : la fenêtre de la défausse (étape 10).
            Command::OpenDiscard => {
                self.close_piles();
                self.discard_open = !self.view().discard.is_empty();
            }
            Command::CloseDiscard => {
                self.discard_open = false;
                self.dummy_discard_open = false;
                self.player_discard_open = None;
            }
            Command::OpenDummyDiscard => {
                self.close_piles();
                self.dummy_discard_open = self
                    .view()
                    .dummy
                    .is_some_and(|dummy| !dummy.discard.is_empty());
            }
            // Spec #313 (C19 à C21, L7) : la défausse et le tour précédent d'un autre joueur.
            Command::OpenPlayerDiscard(player) => {
                self.close_piles();
                self.player_discard_open = self
                    .view()
                    .opponents
                    .iter()
                    .any(|other| other.player == player && !other.discard.is_empty())
                    .then_some(player);
            }
            Command::OpenPreviousTurn(player) => {
                self.close_piles();
                self.previous_turn_open = self
                    .view()
                    .opponents
                    .iter()
                    .any(|other| other.player == player && crate::screen::has_previous_turn(other))
                    .then_some(player);
            }
            Command::ClosePreviousTurn => self.previous_turn_open = None,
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
            Command::PickToken {
                unit,
                ability,
                color,
            } => {
                self.mode = ScreenMode::PickingToken {
                    unit,
                    ability,
                    first: color,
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
            Command::OpenCooperativeProposal(city) => {
                if let Some(mode) = crate::proposing_cooperative_assault(&self.view(), city) {
                    self.mode = mode;
                }
            }
            Command::ToggleCooperativeInvite(row) => {
                if let ScreenMode::ProposingCooperativeAssault { draft, .. } = &mut self.mode {
                    draft.toggle(usize::from(row));
                }
            }
            Command::ChangeCooperativeCount { row, more } => {
                if let ScreenMode::ProposingCooperativeAssault { draft, .. } = &mut self.mode {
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
        self.departure
            .last()
            .filter(|(id, _)| Some(*id) != self.ai_quiet_departure)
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
/// (bac à sable, Q1). Chaque joueur, humain ou ordinateur, y est : première place en solo ; à
/// plusieurs, son nom, son total et sa place (spec #192, C5), son niveau et ses titres (spec #307).
fn score_record(
    view: &PlayerView,
    game_id: &GameId,
    ended_at: String,
    played_seconds: u64,
) -> Option<ScoreRecord> {
    view.game_end?;
    let played = view.scenario.as_ref()?;
    let scenario = played.id();
    // Spec #438 (C20, D3) : les options des cités, quand elles diffèrent du livret.
    let city_level = (played.city_level_change() != 0).then(|| CityLevelRecord {
        change: played.city_level_change(),
        levels: played.city_levels(),
    });
    let random_cities = played.random_cities();
    let megapolis = played.megapolis();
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
            // Spec #307 (C3) : une conquête compétitive a aussi son issue.
            outcome: team
                .map(|team| team.success)
                .or(standings.all_cities_conquered)
                .map(outcome_of),
            team: team.cloned(),
            city_level,
            random_cities,
            megapolis,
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
        outcome: score
            .conquest
            .map(|conquest| outcome_of(conquest.all_conquered)),
        team: None,
        city_level,
        random_cities,
        megapolis,
        players: vec![ScoreRecordPlayer {
            name: String::new(),
            hero,
            rank: 1,
            total: score.total(),
            score,
            player: Some(view.player),
            ai: None,
            titles: Vec::new(),
            city_title: None,
        }],
    })
}

fn outcome_of(success: bool) -> Outcome {
    if success {
        Outcome::Accomplished
    } else {
        Outcome::Failed
    }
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
                player: Some(standing.player),
                ai: crate::screen::ai_level(view, standing.player),
                titles: standing.titles.clone(),
                city_title: standing.city_title,
            })
        })
        .collect()
}

/// Une partie reprise d'une sauvegarde, avec son identifiant et son temps de jeu (spec #74).
struct Resumed {
    runner: GameRunner,
    seats: Vec<SeatHandle>,
    gate: std::rc::Rc<AiGate>,
    game_id: GameId,
    played_seconds: u64,
    tutorial: Option<usize>,
    /// Spec #157 : les explications comprises, identifiants inconnus écartés (C13).
    explained: Option<Vec<&'static str>>,
}

fn resume(path: &Path) -> Result<Resumed, LoadError> {
    let game = load(path)?;
    // Spec #192, #200 : un joueur par héros de la partie sauvegardée, humain ou ordinateur ;
    // l'ordinateur reprend graine par la taille du journal (C6).
    let config = game.events.first().and_then(|saved| match &saved.event {
        Event::GameStarted { config } => Some(config.clone()),
        _ => None,
    });
    let (players, seats, gate) = ai::seats_for(config.as_ref(), game.events.len() as u64);
    let game_id = game.game_id();
    let played_seconds = game.played_seconds;
    let tutorial = game
        .tutorial_step
        .as_ref()
        .and_then(|id| TUTORIAL_SCRIPT.iter().position(|step| step.id == id));
    // Spec #472 : un tutoriel dont l'étape n'existe plus continue en partie libre, expliquée.
    let was_tutorial = game.tutorial.is_some() || game.tutorial_step.is_some();
    let explained = match &game.explained {
        Some(ids) => Some(
            ids.iter()
                .filter_map(|id| crate::explanation::explanation(id).map(|known| known.id))
                .collect(),
        ),
        None => (was_tutorial && tutorial.is_none()).then(Vec::new),
    };
    let runner = game.resume(players)?;
    Ok(Resumed {
        runner,
        seats,
        gate,
        game_id,
        played_seconds,
        tutorial,
        explained,
    })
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
