//! Événements pour `decide` : à plusieurs, qui choisit et à qui passe le tour (spec #191).

use super::*;

/// Spec #191 : à plusieurs, le joueur qui doit choisir. Entre deux manches, celui qui reprend ses
/// bannières ; pendant le choix des tactiques, celui dont le choix qui suit la prise attend, puis
/// celui à qui c'est le tour de choisir (MKUE p. 4, 3.a) ; ensuite le joueur dont c'est le tour.
pub(in crate::engine) fn multiplayer_decider(state: &GameState) -> Option<PlayerId> {
    let in_order = || {
        state
            .turn_order
            .iter()
            .filter_map(|&id| Some((id, state.player(id)?)))
    };
    // Spec #206 : la réponse à un sort contre les autres joueurs passe avant tout, combat en cours
    // compris.
    if let Some(effect) = &state.rival_effect {
        return Some(effect.decider());
    }
    // Spec #198 (D3) : le retrait de tactique, validé par celui qui choisira le premier à la
    // manche suivante, avant la reprise des bannières.
    if !state.team_removal.is_empty() {
        return team_remover(state);
    }
    if let Some((id, _)) = in_order().find(|(_, p)| p.banner_reclaim) {
        return Some(id);
    }
    if state.round_over {
        return None;
    }
    if let Some((id, _)) = in_order().find(|(_, p)| p.tactic_follow_up) {
        return Some(id);
    }
    if state.tactic_choice {
        return tactic_picker(state);
    }
    // Spec #197 : pendant l'assaut coopératif, l'invité qui répond, le participant en cours, puis
    // celui dont la fin de tour vient.
    if let Some(player) = cooperative_decider(state) {
        return Some(player);
    }
    // Spec #194 : pendant le combat entre joueurs, celui qui doit agir ; après, le défenseur en
    // défense complète jusqu'à la fin de son tour (D2).
    if let Some(duel) = &state.duel {
        if let Some(actor) = duel.actor() {
            return Some(actor);
        }
        let choosing = state
            .player(duel.defender)
            .is_some_and(PlayerState::turn_end_choice_pending);
        if duel.attendance == Some(crate::Attendance::Full) && (!duel.defender_done || choosing) {
            return Some(duel.defender);
        }
    }
    Some(state.active)
}

/// MKUE p. 4, 3.a : parmi ceux qui n'ont pas de tactique, la plus faible Gloire ; à égalité, le
/// plus bas dans l'ordre du tour.
fn tactic_picker(state: &GameState) -> Option<PlayerId> {
    lowest_fame(state, |p| p.tactic.is_none())
}

/// Spec #198 (D3) : celui qui choisira sa tactique le premier à la manche suivante.
fn team_remover(state: &GameState) -> Option<PlayerId> {
    lowest_fame(state, |_| true)
}

/// Parmi les joueurs retenus par `keep`, la plus faible Gloire ; à égalité, le plus bas dans
/// l'ordre du tour.
fn lowest_fame(state: &GameState, keep: fn(&PlayerState) -> bool) -> Option<PlayerId> {
    state
        .turn_order
        .iter()
        .enumerate()
        .filter_map(|(rank, &id)| Some((rank, id, state.player(id)?)))
        .filter(|(_, _, p)| keep(p))
        .min_by_key(|&(rank, _, p)| (p.fame, std::cmp::Reverse(rank)))
        .map(|(_, id, _)| id)
}

/// Spec #191 : à plusieurs, les `TurnStarted` que les actions de `player` produisent comme en solo
/// (le même joueur rejoue) sont remis dans l'ordre du tour. Pendant le choix des tactiques, la
/// prise ne commence pas de tour tant qu'un autre doit choisir ; la dernière fixe l'ordre du tour
/// (MKUE p. 4, 3.c) et ouvre le tour du premier. Ensuite, le tour passe au suivant (p. 4, 4.a),
/// sauf le tour de plus d'Au bon moment (tactique de Jour 6).
pub(in crate::engine) fn with_turn_order(
    state: &GameState,
    player: PlayerId,
    events: Vec<Event>,
) -> Vec<Event> {
    if !state.is_multiplayer() {
        return events;
    }
    let mut current = state.clone();
    let mut result = Vec::with_capacity(events.len());
    for event in events {
        let replaced = match event {
            Event::TurnStarted { player: p, turn } if p == player => {
                handed_over(&current, player, turn)
            }
            other => vec![other],
        };
        for event in replaced {
            // Spec #267 : le tour du propriétaire, joué ou passé, reprend ses compétences du centre
            // (MKUE p. 5, 4.b ; p. 6, 2.c).
            for returned in center_returns(&current, &event) {
                current = apply(current, &returned);
                result.push(returned);
            }
            current = apply(current, &event);
            result.push(event);
        }
    }
    result
}

/// Spec #267 : en coopératif, ce que le début (ou le passage) du tour d'un joueur rend de ses
/// compétences encore au centre. Spec #206 : les compétitives aussi, au début d'un tour
/// supplémentaire compris (Compendium, *Time Bending* S14) ; Source gelée attend le cristal quand le
/// tour est joué.
fn center_returns(state: &GameState, event: &Event) -> Vec<Event> {
    let (player, played) = match event {
        Event::TurnStarted { player, .. } => (player, true),
        Event::ExtraTurnStarted { player } if !state.is_cooperative() => (player, true),
        Event::RoundOrderTokenFlippedBack { player } | Event::TurnForfeited { player } => {
            (player, false)
        }
        _ => return Vec::new(),
    };
    // Au bon moment remet le jeton face visible sans passer de tour.
    let right_moment = state
        .player(*player)
        .and_then(|p| p.tactic.as_ref())
        .is_some_and(|tactic| tactic.right_moment);
    let returns = |advantage: &&CenterAdvantage| {
        state.is_cooperative()
            || (advantage.skill.definition().competitive
                && if played {
                    advantage.skill != Skill::SourceFreeze
                } else {
                    !right_moment
                })
    };
    state
        .center_advantages(*player)
        .iter()
        .filter(returns)
        .map(|advantage| Event::CenterSkillReturned {
            player: *player,
            skill: advantage.skill,
        })
        .collect()
}

/// Ce qui remplace le `TurnStarted { player, turn }` produit comme en solo.
fn handed_over(state: &GameState, player: PlayerId, turn: u32) -> Vec<Event> {
    // Spec #197 (MKUE p. 13, 8 ; *Cities* S16) : après une fin de tour de l'assaut coopératif, la
    // suivante ; après la dernière, le tour qui suit celui de l'initiateur.
    if let Some(assault) = &state.cooperative_assault
        && assault.stage == crate::CooperativeStage::TurnEnds
        && assault.involves(player)
    {
        if !assault.turn_ends.is_empty() {
            return Vec::new();
        }
        // Spec #197 (D3 ; Compendium, *Time Bending* S11) : le tour en plus de l'initiateur.
        if state
            .player(assault.initiator)
            .is_some_and(|p| p.extra_turn_pending)
        {
            return vec![Event::ExtraTurnStarted {
                player: assault.initiator,
            }];
        }
        return after_turn_of(state, assault.initiator, turn);
    }
    // Seule la prise d'une tactique (ou le choix qui la suit) ouvre un tour 1 ; la fin d'un tour
    // ouvre le tour suivant de la manche.
    if turn == 1 {
        if state.players.iter().any(|p| p.tactic.is_none()) {
            let follow_up = state.player(player).is_some_and(|p| p.tactic_follow_up);
            return follow_up
                .then_some(Event::TacticFollowUpDone { player })
                .into_iter()
                .collect();
        }
        let mut order = state.turn_order.clone();
        order.sort_by_key(|&id| {
            state
                .player(id)
                .and_then(|p| p.tactic.as_ref())
                .map(|tactic| tactic.tactic.number())
        });
        let first = order.first().copied().unwrap_or(player);
        let set = Event::RoundOrderSet { order };
        // Le dernier à choisir a fait le choix qui suit sa prise (Faux départ…) : il est fait
        // même si un autre joue en premier.
        let done = state
            .player(player)
            .is_some_and(|p| p.tactic_follow_up)
            .then_some(Event::TacticFollowUpDone { player });
        // Spec #198 : le fantôme à la plus petite tactique joue avant le premier joueur.
        let after = apply(state.clone(), &set);
        let dummy = (after.turn_seats().first() == Some(&crate::TurnSeat::Dummy))
            .then(|| dummy_seat_turn(&after, false))
            .flatten();
        let mut events: Vec<Event> = done.into_iter().collect();
        events.push(set);
        events.extend(dummy);
        events.push(Event::TurnStarted {
            player: first,
            turn: 1,
        });
        return events;
    }
    after_turn_of(state, player, turn)
}

/// Le tour qui suit celui de `player` : son tour de plus d'Au bon moment, ou le suivant.
fn after_turn_of(state: &GameState, player: PlayerId, turn: u32) -> Vec<Event> {
    let right_moment = state
        .player(player)
        .and_then(|p| p.tactic.as_ref())
        .is_some_and(|tactic| tactic.right_moment);
    if right_moment {
        return vec![Event::TurnStarted { player, turn }];
    }
    next_turn(state, player, turn)
}

/// Le tour suivant celui de `player` (MKUE p. 4, 4.a) : le suivant dans l'ordre du tour, ou, une
/// fois la fin de la manche annoncée, le suivant qui doit encore son dernier tour de la manche
/// (p. 6, 3), qui le passe s'il n'a plus ni main ni deck (3.d) ; une fois la fin de la partie
/// annoncée, le suivant qui doit encore son dernier tour (p. 18). Plus personne : la manche finit,
/// ou la partie.
///
/// Spec #198 : à plusieurs avec le fantôme, il joue en passant sa place ; la fin de la manche
/// annoncée par un joueur, il doit encore son dernier tour si sa place vient avant celle de
/// l'annonceur à partir de `player`.
pub(in crate::engine) fn next_turn(state: &GameState, player: PlayerId, turn: u32) -> Vec<Event> {
    let mut events = Vec::new();
    let mut state = state.clone();
    let seats = state.seats_after(player);
    let announcer = state.round_announced.map(crate::TurnSeat::Player);
    let dummy_due = match announcer {
        Some(announcer) => {
            seats
                .iter()
                .position(|&seat| seat == crate::TurnSeat::Dummy)
                < seats.iter().position(|&seat| seat == announcer)
        }
        None => true,
    };
    for seat in seats {
        let id = match seat {
            crate::TurnSeat::Dummy => {
                if let Some(event) = dummy_seat_turn(&state, dummy_due) {
                    state = apply(state, &event);
                    events.push(event);
                }
                continue;
            }
            crate::TurnSeat::Player(id) => id,
        };
        let state = &state;
        let game_end_due =
            state.last_turn != LastTurn::NotAnnounced && !state.round_end_announced();
        let due = if state.round_end_announced() {
            state.round_turns_due.contains(&id)
        } else if game_end_due {
            state.last_turns_due.contains(&id)
        } else {
            true
        };
        if !due {
            continue;
        }
        // Spec #194 (MKUE p. 6, 2 ; p. 12, 3.a) : le jeton retourné, ce tour est passé.
        if state.round_order_flipped(id) {
            events.push(Event::RoundOrderTokenFlippedBack { player: id });
            continue;
        }
        if state.round_end_announced() && state.player(id).is_some_and(must_announce_end_of_round) {
            events.push(Event::TurnForfeited { player: id });
            continue;
        }
        events.push(Event::TurnStarted { player: id, turn });
        return events;
    }
    events.push(if state.round_end_announced() {
        Event::RoundEnded { round: state.round }
    } else {
        Event::GameEnded {
            reason: crate::game_end::last_turn_reason(&state),
        }
    });
    events
}
