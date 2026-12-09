//! `decide` : combat entre joueurs (spec #194).

use super::*;

/// Les événements d'une action de ce thème, déjà validée.
pub(super) fn duel_actions(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    _rngs: &mut GameRngs,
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
        _ => Ok(Vec::new()),
    }
}
