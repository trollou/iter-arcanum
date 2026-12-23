//! Effets contre les autres joueurs (spec #206) : ceux en place contre le joueur, la Blessure que
//! coûterait un mana, les réponses à un sort, ce que les autres lui ont fait.

use super::*;

/// La section « Effets contre vous » (C58), sous les compétences du joueur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RivalEffects {
    pub title: String,
    pub lines: Vec<RivalEffectLine>,
}

/// « Source gelée de Max », ce que l'effet change pour le joueur, et le texte de la compétence ou
/// du sort en infobulle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RivalEffectLine {
    pub text: String,
    pub effect: String,
    pub tooltip: String,
}

/// La fenêtre de la victime (C61) ou du lanceur (C62).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RivalWindow {
    pub title: String,
    pub hands: Vec<ShownHandView>,
    /// Les cartes à défausser ou à voler, ou les unités à épuiser, chacune avec son bouton.
    pub cards: Vec<OfferCardView>,
    /// Les cristaux perdus à prendre.
    pub crystals: Vec<TokenButton>,
    /// « Aucun », ou « Fermer » quand il n'y a que des mains à voir ; rien pour la victime.
    pub decline: Option<Button>,
}

/// Une main montrée par Lecture d'esprit : la phrase, puis les cartes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownHandView {
    pub text: String,
    pub cards: Vec<OfferCardView>,
}

/// « Depuis votre dernier tour » (C63), une ligne par effet subi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SufferedNote {
    pub title: String,
    pub lines: Vec<String>,
}
