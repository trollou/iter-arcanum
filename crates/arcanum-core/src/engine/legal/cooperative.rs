//! Actions légales de l'assaut coopératif de cité (spec #197, MKUE p. 13).

use super::*;
use crate::{CooperativeAssaultOffer, CooperativeStage};

/// Une cité que `player` peut proposer d'attaquer, et ses partenaires invitables.
struct Proposable {
    city: Hex,
    defenders: usize,
    partners: Vec<PlayerId>,
    /// Spec #273 : hors de portée d'un pas, elle s'attaque par Attaque souterraine.
    by_spell: bool,
}

/// Spec #197, #273 (MKUE p. 13, 1, 2.a à 2.d ; Compendium, *Cities* S9, S10) : les cités que `player`
/// peut proposer d'attaquer avec des héros invitables ; celles à un pas d'abord, puis par coordonnées.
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
    let mut cities: Vec<(bool, Hex)> = state
        .cities
        .iter()
        .filter(|(_, city)| !city.is_conquered())
        .map(|(&hex, _)| (!one_step_away(state, player, hex), hex))
        .collect();
    cities.sort();
    cities
        .into_iter()
        .filter_map(|(by_spell, city)| {
            let defenders = state
                .site_hexes(city)
                .into_iter()
                .map(|hex| state.enemy_tokens_at(hex).len())
                .sum();
            let partners: Vec<PlayerId> = state
                .order_after(player)
                .into_iter()
                .filter(|&id| id != player && beside(state, id, city))
                .collect();
            // Le sort se cherche en dernier : c'est ce qui coûte.
            let proposable = defenders >= 2
                && !partners.is_empty()
                && (!by_spell || attacks_underground(state, p, city));
            proposable.then_some(Proposable {
                city,
                defenders,
                partners,
                by_spell,
            })
        })
        .collect()
}

/// Spec #273 : la cité est voisine de la figurine, ou à deux cases avec Distorsion spatiale
/// (Compendium, *Cities* S10). Spec #502 : l'une ou l'autre moitié d'une Mégapole, ici comme pour
/// tout ce qui suit (MKUE p. 18).
pub(crate) fn one_step_away(state: &GameState, player: PlayerId, city: Hex) -> bool {
    let bending = state.move_rules(player).space_bending;
    let hexes = state.site_hexes(city);
    state.figure(player).is_some_and(|figure| {
        crate::steps(figure, bending)
            .iter()
            .any(|to| hexes.contains(to))
    })
}

/// Spec #273 (MKUE p. 13, 2.c, note) : Attaque souterraine se lance maintenant vers `city`, de la main
/// ou de l'offre de sorts.
fn attacks_underground(state: &GameState, p: &PlayerState, city: Hex) -> bool {
    let spell = DeedCard::Spell(crate::Spell::UndergroundTravel);
    let Some(definition) = spell.definition() else {
        return false;
    };
    let talented = p
        .modifiers
        .iter()
        .any(|modifier| modifier.kind == ModifierKind::CastFromOffer(definition.color));
    let offered = state
        .offer(Offer::Spells)
        .iter()
        .filter(|_| talented)
        .filter_map(|card| card.deed());
    let held = p.hand.iter().copied().map(|card| (card, false));
    // Ce seul sort : énumérer toutes les cartes coûterait à chaque vue.
    let casts = held
        .chain(offered.map(|card| (card, true)))
        .filter(|(card, _)| card.card() == spell)
        .flat_map(|(card, from_offer)| cast_actions(state, p, card, definition, from_offer))
        .collect();
    let hexes = state.site_hexes(city);
    legal_among(with_choices(state, p, casts))
        .iter()
        .any(|action| arrival(action).is_some_and(|to| hexes.contains(&to)))
}

/// La case où un sort ou une compétence emmène la figurine.
fn arrival(action: &Action) -> Option<Hex> {
    match action {
        Action::PlayCard {
            play: CardPlay::Cast { targets, .. },
            ..
        } => targets.destination,
        Action::UseSkill {
            target: Some(SkillTarget::Space(hex)),
            ..
        } => Some(*hex),
        _ => None,
    }
}

/// Spec #273 (C14) : l'initiateur, pas encore entré dans la cité, y viendra par Attaque souterraine.
/// Public : proposer de loin le montre.
pub(crate) fn cooperative_by_spell(state: &GameState) -> bool {
    state.cooperative_assault.as_ref().is_some_and(|assault| {
        let hexes = state.site_hexes(assault.city);
        let figure = state.figure(assault.initiator);
        assault.current == 0
            && !figure.is_some_and(|figure| hexes.contains(&figure))
            && !one_step_away(state, assault.initiator, assault.city)
    })
}

/// MKUE p. 13, 2.d : voisin de la cité, jeton d'ordre du tour face visible ; avoir déjà joué ne
/// compte pas (*Cities* S16).
fn beside(state: &GameState, player: PlayerId, city: Hex) -> bool {
    let hexes = state.site_hexes(city);
    state.player(player).is_some_and(|p| {
        p.figure
            .is_some_and(|figure| hexes.iter().any(|hex| hex.is_adjacent(figure)))
            && !p.round_order_flipped
    })
}

/// MKUE p. 13, 2.d : une carte autre qu'une Blessure en main.
pub(crate) fn holds_a_deed(state: &GameState, player: PlayerId) -> bool {
    state
        .hand(player)
        .iter()
        .any(|card| !card.card().is_wound())
}

/// Spec #197 (C2), #273 : ce que `player` peut proposer, pour sa vue, cité par cité.
/// `decision` : la décision en attente, déjà calculée par la vue.
pub(crate) fn cooperative_assault_offers(
    state: &GameState,
    player: PlayerId,
    decision: Option<PendingDecision>,
) -> Vec<CooperativeAssaultOffer> {
    if decision.map(|decision| decision.player) != Some(player) {
        return Vec::new();
    }
    proposable(state, player)
        .into_iter()
        .filter_map(|proposable| {
            let city = state.city(proposable.city)?;
            Some(CooperativeAssaultOffer {
                city: proposable.city,
                color: city.color,
                level: city.total_level(),
                defenders: u8::try_from(proposable.defenders).unwrap_or(u8::MAX),
                partners: proposable.partners,
                by_spell: proposable.by_spell,
            })
        })
        .collect()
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
/// Spec #273 : directement dans la cité, donc ni trajet (deux pas au moins), ni effet qui mène ailleurs.
fn before_entering(state: &GameState, player: PlayerId, p: &PlayerState, city: Hex) -> Vec<Action> {
    let mut actions = card_actions(state, player);
    actions.extend(unit_actions(state, player));
    actions.extend(skill_actions(state, player));
    let hexes = state.site_hexes(city);
    actions.retain(|action| arrival(action).is_none_or(|to| hexes.contains(&to)));
    actions.extend(healing_actions(state, player));
    actions.extend(
        affordable_moves(state, player)
            .into_iter()
            .filter(|(to, _)| hexes.contains(to))
            .map(|(to, _)| Action::MoveHero { to }),
    );
    actions.extend(keep_die_action(p));
    actions.extend(right_moment_action(p));
    actions.push(Action::GiveUpCooperativeAssault);
    actions
}
