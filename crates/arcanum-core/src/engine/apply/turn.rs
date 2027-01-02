//! `apply` : tour, manche et tactiques (spec 060).

use super::*;

/// `apply_event` pour les événements de ce thème ; les autres ne changent rien ici.
pub(super) fn turn_event(state: &mut GameState, event: &Event) {
    match event {
        Event::TurnEnded { player } => apply_turn_ended(state, player),
        Event::TurnStarted { player, turn } => apply_turn_started(state, player, *turn),
        Event::TacticChosen { player, tactic } => {
            if let Some(p) = state.player_mut(*player) {
                p.tactic = Some(crate::TacticState::new(*tactic));
                // Spec 060 (Q3) : le choix « en la prenant » suit, jusqu'au `TurnStarted`.
                p.tactic_follow_up = matches!(
                    tactic,
                    Tactic::Rethink | Tactic::ManaSteal | Tactic::Preparation
                );
            }
            state.tactic_choice = state.awaits_tactic();
        }
        Event::DieStolen { player, die } => {
            if let Some(tactic) = state.player_mut(*player).and_then(|p| p.tactic.as_mut()) {
                tactic.stolen_die = Some(*die);
            }
        }
        Event::LongNightUsed { player, cards } => {
            if let Some(p) = state.player_mut(*player) {
                for card in cards {
                    if let Some(index) = p.discard_pile.iter().position(|held| held == card) {
                        p.discard_pile.remove(index);
                    }
                }
                let mut deck = p.deck.cards().to_vec();
                deck.extend_from_slice(cards);
                p.deck = DeedDeck::new(deck);
                if let Some(tactic) = p.tactic.as_mut() {
                    tactic.flipped = true;
                }
            }
        }
        Event::CardStored { player, card } => {
            if let Some(p) = state.player_mut(*player)
                && p.deck.remove(*card)
            {
                p.sparing_pending = false;
                if let Some(tactic) = p.tactic.as_mut() {
                    tactic.stored.push(*card);
                }
            }
        }
        Event::StoredCardsTaken { player } => {
            if let Some(p) = state.player_mut(*player) {
                p.sparing_pending = false;
                if let Some(tactic) = p.tactic.as_mut() {
                    tactic.flipped = true;
                    p.hand.append(&mut tactic.stored);
                }
            }
        }
        Event::CardsShuffledIntoDeck { player, cards } => {
            if let Some(p) = state.player_mut(*player) {
                let mut deck = p.deck.cards().to_vec();
                for &card in cards {
                    if take_from_hand(&mut p.hand, card) {
                        deck.push(card);
                    }
                }
                p.deck = DeedDeck::new(deck);
                if let Some(tactic) = p.tactic.as_mut() {
                    tactic.flipped = true;
                }
            }
        }
        Event::ManaSearchUsed { player } => {
            if let Some(tactic) = state.player_mut(*player).and_then(|p| p.tactic.as_mut()) {
                tactic.mana_search_used = true;
            }
        }
        Event::DrawStopped { player, missing } => {
            if let Some(p) = state.player_mut(*player) {
                // Zéro carte manquante : la pioche arrêtée est close (issue #305).
                p.draw_stopped = (*missing > 0).then_some(*missing);
            }
        }
        Event::RightMomentAnnounced { player } => {
            if let Some(tactic) = state.player_mut(*player).and_then(|p| p.tactic.as_mut()) {
                tactic.right_moment = true;
                tactic.flipped = true;
            }
        }
        Event::StolenDieUsed { player } => {
            if let Some(tactic) = state.player_mut(*player).and_then(|p| p.tactic.as_mut()) {
                tactic.flipped = true;
            }
        }
        Event::StolenDieReturned { player, color } => {
            let die = state
                .player_mut(*player)
                .and_then(|p| p.tactic.as_mut())
                .and_then(|tactic| tactic.stolen_die.take());
            if let Some(face) = die.and_then(|die| state.source.get_mut(usize::from(die))) {
                *face = *color;
            }
        }
        Event::CardSearched { player, card } => {
            if let Some(p) = state.player_mut(*player)
                && p.deck.remove(*card)
            {
                p.hand.push(*card);
            }
        }
        Event::TacticsRemoved { tactics } => {
            state.removed_tactics.extend(tactics.iter().copied());
        }
        Event::TacticRemovedByTeam { tactic } => {
            state.removed_tactics.push(*tactic);
            state.team_removal.clear();
        }
        Event::RoundEnded { .. } => apply_round_ended(state),
        // Spec #439 (MKUE p. 22, *Special Rules*) : il ne joue plus, et n'est plus sur le plateau de jeu.
        Event::HeroEliminated { player } => {
            if let Some(p) = state.player_mut(*player) {
                p.eliminated = true;
                p.figure = None;
                p.banner_reclaim = false;
            }
            state.turn_order.retain(|id| id != player);
        }
        Event::RoundStarted { round, time_of_day } => {
            apply_round_started(state, *round, *time_of_day)
        }
        Event::EndOfRoundAnnounced { player } => apply_round_announced(state, player),
        Event::TurnForfeited { player } => {
            state.round_turns_due.retain(|id| id != player);
            state.last_turns_due.retain(|id| id != player);
            if let Some(p) = state.player_mut(*player) {
                clear_partial_defense(p);
            }
        }
        Event::RoundOrderSet { order } => {
            state.turn_order = order.clone();
        }
        Event::TacticFollowUpDone { player } => {
            if let Some(p) = state.player_mut(*player) {
                p.tactic_follow_up = false;
            }
        }
        Event::ExtraTurnStarted { player } => {
            state.active = *player;
            if let Some(p) = state.player_mut(*player) {
                start_turn(p);
                p.extra_turn_pending = false;
                p.extra_turn = true;
            }
        }
        _ => {}
    }
}

/// `Event::TurnEnded` : la fin du tour.
fn apply_turn_ended(state: &mut GameState, player: &PlayerId) {
    // Spec #194 : le défenseur complet a fini son tour (D2) ; la fin du tour de l'agresseur
    // ferme le combat entre joueurs.
    if let Some(duel) = state.duel.as_mut() {
        if duel.outcome.is_some() && *player == duel.defender {
            duel.defender_done = true;
        }
        if *player == duel.aggressor {
            state.duel = None;
        }
    }
    let spells_offered = !state.offer(Offer::Spells).is_empty();
    let advanced_offered = !state.offer(Offer::AdvancedActions).is_empty();
    let units_offered = state
        .offer(Offer::Units)
        .iter()
        .any(|card| card.unit().is_some());
    // Spec #206 : les mains montrées pendant ce tour ne le sont plus.
    state.shown_hands.retain(|shown| shown.by != *player);
    if let Some(p) = state.player_mut(*player) {
        // Spec #206 : ce qu'il a subi depuis son dernier tour est lu ; une Malédiction de mana peut le
        // blesser de nouveau au tour suivant.
        p.suffered.clear();
        p.cursed.clear();
        // Spec #313 : le tour précédent, avant que la zone de jeu soit défaussée.
        record_previous_turn(p);
        discard_play_area(p);
        clear_turn_points(p);
        p.source_dice_forbidden = false;
        // Spec 058 (Q1) : l'avantage posé ce tour servira au tour suivant.
        let calming = p
            .center_advantages
            .iter()
            .any(|advantage| advantage.skill == Skill::CalmingTheWeather && !advantage.active);
        for advantage in &mut p.center_advantages {
            advantage.active = true;
        }
        p.opening_die = None;
        p.opening_die_kept = false;
        p.opening_die_due = false;
        clear_turn_mana(p);
        // Le combat du tour est fini (spec 031) : ses ennemis non vaincus restent.
        p.movement_ended = false;
        p.enemies_to_fight.clear();
        p.combat = None;
        p.moved_or_fought = false;
        p.interaction = None;
        p.burning = None;
        p.assault = None;
        p.adventure = None;
        p.night_adventure = false;
        p.reward_die = None;
        // Spec 043 : les récompenses sort deviennent des choix, sauf offre vide.
        p.spell_choices = if spells_offered { p.spell_rewards } else { 0 };
        p.spell_rewards = 0;
        // Spec 045 : les récompenses de ruines deviennent des choix, sauf offre vide
        // (Compendium, *Miscellaneous* S11) ; le lot de cristaux est déjà donné.
        p.crystal_set_rewards = 0;
        if advanced_offered {
            p.advanced_action_choices += p.advanced_action_rewards;
        }
        p.advanced_action_rewards = 0;
        p.unit_choices = if units_offered { p.unit_rewards } else { 0 };
        p.unit_rewards = 0;
        p.plundered = false;
        p.units_recruited = 0;
        p.unit_activated = false;
        // Spec 035 : les niveaux gagnés ne valent que pour le tour qui suit.
        p.levels_gained.clear();
        // Spec 051 : les compétences « une fois par tour » de nouveau prêtes (MKUE p. 5,
        // *Using Skills* 4.c).
        for owned in &mut p.skills {
            if owned.state == SkillState::UsedThisTurn {
                owned.state = SkillState::Ready;
            }
        }
        p.motivation_block = p.motivation_block.saturating_sub(1);
        clear_turn_modifiers(p);
        // Spec 058 (Q2) : l'avantage de Temps calme, d'office pour le tour suivant.
        if calming {
            p.modifiers.push(calm_weather(CALM_ADVANTAGE));
        }
    }
}

fn apply_turn_started(state: &mut GameState, player: &PlayerId, turn: u32) {
    // Spec #197 : le refus n'est plus montré au tour suivant.
    state.cooperative_refusal = None;
    state.turn = turn;
    state.active = *player;
    state.round_turns_due.retain(|id| id != player);
    // Spec #191 : à plusieurs, le dernier tour de la partie est celui du dernier joueur dû.
    let due = state.last_turns_due.contains(player);
    state.last_turns_due.retain(|id| id != player);
    // Spec 063 : en solo, le tour qui suit l'annonce est le dernier.
    let last = !state.is_multiplayer() || (due && state.last_turns_due.is_empty());
    if last && state.last_turn == LastTurn::Next {
        state.last_turn = LastTurn::Current;
    }
    // Spec 050 : un choix d'action avancée ne survit pas à la fin du tour.
    if let Some(p) = state.player_mut(*player) {
        start_turn(p);
        p.extra_turn = false;
        // Spec 060 : le tour de plus d'Au bon moment commence ; il survit à Distorsion (L7).
        if let Some(tactic) = p.tactic.as_mut() {
            tactic.right_moment = false;
        }
    }
}

fn apply_round_ended(state: &mut GameState) {
    state.round_over = true;
    // Spec #198 (MKUE p. 20, *Special Rules*) : l'équipe retirera une des tactiques des joueurs,
    // sauf à la fin des deux dernières manches.
    let team_removal = state.scenario.is_some_and(|scenario| {
        matches!(
            scenario.tactics(),
            crate::TacticRule::Chosen {
                removal: crate::TacticRemoval::OneByTeam,
                ..
            }
        ) && state.round + 1 < u32::from(scenario.rounds())
    });
    if team_removal {
        state.team_removal = state
            .turn_order
            .iter()
            .filter_map(|&id| Some(state.player(id)?.tactic.as_ref()?.tactic))
            .collect();
    }
    // Annoncer la fin de la manche est une décision du tour : plus de bandeau (spec 035).
    for p in &mut state.players {
        p.levels_gained.clear();
        // Spec #194 : le jeton d'ordre du tour retourné est remis avec la manche.
        p.round_order_flipped = false;
        // Spec 057 : Puits de mana finit avec la manche ; le dé gardé revient.
        p.modifiers
            .retain(|modifier| modifier.duration != ModifierDuration::Round);
        p.kept_die = None;
        // Spec 055 (Q2) : le choix des bannières à reprendre attend.
        // Spec #439 : pas à un joueur éliminé.
        p.banner_reclaim = !p.eliminated && p.units.iter().any(|owned| owned.banner.is_some());
        // Spec 060 (MKUE p. 4, 2.f) : les tactiques sont reprises.
        // Spec 060 (MKUE p. 4, 2.g) : les cartes sous Provisions rejoignent les autres.
        if let Some(tactic) = p.tactic.as_mut() {
            p.discard_pile.append(&mut tactic.stored);
        }
        p.tactic = None;
    }
    // Spec 061 : la tactique du fantôme est reprise ; son annonce ne vaut que pour la manche.
    if let Some(dummy) = state.dummy.as_mut() {
        dummy.tactic = None;
        dummy.announced = false;
    }
}

fn apply_round_started(state: &mut GameState, round: u32, time_of_day: TimeOfDay) {
    state.round = round;
    state.round_announced = None;
    state.round_turns_due.clear();
    state.team_removal.clear();
    state.time_of_day = time_of_day;
    state.round_over = false;
    // Spec 051 : les compétences retournées face visible (MKUE p. 4, 2.g) ; Motivation
    // de nouveau permise (Compendium, *Motivation* S5).
    for p in &mut state.players {
        for owned in &mut p.skills {
            owned.state = SkillState::Ready;
        }
        p.motivation_block = 0;
        // Spec 058 (Compendium, *Skill Tokens* S4) : la fin de la manche efface les
        // avantages du centre.
        p.center_advantages.clear();
        // Spec #206 : avec elles, ce qu'elles ont déjà puni.
        p.exploited.clear();
        p.cursed.clear();
    }
    // Spec 060 (MKUE p. 4, 3) : le choix des tactiques ouvre la manche.
    state.tactic_choice = !offered_tactics(state).is_empty();
}

fn apply_round_announced(state: &mut GameState, player: &PlayerId) {
    state.round_announced = Some(*player);
    let mut due = state.order_after(*player);
    due.retain(|id| id != player);
    // MKUE p. 4, 4.d : la fin de partie annoncée d'abord garde ses derniers tours.
    if state.last_turn != LastTurn::NotAnnounced {
        due.retain(|id| state.last_turns_due.contains(id));
    }
    state.round_turns_due = due;
    // Spec #313 (L4, MKUE p. 6, 3) : à plusieurs, l'annonce tient lieu de tour, sans carte jouée ;
    // elle devient le tour précédent, comme un tour fini (en solo, `TurnEnded` suit).
    if state.is_multiplayer()
        && let Some(p) = state.player_mut(*player)
    {
        // Spec #206 : ce qu'il a subi est lu, comme à la fin d'un tour.
        p.suffered.clear();
        record_previous_turn(p);
        clear_partial_defense(p);
    }
}

/// Issue #536 (MKUE p. 6, 4 ; p. 12, 3.b) : un tour échangé contre l'annonce, ou passé, finit sans
/// `TurnEnded`. Ce qu'un défenseur partiel gardait jusqu'à la fin de ce tour part avec lui : ses
/// cartes dans la défausse, pour le mélange de la manche suivante ; ses points, son mana et ses effets
/// perdus. Un dé mis sur une couleur attend la nouvelle Source : pas d'étapes de fin du tour
/// (Compendium, *End of Round* S1).
fn clear_partial_defense(p: &mut crate::state::PlayerState) {
    discard_play_area(p);
    clear_turn_points(p);
    clear_turn_mana(p);
    clear_turn_modifiers(p);
}

/// MKUE p. 11, 3.b : la zone de jeu dans la défausse, dans l'ordre où les cartes ont été jouées.
fn discard_play_area(p: &mut crate::state::PlayerState) {
    p.discard_pile
        .extend(p.play_area.drain(..).map(|played| played.card));
    // Spec #6 : les Effets maximum du tour, avec la zone de jeu.
    p.maximal_effects.clear();
}

/// MKUE p. 11, 3.d : les points non dépensés sont perdus, soin compris.
fn clear_turn_points(p: &mut crate::state::PlayerState) {
    p.move_points = 0;
    p.influence_points = 0;
    p.interaction_influence = 0;
    p.healing = 0;
}

/// MKUE p. 11, 3.a : les jetons retournent à la réserve.
fn clear_turn_mana(p: &mut crate::state::PlayerState) {
    p.mana_tokens.clear();
    p.spent_mana_tokens.clear();
    // Spec 056 : Maîtrise du cristal ne vaut que pour les cristaux du tour.
    p.crystals_spent.clear();
    // Les dés de plus ne valaient que pour ce tour (spec 025).
    p.extra_dice = 0;
    p.black_any_dice = 0;
    p.any_color_dice = false;
}

/// MKUE p. 5, *Effects* 1.b ; ADR 0008 : les effets du tour finissent avec lui.
fn clear_turn_modifiers(p: &mut crate::state::PlayerState) {
    p.modifiers
        .retain(|modifier| modifier.duration != ModifierDuration::Turn);
}

/// Spec #313 : le tour qui finit devient le tour précédent ; les faits qui suivent jusqu'au tour
/// suivant de quiconque s'y ajoutent (`turn_closing`).
fn record_previous_turn(p: &mut crate::state::PlayerState) {
    p.previous_turn = Some(crate::TurnRecord {
        cards: std::mem::take(&mut p.turn_cards),
        facts: p.turn_facts.clone(),
    });
    p.turn_closing = true;
}
