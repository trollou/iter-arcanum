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
    Some(state.active)
}

/// MKUE p. 4, 3.a : parmi ceux qui n'ont pas de tactique, la plus faible Gloire ; à égalité, le
/// plus bas dans l'ordre du tour.
fn tactic_picker(state: &GameState) -> Option<PlayerId> {
    state
        .turn_order
        .iter()
        .enumerate()
        .filter_map(|(rank, &id)| Some((rank, id, state.player(id)?)))
        .filter(|(_, _, p)| p.tactic.is_none())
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
            current = apply(current, &event);
            result.push(event);
        }
    }
    result
}

/// Ce qui remplace le `TurnStarted { player, turn }` produit comme en solo.
fn handed_over(state: &GameState, player: PlayerId, turn: u32) -> Vec<Event> {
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
        return vec![
            Event::RoundOrderSet { order },
            Event::TurnStarted {
                player: first,
                turn: 1,
            },
        ];
    }
    let right_moment = state
        .player(player)
        .and_then(|p| p.tactic.as_ref())
        .is_some_and(|tactic| tactic.right_moment);
    let next = if right_moment {
        player
    } else {
        next_in_order(state, player)
    };
    vec![Event::TurnStarted { player: next, turn }]
}

/// Le joueur qui suit `player` dans l'ordre du tour, le premier après le dernier.
fn next_in_order(state: &GameState, player: PlayerId) -> PlayerId {
    let order = &state.turn_order;
    order
        .iter()
        .position(|&id| id == player)
        .and_then(|rank| order.get((rank + 1) % order.len()))
        .copied()
        .unwrap_or(player)
}
