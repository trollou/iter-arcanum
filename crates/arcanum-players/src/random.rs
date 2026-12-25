use arcanum_core::{Action, Player, PlayerView};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::grouping::group_actions;

/// Spec #200 : le joueur aléatoire, base de comparaison des joueurs automatiques. Il tire
/// uniformément parmi les représentants des choix regroupés (spec #300, D2), sauf les fins de tour
/// et l'annonce de fin de manche tant qu'il reste autre chose à faire (C4) : sans cet écart, il
/// finirait ses tours sans jouer.
pub struct RandomPlayer {
    rng: ChaCha8Rng,
    choice: Option<usize>,
}

impl RandomPlayer {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
            choice: None,
        }
    }
}

/// MKUE p. 6, 3 : l'annonce de la fin de la manche tient lieu de tour.
pub(crate) fn ends_turn(action: &Action) -> bool {
    matches!(action, Action::EndTurn { .. } | Action::AnnounceEndOfRound)
}

impl Player for RandomPlayer {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        let choices: Vec<usize> = group_actions(view, legal_actions)
            .into_iter()
            .map(|group| group.representative)
            .collect();
        let busy: Vec<usize> = choices
            .iter()
            .copied()
            .filter(|&i| !ends_turn(&legal_actions[i]))
            .collect();
        self.choice = if busy.is_empty() {
            (!choices.is_empty()).then(|| choices[self.rng.random_range(0..choices.len())])
        } else {
            Some(busy[self.rng.random_range(0..busy.len())])
        };
    }

    fn poll(&mut self) -> Option<usize> {
        self.choice.take()
    }
}
