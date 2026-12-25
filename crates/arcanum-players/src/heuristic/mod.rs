//! Spec #201 : le joueur heuristique des niveaux Facile et Normal. Il ne lit que sa vue et le
//! simulateur scellé (ADR 0011), jamais l'état de la partie.

mod assault;
mod estimate;
mod fight;
mod goals;
mod note;
mod params;
mod plan;
mod prospect;
mod rules;

pub use fight::{FightRules, Foe, KEEP, Outlook, Resources, Stakes, outlook};
pub use goals::threshold_outcome;
pub use note::{card_value, distance, note, outcome_fame, turn_end_note};
pub use params::{
    AiParams, AiParamsError, CardValues, EnemyValue, FrontierParams, GoalParams, NoteParams,
    PlannerParams, RallyParams, RuleParams,
};
pub use plan::{End, Line, Plan, frontier_value, plan, plan_lines, plan_moves, plan_until};
pub use prospect::prospect;
pub use rules::{Ruling, rule};

use arcanum_core::{Action, Player, PlayerView, Simulator};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::grouping::group_actions;

/// Le joueur heuristique. Il ne garde rien d'une décision à l'autre, sauf son générateur (bruit
/// de Facile) : une sauvegarde rechargée rejoue la même suite.
pub struct HeuristicPlayer {
    params: AiParams,
    rng: ChaCha8Rng,
    choice: Option<usize>,
    turn: (u32, u32),
}

impl HeuristicPlayer {
    pub fn new(seed: u64, params: AiParams) -> Self {
        Self {
            params,
            rng: ChaCha8Rng::seed_from_u64(seed),
            choice: None,
            turn: (0, 0),
        }
    }

    /// Ses paramètres.
    pub fn params(&self) -> &AiParams {
        &self.params
    }

    /// Sans simulateur : le premier choix regroupé.
    fn first_choice(view: &PlayerView, legal_actions: &[Action]) -> Option<usize> {
        group_actions(view, legal_actions)
            .first()
            .map(|group| group.representative)
    }
}

impl Player for HeuristicPlayer {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        self.choice = Self::first_choice(view, legal_actions);
    }

    fn poll(&mut self) -> Option<usize> {
        self.choice.take()
    }

    fn simulates(&self) -> bool {
        true
    }

    fn request_with_simulator(
        &mut self,
        view: &PlayerView,
        legal_actions: &[Action],
        simulator: Simulator,
    ) {
        if self.params.goals.others < 1.0
            && self.turn != (view.round, view.turn)
            && view.figure.is_some()
        {
            self.turn = (view.round, view.turn);
            self.params.goals.aim = goals::choose_aim(view, &self.params, self.params.goals.aim);
        }
        self.choice = Some(match rule(view, legal_actions, &self.params) {
            Ruling::Play(index) => index,
            Ruling::Plan { forbidden } => {
                plan_until(
                    simulator.root(),
                    &self.params,
                    &mut self.rng,
                    &forbidden,
                    simulator.interrupt(),
                )
                .choice
            }
        });
    }
}
