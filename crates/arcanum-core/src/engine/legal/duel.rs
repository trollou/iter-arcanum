//! Actions légales du combat entre joueurs (spec #194).

use super::*;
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

/// Les cartes, unités, compétences et conversions jouables dans l'attaque ou la parade en cours.
fn exchange_actions(state: &GameState, player: PlayerId) -> Vec<Action> {
    let mut actions = card_actions(state, player);
    actions.extend(unit_actions(state, player));
    actions.extend(skill_actions(state, player));
    if let Some(p) = state.player(player)
        && let Some(combat) = &p.combat
    {
        actions.extend(conversion_actions(p, combat));
    }
    actions
}
