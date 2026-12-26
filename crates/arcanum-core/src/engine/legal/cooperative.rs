//! Actions légales de l'assaut coopératif de cité (spec #197, MKUE p. 13).

use super::*;
use crate::{CooperativeAssaultOffer, CooperativeStage};

/// Une cité que `player` peut proposer d'attaquer, et ses partenaires invitables.
struct Proposable {
    city: Hex,
    defenders: usize,
    partners: Vec<PlayerId>,
}

/// Spec #197 (MKUE p. 13, 1, 2.a à 2.d ; Compendium, *Cities* S9, S10) : les cités voisines de
/// `player` qu'il peut proposer d'attaquer avec des héros invitables.
fn proposable(state: &GameState, player: PlayerId) -> Vec<Proposable> {
    let mut cities = candidates(state, player);
    for city in &mut cities {
        city.partners.retain(|&id| holds_a_deed(state, id));
    }
    cities.retain(|city| !city.partners.is_empty());
    cities
}

/// Spec #302 : les partenaires dont `player` sait, par ce qu'il peut proposer, s'ils ont en main une
/// carte autre qu'une Blessure.
pub(crate) fn cooperative_candidates(state: &GameState, player: PlayerId) -> Vec<PlayerId> {
    let cities = candidates(state, player);
    let all: std::collections::BTreeSet<PlayerId> =
        cities.into_iter().flat_map(|city| city.partners).collect();
    all.into_iter().collect()
}

/// [`proposable`], sans regarder la main des partenaires.
fn candidates(state: &GameState, player: PlayerId) -> Vec<Proposable> {
    let Some(p) = state.player(player) else {
        return Vec::new();
    };
    let Some(figure) = p.figure else {
        return Vec::new();
    };
    let allowed = state
        .scenario()
        .is_some_and(crate::Scenario::cooperative_assault_allowed)
        && state.active == player
        && state.cooperative_assault.is_none()
        && state.duel.is_none()
        && !state.round_end_announced()
        && state.last_turn == LastTurn::NotAnnounced
        && !turn_action_taken(p)
        && p.assault.is_none()
        && !other_player_on(state, player, figure);
    if !allowed {
        return Vec::new();
    }
    let mut cities: Vec<Hex> = state
        .cities
        .iter()
        .filter(|(_, city)| !city.is_conquered())
        .map(|(&hex, _)| hex)
        .collect();
    cities.sort();
    cities
        .into_iter()
        .filter_map(|city| {
            let defenders = state.enemy_tokens_at(city).len();
            let partners: Vec<PlayerId> = state
                .order_after(player)
                .into_iter()
                .filter(|&id| id != player && beside(state, id, city))
                .collect();
            // Spec #273 : voisin de la cité, ou capable d'y entrer avec Attaque souterraine.
            (defenders >= 2
                && !partners.is_empty()
                && (crate::steps(figure, state.move_rules(player).space_bending).contains(&city)
                    || !attacks_underground(state, player, city).is_empty()))
            .then_some(Proposable {
                city,
                defenders,
                partners,
            })
        })
        .collect()
}

/// Spec #273 (MKUE p. 13, 2.c, note) : les façons de lancer Attaque souterraine vers `city`.
fn attacks_underground(state: &GameState, player: PlayerId, city: Hex) -> Vec<Action> {
    card_actions(state, player)
        .into_iter()
        .filter(|action| leaves(action) == Some(city))
        .collect()
}

/// L'arrivée d'une carte qui déplace la figurine.
fn leaves(action: &Action) -> Option<Hex> {
    match action {
        Action::PlayCard {
            card,
            play: play @ crate::CardPlay::Cast { targets, .. },
        } => match card.effect(*play) {
            Some(Effect::UndergroundMove { .. } | Effect::FlyMove { .. }) => targets.destination,
            _ => None,
        },
        _ => None,
    }
}

/// MKUE p. 13, 2.d : voisin de la cité, jeton d'ordre du tour face visible ; avoir déjà joué ne
/// compte pas (*Cities* S16).
fn beside(state: &GameState, player: PlayerId, city: Hex) -> bool {
    state.player(player).is_some_and(|p| {
        p.figure.is_some_and(|hex| hex.is_adjacent(city)) && !p.round_order_flipped
    })
}

/// MKUE p. 13, 2.d : une carte autre qu'une Blessure en main.
pub(crate) fn holds_a_deed(state: &GameState, player: PlayerId) -> bool {
    state
        .hand(player)
        .iter()
        .any(|card| !card.card().is_wound())
}

/// Spec #197 (C2) : ce que `player` peut proposer, pour sa vue : la première cité.
/// `decision` : la décision en attente, déjà calculée par la vue.
pub(crate) fn cooperative_assault_offer(
    state: &GameState,
    player: PlayerId,
    decision: Option<PendingDecision>,
) -> Option<CooperativeAssaultOffer> {
    if decision.map(|decision| decision.player) != Some(player) {
        return None;
    }
    let first = proposable(state, player).into_iter().next()?;
    let city = state.city(first.city)?;
    Some(CooperativeAssaultOffer {
        city: first.city,
        color: city.color,
        level: city.level,
        defenders: u8::try_from(first.defenders).unwrap_or(u8::MAX),
        partners: first.partners,
    })
}

/// Spec #197 (C1, MKUE p. 13, 3.a et 3.b) : chaque groupe d'invités, dans l'ordre du tour, et
/// chaque répartition des défenseurs restants, au moins un chacun.
pub(super) fn proposal_actions(state: &GameState, player: PlayerId) -> Vec<Action> {
    let mut actions = Vec::new();
    for proposable in proposable(state, player) {
        let partners = &proposable.partners;
        for size in 1..=partners.len().min(proposable.defenders - 1) {
            for group in combinations_of(partners, size) {
                for counts in compositions(proposable.defenders, size + 1) {
                    let shares = std::iter::once(player)
                        .chain(group.iter().copied())
                        .zip(counts)
                        .collect();
                    actions.push(Action::ProposeCooperativeAssault {
                        city: proposable.city,
                        shares,
                    });
                }
            }
        }
    }
    actions
}

/// Les sous-ensembles de `size` éléments de `items`, dans leur ordre.
fn combinations_of(items: &[PlayerId], size: usize) -> Vec<Vec<PlayerId>> {
    if size == 0 {
        return vec![Vec::new()];
    }
    let mut result = Vec::new();
    for (index, &item) in items.iter().enumerate() {
        for mut rest in combinations_of(&items[index + 1..], size - 1) {
            rest.insert(0, item);
            result.push(rest);
        }
    }
    result
}

/// Les suites de `parts` nombres d'au moins 1 qui font `total`, dans l'ordre croissant.
fn compositions(total: usize, parts: usize) -> Vec<Vec<u8>> {
    if parts == 1 {
        return u8::try_from(total)
            .map(|n| vec![vec![n]])
            .unwrap_or_default();
    }
    let mut result = Vec::new();
    for first in 1..=total.saturating_sub(parts - 1) {
        for mut rest in compositions(total - first, parts - 1) {
            rest.insert(0, u8::try_from(first).unwrap_or(u8::MAX));
            result.push(rest);
        }
    }
    result
}

/// Spec #197 : pendant l'assaut coopératif, le joueur qui doit choisir ; `None` : le joueur dont
/// c'est le tour.
pub(crate) fn cooperative_decider(state: &GameState) -> Option<PlayerId> {
    let assault = state.cooperative_assault.as_ref()?;
    match assault.stage {
        CooperativeStage::Proposal => assault.invitee_to_answer(),
        CooperativeStage::Assaults => assault.current_participant(),
        // MKUE p. 11 : les choix de fin de tour (niveaux…) avant la fin de tour du suivant.
        CooperativeStage::TurnEnds => assault
            .participants()
            .find(|&id| {
                state
                    .player(id)
                    .is_some_and(PlayerState::turn_end_choice_pending)
            })
            .or_else(|| assault.turn_ends.first().copied()),
    }
}

/// Spec #197 : les actions du joueur pendant l'assaut coopératif, quand elles diffèrent des
/// actions habituelles ; `None` sinon.
pub(super) fn cooperative_available_actions(
    state: &GameState,
    player: PlayerId,
) -> Option<Vec<Action>> {
    let assault = state.cooperative_assault.as_ref()?;
    match assault.stage {
        // MKUE p. 13, 3.c : accepter ou refuser.
        CooperativeStage::Proposal => Some(if assault.invitee_to_answer() == Some(player) {
            vec![
                Action::AnswerCooperativeAssault { accept: true },
                Action::AnswerCooperativeAssault { accept: false },
            ]
        } else {
            Vec::new()
        }),
        CooperativeStage::Assaults => {
            if assault.current_participant() != Some(player) {
                return Some(Vec::new());
            }
            let p = state.player(player)?;
            // Entré dans la cité : l'assaut habituel (défis, combat).
            if p.assault.is_some() {
                return None;
            }
            Some(before_entering(state, player, p, assault.city))
        }
        // MKUE p. 13, 8 : soins, effets spéciaux et fin de tour, chacun à son tour.
        CooperativeStage::TurnEnds => Some(if assault.turn_ends.first() == Some(&player) {
            let mut actions = card_actions(state, player);
            actions.extend(unit_actions(state, player));
            actions.extend(skill_actions(state, player));
            actions.extend(healing_actions(state, player));
            actions.extend(end_turn_actions(state, player));
            actions
        } else {
            Vec::new()
        }),
    }
}

/// MKUE p. 13, 6.b et 6.c ; Compendium, *Cities* S9, S18 : avant d'entrer, les cartes, les
/// unités, les compétences, la Source et les soins, puis entrer dans la cité ou renoncer (D2).
fn before_entering(state: &GameState, player: PlayerId, p: &PlayerState, city: Hex) -> Vec<Action> {
    let mut actions = card_actions(state, player);
    // Spec #273 : aucun sort n'emmène ailleurs que dans la cité (reste la compétence Vol).
    actions.retain(|action| leaves(action).is_none_or(|to| to == city));
    actions.extend(unit_actions(state, player));
    actions.extend(skill_actions(state, player));
    actions.extend(healing_actions(state, player));
    actions.extend(
        affordable_moves(state, player)
            .into_iter()
            .filter(|&(to, _)| to == city)
            .map(|(to, _)| Action::MoveHero { to }),
    );
    // Spec #273 : pas de trajet, deux pas au moins n'entrent jamais directement dans la cité.
    actions.extend(keep_die_action(p));
    actions.extend(right_moment_action(p));
    actions.push(Action::GiveUpCooperativeAssault);
    actions
}
