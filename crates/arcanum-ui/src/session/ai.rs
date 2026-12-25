//! Spec #200 : les sièges de la session (humains ou ordinateur), la cadence des coups de
//! l'ordinateur (C14), « Accélérer » (C20) et le retour en arrière par-dessus ses réponses (C23).

use std::cell::Cell;
use std::rc::Rc;

use arcanum_core::{Action, Player, Seat};

use crate::AiBanner;
use arcanum_players::search::search_threads;
use arcanum_players::{Threaded, ai_player_on};

use super::*;

/// Spec #200 (C22) : « réfléchit… » ne s'affiche qu'après ce temps d'attente de sa réponse, pour
/// ne pas clignoter à chaque coup d'un joueur qui répond aussitôt (le joueur aléatoire).
const THINKING_DELAY: Duration = Duration::from_millis(300);

/// Ce que la session tient pour chaque joueur.
pub(super) enum SeatHandle {
    Human(HumanHandle),
    Ai,
}

/// La barrière commune aux joueurs automatiques : un seul coup de l'ordinateur passe à la fois,
/// quand la session l'ouvre (animations du coup d'avant finies).
#[derive(Default)]
pub(super) struct AiGate {
    open: Cell<bool>,
    moved: Cell<bool>,
}

/// La moitié `Player` d'un siège automatique : il réfléchit dans son fil (`Threaded`) et ne rend
/// son choix qu'à travers la barrière.
struct GatedAi {
    inner: Threaded,
    gate: Rc<AiGate>,
}

impl Player for GatedAi {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        self.inner.request(view, legal_actions);
        // Le coup demandé ne passe qu'à une image suivante : la session voit l'ordinateur décider.
        self.gate.open.set(false);
    }

    fn simulates(&self) -> bool {
        self.inner.simulates()
    }

    fn request_with_simulator(
        &mut self,
        view: &PlayerView,
        legal_actions: &[Action],
        simulator: arcanum_core::Simulator,
    ) {
        self.inner
            .request_with_simulator(view, legal_actions, simulator);
        self.gate.open.set(false);
    }

    fn poll(&mut self) -> Option<usize> {
        if !self.gate.open.get() {
            return None;
        }
        let choice = self.inner.poll()?;
        self.gate.open.set(false);
        self.gate.moved.set(true);
        Some(choice)
    }

    fn cancel(&mut self) {
        self.inner.cancel();
    }
}

/// Les joueurs de la boucle, ce que la session en garde, et la barrière commune, d'après les
/// sièges de la configuration (vides : tous humains). `resume_point` : 0 pour une partie neuve,
/// la taille du journal à la reprise.
pub(super) fn seats_for(
    config: Option<&GameConfig>,
    resume_point: u64,
) -> (Vec<Box<dyn Player>>, Vec<SeatHandle>, Rc<AiGate>) {
    let gate = Rc::new(AiGate::default());
    // Spec #303 (C17) : une recherche prend la moitié des cœurs, le reste est à l'écran et au système.
    let threads =
        search_threads(std::thread::available_parallelism().map_or(1, std::num::NonZero::get));
    let count = config.map_or(1, |config| config.heroes.len().max(1));
    let (players, handles) = (0..count)
        .map(|index| {
            let seat = config
                .and_then(|config| config.seats.get(index))
                .copied()
                .unwrap_or_default();
            match seat {
                Seat::Human => {
                    let (player, human) = human_player();
                    (
                        Box::new(player) as Box<dyn Player>,
                        SeatHandle::Human(human),
                    )
                }
                Seat::Ai(ai) => (
                    Box::new(GatedAi {
                        inner: Threaded::new(ai_player_on(&ai, resume_point, threads)),
                        gate: Rc::clone(&gate),
                    }) as Box<dyn Player>,
                    SeatHandle::Ai,
                ),
            }
        })
        .unzip();
    (players, handles, gate)
}

impl GameSession {
    pub(super) fn is_human(&self, player: PlayerId) -> bool {
        matches!(
            self.seats.get(usize::from(player.0)),
            Some(SeatHandle::Human(_))
        )
    }

    pub(super) fn human_count(&self) -> usize {
        self.seats
            .iter()
            .filter(|seat| matches!(seat, SeatHandle::Human(_)))
            .count()
    }

    pub(super) fn has_ai(&self) -> bool {
        self.seats.iter().any(|seat| matches!(seat, SeatHandle::Ai))
    }

    /// La poignée humaine du joueur `player`.
    pub(super) fn human_of(&self, player: PlayerId) -> Option<&HumanHandle> {
        match self.seats.get(usize::from(player.0)) {
            Some(SeatHandle::Human(human)) => Some(human),
            _ => None,
        }
    }

    /// Le joueur qui doit décider, s'il est un ordinateur.
    pub(super) fn deciding_ai(&self) -> Option<PlayerId> {
        pending_decision(self.runner.state())
            .map(|decision| decision.player)
            .filter(|&player| !self.is_human(player))
    }

    /// L'ordinateur dont c'est le tour, partie en cours.
    pub(super) fn ai_on_turn(&self) -> Option<PlayerId> {
        if !self.has_ai() || self.phase != Phase::Playing {
            return None;
        }
        // Un défenseur en défense complète finit son tour pendant celui de l'agresseur (spec #194) :
        // seule la fin du tour du joueur dont c'est le tour compte, ou son annonce de la fin de la
        // manche, qui en tient lieu (MKUE p. 6, 3).
        let mut ended = Vec::new();
        self.runner
            .log()
            .entries()
            .iter()
            .rev()
            .find_map(|entry| match entry.event {
                Event::TurnStarted { player, .. } => Some(player),
                Event::TurnEnded { player } | Event::EndOfRoundAnnounced { player } => {
                    ended.push(player);
                    None
                }
                _ => None,
            })
            .filter(|player| !ended.contains(player) && !self.is_human(*player))
    }

    /// L'ordinateur dont c'est le tour, hors des décisions d'un humain (défense, assaut
    /// coopératif) : l'écran montre son côté et propose « Accélérer » (C12, C20).
    pub(super) fn ai_playing(&self) -> Option<PlayerId> {
        self.ai_on_turn().filter(|_| self.deciding_ai().is_some())
    }

    /// Retient le joueur humain qui décide : l'écran reste sur lui pendant les décisions de
    /// l'ordinateur (C11).
    pub(super) fn note_screen_human(&mut self) {
        if let Some(decision) = pending_decision(self.runner.state())
            && self.is_human(decision.player)
        {
            self.last_human = decision.player;
        }
    }

    /// Avant une image de la boucle : la barrière s'ouvre si les animations du coup d'avant
    /// sont finies, et le côté public de l'ordinateur qui va jouer est relevé (C15 à C18) ;
    /// « Accélérer » tombe à la fin du tour accéléré.
    pub(super) fn before_ai_frame(&mut self) {
        if self.hurried.is_some() && self.hurried != self.ai_on_turn() {
            self.hurried = None;
        }
        // Spec #313 : la pause tient la barrière fermée, aucun ordinateur ne joue.
        self.note_ai_pause();
        if self.ai_hold.is_zero() && self.ai_pause.is_none() {
            self.ai_gate.open.set(true);
            let viewer = self.screen_player();
            self.ai_before = self.deciding_ai().and_then(|ai| {
                view(self.runner.state(), viewer)
                    .opponents
                    .into_iter()
                    .find(|opponent| opponent.player == ai)
            });
        }
    }

    /// Après une image : le coup de l'ordinateur qui vient d'être joué, à animer.
    pub(super) fn after_ai_frame(&mut self) {
        if self.ai_gate.moved.take() {
            self.ai_waiting = Duration::ZERO;
            self.ai_moved = true;
        }
        if self.phase != Phase::Playing {
            self.ai_hold = Duration::ZERO;
            self.hurried = None;
        }
        self.note_screen_human();
    }

    /// Après le relevé du trajet et des ennemis vaincus : les animations du coup que
    /// l'ordinateur vient de jouer, et le temps que son coup suivant attend (C14 à C20).
    /// `departure_before` : le numéro du dernier départ des ennemis avant l'image.
    pub(super) fn record_ai_move(&mut self, departure_before: Option<u64>) {
        if !std::mem::take(&mut self.ai_moved) {
            return;
        }
        let before = self.ai_before.take();
        let departure = self
            .departure
            .last()
            .map(|(id, enemies)| (id, enemies.len()))
            .filter(|(id, _)| Some(*id) != departure_before);
        let quiet = self.hurried.is_some() || self.phase != Phase::Playing;
        if quiet {
            // C20 : accéléré, ni trajet ni départ animé.
            self.ai_quiet_departure = departure.map(|(id, _)| id);
            self.ai_hold = Duration::ZERO;
            return;
        }
        let Some(before) = before else {
            self.ai_hold = Duration::ZERO;
            return;
        };
        let mover = before.player;
        let viewer = self.screen_player();
        let Some(after) = view(self.runner.state(), viewer)
            .opponents
            .into_iter()
            .find(|opponent| opponent.player == mover)
        else {
            self.ai_hold = Duration::ZERO;
            return;
        };
        let path = self.last_decision_walk(mover);
        let animations = crate::ai_move_animations(
            &before,
            &after,
            path.len().saturating_sub(1),
            departure.map_or(0, |(_, count)| count),
            self.ai_pace,
        );
        self.ai_hold = crate::ai_animations_end(&animations).mul_f64(self.ai_slow_motion);
        if animations.is_empty() {
            return;
        }
        let walk = (path.len() > 1).then(|| {
            self.walk_count += 1;
            self.walk = Some((self.walk_count, path));
            self.walk_count
        });
        self.ai_move_count += 1;
        self.ai_move = Some(crate::AiMoveRecord {
            id: self.ai_move_count,
            player: mover,
            animations,
            walk,
            departure: departure.map(|(id, _)| id),
            factor: self.ai_pace.factor(),
        });
    }

    /// Le trajet de la figurine de `mover` pendant la dernière décision, de sa case de départ à
    /// sa case d'arrivée (vide sans déplacement).
    fn last_decision_walk(&self, mover: PlayerId) -> Vec<Hex> {
        let entries = self.runner.log().entries();
        let Some(last) = entries.last().map(|entry| entry.decision) else {
            return Vec::new();
        };
        let mut path = Vec::new();
        for entry in entries.iter().filter(|entry| entry.decision == last) {
            if let Event::HeroMoved {
                player, from, to, ..
            } = entry.event
                && player == mover
            {
                if path.is_empty() {
                    path.push(from);
                }
                path.push(to);
            }
        }
        path
    }

    /// Spec #200 (C19) : la préférence « Animations » et la vitesse de l'ordinateur.
    pub fn with_ai_pace(mut self, pace: crate::AiPace) -> Self {
        self.set_ai_pace(pace);
        self
    }

    /// Spec #200 (C19) : change la préférence « Animations » ou la vitesse de l'ordinateur.
    pub fn set_ai_pace(&mut self, pace: crate::AiPace) {
        self.ai_pace = pace;
        // Spec #313 (C15) : décochée, la pause en cours se termine comme par « Suivant ».
        if !pace.pause {
            self.ai_pause = None;
        }
    }

    /// Issue #311 : la cadence de l'ordinateur ralentie comme le dessin de ses animations
    /// (`ARCANUM_ANIMATION_SCALE`, captures sous Xvfb).
    pub fn with_ai_slow_motion(mut self, scale: f64) -> Self {
        self.set_ai_slow_motion(scale);
        self
    }

    pub fn set_ai_slow_motion(&mut self, scale: f64) {
        self.ai_slow_motion = scale;
    }

    /// Spec #313 : l'ordinateur dont la pause de fin de tour est en cours.
    pub fn ai_pause(&self) -> Option<PlayerId> {
        self.ai_pause
    }

    /// Spec #313 (C10) : pendant la pause, seuls « Suivant », le Menu, la caméra et les fenêtres
    /// de consultation agissent, comme pendant une décision de l'ordinateur.
    pub(super) fn blocked_by_ai_pause(&self, command: Command) -> bool {
        self.ai_pause.is_some()
            && !matches!(
                command,
                Command::EndAiPause
                    | Command::RevealHand
                    | Command::Save
                    | Command::OpenLoad
                    | Command::Load(_)
                    | Command::CloseLoad
                    | Command::OpenNewGame
                    | Command::OpenAbout
                    | Command::CloseAbout
                    | Command::OpenPreferences
                    | Command::ClosePreferences
                    | Command::OpenScores
                    | Command::CloseScores
                    | Command::Quit
                    | Command::Recenter
                    | Command::ToggleFullscreen
                    | Command::OpenOffers
                    | Command::ToggleRecruitPlace(_)
                    | Command::CloseRecruitPlace
                    | Command::CloseOffers
                    | Command::CloseDiscard
                    | Command::OpenPlayerDiscard(_)
                    | Command::OpenPreviousTurn(_)
                    | Command::ClosePreviousTurn
            )
    }

    /// Spec #313 (C7, C9, C11) : la pause commence, préférence cochée, quand un ordinateur a
    /// fini toute sa fin de tour (son `TurnEnded`, puis le tour suivant de quiconque, la fin de
    /// la manche ou de la partie) et que les animations de son dernier coup sont finies. Un tour
    /// passé n'a pas de `TurnEnded` ; la fin de tour d'un ordinateur pendant le tour d'un autre
    /// (défense complète, spec #194 ; assaut coopératif, spec #197) ne donne pas de pause (L3).
    pub(super) fn note_ai_pause(&mut self) {
        let entries = self.runner.log().entries();
        if !self.ai_pace.pause {
            self.ai_pause_scanned = entries.len();
            return;
        }
        if self.ai_pause.is_some() || !self.ai_hold.is_zero() {
            return;
        }
        let start = self.ai_pause_scanned.min(entries.len());
        let mut ended = None;
        for (index, entry) in entries.iter().enumerate().skip(start) {
            match entry.event {
                // L4 (MKUE p. 6, 3) : à plusieurs, l'annonce de la fin de la manche tient lieu de
                // tour.
                Event::TurnEnded { player } | Event::EndOfRoundAnnounced { player }
                    if !self.is_human(player) && on_turn_at(entries, index) == Some(player) =>
                {
                    ended = Some(player);
                }
                Event::TurnStarted { .. }
                | Event::ExtraTurnStarted { .. }
                | Event::RoundEnded { .. }
                | Event::GameEnded { .. } => {
                    self.ai_pause_scanned = index + 1;
                    if let Some(player) = ended {
                        self.ai_pause = Some(player);
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    /// Spec #200 (C15 à C19) : les animations du dernier coup animé de l'ordinateur.
    pub fn ai_move(&self) -> Option<&crate::AiMoveRecord> {
        self.ai_move.as_ref()
    }

    /// Spec #200 (C14) : le temps qui reste avant que l'ordinateur joue son coup suivant, pour
    /// laisser finir les animations du précédent.
    pub fn ai_hold(&self) -> Duration {
        self.ai_hold
    }

    /// Le temps passé depuis l'image précédente, pour les animations de l'ordinateur et son
    /// attente (C22).
    pub(super) fn advance_ai_time(&mut self, elapsed: Duration) {
        if self.ai_hold.is_zero() && self.deciding_ai().is_some() {
            self.ai_waiting += elapsed;
        }
        self.ai_hold = self.ai_hold.saturating_sub(elapsed);
    }

    /// Spec #200 (C20, C22) : la barre d'action pendant une décision de l'ordinateur.
    pub(super) fn ai_banner(&self, view: &PlayerView, catalog: &Catalog) -> Option<AiBanner> {
        let deciding = self.deciding_ai().filter(|_| self.phase == Phase::Playing);
        let playing = self.ai_playing();
        if deciding.is_none() && playing.is_none() {
            return None;
        }
        let thinking = deciding
            .filter(|_| self.ai_hold.is_zero() && self.ai_waiting >= THINKING_DELAY)
            .map(|ai| catalog.format("ai.thinking", &[("name", &display_name(view, ai, catalog))]));
        let hurry = playing.map(|_| Button {
            label: catalog.text("ai.hurry"),
            command: Command::HurryAi,
            shortcut: shortcut_label(Shortcut::RevealHand, catalog),
        });
        (thinking.is_some() || hurry.is_some()).then_some(AiBanner { thinking, hurry })
    }

    /// C20 : « Accélérer » pendant le tour de l'ordinateur.
    pub(super) fn hurry_ai(&mut self) {
        if let Some(player) = self.ai_playing() {
            self.hurried = Some(player);
            self.ai_hold = Duration::ZERO;
        }
    }

    /// Spec #200 (C12) : le joueur dont les panneaux montrent le côté : l'ordinateur dont c'est
    /// le tour, sauf pendant une décision d'un humain, sinon le joueur de l'écran.
    pub fn shown_player(&self) -> PlayerId {
        // Spec #313 (C7) : pendant sa pause, l'ordinateur qui vient de jouer.
        self.ai_pause
            .or_else(|| self.ai_playing())
            .unwrap_or_else(|| self.screen_player())
    }

    /// C23 (MKUE p. 5, *Reverting*) : avec un ordinateur, le retour en arrière n'est possible que
    /// pendant la décision d'un humain, et seulement sur une décision humaine : jamais sur celle
    /// de l'ordinateur.
    pub(super) fn ai_undo_status(&self, status: UndoStatus) -> UndoStatus {
        if !self.has_ai() || status != UndoStatus::Possible {
            return status;
        }
        let human_decides = self.deciding_ai().is_none();
        let human_last = self
            .runner
            .undo_deciders()
            .first()
            .is_some_and(|&player| self.is_human(player));
        if human_decides && human_last {
            UndoStatus::Possible
        } else {
            UndoStatus::NothingSinceTurnStart
        }
    }
}

/// Spec #313 (L3) : le joueur dont c'était le tour à cette place du journal.
fn on_turn_at(entries: &[arcanum_core::LoggedEvent], index: usize) -> Option<PlayerId> {
    entries[..index]
        .iter()
        .rev()
        .find_map(|entry| match entry.event {
            Event::TurnStarted { player, .. } | Event::ExtraTurnStarted { player } => Some(player),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use arcanum_core::{GameState, Hero, Scenario, Simulator, apply, legal_actions, new_game};

    use super::*;

    /// Un joueur qui simule : il compte les simulateurs reçus et joue la première action.
    struct Simulating {
        simulators: Arc<AtomicUsize>,
        answer: Option<usize>,
    }

    impl Player for Simulating {
        fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {
            self.answer = Some(0);
        }

        fn poll(&mut self) -> Option<usize> {
            self.answer.take()
        }

        fn simulates(&self) -> bool {
            true
        }

        fn request_with_simulator(
            &mut self,
            _view: &PlayerView,
            _legal_actions: &[Action],
            _simulator: Simulator,
        ) {
            self.simulators.fetch_add(1, Ordering::SeqCst);
            self.answer = Some(0);
        }
    }

    // Spec #201, C8 — `GatedAi` transmet le simulateur à son fil, derrière la barrière.
    #[test]
    fn gated_ai_forwards_simulator() {
        let simulators = Arc::new(AtomicUsize::new(0));
        let gate = Rc::new(AiGate::default());
        let mut gated = GatedAi {
            inner: Threaded::new(Box::new(Simulating {
                simulators: Arc::clone(&simulators),
                answer: None,
            })),
            gate: Rc::clone(&gate),
        };
        assert!(gated.simulates());
        let config = GameConfig::solo(2, Scenario::sandbox(), Hero::Tovak);
        let state = new_game(&config, &mut config.rngs())
            .iter()
            .fold(GameState::default(), apply);
        let player = PlayerId::SOLO;
        let simulator = Simulator::new(&state).expect("décision");
        gated.request_with_simulator(
            &view(&state, player),
            &legal_actions(&state, player),
            simulator,
        );
        gate.open.set(true);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut choice = None;
        while choice.is_none() && std::time::Instant::now() < deadline {
            choice = gated.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(choice, Some(0));
        assert_eq!(simulators.load(Ordering::SeqCst), 1);
    }
}
