//! `apply` : combat entre joueurs (spec #194).

use super::*;
use crate::{
    Attendance, CombatPhase, Duel, DuelPhase, DuelRecord, DuelStep, InProgress, ModifierDuration,
};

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
        Event::DuelAttackDeclared { attacker, points } => {
            if let Some(duel) = state.duel.as_mut() {
                let phase = duel.phase;
                duel.attack = Some(points);
                duel.step = DuelStep::Block;
                duel.passes = 0;
                duel.history.push(DuelRecord::Attack {
                    attacker,
                    phase,
                    points,
                });
            }
            close_step(state, attacker);
            sync_combats(state);
        }
        Event::DuelPassed { player } => {
            if let Some(duel) = state.duel.as_mut() {
                duel.passes += 1;
                duel.history.push(DuelRecord::Pass { player });
                next_exchange(duel);
            }
            close_step(state, player);
            sync_combats(state);
        }
        Event::DuelPhaseEnded => {
            if let Some(duel) = state.duel.as_mut() {
                // MKUE p. 13, 1.a : la mêlée commence par l'agresseur.
                duel.phase = DuelPhase::Melee;
                duel.attacker = duel.aggressor;
                duel.step = DuelStep::Attack;
                duel.passes = 0;
            }
            sync_combats(state);
        }
        Event::DuelBlockDeclared {
            blocker,
            total,
            reduction,
            damage,
        } => {
            if let Some(duel) = state.duel.as_mut() {
                duel.block = Some(crate::DuelBlock { total, reduction });
                duel.damage = damage;
                duel.history.push(DuelRecord::Block {
                    blocker,
                    total,
                    reduction,
                    damage,
                });
                if damage == 0 {
                    next_exchange(duel);
                } else {
                    duel.step = DuelStep::Damage;
                }
            }
            close_step(state, blocker);
            sync_combats(state);
        }
        Event::DuelDamageAssigned { target, cost } => {
            if let Some(duel) = state.duel.as_mut() {
                duel.damage = duel.damage.saturating_sub(cost);
                duel.history.push(DuelRecord::Damage { target, cost });
                if duel.damage == 0 {
                    next_exchange(duel);
                }
            }
            sync_combats(state);
        }
        Event::ArtifactStolen { from, to, card } => {
            if let Some(p) = state.player_mut(from) {
                p.discard_pile.retain(|held| *held != card);
                p.play_area.retain(|played| played.card != card);
                for owned in &mut p.units {
                    if owned.banner == Some(card) {
                        owned.banner = None;
                        owned.banner_flipped = false;
                    }
                }
            }
            // MKUE p. 13, 2.a : dans la défausse de l'attaquant.
            if let Some(p) = state.player_mut(to) {
                p.discard_pile.push(card);
            }
        }
        // MKUE p. 6, 2 : le tour passé, le jeton remis face visible.
        Event::RoundOrderTokenFlippedBack { player } => {
            if let Some(p) = state.player_mut(player) {
                p.round_order_flipped = false;
            }
            state.round_turns_due.retain(|id| *id != player);
            state.last_turns_due.retain(|id| *id != player);
        }
        Event::PlayerPushedBack { player, to } => {
            if let Some(p) = state.player_mut(player) {
                p.figure = Some(to);
            }
        }
        Event::DuelDamageEnded { lost } => {
            if let Some(duel) = state.duel.as_mut() {
                if lost > 0 {
                    duel.history.push(DuelRecord::DamageLost { lost });
                }
                next_exchange(duel);
            }
            sync_combats(state);
        }
        Event::DuelEnded { winner } => {
            // La Gloire du vainqueur, calculée comme `decide` avant que `FameGained` la change.
            let fame = winner.zip(state.duel.as_ref()).map_or(0, |(winner, duel)| {
                crate::duel::winner_fame(state, winner, duel.opponent(winner))
            });
            if let Some(duel) = state.duel.as_mut() {
                duel.outcome = Some(winner);
                duel.history.push(DuelRecord::Ended { winner, fame });
                let players = [duel.aggressor, duel.defender];
                let partial = duel.attendance == Some(Attendance::Partial);
                let defender = duel.defender;
                for player in players {
                    close_step(state, player);
                    if let Some(combat) = state.player_mut(player).and_then(|p| p.combat.as_mut()) {
                        combat.ended = true;
                    }
                    // ADR 0008 : la fin du combat retire les modificateurs « combat », même ceux
                    // du défenseur partiel dont le combat se ferme ci-dessous (bilan #229).
                    if let Some(p) = state.player_mut(player) {
                        p.modifiers
                            .retain(|modifier| modifier.duration != ModifierDuration::Combat);
                    }
                }
                // MKUE p. 12, 3.b : la défense partielle s'arrête là ; ses cartes jouées restent
                // dans sa zone de jeu jusqu'à la fin de son prochain tour.
                if partial && let Some(p) = state.player_mut(defender) {
                    p.combat = None;
                    p.movement_ended = false;
                    p.source_dice_forbidden = false;
                }
            }
        }
        _ => {}
    }
    if let Event::DuelWoundsTaken { player, wounds } = event
        && let Some(p) = state.player_mut(*player)
    {
        let count = u16::try_from(wounds.len()).unwrap_or(u16::MAX);
        p.hand.extend(wounds.iter().copied());
        p.wounds_given = p.wounds_given.saturating_add(count);
        if let Some(combat) = p.combat.as_mut() {
            combat.wounds_to_hand += u32::from(count);
        }
    }
}

/// L'échange suivant : l'autre joueur attaque (MKUE p. 12, *Ranged and Siege Attacks* 1).
fn next_exchange(duel: &mut Duel) {
    duel.attacker = duel.opponent(duel.attacker);
    duel.step = DuelStep::Attack;
    duel.attack = None;
    duel.block = None;
    duel.damage = 0;
}

/// L'attaque ou la parade en cours de ce joueur est finie.
fn close_step(state: &mut GameState, player: PlayerId) {
    if let Some(combat) = state.player_mut(player).and_then(|p| p.combat.as_mut()) {
        combat.close_duel_step();
    }
}

/// MKUE p. 12, 3.a : contre le défenseur sur une forteresse ou une tour de mage, le siège seul,
/// sauf effet qui ignore les fortifications (p. 13, *Special Combat Effects* 3).
fn duel_siege_only(state: &GameState, duel: &Duel) -> bool {
    let ignores = state.player(duel.attacker).is_some_and(|p| {
        p.modifiers
            .iter()
            .any(|modifier| modifier.kind == ModifierKind::IgnoreSiteFortifications)
    });
    duel.phase == DuelPhase::Ranged
        && duel.blocker() == duel.defender
        && is_fortified_site(state, duel.hex)
        && !ignores
}

/// Suit les modificateurs posés en cours d'échange (une Démolition, issue #230) : seul le
/// drapeau du siège seul change, pas l'étape du combat.
pub(super) fn refresh_siege_only(state: &mut GameState) {
    let Some(duel) = state.duel.clone() else {
        return;
    };
    if duel.attendance.is_none() || duel.outcome.is_some() {
        return;
    }
    let siege_only = duel_siege_only(state, &duel);
    for player in [duel.aggressor, duel.defender] {
        if let Some(part) = state
            .player_mut(player)
            .and_then(|p| p.combat.as_mut())
            .and_then(|combat| combat.duel.as_mut())
        {
            part.siege_only = siege_only && player == duel.attacker;
        }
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
    let ranged = duel.phase == DuelPhase::Ranged;
    let siege_only = duel_siege_only(state, &duel);
    for player in [duel.aggressor, duel.defender] {
        let Some(p) = state.player_mut(player) else {
            continue;
        };
        let combat = p.combat.get_or_insert_with(Combat::for_duel);
        combat.duel = Some(crate::DuelPart {
            opposing: duel.attack.unwrap_or_default(),
            siege_only: siege_only && player == duel.attacker,
            ranged,
        });
        let attacking = duel.step == DuelStep::Attack && player == duel.attacker;
        let blocking = duel.step == DuelStep::Block && player == duel.blocker();
        if blocking {
            combat.start_phase(CombatPhase::Block);
            if !matches!(combat.in_progress, Some(InProgress::DuelBlock { .. })) {
                combat.in_progress = Some(InProgress::DuelBlock {
                    points: crate::ElementPoints::default(),
                    swift: 0,
                });
            }
        }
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
