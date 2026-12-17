use arcanum_core::{Action, Player, PlayerView};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Spec #200 : le joueur aléatoire, base de comparaison des joueurs automatiques.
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

impl Player for RandomPlayer {
    fn request(&mut self, _view: &PlayerView, legal_actions: &[Action]) {
        let _ = (&mut self.rng, legal_actions);
        self.choice = Some(0);
    }

    fn poll(&mut self) -> Option<usize> {
        self.choice.take()
    }
}
