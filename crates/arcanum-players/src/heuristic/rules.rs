//! Spec #201 : les décisions réglées par une règle (tableau de la spec), celles où la frontière
//! tombe dès le premier coup et où la valeur espérée ne départage rien.

use std::collections::HashMap;

use arcanum_core::{
    Action, BasicColor, CardId, ManaColor, OwnedUnit, PlayerView, TimeOfDay, UnitCard,
};

use super::note::card_value;
use super::params::AiParams;

/// Ce que décide une règle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ruling {
    /// Jouer cette action légale.
    Play(usize),
    /// Laisser décider le planificateur, sans ces actions légales.
    Plan { forbidden: Vec<usize> },
}

/// La règle qui couvre cette décision, s'il y en a une ; sinon le planificateur décide de tout.
pub fn rule(view: &PlayerView, legal: &[Action], params: &AiParams) -> Ruling {
    let mut forbidden = Vec::new();
    let rulings = [
        choose_tactic(legal, params),
        rethink(view, legal),
        steal_die(view, legal),
        long_night(view, legal),
        mana_search(view, legal, &mut forbidden),
        midnight_meditation(view, legal, params),
        prepare(legal, params),
        sparing_power(view, legal),
        remove_tactic(legal, params),
        answer_assault(view, legal, params),
        attend_duel(view, legal, params),
        propose_assault(view, legal, params, &mut forbidden),
        give_up_assault(view, legal, &mut forbidden),
        cap_moves(view, legal, &mut forbidden),
        ready_twin(view, legal, &mut forbidden),
    ];
    match rulings.into_iter().flatten().next() {
        Some(index) => Ruling::Play(index),
        None => Ruling::Plan { forbidden },
    }
}

fn non_wounds(cards: &[CardId]) -> usize {
    cards.iter().filter(|card| !card.card().is_wound()).count()
}

/// Les actions légales qui répondent à `select`, avec leur indice.
fn matching<'a, T>(
    legal: &'a [Action],
    select: impl Fn(&'a Action) -> Option<T> + 'a,
) -> impl Iterator<Item = (usize, T)> + 'a {
    legal
        .iter()
        .enumerate()
        .filter_map(move |(index, action)| select(action).map(|value| (index, value)))
}

/// Le plus grand (ou le plus petit, `lowest`) ; à égalité, le premier.
fn extreme(values: impl Iterator<Item = (usize, f64)>, lowest: bool) -> Option<usize> {
    let mut chosen: Option<(usize, f64)> = None;
    for (index, value) in values {
        let better = chosen.is_none_or(|(_, top)| if lowest { value < top } else { value > top });
        if better {
            chosen = Some((index, value));
        }
    }
    chosen.map(|(index, _)| index)
}

fn tactic_value(params: &AiParams, tactic: &arcanum_core::Tactic) -> f64 {
    params.rules.tactics.get(tactic).copied().unwrap_or(0.0)
}

fn choose_tactic(legal: &[Action], params: &AiParams) -> Option<usize> {
    let tactics = matching(legal, |action| match action {
        Action::ChooseTactic { tactic } => Some(tactic_value(params, tactic)),
        _ => None,
    });
    extreme(tactics, false)
}

fn remove_tactic(legal: &[Action], params: &AiParams) -> Option<usize> {
    let tactics = matching(legal, |action| match action {
        Action::RemoveTactic { tactic } => Some(tactic_value(params, tactic)),
        _ => None,
    });
    extreme(tactics, true)
}

/// Faux départ : les Blessures de la main (au plus 3), sinon rien.
fn rethink(view: &PlayerView, legal: &[Action]) -> Option<usize> {
    let wounds = view
        .hand
        .iter()
        .filter(|card| card.card().is_wound())
        .count()
        .min(3);
    matching(legal, |action| match action {
        Action::RethinkDiscard { cards } => Some(cards),
        _ => None,
    })
    .find(|(_, cards)| cards.len() == wounds && cards.iter().all(|card| card.card().is_wound()))
    .map(|(index, _)| index)
}

/// Combien de cartes non-Blessure de la main demandent chaque couleur.
fn demand(view: &PlayerView) -> HashMap<BasicColor, usize> {
    let mut demand = HashMap::new();
    for definition in view.hand.iter().filter_map(|card| card.card().definition()) {
        *demand.entry(definition.color).or_insert(0) += 1;
    }
    demand
}

/// Vol de mana : le dé de la couleur la plus demandée par la main.
fn steal_die(view: &PlayerView, legal: &[Action]) -> Option<usize> {
    let demand = demand(view);
    let dice = matching(legal, |action| match action {
        Action::StealDie { die } => Some(match view.source.get(usize::from(*die)) {
            Some(ManaColor::Basic(color)) => demand.get(color).copied().unwrap_or(0) as f64,
            _ => 0.0,
        }),
        _ => None,
    });
    extreme(dice, false)
}

/// Longue Nuit : l'utiliser si la défausse a une carte non-Blessure.
fn long_night(view: &PlayerView, legal: &[Action]) -> Option<usize> {
    let wanted = if non_wounds(&view.discard) > 0 {
        Action::UseLongNight
    } else {
        Action::DeclineLongNight
    };
    let offered = legal
        .iter()
        .any(|action| matches!(action, Action::UseLongNight | Action::DeclineLongNight));
    let index = legal.iter().position(|action| *action == wanted);
    match (offered, index) {
        (true, Some(index)) => Some(index),
        _ => None,
    }
}

/// Appel du mana : les dés inutilisables (noir de Jour, or de Nuit), puis ceux d'une couleur
/// qu'aucune carte de la main ne demande, au plus 2. Les autres relances sont écartées.
fn mana_search(view: &PlayerView, legal: &[Action], forbidden: &mut Vec<usize>) -> Option<usize> {
    let searches: Vec<(usize, &Vec<u8>)> = matching(legal, |action| match action {
        Action::ManaSearch { dice } => Some(dice),
        _ => None,
    })
    .collect();
    if searches.is_empty() {
        return None;
    }
    let demand = demand(view);
    let unusable = |color: &ManaColor| {
        matches!(
            (color, view.time_of_day),
            (ManaColor::Black, TimeOfDay::Day) | (ManaColor::Gold, TimeOfDay::Night)
        )
    };
    let unwanted =
        |color: &ManaColor| matches!(color, ManaColor::Basic(basic) if !demand.contains_key(basic));
    let positions = |test: &dyn Fn(&ManaColor) -> bool| -> Vec<u8> {
        (0..view.source.len())
            .filter(|&die| test(&view.source[die]))
            .filter_map(|die| u8::try_from(die).ok())
            .collect()
    };
    let mut target = positions(&unusable);
    target.extend(positions(&unwanted));
    target.truncate(2);
    target.sort_unstable();
    let chosen = searches.iter().find(|(_, dice)| {
        let mut dice = dice.to_vec();
        dice.sort_unstable();
        !target.is_empty() && dice == target
    });
    forbidden.extend(searches.iter().map(|(index, _)| *index));
    chosen.map(|(index, _)| *index)
}

/// Méditation nocturne : les Blessures de la main (1 à 5) ; sans Blessure, la carte la moins utile.
fn midnight_meditation(view: &PlayerView, legal: &[Action], params: &AiParams) -> Option<usize> {
    let meditations: Vec<(usize, &Vec<CardId>)> = matching(legal, |action| match action {
        Action::MidnightMeditation { cards } => Some(cards),
        _ => None,
    })
    .collect();
    if meditations.is_empty() {
        return None;
    }
    let mut wounds: Vec<CardId> = view
        .hand
        .iter()
        .filter(|card| card.card().is_wound())
        .copied()
        .take(5)
        .collect();
    if wounds.is_empty() {
        let least = view.hand.iter().copied().min_by(|a, b| {
            card_value(a.card(), &params.note).total_cmp(&card_value(b.card(), &params.note))
        });
        wounds.extend(least);
    }
    wounds.sort();
    meditations
        .iter()
        .find(|(_, cards)| {
            let mut cards = cards.to_vec();
            cards.sort();
            cards == wounds
        })
        .map(|(index, _)| *index)
}

/// Préparation : la carte de plus grande valeur.
fn prepare(legal: &[Action], params: &AiParams) -> Option<usize> {
    let cards = matching(legal, |action| match action {
        Action::PrepareCard { card } => Some(card_value(card.card(), &params.note)),
        _ => None,
    });
    extreme(cards, false)
}

/// Provisions : poser tant que la pioche a des cartes et que la fin de manche n'est pas annoncée.
fn sparing_power(view: &PlayerView, legal: &[Action]) -> Option<usize> {
    let offered = legal
        .iter()
        .any(|action| matches!(action, Action::SparingPower { .. }));
    if !offered {
        return None;
    }
    let take = view.deck_cards.is_empty() || view.round_announced_by.is_some();
    legal
        .iter()
        .position(|action| *action == Action::SparingPower { take })
        .or_else(|| {
            legal
                .iter()
                .position(|action| matches!(action, Action::SparingPower { .. }))
        })
}

/// Répondre à une invitation : accepter avec assez de cartes non-Blessure en main.
fn answer_assault(view: &PlayerView, legal: &[Action], params: &AiParams) -> Option<usize> {
    let accept = non_wounds(&view.hand) >= params.rules.assault_min_hand;
    legal
        .iter()
        .position(|action| *action == Action::AnswerCooperativeAssault { accept })
}

/// Défense d'un combat entre joueurs : complète avec peu de cartes, sinon partielle.
fn attend_duel(view: &PlayerView, legal: &[Action], params: &AiParams) -> Option<usize> {
    let full = non_wounds(&view.hand) <= params.rules.full_defense_hand;
    legal
        .iter()
        .position(|action| *action == Action::AttendDuel { full })
}

/// La force d'un héros pour un assaut : son niveau et les niveaux de ses unités.
fn strength(level: u8, units: &[arcanum_core::OwnedUnit]) -> f64 {
    f64::from(level)
        + units
            .iter()
            .map(|unit| f64::from(unit.card.unit.definition().level))
            .sum::<f64>()
}

/// Proposer un assaut coopératif : seulement si la force seule n'atteint pas le niveau de la cité
/// et que celle des invités avec la sienne l'atteint ; parts au plus près de l'égalité.
fn propose_assault(
    view: &PlayerView,
    legal: &[Action],
    params: &AiParams,
    forbidden: &mut Vec<usize>,
) -> Option<usize> {
    let proposals: Vec<(usize, &Vec<(arcanum_core::PlayerId, u8)>)> =
        matching(legal, |action| match action {
            Action::ProposeCooperativeAssault { shares, .. } => Some(shares),
            _ => None,
        })
        .collect();
    if proposals.is_empty() {
        return None;
    }
    forbidden.extend(proposals.iter().map(|(index, _)| *index));
    let level = f64::from(view.cooperative_assault_offer.as_ref()?.level);
    let readiness = params.rules.assault_readiness;
    let own = strength(view.level, &view.units);
    if own * readiness >= level {
        return None;
    }
    let force = |player| {
        if player == view.player {
            own
        } else {
            view.opponents
                .iter()
                .find(|opponent| opponent.player == player)
                .map_or(0.0, |opponent| strength(opponent.level, &opponent.units))
        }
    };
    let spread = |shares: &[(arcanum_core::PlayerId, u8)]| {
        let counts = shares.iter().map(|(_, count)| *count);
        f64::from(counts.clone().max().unwrap_or(0) - counts.min().unwrap_or(0))
    };
    let ready = proposals.iter().filter(|(_, shares)| {
        shares.iter().map(|(player, _)| force(*player)).sum::<f64>() * readiness >= level
    });
    extreme(ready.map(|(index, shares)| (*index, spread(shares))), true)
}

/// Spec #201 (D9) : les pas qu'un tour permet au planificateur ; au-delà, des déplacements
/// gratuits faisaient aller et venir le héros sans fin (issue #327).
const MAX_TURN_STEPS: usize = 20;

/// Plus de déplacement en premier coup après `MAX_TURN_STEPS` pas du tour.
fn cap_moves(view: &PlayerView, legal: &[Action], forbidden: &mut Vec<usize>) -> Option<usize> {
    if view.turn_steps >= MAX_TURN_STEPS {
        forbidden.extend(
            matching(legal, |action| {
                matches!(action, Action::MoveHero { .. } | Action::FollowRoute { .. }).then_some(())
            })
            .map(|(index, ())| index),
        );
    }
    None
}

/// Pas de redressement d'une unité par sa jumelle : l'une s'épuise, l'autre se redresse, et rien
/// n'a changé qu'un numéro d'exemplaire. Gratuit, il valait autant ou plus que finir le tour, et
/// deux Herboristes se redressaient sans fin (spec #201, D10 ; issue #328).
fn ready_twin(view: &PlayerView, legal: &[Action], forbidden: &mut Vec<usize>) -> Option<usize> {
    let owned = |card: UnitCard| view.units.iter().find(|unit| unit.card == card);
    // Ce qui rend une jumelle plus utile prête : Loyauté sans faille, puis une bannière. Redresser
    // n'est permis que vers la plus utile : un seul sens, donc aucune boucle. Une cible blessée ne
    // peut pas rendre la pareille.
    let rank = |unit: &OwnedUnit| (view.bonds_unit == Some(unit.card), unit.banner.is_some());
    let twins = |unit: UnitCard, target: UnitCard| {
        unit.unit == target.unit
            && owned(unit)
                .zip(owned(target))
                .is_some_and(|(unit, target)| !target.is_wounded() && rank(target) <= rank(unit))
    };
    forbidden.extend(
        matching(legal, |action| match action {
            Action::ActivateUnit {
                unit,
                target: Some(target),
                ..
            } => twins(*unit, *target).then_some(()),
            _ => None,
        })
        .map(|(index, ())| index),
    );
    None
}

/// Renoncer à l'assaut : seulement sans carte non-Blessure en main.
fn give_up_assault(
    view: &PlayerView,
    legal: &[Action],
    forbidden: &mut Vec<usize>,
) -> Option<usize> {
    let index = legal
        .iter()
        .position(|action| *action == Action::GiveUpCooperativeAssault)?;
    if non_wounds(&view.hand) == 0 {
        Some(index)
    } else {
        forbidden.push(index);
        None
    }
}
