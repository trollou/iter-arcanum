//! Le vol de la carte jouée, de sa place dans la main à sa miniature de la zone de jeu (spec #98,
//! C10 à C12, L2) : fonctions pures, l'écran ne fait que dessiner.

use arcanum_core::CardId;
use eframe::egui::Rect;

/// Durée du vol, fois `ARCANUM_ANIMATION_SCALE` (spec #98, Q2).
pub const CARD_FLIGHT_SECONDS: f64 = 0.35;

/// Spec #277 (C31) : écart entre deux Blessures qui volent vers la main, fois
/// `ARCANUM_ANIMATION_SCALE`.
pub const WOUND_FLIGHT_STAGGER: f64 = 0.12;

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
    played_before: &[CardId],
    played_now: &[CardId],
    hand_before: &[(CardId, Rect)],
    animations: bool,
    now: f64,
) -> Option<CardFlight> {
    // Une carte de plus : la dernière ligne (L3, deux cartes en une action : seule la dernière
    // vole). Une répétition d'Effet maximum n'ajoute pas de ligne (C12).
    if !animations || played_now.len() <= played_before.len() {
        return None;
    }
    let card = *played_now.last()?;
    let &(_, from) = hand_before.iter().find(|(held, _)| *held == card)?;
    Some(CardFlight {
        card,
        from,
        start: now,
    })
}

/// Où en est le vol à `now`, de 0 à 1, ralenti à l'arrivée ; `None` une fois arrivé.
pub fn flight_progress(flight: &CardFlight, now: f64, scale: f64) -> Option<f32> {
    let duration = CARD_FLIGHT_SECONDS * scale;
    let elapsed = (now - flight.start).max(0.0);
    // L'heure d'egui s'additionne en flottants : un millionième de seconde près.
    if elapsed + 1e-6 >= duration {
        return None;
    }
    // Ralenti à l'arrivée : cubique sortante.
    let t = (elapsed / duration) as f32;
    Some(1.0 - (1.0 - t).powi(3))
}

/// Spec #277 (C31) : les Blessures entrées en main entre `hand_before` et `hand_now` volent de la
/// carte de l'ennemi qui a frappé (`from`) à leur place dans la main, l'une après l'autre ; rien
/// sans animations (L7).
pub fn wound_flights(
    hand_before: &[CardId],
    hand_now: &[CardId],
    from: Rect,
    animations: bool,
    now: f64,
) -> Vec<CardFlight> {
    if !animations {
        return Vec::new();
    }
    hand_now
        .iter()
        .filter(|card| card.card().is_wound() && !hand_before.contains(card))
        .enumerate()
        .map(|(rank, &card)| CardFlight {
            card,
            from,
            start: now + WOUND_FLIGHT_STAGGER * rank as f64,
        })
        .collect()
}
