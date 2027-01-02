//! `apply` : combat entre joueurs (spec #194).

use super::*;
use crate::{
    Attendance, CombatPhase, Duel, DuelPhase, DuelRecord, DuelStep, DuelUnitChange, InProgress,
    ModifierDuration,
};

/// `apply_event` pour les événements de ce thème.
pub(super) fn duel_event(state: &mut GameState, event: &Event) {
    match *event {
        Event::DuelStarted {
            aggressor,
            defender,
            hex,
            from,
        } => started(state, aggressor, defender, hex, from),
        Event::DuelAttended { player, full } => attended(state, player, full),
        Event::RoundOrderTokenFlipped { player } => {
            // Spec #197 (C35) : retourné par l'accord d'un assaut coopératif, ou par une défense
            // complète.
            let cause = if state
                .cooperative_assault
                .as_ref()
                .is_some_and(|assault| assault.involves(player))
            {
                crate::RoundOrderFlip::CooperativeAssault
            } else {
                crate::RoundOrderFlip::FullDefense
            };
            if let Some(p) = state.player_mut(player) {
                p.round_order_flipped = true;
                p.round_order_flip = Some(cause);
            }
        }
        Event::DuelAttackDeclared { attacker, points } => attack_declared(state, attacker, points),
        Event::DuelPassed { player } => passed(state, player),
        Event::DuelPhaseEnded => phase_ended(state),
        Event::DuelBlockDeclared {
            blocker,
            total,
            reduction,
            damage,
        } => block_declared(state, blocker, total, reduction, damage),
        Event::DuelDamageAssigned { target, cost } => damage_assigned(state, target, cost),
        Event::ArtifactStolen { from, to, card } => artifact_stolen(state, from, to, card),
        // MKUE p. 6, 2 : le tour passé, le jeton remis face visible.
        Event::RoundOrderTokenFlippedBack { player } => {
            if let Some(p) = state.player_mut(player) {
                p.round_order_flipped = false;
                // Spec #197 (Compendium, *Time Bending* S8, S11) : le tour de Distorsion
                // temporelle de l'invité se réduit à remettre son jeton face visible.
                p.extra_turn_pending = false;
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
        Event::DuelEnded { winner } => ended(state, winner),
        Event::DuelWoundsTaken { player, ref wounds } => wounds_taken(state, player, wounds),
        Event::DuelUnitAffected {
            player,
            unit,
            change,
            source,
        } => unit_affected(state, player, unit, change, source),
        Event::DuelContributionCancelled {
            player,
            unit,
            points,
            source,
        } => {
            let strong = strong_source(state, player, source);
            if let Some(duel) = state.duel.as_mut() {
                for contribution in &mut duel.contributions {
                    if contribution.unit == unit {
                        contribution.cancelled = true;
                    }
                }
                if let Some(attack) = duel.attack.as_mut() {
                    for element in crate::Element::ALL {
                        let left = attack.get(element).saturating_sub(points.get(element));
                        *attack = with_element(*attack, element, left);
                    }
                }
                duel.history.push(DuelRecord::ContributionCancelled {
                    owner: player,
                    unit,
                    points,
                    source,
                    strong,
                });
            }
            // La parade en cours suit l'attaque baissée.
            sync_combats(state);
        }
        Event::DuelUnitMarked { unit, source, .. } => {
            if let Some(duel) = state.duel.as_mut() {
                duel.marked = Some((unit, source));
            }
        }
        Event::DuelFortificationsLifted { .. } => {
            if let Some(duel) = state.duel.as_mut() {
                duel.fortifications_lifted = true;
            }
        }
        _ => {}
    }
}

fn started(state: &mut GameState, aggressor: PlayerId, defender: PlayerId, hex: Hex, from: Hex) {
    state.duel = Some(Duel::new(aggressor, defender, hex, from));
    if let Some(p) = state.player_mut(aggressor) {
        // MKUE p. 7, 8.c : attaquer est l'action du tour et finit le déplacement.
        p.movement_ended = true;
        p.move_points = 0;
        p.influence_points = 0;
        p.moved_or_fought = true;
    }
    if let Some(p) = state.player_mut(defender) {
        forget_partial_defense(p);
    }
}

fn attended(state: &mut GameState, player: PlayerId, full: bool) {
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

fn attack_declared(state: &mut GameState, attacker: PlayerId, points: crate::ElementPoints) {
    // Spec #228 (MKUE p. 13, 4) : la part de chaque unité dans l'attaque validée.
    let mut contributions: Vec<crate::DuelContribution> = Vec::new();
    for &(unit, added) in state
        .combat(attacker)
        .map_or(&[][..], |combat| combat.unit_points.as_slice())
    {
        match contributions.iter_mut().find(|known| known.unit == unit) {
            Some(known) => {
                for element in crate::Element::ALL {
                    known.points.add(element, added.get(element));
                }
            }
            None => contributions.push(crate::DuelContribution {
                unit,
                points: added,
                cancelled: false,
            }),
        }
    }
    let mana = state
        .combat(attacker)
        .map_or(0, |combat| combat.attack_mana);
    if let Some(duel) = state.duel.as_mut() {
        duel.contributions = contributions;
        duel.attack_mana = mana;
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

fn passed(state: &mut GameState, player: PlayerId) {
    if let Some(duel) = state.duel.as_mut() {
        duel.passes += 1;
        duel.history.push(DuelRecord::Pass { player });
        next_exchange(duel);
    }
    close_step(state, player);
    sync_combats(state);
}

fn phase_ended(state: &mut GameState) {
    if let Some(duel) = state.duel.as_mut() {
        // MKUE p. 13, 1.a : la mêlée commence par l'agresseur.
        duel.phase = DuelPhase::Melee;
        duel.attacker = duel.aggressor;
        duel.step = DuelStep::Attack;
        duel.passes = 0;
    }
    sync_combats(state);
}

fn block_declared(
    state: &mut GameState,
    blocker: PlayerId,
    total: u32,
    reduction: u32,
    damage: u32,
) {
    // Spec #228 (MKUE p. 13, 2.e) : la parade réussie ramène l'attaque à 0 ; une attaque toute
    // annulée ne compte pas (Compendium, *Banner of Fear* Q1).
    let success = damage == 0
        && state
            .duel
            .as_ref()
            .and_then(|duel| duel.attack)
            .is_some_and(|attack| crate::Element::ALL.into_iter().any(|e| attack.get(e) > 0));
    if let Some(p) = state.player_mut(blocker)
        && let Some(combat) = p.combat.as_mut()
    {
        let pending = std::mem::take(&mut combat.on_block_success);
        if success {
            p.modifiers.extend(
                pending
                    .into_iter()
                    .filter(|(kind, _)| matches!(kind, ModifierKind::DeferredAttack { .. }))
                    .map(|(kind, source)| crate::Modifier {
                        kind,
                        source,
                        duration: ModifierDuration::Combat,
                    }),
            );
        }
    }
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

fn damage_assigned(state: &mut GameState, target: crate::DuelTarget, cost: u32) {
    if let Some(duel) = state.duel.as_mut() {
        duel.damage = duel.damage.saturating_sub(cost);
        duel.history.push(DuelRecord::Damage { target, cost });
        if duel.damage == 0 {
            next_exchange(duel);
        }
    }
    sync_combats(state);
}

fn artifact_stolen(state: &mut GameState, from: PlayerId, to: PlayerId, card: CardId) {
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

fn ended(state: &mut GameState, winner: Option<PlayerId>) {
    // La Gloire du vainqueur, calculée comme `decide` avant que `FameGained` la change.
    let fame = winner.zip(state.duel.as_ref()).map_or(0, |(winner, duel)| {
        crate::duel::winner_fame(state, winner, duel.opponent(winner))
    });
    let Some(duel) = state.duel.as_mut() else {
        return;
    };
    duel.outcome = Some(winner);
    duel.history.push(DuelRecord::Ended { winner, fame });
    // Spec #228 (MKUE p. 13, 3) : les changements des unités s'effacent à la fin du combat.
    duel.unit_changes.clear();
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

/// Spec #228 (MKUE p. 13, 2 et 3) : le changement d'une unité, jusqu'à la fin du combat.
fn unit_affected(
    state: &mut GameState,
    owner: PlayerId,
    unit: UnitCard,
    change: DuelUnitChange,
    source: ModifierSource,
) {
    let strong = strong_source(state, owner, source);
    let Some(duel) = state.duel.as_mut() else {
        return;
    };
    if change != DuelUnitChange::Wounded {
        let index = match duel
            .unit_changes
            .iter()
            .position(|changes| changes.owner == owner && changes.unit == unit)
        {
            Some(index) => index,
            None => {
                duel.unit_changes.push(crate::DuelUnitChanges {
                    owner,
                    unit,
                    armor_reduction: 0,
                    resistances_lost: false,
                    lost: Vec::new(),
                    fortification_lost: false,
                });
                duel.unit_changes.len() - 1
            }
        };
        let changes = &mut duel.unit_changes[index];
        match change {
            DuelUnitChange::ArmorReduced(by) => {
                changes.armor_reduction = changes.armor_reduction.saturating_add(by)
            }
            DuelUnitChange::ResistancesLost => changes.resistances_lost = true,
            DuelUnitChange::ResistanceLost(resistance) => {
                if !changes.lost.contains(&resistance) {
                    changes.lost.push(resistance);
                }
            }
            DuelUnitChange::FortificationLost => changes.fortification_lost = true,
            DuelUnitChange::Wounded => {}
        }
    }
    // L'armure après le changement, pour l'historique (C31).
    let armor = crate::duel::unit_armor(state, owner, unit);
    if let Some(duel) = state.duel.as_mut() {
        duel.history.push(DuelRecord::UnitAffected {
            owner,
            unit,
            change,
            source,
            strong,
            armor,
        });
    }
}

/// Spec #228 (C31) : la carte source jouée renforcée par l'adversaire de `owner` (Tornade, Frisson
/// fatal), lue dans sa zone de jeu, pour que l'historique la nomme.
fn strong_source(state: &GameState, owner: PlayerId, source: ModifierSource) -> bool {
    let ModifierSource::Card(card) = source else {
        return false;
    };
    let Some(duel) = state.duel.as_ref() else {
        return false;
    };
    let other = if owner == duel.aggressor {
        duel.defender
    } else {
        duel.aggressor
    };
    state
        .play_area(other)
        .iter()
        .any(|played| played.card == card && played.play.is_strong())
}

fn wounds_taken(state: &mut GameState, player: PlayerId, wounds: &[CardId]) {
    if let Some(p) = state.player_mut(player) {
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
    duel.contributions.clear();
    duel.attack_mana = 0;
    duel.marked = None;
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
        // Spec #228 (D3) : Exposition de masse.
        && !duel.fortifications_lifted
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
        let opponents = opponents(state, &duel, player);
        if let Some(part) = state
            .player_mut(player)
            .and_then(|p| p.combat.as_mut())
            .and_then(|combat| combat.duel.as_mut())
        {
            part.siege_only = siege_only && player == duel.attacker;
            part.opponents = opponents;
            part.attack_mana = duel.attack_mana;
        }
    }
}

/// Spec #228 (MKUE p. 13, 2.f ; Compendium, *Call to Arms* S12) : les « ennemis » de `player` :
/// les unités de l'autre disponibles et non blessées, plus celles qui contribuent à l'attaque en
/// cours, plus son héros.
fn opponents(state: &GameState, duel: &Duel, player: PlayerId) -> usize {
    let mut units: Vec<UnitCard> = state
        .player(duel.opponent(player))
        .filter(|p| !p.units_sit_out())
        .map(|p| {
            p.units
                .iter()
                .filter(|owned| owned.ready && owned.wounds == 0)
                .map(|owned| owned.card)
                .collect()
        })
        .unwrap_or_default();
    if player == duel.blocker() && duel.step == DuelStep::Block {
        for contribution in duel.contributions.iter().filter(|known| !known.cancelled) {
            if !units.contains(&contribution.unit) {
                units.push(contribution.unit);
            }
        }
    }
    units.len() + 1
}

/// Spec #228 (D4) : un mana payé par `player` pendant son attaque en cours contre un joueur.
pub(super) fn count_duel_mana(state: &mut GameState, event: &Event) {
    let player = match *event {
        Event::DieTaken { player, .. }
        | Event::CrystalUsed { player, .. }
        | Event::ManaTokenUsed { player, .. }
        | Event::EndlessManaUsed { player, .. }
        | Event::StolenDieUsed { player } => player,
        _ => return,
    };
    if let Some(combat) = state.player_mut(player).and_then(|p| p.combat.as_mut())
        && combat.duel.is_some()
        && matches!(combat.in_progress, Some(InProgress::Attack { .. }))
    {
        combat.attack_mana += 1;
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
        let opponents = opponents(state, &duel, player);
        let Some(p) = state.player_mut(player) else {
            continue;
        };
        let combat = p.combat.get_or_insert_with(Combat::for_duel);
        combat.duel = Some(crate::DuelPart {
            opposing: duel.attack.unwrap_or_default(),
            siege_only: siege_only && player == duel.attacker,
            ranged,
            opponents,
            attack_mana: duel.attack_mana,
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

/// `points` avec `value` pour cet élément.
fn with_element(
    mut points: crate::ElementPoints,
    element: crate::Element,
    value: u32,
) -> crate::ElementPoints {
    match element {
        crate::Element::Physical => points.physical = value,
        crate::Element::Fire => points.fire = value,
        crate::Element::Ice => points.ice = value,
        crate::Element::ColdFire => points.cold_fire = value,
    }
    points
}
