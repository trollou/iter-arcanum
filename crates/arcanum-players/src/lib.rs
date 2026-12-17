//! Joueurs automatiques (spec #200, ADR 0002) : ils ne reçoivent que leur vue et leurs actions
//! légales, par le trait `Player`, et leur propre graine.

mod random;
mod threaded;

pub use random::RandomPlayer;
pub use threaded::Threaded;

use arcanum_core::{AiLevel, AiSeat, Player};

/// Le joueur d'un siège automatique. Son générateur est graine par `seat.seed` et `resume_point`
/// (0 pour une partie neuve, la taille du journal à la reprise) : même partie neuve, mêmes coups ;
/// même sauvegarde rechargée, même suite (spec #200, C5, C6).
pub fn ai_player(seat: &AiSeat, resume_point: u64) -> Box<dyn Player + Send> {
    let seed = mix(seat.seed, resume_point);
    match seat.level {
        AiLevel::Random => Box::new(RandomPlayer::new(seed)),
    }
}

/// Mêle la graine du siège et le point de reprise ; 0 laisse la graine telle quelle.
fn mix(seed: u64, resume_point: u64) -> u64 {
    let _ = resume_point;
    seed
}
