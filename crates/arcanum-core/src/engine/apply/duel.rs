//! `apply` : combat entre joueurs (spec #194).

use super::*;
use crate::{Attendance, CombatPhase, Duel, DuelPhase, DuelRecord, DuelStep, InProgress};

/// `apply_event` pour les événements de ce thème.
pub(super) fn duel_event(state: &mut GameState, event: &Event) {
    match *event {
        Event::DuelStarted {
            aggressor,
            defender,
            hex,
            from,
        } => {
            state.duel = Some(Duel::new(aggressor, defender, hex, from));
            if let Some(p) = state.player_mut(aggressor) {
                // MKUE p. 7, 8.c : attaquer est l'action du tour et finit le déplacement.
                p.movement_ended = true;
                p.move_points = 0;
                p.influence_points = 0;
                p.moved_or_fought = true;
            }
        }
        Event::DuelAttended { player, full } => {
            if let Some(duel) = state.duel.as_mut() {
                duel.attendance = Some(if full {
                    Attendance::Full
                } else {
                    Attendance::Partial
                });
                duel.history.push(DuelRecord::Attended { player, full });
                // MKUE p. 13, 1.a : la phase à distance commence par le défenseur.
                duel.phase = DuelPhase::Ranged;
                duel.attacker = duel.defender;
                duel.step = DuelStep::Attack;
            }
            if let Some(p) = state.player_mut(player) {
                // MKUE p. 12, 2 : le défenseur ne se déplace pas ; 3.b : pas de dé de la Source.
                p.movement_ended = true;
                p.source_dice_forbidden |= !full;
            }
            sync_combats(state);
        }
        Event::RoundOrderTokenFlipped { player } => {
            if let Some(p) = state.player_mut(player) {
                p.round_order_flipped = true;
            }
        }
        _ => {}
    }
}

/// Met le combat de chaque participant à l'étape du combat entre joueurs : l'attaquant dans une
/// attaque en cours, à distance ou en mêlée ; l'autre sans attaque ni parade.
fn sync_combats(state: &mut GameState) {
    let Some(duel) = state.duel.clone() else {
        return;
    };
    if duel.attendance.is_none() || duel.outcome.is_some() {
        return;
    }
    for player in [duel.aggressor, duel.defender] {
        let Some(p) = state.player_mut(player) else {
            continue;
        };
        let combat = p.combat.get_or_insert_with(Combat::for_duel);
        let attacking = duel.step == DuelStep::Attack && player == duel.attacker;
        if attacking {
            combat.start_phase(match duel.phase {
                DuelPhase::Ranged => CombatPhase::RangedAndSiege,
                DuelPhase::Melee => CombatPhase::Attack,
            });
            if !matches!(combat.in_progress, Some(InProgress::Attack { .. })) {
                combat.declare_attack(&[]);
            }
        }
    }
}
