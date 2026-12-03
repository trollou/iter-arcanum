//! Le vol de la carte jouée, de sa place dans la main à sa miniature de la zone de jeu (spec #98,
//! C10 à C12, L2) : fonctions pures, l'écran ne fait que dessiner.

use arcanum_core::CardId;
use eframe::egui::Rect;

/// Durée du vol, fois `ARCANUM_ANIMATION_SCALE` (spec #98, Q2).
pub const CARD_FLIGHT_SECONDS: f64 = 0.35;

/// Une carte en vol : d'où elle part et quand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardFlight {
    pub card: CardId,
    pub from: Rect,
    pub start: f64,
}

/// Le vol à lancer quand la zone de jeu passe de `played_before` à `played_now` : la dernière
/// carte entrée, si elle était dans la main à l'image d'avant (`hand_before`, sa place) et que
/// les animations sont actives (spec #5).
pub fn card_flight(
    _played_before: &[CardId],
    _played_now: &[CardId],
    _hand_before: &[(CardId, Rect)],
    _animations: bool,
    _now: f64,
) -> Option<CardFlight> {
    todo!()
}

/// Où en est le vol à `now`, de 0 à 1, ralenti à l'arrivée ; `None` une fois arrivé.
pub fn flight_progress(_flight: &CardFlight, _now: f64, _scale: f64) -> Option<f32> {
    todo!()
}
