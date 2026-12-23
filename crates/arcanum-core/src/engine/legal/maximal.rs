//! Actions légales d'Effet maximum (spec #6) : ses cibles, puis les répétitions de l'Effet maximum
//! en cours, une par une.

use super::*;

/// Les jeux d'Effet maximum `maximal` (`play_with` : sa façon de jouer avec une cible), avec chaque
/// autre carte action de la main dont toutes les répétitions sont possibles (Q1).
pub(super) fn maximal_target_actions(
    state: &GameState,
    player: PlayerId,
    p: &PlayerState,
    maximal: CardId,
    play_with: impl Fn(CardId) -> CardPlay,
) -> Vec<Action> {
    // Deux exemplaires d'une même carte ont la même réponse : une seule recherche (issue #335).
    let mut known: Vec<(DeedCard, bool)> = Vec::new();
    let mut possible = |target: CardId, play: &CardPlay| {
        if let Some(&(_, possible)) = known.iter().find(|(card, _)| *card == target.card()) {
            return possible;
        }
        let possible = play_card_events(state, player, &maximal, play, &mut simulation_rngs())
            .is_ok_and(|events| chain_possible(applied(state.clone(), &events), player));
        known.push((target.card(), possible));
        possible
    };
    p.hand
        .iter()
        .copied()
        .filter(|&target| target != maximal && is_action_card(target))
        .map(|target| (target, play_with(target)))
        .filter(|(target, play)| possible(*target, play))
        .map(|(_, play)| Action::PlayCard {
            card: maximal,
            play,
        })
        .collect()
}

/// Les répétitions de l'Effet maximum en cours qui laissent un enchaînement des suivantes (Q1).
pub(super) fn repetition_actions(state: &GameState, player: PlayerId) -> Vec<Action> {
    let Some(maximal) = state.maximal_effect(player) else {
        return Vec::new();
    };
    let in_hand = with_target_in_hand(state.clone(), player, maximal.target);
    repetition_candidates(&in_hand, player, &maximal)
        .into_iter()
        .filter(|(play, unit)| possible_after(&in_hand, player, &maximal, play, *unit))
        .map(|(play, unit)| Action::PlayRepetition { play, unit })
        .collect()
}

/// Vrai s'il reste un enchaînement de toutes les répétitions de l'Effet maximum en cours, ou s'il
/// n'y en a pas (Q1). Prend l'état pour ne pas le copier (issue #335).
pub(in crate::engine) fn chain_possible(state: GameState, player: PlayerId) -> bool {
    let Some(maximal) = state.maximal_effect(player) else {
        return true;
    };
    let in_hand = with_target_in_hand(state, player, maximal.target);
    repetition_candidates(&in_hand, player, &maximal)
        .iter()
        .any(|(play, unit)| possible_after(&in_hand, player, &maximal, play, *unit))
}

/// La répétition jouée pour voir, depuis l'état où la cible est remise en main : vrai si elle pioche
/// (les cartes à piocher ne comptent pas, mais peuvent servir : Q1), sinon si un enchaînement des
/// suivantes reste possible sans les cartes qui viendront dans les offres ni les faces des dés
/// relancés.
fn possible_after(
    in_hand: &GameState,
    player: PlayerId,
    maximal: &MaximalEffect,
    play: &CardPlay,
    unit: Option<UnitCard>,
) -> bool {
    let Ok(events) =
        repetition_events_in_hand(in_hand, player, maximal, play, unit, &mut simulation_rngs())
    else {
        return false;
    };
    // La dernière répétition n'a pas de suite à chercher : pas de copie de l'état (issue #335).
    if maximal.played() + maximal.lost + 1 >= maximal.total
        || events
            .iter()
            .any(|event| matches!(event, Event::CardDrawn { .. }))
    {
        return true;
    }
    let known: Vec<Event> = events
        .into_iter()
        .filter(|event| !matches!(event, Event::OfferCardDealt { .. }))
        .map(|event| match event {
            // Une face inconnue : le noir ne paie aucune couleur de base.
            Event::DieRerolled { die, .. } => Event::DieRerolled {
                die,
                color: ManaColor::Black,
            },
            other => other,
        })
        .collect();
    let mut before = in_hand.clone();
    if let Some(p) = before.player_mut(player) {
        // La cible, que `with_target_in_hand` a mise en dernier.
        p.hand.pop();
    }
    chain_possible(applied(before, &known), player)
}

/// Les répétitions de `maximal`, l'Effet maximum en cours : les jeux de la cible, remise en main dans
/// `in_hand`, de base (Effet maximum de base) ou renforcés sans payer (renforcé), avec leurs choix.
fn repetition_candidates(
    in_hand: &GameState,
    player: PlayerId,
    maximal: &MaximalEffect,
) -> Vec<(CardPlay, Option<UnitCard>)> {
    let target = maximal.target;
    let Some(p) = in_hand.player(player) else {
        return Vec::new();
    };
    let plays = one_card_actions(in_hand, player, p, target, maximal.strong);
    with_choices(in_hand, p, plays)
        .into_iter()
        .filter(|action| !invokes_played_card(action))
        .filter_map(|action| match action {
            Action::PlayCard { card, play } if card == target => Some((play, None)),
            Action::PlayCardOnUnit { card, play, target } if card == maximal.target => {
                Some((play, Some(target)))
            }
            _ => None,
        })
        .filter(|(play, _)| match play {
            CardPlay::Boosted { .. } => maximal.strong,
            CardPlay::Basic { with: None, .. } => {
                !maximal.strong && !converts_crystal(target, play)
            }
            _ => false,
        })
        .collect()
}

/// Vrai pour un cristal payé pour lui-même (Cristallisation de base) : permis pour la carte seule
/// (spec 025, L1), pas pour une répétition, sans quoi trois répétitions se paieraient d'un seul
/// mana (Compendium, *Maximal Effect* S1 : « If you cannot convert three mana… »).
fn converts_crystal(target: CardId, play: &CardPlay) -> bool {
    let CardPlay::Basic {
        option,
        mana: Some(ManaPayment::Crystal),
        ..
    } = play
    else {
        return false;
    };
    matches!(
        target
            .card()
            .definition()
            .and_then(|definition| definition.basic.option(*option)),
        Some(Effect::PayForCrystal(_))
    )
}

/// L'état après `events`.
fn applied(state: GameState, events: &[Event]) -> GameState {
    events.iter().fold(state, apply)
}

/// Un générateur pour jouer pour voir : ce qu'il tire ne compte pas (Q1).
fn simulation_rngs() -> GameRngs {
    GameRngs::new(0)
}
