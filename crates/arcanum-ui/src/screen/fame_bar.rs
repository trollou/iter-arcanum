//! Barre de Gloire sous le portrait du héros (spec #102) : progression vers le niveau suivant, ce
//! qu'il apporte, et la table des dix niveaux en infobulle.

use arcanum_core::PlayerView;
use arcanum_i18n::Catalog;

/// La barre de Gloire du panneau latéral (spec #102).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FameBar {
    /// Gloire gagnée depuis le seuil du niveau de la barre…
    pub gained: u32,
    /// … sur l'écart jusqu'au seuil suivant ; au niveau 10, `gained == span` (barre pleine, C2).
    pub span: u32,
    /// Une ligne franchie pendant ce tour : barre jaune pleine, remplissage blanc doré (Q1, C3).
    pub pending: bool,
    /// « Niveau 3 : armure 3, un jeton de commandement de plus », absente au niveau 10 (C4).
    pub next_level: Option<String>,
    /// « Progression du héros », titre de l'infobulle (C5).
    pub title: String,
    /// « (niveau actuel) », après la ligne marquée (C5).
    pub current_note: String,
    /// Les dix niveaux, dans l'ordre (C5).
    pub table: Vec<LevelRow>,
}

impl FameBar {
    /// Part remplie, entre 0 et 1.
    pub fn fraction(&self) -> f32 {
        0.0
    }
}

/// Une ligne de la table des niveaux.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelRow {
    pub text: String,
    /// Le niveau actuel du héros (`PlayerView::level`).
    pub current: bool,
}

/// Le niveau que la barre montre : celui de la fin du tour s'il y en a un (Q1).
pub(super) fn bar_level(view: &PlayerView) -> u8 {
    view.pending_level.unwrap_or(view.level)
}

// Squelette des tests rouges : une barre vide, pour que l'écran se construise encore.
pub(super) fn fame_bar(_view: &PlayerView, _catalog: &Catalog) -> FameBar {
    FameBar {
        gained: 0,
        span: 0,
        pending: false,
        next_level: None,
        title: String::new(),
        current_note: String::new(),
        table: Vec::new(),
    }
}
