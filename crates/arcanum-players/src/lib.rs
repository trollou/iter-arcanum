//! Joueurs automatiques (spec #200, ADR 0002) : ils ne reçoivent que leur vue et leurs actions
//! légales, par le trait `Player`, et leur propre graine.

pub mod arena;
pub mod grouping;
pub mod heuristic;
pub mod oracle;
mod random;
pub mod search;
mod threaded;

pub use random::RandomPlayer;
pub use threaded::Threaded;

use arcanum_core::{AiLevel, AiSeat, Player};
use heuristic::{AiParams, HeuristicPlayer};
use search::{Campaign, SearchParams, SearchPlayer};

/// Le joueur d'un siège automatique. Son générateur est graine par `seat.seed` et `resume_point`
/// (0 pour une partie neuve, la taille du journal à la reprise) : même partie neuve, mêmes coups ;
/// même sauvegarde rechargée, même suite (spec #200, C5, C6).
pub fn ai_player(seat: &AiSeat, resume_point: u64) -> Box<dyn Player + Send> {
    ai_player_on(seat, resume_point, 1)
}

/// Spec #303 (C17) : le même joueur, dont chaque recherche prend `threads` fils ; ses coups n'en
/// dépendent pas (C4).
pub fn ai_player_on(seat: &AiSeat, resume_point: u64, threads: usize) -> Box<dyn Player + Send> {
    let seed = mix(seat.seed, resume_point);
    match seat.level {
        AiLevel::Random => Box::new(RandomPlayer::new(seed)),
        AiLevel::Easy | AiLevel::Normal => match AiParams::embedded(seat.level) {
            Some(params) => heuristic_player(seat, resume_point, params),
            None => Box::new(RandomPlayer::new(seed)),
        },
        AiLevel::Hard | AiLevel::Expert => match SearchParams::embedded(seat.level) {
            Some(params) => search_player(seat, resume_point, params, threads),
            None => Box::new(RandomPlayer::new(seed)),
        },
    }
}

/// Issue #371 : le joueur qui cherche d'un siège, avec ces paramètres (l'arène, `--params`) ; les
/// poids restent ceux de Normal et de la campagne (spec #358), et la graine celle d'`ai_player`.
pub fn search_player(
    seat: &AiSeat,
    resume_point: u64,
    params: SearchParams,
    threads: usize,
) -> Box<dyn Player + Send> {
    match AiParams::embedded(AiLevel::Normal) {
        Some(mut normal) => Box::new({
            for (name, &value) in &params.weights {
                *normal.weight_mut(name).expect("poids connu") = value;
            }
            SearchPlayer::new(mix(seat.seed, resume_point), normal, params, threads)
                .with_campaign(Campaign::embedded())
        }),
        None => Box::new(RandomPlayer::new(mix(seat.seed, resume_point))),
    }
}

/// Spec #201 : le joueur heuristique d'un siège, avec ces paramètres (l'arène, `--params`) ; même
/// graine que `ai_player`.
pub fn heuristic_player(
    seat: &AiSeat,
    resume_point: u64,
    params: AiParams,
) -> Box<dyn Player + Send> {
    Box::new(HeuristicPlayer::new(mix(seat.seed, resume_point), params))
}

/// Mêle la graine du siège et le point de reprise ; 0 laisse la graine telle quelle. Formule
/// fixe : une sauvegarde rechargée retrouve la même suite d'une version à l'autre.
fn mix(seed: u64, resume_point: u64) -> u64 {
    seed ^ resume_point.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// Spec #200 (C27) : la graine du siège automatique `index`, tirée de la graine de la partie et
/// de sa place : même graine de partie, mêmes sièges, même partie jouée par l'ordinateur.
/// Formule fixe (celle de l'essai de faisabilité) : `10 × graine + place`, sans débordement.
/// Partagée par l'écran de nouvelle partie et l'arène (spec #299).
pub fn ai_seed(game_seed: u64, index: usize) -> u64 {
    game_seed
        .wrapping_mul(10)
        .wrapping_add(u64::try_from(index).unwrap_or(u64::MAX))
}
