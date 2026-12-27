//! Spec #201 : le joueur heuristique des niveaux Facile et Normal. Il ne lit que sa vue et le
//! simulateur scellé (ADR 0011), jamais l'état de la partie.

mod assault;
mod estimate;
pub mod essai;
mod fight;
mod goals;
mod note;
mod params;
mod plan;
mod prospect;
mod rules;

pub use fight::{FightRules, Foe, Outlook, Resources, Stakes, outlook};
pub use goals::{own_share_outcome, threshold_outcome};
pub use note::{card_value, distance, note, outcome_fame, turn_end_note};
pub use params::{
    AiParams, AiParamsError, CardValues, EnemyValue, FrontierParams, GoalParams, NoteParams,
    PlannerParams, RallyParams, RuleParams,
};
pub use plan::{End, Line, Plan, frontier_value, plan, plan_lines, plan_moves, plan_until};
pub use prospect::prospect;
pub use rules::{Ruling, rule, rule_from};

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
    /// Essai #387 : la suite choisie au coup précédent, son état attendu et sa valeur.
    kept: Option<(arcanum_core::SimNode, std::collections::VecDeque<Action>, f64)>,
}

impl HeuristicPlayer {
    pub fn new(seed: u64, params: AiParams) -> Self {
        Self {
            params,
            rng: ChaCha8Rng::seed_from_u64(seed),
            choice: None,
            kept: None,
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
        self.choice = Some(
            match rule_from(simulator.root(), view, legal_actions, &self.params) {
                Ruling::Play(index) => index,
                Ruling::Plan { forbidden } => {
                    let params = self.params.clone();
                    let verified = essai::on("EX_VERIF")
                        .then(|| {
                            essai::verified_choice(
                                &mut self.kept,
                                &simulator,
                                legal_actions,
                                &params,
                                &forbidden,
                            )
                        })
                        .flatten();
                    if let Some(index) = verified {
                        index
                    } else if essai::on("EX_KEEP") {
                        essai::keep_line(
                            &mut self.kept,
                            &simulator,
                            legal_actions,
                            &params,
                            &mut self.rng,
                            &forbidden,
                        )
                    } else {
                        plan_until(
                            simulator.root(),
                            &params,
                            &mut self.rng,
                            &forbidden,
                            simulator.interrupt(),
                        )
                        .choice
                    }
                }
            },
        );
    }
}
