//! Actions légales du combat entre joueurs (spec #194).

use super::*;
use crate::engine::duel_effects::{Pick, Pool, UnitEffect};
use crate::{Duel, DuelStep};

/// Les actions de `player`, participant au combat entre joueurs en cours `duel`.
pub(super) fn duel_available_actions(
    state: &GameState,
    player: PlayerId,
    duel: &Duel,
) -> Vec<Action> {
    if duel.actor() != Some(player) {
        return Vec::new();
    }
    let Some(p) = state.player(player) else {
        return Vec::new();
    };
    match duel.step {
        // MKUE p. 12, 3 : les effets « avant votre tour » (le pillage), puis le choix ; la défense
        // complète demande une carte autre qu'une Blessure (note de 3.a).
        DuelStep::Attendance => {
            let mut actions = Vec::new();
            if can_plunder(state, player) {
                actions.push(Action::PlunderVillage);
            }
            if p.hand.iter().any(|card| !card.card().is_wound()) {
                actions.push(Action::AttendDuel { full: true });
            }
            actions.push(Action::AttendDuel { full: false });
            actions
        }
        DuelStep::Attack => {
            let mut actions = exchange_actions(state, player);
            // Spec #228 (Compendium, *PvP* S9) : l'attaque différée du Bouclier ardent, en mêlée.
            if duel.phase == crate::DuelPhase::Melee && deferred_attack(p).is_some() {
                actions.push(Action::UseDeferredAttack);
            }
            let points = p
                .combat
                .as_ref()
                .and_then(Combat::in_progress_total)
                .unwrap_or(0);
            actions.push(if points > 0 {
                Action::DeclareDuelAttack
            } else {
                Action::PassDuelAttack
            });
            actions
        }
        DuelStep::Block => {
            let mut actions = exchange_actions(state, player);
            actions.push(Action::DeclareDuelBlock);
            actions
        }
        // MKUE p. 12, 5 et 5.c : une cible par coût au plus les dégâts restants, ou finir.
        DuelStep::Damage => {
            let mut actions: Vec<Action> = crate::duel::duel_targets(state)
                .into_iter()
                .filter(|&(_, cost)| cost <= duel.damage)
                .map(|(target, _)| Action::AssignDuelDamage { target })
                .collect();
            actions.push(Action::EndDuelDamage);
            actions
        }
    }
}

/// Les cartes, unités, compétences, bannières et conversions jouables dans l'attaque ou la
/// parade en cours ; celles qui visent un ennemi, contre les unités de l'autre (spec #228).
fn exchange_actions(state: &GameState, player: PlayerId) -> Vec<Action> {
    let mut actions = card_actions(state, player);
    actions.extend(unit_actions(state, player));
    actions.extend(skill_actions(state, player));
    if let Some(p) = state.player(player) {
        actions.extend(banner_use_actions(p));
        if let Some(combat) = &p.combat {
            actions.extend(conversion_actions(p, combat));
        }
    }
    let Some(duel) = state.duel.as_ref() else {
        return actions;
    };
    actions
        .into_iter()
        .flat_map(|action| against_units(state, player, duel, action))
        .collect()
}

/// Spec #228 (MKUE p. 13, *Special Combat Effects* 2) : l'action telle quelle si elle ne vise
/// aucune unité ; sinon, une action par choix d'unités de l'autre, aucune sans cible.
fn against_units(state: &GameState, player: PlayerId, duel: &Duel, action: Action) -> Vec<Action> {
    let Some(effect) = unit_effect(state, player, &action) else {
        return vec![action];
    };
    if !allowed_now(state, player, duel, &effect) {
        return Vec::new();
    }
    let targets = candidates(state, player, duel, &effect);
    let choices: Vec<Vec<UnitCard>> = match effect.pick {
        Pick::Nothing => {
            let all = candidates(
                state,
                player,
                duel,
                &UnitEffect {
                    pool: Pool::Any,
                    ..effect.clone()
                },
            );
            return if all.is_empty() && !effect.other_benefit && !effect.lifts {
                Vec::new()
            } else {
                vec![action]
            };
        }
        Pick::One => targets.iter().map(|&unit| vec![unit]).collect(),
        Pick::UpTo(count) => (1..=targets.len().min(count))
            .flat_map(|size| combinations(&targets, size))
            .collect(),
        Pick::Wings => {
            let points = state.player(player).map_or(0, |p| p.move_points);
            (1..=targets.len().min(crate::PICKS))
                .filter(|&size| wings_of_night_cost(size) <= points)
                .flat_map(|size| combinations(&targets, size))
                .collect()
        }
    };
    if choices.is_empty() && effect.optional {
        return vec![action];
    }
    choices
        .into_iter()
        .map(|units| {
            // Ailes de la nuit : le Mouvement payé selon le nombre d'unités (spec 057).
            let inner = match (&action, effect.pick) {
                (Action::PlayCard { card, play }, Pick::Wings) => Action::PlayCard {
                    card: *card,
                    play: with_units(*play, &units),
                },
                _ => action.clone(),
            };
            Action::OnDuelUnits {
                action: Box::new(inner),
                units,
            }
        })
        .collect()
}
