//! Barre de Gloire sous le portrait du héros (spec #102) : progression vers le niveau suivant, ce
//! qu'il apporte, et la table des dix niveaux en infobulle.

use arcanum_core::{GameContent, LevelReward, MAX_LEVEL, PlayerView};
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
        if self.span == 0 {
            return 1.0;
        }
        // Gloire et écarts de la piste restent sous 2^24 : la conversion est exacte.
        (self.gained as f32 / self.span as f32).clamp(0.0, 1.0)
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

/// Le seuil du niveau suivant celui de la barre ; aucun au niveau 10 (C2, C3).
pub(super) fn next_threshold(view: &PlayerView) -> Option<u32> {
    GameContent::embedded()
        .fame_track()
        .next_threshold(bar_level(view))
}

pub(super) fn fame_bar(view: &PlayerView, catalog: &Catalog) -> FameBar {
    let track = GameContent::embedded().fame_track();
    let level = bar_level(view);
    let from = track.definition(level).fame;
    let (gained, span) = match track.next_threshold(level) {
        Some(to) => (view.fame.saturating_sub(from).min(to - from), to - from),
        None => (1, 1),
    };
    let next_level = (level < MAX_LEVEL).then(|| {
        let next = level + 1;
        catalog.format(
            "level.next",
            &[
                ("level", &next.to_string()),
                ("reward", &reward(next, catalog)),
            ],
        )
    });
    let table = (1..=MAX_LEVEL)
        .map(|row| LevelRow {
            text: catalog.format(
                "level.row",
                &[
                    ("level", &row.to_string()),
                    ("fame", &track.definition(row).fame.to_string()),
                    ("reward", &reward(row, catalog)),
                ],
            ),
            current: row == view.level,
        })
        .collect();
    FameBar {
        gained,
        span,
        pending: view.pending_level.is_some(),
        next_level,
        title: catalog.text("level.track_title"),
        current_note: catalog.text("level.current"),
        table,
    }
}

/// Ce que donne un niveau (MKUE p. 11, 6.a et 6.b) : niveau impair, ce qui monte sur le jeton de
/// niveau, puis un jeton de commandement de plus.
fn reward(level: u8, catalog: &Catalog) -> String {
    let track = GameContent::embedded().fame_track();
    let now = track.definition(level);
    match now.reward {
        LevelReward::Start => catalog.format(
            "level.reward.start",
            &[
                ("armor", &now.token.armor.to_string()),
                ("hand_limit", &now.token.hand_limit.to_string()),
            ],
        ),
        LevelReward::SkillAndAdvancedAction => catalog.text("level.reward.skill"),
        LevelReward::LevelToken => {
            let before = track.definition(level - 1).token;
            let mut parts = Vec::new();
            if now.token.armor > before.armor {
                parts.push(catalog.format(
                    "level.reward.armor",
                    &[("armor", &now.token.armor.to_string())],
                ));
            }
            if now.token.hand_limit > before.hand_limit {
                parts.push(catalog.format(
                    "level.reward.hand_limit",
                    &[("hand_limit", &now.token.hand_limit.to_string())],
                ));
            }
            parts.push(catalog.text("level.reward.command"));
            parts.join(", ")
        }
    }
}
