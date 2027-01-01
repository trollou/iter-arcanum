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
        // D2 : sa part reste invaincue, puis le participant suivant.
        Action::GiveUpCooperativeAssault => {
            let given_up = Event::CooperativeAssaultGivenUp { player };
            let after = apply(state.clone(), &given_up);
            let mut events = vec![given_up];
            events.extend(cooperative_next(&after));
            Ok(events)
        }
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
    // Spec #502 : toute la garnison d'une Mégapole, mélangée.
    let mut defenders: Vec<EnemyToken> = state
        .site_hexes(assault.city)
        .into_iter()
        .flat_map(|hex| state.enemy_tokens_at(hex).to_vec())
        .collect();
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

/// MKUE p. 13, 6.a : après le combat (ou la renonciation) du participant en cours, le suivant.
pub(super) fn cooperative_next(state: &GameState) -> Vec<Event> {
    let Some(assault) = state.cooperative_assault.as_ref() else {
        return Vec::new();
    };
    if let Some(next) = assault.shares.get(assault.current + 1) {
        return vec![Event::CooperativeAssaultTurn {
            player: next.player,
        }];
    }
    let city = assault.city;
    let mut events = Vec::new();
    if state.is_defended(city) {
        let hexes = state.site_hexes(city);
        // MKUE p. 13, 7.a ; Compendium, *Cities* S1 : chacun revient sur sa case d'entrée.
        events.extend(assault.participants().filter_map(|player| {
            let entered = state
                .assault(player)
                .filter(|entered| hexes.contains(&entered.site))?;
            Some(Event::HeroWithdrew {
                player,
                from: entered.site,
                to: entered.from,
            })
        }));
    } else {
        // MKUE p. 13, 7 ; *Cities* S3 : le Seigneur, le plus de Boucliers, le premier posé à
        // égalité ; *Cities* S17 : l'initiateur est le conquérant.
        let shields = state
            .city(city)
            .map(|city| city.shields.clone())
            .unwrap_or_default();
        events.push(Event::CityConquered {
            hex: city,
            leader: crate::CityState::leader_of(&shields).unwrap_or(assault.initiator),
        });
        events.extend(crate::game_end::conquest_last_turn(
            state,
            assault.initiator,
            &events,
        ));
    }
    events.push(Event::CooperativeAssaultCombatsEnded);
    events
}
