//! Spec #201, avenant 1 : l'Influence que le héros peut espérer d'une main (issue #435), pour juger un
//! recrutement. Une approximation : la plus grande valeur d'un effet de chaque carte.

use arcanum_core::{CardId, Effect, PlayerView, SkillState};

/// L'Influence d'un effet.
fn of_effect(effect: Effect) -> f64 {
    match effect {
        Effect::Influence(amount)
        | Effect::InfluenceReputation { amount, .. }
        | Effect::InfluenceInInteraction { amount, .. }
        | Effect::InfluenceAndFame { amount, .. } => f64::from(amount),
        _ => 0.0,
    }
}

/// L'Influence d'une carte : le plus grand de ses effets, de base ou renforcés, et au moins 1,
/// jouée de côté (MKUE p. 4). Rien pour une Blessure.
fn of_card(card: CardId) -> f64 {
    let deed = card.card();
    if deed.is_wound() {
        return 0.0;
    }
    let Some(definition) = deed.definition() else {
        return 1.0;
    };
    [definition.basic, definition.strong]
        .into_iter()
        .flat_map(|effect| (0..=u8::MAX).map_while(move |option| effect.option(option)))
        .map(of_effect)
        .fold(1.0, f64::max)
}

/// L'Influence qu'une main peut réunir (MKUE p. 8, 4.a : une unité se paie en un tour).
#[derive(Clone, Copy, Debug)]
pub(super) struct Influence {
    /// Ce tour, ou au suivant s'il promet plus.
    pub(super) now: f64,
    /// Au tour suivant : les points de ce tour auront disparu.
    pub(super) next: f64,
}

impl Influence {
    /// Unités et compétences prêtes comprises. La main suivante : les cartes gardées et, pour chacune qui
    /// manque, la carte moyenne de la pioche ; pioche vide, de toutes ses cartes (la manche suivante).
    pub(super) fn of(view: &PlayerView) -> Influence {
        let cards = |cards: &[CardId]| cards.iter().copied().map(of_card).sum::<f64>();
        let units = view
            .units
            .iter()
            .filter(|unit| unit.ready && !unit.is_wounded())
            .map(|unit| {
                let abilities = &unit.card.unit.definition().abilities;
                abilities
                    .iter()
                    .flat_map(|ability| ability.options())
                    .map(|option| of_effect(option.effect))
                    .fold(0.0, f64::max)
            });
        let units = units.sum::<f64>();
        let skills = |usable: fn(SkillState) -> bool| {
            view.skills
                .iter()
                .filter(|skill| usable(skill.state))
                .map(|skill| {
                    let options = skill.skill.definition().options();
                    options
                        .iter()
                        .map(|option| of_effect(option.effect(view.time_of_day)))
                        .fold(0.0, f64::max)
                })
                .sum::<f64>()
        };
        let hand = cards(&view.hand);
        let next = if view.deck_cards.is_empty() {
            let played: Vec<CardId> = view.play_area.iter().map(|played| played.card).collect();
            let count = view.hand.len() + view.discard.len() + played.len();
            let all = hand + cards(&view.discard) + cards(&played);
            view.hand_limit.min(count) as f64 * all / count.max(1) as f64
        } else {
            let deck = view.deck_cards.len();
            let drawn = view.hand_limit.saturating_sub(view.hand.len()).min(deck);
            hand + drawn as f64 * cards(&view.deck_cards) / deck as f64
        };
        // Une compétence utilisée ce tour est de nouveau prête au suivant.
        let next = next
            + units
            + skills(|state| matches!(state, SkillState::Ready | SkillState::UsedThisTurn));
        let turn = hand
            + f64::from(view.influence_points.max(0))
            + units
            + skills(|state| state == SkillState::Ready);
        Influence {
            now: turn.max(next),
            next,
        }
    }
}
