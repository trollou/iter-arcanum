//! Spec #201, avenant 1 : l'Influence que le héros peut espérer de sa manche, pour juger un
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

/// L'Influence de la manche : la main, `deck_share` × la pioche, les points du tour, les unités
/// prêtes et les compétences prêtes.
pub(super) fn round_influence(view: &PlayerView, deck_share: f64) -> f64 {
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
    let skills = view
        .skills
        .iter()
        .filter(|skill| skill.state == SkillState::Ready)
        .map(|skill| {
            let options = skill.skill.definition().options();
            options
                .iter()
                .map(|option| of_effect(option.effect(view.time_of_day)))
                .fold(0.0, f64::max)
        });
    cards(&view.hand)
        + f64::from(view.influence_points.max(0))
        + units.chain(skills).sum::<f64>()
        + deck_share * cards(&view.deck_cards)
}
