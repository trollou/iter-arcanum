//! Spec #200 : les sièges de la session (humains ou ordinateur), la cadence des coups de
//! l'ordinateur (C14), « Accélérer » (C20) et le retour en arrière par-dessus ses réponses (C23).

use std::cell::Cell;
use std::rc::Rc;

use arcanum_core::{Action, Player, Seat};

use crate::AiBanner;
use arcanum_players::{Threaded, ai_player};

use super::*;

/// Durée du vol d'une carte jouée à vitesse Normale (spec #98).
const CARD_FLIGHT: Duration = Duration::from_millis(350);

/// Durée d'un pas de la figurine (spec 075).
const WALK_STEP: Duration = Duration::from_millis(150);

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

    fn poll(&mut self) -> Option<usize> {
        if !self.gate.open.get() {
            return None;
        }
        let choice = self.inner.poll()?;
        self.gate.open.set(false);
        self.gate.moved.set(true);
        Some(choice)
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
                        inner: Threaded::new(ai_player(&ai, resume_point)),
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
        self.runner
            .log()
            .entries()
            .iter()
            .rev()
            .find_map(|entry| match entry.event {
                Event::TurnStarted { player, .. } => Some(Some(player)),
                Event::TurnEnded { .. } => Some(None),
                _ => None,
            })
            .flatten()
            .filter(|&player| !self.is_human(player))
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
    /// sont finies ; « Accélérer » tombe à la fin du tour accéléré.
    pub(super) fn before_ai_frame(&mut self) {
        if self.hurried.is_some() && self.hurried != self.ai_on_turn() {
            self.hurried = None;
        }
        if self.ai_hold.is_zero() {
            self.ai_gate.open.set(true);
        }
    }

    /// Après une image : la durée des animations du coup de l'ordinateur qui vient d'être joué.
    pub(super) fn after_ai_frame(&mut self) {
        if self.ai_gate.moved.take() {
            self.ai_waiting = Duration::ZERO;
            self.ai_hold = if self.hurried.is_some() {
                Duration::ZERO
            } else {
                self.last_move_animations()
            };
        }
        if self.phase != Phase::Playing {
            self.ai_hold = Duration::ZERO;
            self.hurried = None;
        }
        self.note_screen_human();
    }

    /// C14 : les animations du dernier coup au journal (vols de cartes, pas de la figurine).
    fn last_move_animations(&self) -> Duration {
        let Some(mover) = self
            .runner
            .decision_log()
            .entries()
            .last()
            .map(|record| record.player)
        else {
            return Duration::ZERO;
        };
        let entries = self.runner.log().entries();
        let Some(last) = entries.last().map(|entry| entry.decision) else {
            return Duration::ZERO;
        };
        entries
            .iter()
            .rev()
            .take_while(|entry| entry.decision == last)
            .map(|entry| match entry.event {
                Event::CardPlayed { player, .. } if player == mover => CARD_FLIGHT,
                Event::HeroMoved { player, .. } if player == mover => WALK_STEP,
                _ => Duration::ZERO,
            })
            .sum()
    }

    /// Spec #200 (C19) : la préférence « Animations » et la vitesse de l'ordinateur.
    pub fn with_ai_pace(mut self, pace: crate::AiPace) -> Self {
        self.set_ai_pace(pace);
        self
    }

    /// Spec #200 (C19) : change la préférence « Animations » ou la vitesse de l'ordinateur.
    pub fn set_ai_pace(&mut self, pace: crate::AiPace) {
        self.ai_pace = pace;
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
        let on_turn = self.ai_on_turn();
        if deciding.is_none() && on_turn.is_none() {
            return None;
        }
        let thinking = deciding
            .filter(|_| self.ai_hold.is_zero() && self.ai_waiting >= THINKING_DELAY)
            .map(|ai| catalog.format("ai.thinking", &[("name", &display_name(view, ai, catalog))]));
        let hurry = on_turn.map(|_| Button {
            label: catalog.text("ai.hurry"),
            command: Command::HurryAi,
            shortcut: shortcut_label(Shortcut::RevealHand, catalog),
        });
        (thinking.is_some() || hurry.is_some()).then_some(AiBanner { thinking, hurry })
    }

    /// C20 : « Accélérer » pendant le tour de l'ordinateur.
    pub(super) fn hurry_ai(&mut self) {
        if let Some(player) = self.ai_on_turn() {
            self.hurried = Some(player);
            self.ai_hold = Duration::ZERO;
        }
    }

    /// Spec #200 (C12) : le joueur dont les panneaux montrent le côté : l'ordinateur dont c'est
    /// le tour, sinon le joueur de l'écran.
    pub fn shown_player(&self) -> PlayerId {
        self.ai_on_turn().unwrap_or_else(|| self.screen_player())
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
