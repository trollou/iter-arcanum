//! `decide` : combat entre joueurs (spec #194).

use super::*;
use crate::{Duel, DuelPhase, DuelTarget, ElementPoints};

/// Les événements d'une action de ce thème, déjà validée.
pub(super) fn duel_actions(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    match *action {
        Action::AttackPlayer { defender } => {
            let p = state.player(player).ok_or(ActionError::NotLegal)?;
            let hex = p.figure.ok_or(ActionError::NotLegal)?;
            // MKUE p. 13, 2.a : la case d'avant dans le trajet ; l'entrée d'une forteresse, celle
            // de l'assaut.
            let from = p
                .assault
                .map(|assault| assault.from)
                .or_else(|| p.turn_path.iter().rev().nth(1).copied())
                .unwrap_or(hex);
            Ok(vec![Event::DuelStarted {
                aggressor: player,
                defender,
                hex,
                from,
            }])
        }
        // MKUE p. 12, 3.a : la défense complète retourne le jeton d'ordre du tour ; les effets du
        // début du tour suivent (`with_glade_token`).
        Action::AttendDuel { full } => {
            let mut events = vec![Event::DuelAttended { player, full }];
            if full {
                events.push(Event::RoundOrderTokenFlipped { player });
            }
            Ok(events)
        }
        // Compendium, *PvP* Q1, 3.a : l'attaque en cours, figée.
        Action::DeclareDuelAttack => {
            let points = match state
                .combat(player)
                .and_then(|combat| combat.in_progress.clone())
            {
                Some(crate::InProgress::Attack { points, .. }) => points,
                _ => return Err(ActionError::NotLegal),
            };
            Ok(vec![Event::DuelAttackDeclared {
                attacker: player,
                points,
            }])
        }
        // MKUE p. 12, 6 ; p. 13, 3 : deux passes de suite finissent la phase.
        Action::PassDuelAttack => {
            let duel = state.duel.as_ref().ok_or(ActionError::NotLegal)?;
            let mut events = vec![Event::DuelPassed { player }];
            if duel.passes >= 1 {
                events.extend(match duel.phase {
                    DuelPhase::Ranged => vec![Event::DuelPhaseEnded],
                    DuelPhase::Melee => draw_events(state, duel),
                });
            }
            Ok(events)
        }
        // MKUE p. 12, 4 ; p. 13, 1.d : la parade baisse l'attaque, le reste en dégâts.
        Action::DeclareDuelBlock => {
            let duel = state.duel.as_ref().ok_or(ActionError::NotLegal)?;
            let block = state
                .combat(player)
                .and_then(crate::Combat::duel_block)
                .unwrap_or_default();
            let attack = duel.attack.map_or(0, |points| attack_total(&points));
            let damage = attack.saturating_sub(block.reduction);
            let mut events = vec![Event::DuelBlockDeclared {
                blocker: player,
                total: block.total,
                reduction: block.reduction,
                damage,
            }];
            // Spec #228 (MKUE p. 13, 2.e) : Bouclier explosif, l'unité marquée blessée si la
            // parade ramène l'attaque à 0.
            if attack > 0
                && damage == 0
                && let Some((unit, source)) = duel.marked
            {
                events.push(Event::DuelUnitAffected {
                    player: duel.attacker,
                    unit,
                    change: crate::DuelUnitChange::Wounded,
                    source,
                });
                events.push(Event::UnitWounded {
                    player: duel.attacker,
                    unit,
                    wounds: 1,
                });
            }
            Ok(events)
        }
        Action::AssignDuelDamage { target } => damage_events(state, target),
        // MKUE p. 12, 5.c : les dégâts non assignés sont perdus.
        // Spec #228 : l'action enveloppée ; son effet sur les unités suit (`decide`).
        Action::OnDuelUnits { ref action, .. } => super::theme_events(state, player, action, rngs),
        Action::EndDuelDamage => {
            let duel = state.duel.as_ref().ok_or(ActionError::NotLegal)?;
            Ok(vec![Event::DuelDamageEnded { lost: duel.damage }])
        }
        _ => Ok(Vec::new()),
    }
}

/// La valeur d'une attaque contre un joueur : tous ses points, sans résistance.
fn attack_total(points: &ElementPoints) -> u32 {
    crate::Element::ALL
        .into_iter()
        .map(|element| points.get(element))
        .sum()
}

/// MKUE p. 13, *Combat Outcome* 2.a : deux passes de suite en mêlée, nul. L'agresseur revient sur
/// la case d'où il a attaqué si elle est sécurisée ; sinon, la retraite forcée de fin de tour.
fn draw_events(state: &GameState, duel: &Duel) -> Vec<Event> {
    let mut events = vec![Event::DuelEnded { winner: None }];
    let conquered = state.conquered_sites();
    let free = !state
        .players
        .iter()
        .any(|other| other.figure == Some(duel.from));
    if duel.from != duel.hex && free && is_safe_space(&state.map, duel.from, &conquered) {
        events.push(Event::HeroWithdrew {
            player: duel.aggressor,
            from: duel.hex,
            to: duel.from,
        });
    }
    events
}

/// Les dégâts assignés à `target` par l'attaquant (MKUE p. 12, 5 ; p. 13, 2).
fn damage_events(state: &GameState, target: DuelTarget) -> Result<Vec<Event>, ActionError> {
    let duel = state.duel.as_ref().ok_or(ActionError::NotLegal)?;
    let blocker = duel.blocker();
    let cost = crate::duel::duel_targets(state)
        .into_iter()
        .find_map(|(candidate, cost)| (candidate == target).then_some(cost))
        .ok_or(ActionError::NotLegal)?;
    let mut events = vec![Event::DuelDamageAssigned { target, cost }];
    match target {
        DuelTarget::Hero => {
            let p = state.player(blocker).ok_or(ActionError::NotLegal)?;
            let wound = CardId::new(DeedCard::Wound, p.wounds_given.saturating_add(1));
            events.push(Event::DuelWoundsTaken {
                player: blocker,
                wounds: vec![wound],
            });
            // Spec 034 : assommé quand les Blessures de tout le combat atteignent la limite de
            // main du jeton de niveau (MKUE p. 9, 5.c).
            let combat = p.combat.as_ref();
            let knocked_out = combat.is_some_and(|combat| combat.knocked_out);
            let wounds = combat.map_or(0, |combat| combat.wounds_to_hand) + 1;
            if !knocked_out && wounds >= u32::from(p.level_token().hand_limit) {
                events.push(Event::KnockedOut {
                    player: blocker,
                    cards: p
                        .hand
                        .iter()
                        .copied()
                        .filter(|card| !card.card().is_wound())
                        .collect(),
                });
            }
        }
        DuelTarget::Unit(unit) => events.push(Event::UnitWounded {
            player: blocker,
            unit,
            wounds: 1,
        }),
        DuelTarget::Artifact(card) => events.push(Event::ArtifactStolen {
            from: blocker,
            to: duel.attacker,
            card,
        }),
        // MKUE p. 13, 2.b : repoussé sans provoquer, le combat finit.
        DuelTarget::PushBack(to) => {
            events.push(Event::PlayerPushedBack {
                player: blocker,
                to,
            });
            events.extend(won_events(state, duel, duel.attacker));
        }
    }
    Ok(events)
}

/// Le combat fini par la victoire de `winner` (MKUE p. 13, *Combat Outcome*) : sa Gloire, et la
/// forteresse du perdant repoussé prise par l'agresseur (Compendium, *PvP* S6).
fn won_events(state: &GameState, duel: &Duel, winner: PlayerId) -> Vec<Event> {
    let loser = duel.opponent(winner);
    let mut events = vec![Event::DuelEnded {
        winner: Some(winner),
    }];
    let fame = crate::duel::winner_fame(state, winner, loser);
    if fame > 0 {
        events.push(Event::FameGained {
            player: winner,
            fame,
        });
    }
    if winner == duel.aggressor && state.others_keep(winner, duel.hex) == Some(loser) {
        events.push(Event::SiteConquered {
            player: winner,
            hex: duel.hex,
        });
    }
    events
}
