//! `decide` : assaut coopératif de cité (spec #197).

use super::*;

/// Les événements d'une action de ce thème, déjà validée.
pub(super) fn cooperative_actions(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    match action {
        // MKUE p. 13, 3 : la proposition, publique ; la décision passe au premier invité.
        Action::ProposeCooperativeAssault { city, shares } => {
            Ok(vec![Event::CooperativeAssaultProposed {
                initiator: player,
                city: *city,
                shares: shares.clone(),
            }])
        }
        Action::AnswerCooperativeAssault { accept } => answer(state, player, *accept, rngs),
        _ => Err(ActionError::NotLegal),
    }
}

/// MKUE p. 13, 3.c à 5 : la réponse ; au dernier accord, les jetons des invités retournés (p. 6,
/// 2) puis les parts tirées au hasard.
fn answer(
    state: &GameState,
    player: PlayerId,
    accept: bool,
    rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    let assault = state
        .cooperative_assault
        .as_ref()
        .ok_or(ActionError::NotLegal)?;
    let mut events = vec![Event::CooperativeAssaultAnswered { player, accept }];
    let last = assault.participants().skip(1).last() == Some(player);
    if !accept || !last {
        return Ok(events);
    }
    events.extend(
        assault
            .participants()
            .skip(1)
            .map(|player| Event::RoundOrderTokenFlipped { player }),
    );
    let mut defenders = state.enemy_tokens_at(assault.city).to_vec();
    defenders.shuffle(rngs.rng(RngUsage::CooperativeAssault));
    let mut drawn = defenders.into_iter();
    let shares = assault
        .shares
        .iter()
        .map(|share| {
            (
                share.player,
                drawn.by_ref().take(usize::from(share.count)).collect(),
            )
        })
        .collect();
    events.push(Event::CooperativeAssaultStarted { shares });
    Ok(events)
}
