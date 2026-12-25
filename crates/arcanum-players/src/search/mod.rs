//! Spec #303 : le joueur des niveaux Difficile et Expert, une recherche entre stratégies. Au premier
//! coup d'un segment de tour (entre deux points de non-retour), les meilleures suites de Normal et de
//! ses variantes sont jouées sur les mêmes états tirés (spec #302), puis poursuivies par le planificateur
//! pour tous les joueurs ; la meilleure moyenne gagne. Il ne lit que sa vue, le simulateur scellé et ces
//! états tirés (ADR 0011).

mod params;
mod rollout;

pub use params::{SearchParams, SearchParamsError, Strategy};
pub use rollout::policy_moves;

use arcanum_core::{Action, Player, PlayerView, Simulator};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::heuristic::AiParams;

/// Ce que la recherche a fait depuis le début : pour les tests et les mesures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchStats {
    pub searches: usize,
    /// Les recherches qui ont préféré une autre suite que celle de Normal.
    pub overruled: usize,
    pub rollouts: usize,
}

/// Les fils d'une recherche à l'écran : la moitié des cœurs, un au moins et quatre au plus (D5).
pub fn search_threads(cores: usize) -> usize {
    let _ = cores;
    todo!()
}

/// La suite retenue, d'après les notes de chacune sur les mêmes tirages ; la première est celle de Normal.
/// Une suite jouée moins longtemps que les autres (écartée en route) ne gagne pas.
pub fn preferred(values: &[Vec<f64>], margin: f64) -> usize {
    let _ = (values, margin);
    todo!()
}

pub struct SearchPlayer {
    normal: AiParams,
    params: SearchParams,
    threads: usize,
    rng: ChaCha8Rng,
    choice: Option<usize>,
    stats: SearchStats,
}

impl SearchPlayer {
    /// `normal` : les poids, et le juge des simulations ; `threads` : les fils d'une recherche, qui ne
    /// changent pas son choix (C4).
    pub fn new(seed: u64, normal: AiParams, params: SearchParams, threads: usize) -> Self {
        Self {
            normal,
            params,
            threads: threads.max(1),
            rng: ChaCha8Rng::seed_from_u64(seed),
            choice: None,
            stats: SearchStats::default(),
        }
    }

    pub fn stats(&self) -> SearchStats {
        self.stats
    }
}

impl Player for SearchPlayer {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {
        self.choice = Some(0);
    }

    fn poll(&mut self) -> Option<usize> {
        self.choice.take()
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
        let _ = (&self.normal, &self.params, self.threads, &self.rng);
        todo!()
    }
}
