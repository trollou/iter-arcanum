//! Gloire et niveau du panneau latéral, bandeau du changement de niveau (spec 035).

use arcanum_core::{GameContent, LevelReward, ModifierKind, PlayerView, Tactic, level_token};
use arcanum_i18n::Catalog;

use super::IconLine;
use crate::{Icon, icon_value};

/// L'icône Armure et l'armure du héros (spec 071, C5).
pub(super) fn level_stats(view: &PlayerView, catalog: &Catalog) -> IconLine {
    IconLine {
        icons: vec![icon_value(Icon::Armor, view.armor.to_string(), catalog)],
        text: String::new(),
    }
}

/// Un bandeau par niveau gagné à la dernière fin de tour, tant que rien n'a été décidé ce tour :
/// ni carte jouée, ni dé pris, ni déplacement ou combat (comme `round.new`).
pub(super) fn level_gained_banners(
    view: &PlayerView,
    playing: bool,
    catalog: &Catalog,
) -> Vec<String> {
    let untouched = view.play_area.is_empty() && view.dice_taken.is_empty() && view.can_rest;
    if !playing || !untouched {
        return Vec::new();
    }
    let track = GameContent::embedded().fame_track();
    view.levels_gained
        .iter()
        .map(|&level| {
            let number = level.to_string();
            match track.definition(level).reward {
                LevelReward::SkillAndAdvancedAction => {
                    catalog.format("level.gained_even", &[("level", &number)])
                }
                LevelReward::LevelToken | LevelReward::Start => {
                    let token = level_token(level);
                    catalog.format(
                        "level.gained",
                        &[
                            ("level", &number),
                            ("armor", &token.armor.to_string()),
                            ("hand_limit", &token.hand_limit.to_string()),
                        ],
                    )
                }
            }
        })
        .collect()
}

/// Issue #421 : les parts de la limite de main d'un joueur.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct HandLimit {
    pub level: u8,
    /// Celle du jeton de niveau.
    pub base: usize,
    pub keep: usize,
    pub city: usize,
    /// Méditation : la prochaine pioche seulement.
    pub draw: usize,
    /// Planification : la prochaine pioche seulement.
    pub planning: bool,
}

impl HandLimit {
    pub fn of(view: &PlayerView) -> Self {
        Self {
            level: view.level,
            base: view.hand_limit,
            keep: view.keep_hand_bonus,
            city: view.city_hand_bonus,
            draw: view
                .modifiers
                .iter()
                .map(|modifier| match modifier.kind {
                    ModifierKind::DrawBonus(bonus) => usize::from(bonus),
                    _ => 0,
                })
                .sum(),
            planning: view
                .tactic
                .as_ref()
                .is_some_and(|tactic| tactic.tactic == Tactic::Planning),
        }
    }

    /// La limite de la pioche : de la forteresse et de la cité, seul le plus grand bonus compte
    /// (Compendium, *End of Turn* S8).
    pub fn total(&self) -> usize {
        self.base + self.keep.max(self.city)
    }

    /// Le calcul, une ligne par part ; ce qui ne vaut que pour la prochaine pioche en dernier.
    pub fn tooltip(&self, catalog: &Catalog) -> String {
        let number = |key, value: usize| catalog.format(key, &[("bonus", &value.to_string())]);
        let mut lines = vec![
            catalog.format("hand.limit", &[("limit", &self.total().to_string())]),
            catalog.format(
                "hand.limit_level",
                &[
                    ("level", &self.level.to_string()),
                    ("limit", &self.base.to_string()),
                ],
            ),
        ];
        let greatest = self.keep.max(self.city);
        // À égalité, un seul des deux compte aussi : le second le dit.
        for (key, bonus, ignored) in [
            ("hand.limit_keep", self.keep, self.keep < greatest),
            (
                "hand.limit_city",
                self.city,
                self.city < greatest || self.city == self.keep,
            ),
        ] {
            if bonus > 0 {
                let mut line = number(key, bonus);
                if ignored {
                    line = format!("{line} {}", catalog.text("hand.limit_ignored"));
                }
                lines.push(line);
            }
        }
        if self.draw > 0 {
            lines.push(number("hand.next_meditation", self.draw));
        }
        if self.planning {
            lines.push(catalog.text("hand.next_planning"));
        }
        lines.join("\n")
    }
}

/// Le titre « Main : 5/5 » et son infobulle.
pub(super) fn hand_title(view: &PlayerView, count: usize, catalog: &Catalog) -> (String, String) {
    let limit = HandLimit::of(view);
    let title = catalog.format(
        "hand.count",
        &[
            ("count", &count.to_string()),
            ("limit", &limit.total().to_string()),
        ],
    );
    (title, limit.tooltip(catalog))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn french() -> Catalog {
        Catalog::load(
            &crate::repository_assets_dir().join("i18n"),
            &arcanum_i18n::Language("fr".into()),
        )
        .expect("fr.json du dépôt")
    }

    // Compendium, End of Turn S8 : de la forteresse et de la cité, seul le plus grand compte.
    #[test]
    fn hand_tooltip_keeps_only_the_greatest_bonus() {
        let limit = HandLimit {
            level: 3,
            base: 5,
            keep: 1,
            city: 2,
            ..HandLimit::default()
        };
        assert_eq!(limit.total(), 7);
        assert_eq!(
            limit.tooltip(&french()),
            "Limite de main : 7\nNiveau 3 : 5\nForteresses : +1 (non compté : seul le plus grand \
             bonus compte)\nCité : +2"
        );
        let limit = HandLimit {
            keep: 3,
            city: 2,
            ..limit
        };
        assert_eq!(limit.total(), 8);
        assert_eq!(
            limit.tooltip(&french()),
            "Limite de main : 8\nNiveau 3 : 5\nForteresses : +3\nCité : +2 (non compté : seul le \
             plus grand bonus compte)"
        );
        // À égalité, un seul des deux est marqué.
        let limit = HandLimit { keep: 2, ..limit };
        assert_eq!(limit.total(), 7);
        assert_eq!(limit.tooltip(&french()).matches("non compté").count(), 1);
    }
}
