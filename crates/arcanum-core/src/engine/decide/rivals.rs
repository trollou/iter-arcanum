//! Décision des effets contre les autres joueurs (spec #206) : les réponses attendues, ce qu'un sort
//! leur fait quand il est lancé, et les Blessures données.

use super::*;
use crate::{RivalEffect, RivalSource, RivalStage, Spell};

/// Les événements d'une action de ce thème, déjà validée par `decide`.
pub(super) fn rival_actions(
    state: &GameState,
    player: PlayerId,
    action: &Action,
) -> Result<Vec<Event>, ActionError> {
    if let Action::TakeFrozenCrystal { color } = action {
        return frozen_crystal_events(state, player, *color);
    }
    let effect = state.rival_effect.as_ref().ok_or(ActionError::NotLegal)?;
    let (by, spell) = (effect.caster, effect.spell);
    match action {
        Action::DiscardForRival { card } => {
            let discarded = Event::CardDiscardedByOther {
                by,
                spell,
                player,
                card: *card,
            };
            let after = apply(state.clone(), &discarded);
            let mut events = vec![discarded];
            events.extend(forced_answers(after));
            Ok(events)
        }
        Action::StealCard { from, card } => Ok(vec![Event::CardStolen {
            spell,
            from: *from,
            to: player,
            card: *card,
            gained: free_copy(state, player, *card),
        }]),
        Action::TakeLostCrystal { color } => {
            let mut inventory = state.inventory(player);
            Ok(vec![
                Event::LostCrystalTaken {
                    player,
                    color: *color,
                },
                gained_crystal(&mut inventory, player, *color),
            ])
        }
        Action::SpendRivalUnit { owner, unit } => Ok(vec![Event::UnitSpentByOther {
            by,
            spell,
            owner: *owner,
            unit: *unit,
        }]),
        Action::DeclineInteraction => Ok(vec![Event::InteractionDeclined { player }]),
        // L'aiguillage de `decide` n'envoie ici que les actions de ce thème.
        _ => Err(ActionError::NotLegal),
    }
}

/// Source gelée au tour suivant : le cristal (ou un jeton), le dé reste ; la compétence revient.
fn frozen_crystal_events(
    state: &GameState,
    player: PlayerId,
    color: BasicColor,
) -> Result<Vec<Event>, ActionError> {
    let mut inventory = state.inventory(player);
    Ok(vec![
        gained_crystal(&mut inventory, player, color),
        Event::CenterSkillReturned {
            player,
            skill: Skill::SourceFreeze,
        },
    ])
}

/// `card` pour son nouveau propriétaire : avec un autre numéro d'exemplaire s'il a déjà celui-là
/// (deux decks de départ ont les mêmes cartes).
fn free_copy(state: &GameState, player: PlayerId, card: CardId) -> CardId {
    /// Loin des numéros du contenu.
    const STOLEN_COPY: u16 = 1000;
    let mut gained = card;
    while owns_card(state, player, gained) {
        gained = CardId::new(gained.card(), gained.copy().saturating_add(STOLEN_COPY));
    }
    gained
}

/// `player` a cette carte, où qu'elle soit.
fn owns_card(state: &GameState, player: PlayerId, card: CardId) -> bool {
    state.player(player).is_some_and(|p| {
        p.hand
            .iter()
            .chain(p.deck.cards())
            .chain(&p.discard_pile)
            .chain(&p.set_aside)
            .chain(p.play_area.iter().map(|played| &played.card))
            .chain(p.tactic.iter().flat_map(|tactic| &tactic.stored))
            .any(|held| *held == card)
    })
}

/// Ce que le sort `card`, lancé par `play` avec les événements `events`, fait aux autres joueurs, tant
/// que les effets nouveaux sont permis (Compendium, *End of Round* S2), depuis l'offre compris.
pub(super) fn rival_spell_events(
    state: &GameState,
    player: PlayerId,
    card: CardId,
    play: &CardPlay,
    events: &[Event],
    rngs: &mut GameRngs,
) -> Vec<Event> {
    let (DeedCard::Spell(spell), CardPlay::Cast { black, targets, .. }) = (card.card(), play)
    else {
        return Vec::new();
    };
    if !state.interactions_open() || !spell.is_competitive() {
        return Vec::new();
    }
    let after = events.iter().fold(state.clone(), apply);
    let strong = black.is_some();
    match (spell, card.effect(*play)) {
        (Spell::ManaMeltdown, Some(Effect::OthersOnly)) => {
            meltdown_events(&after, player, card, rngs)
        }
        // Brûlure de mana : une Blessure par cristal de la couleur, sans le perdre.
        (Spell::ManaMeltdown, Some(Effect::WoundsPerCrystal(color))) => rivals(&after, player)
            .flat_map(|rival| {
                let count = usize::from(after.inventory(rival).crystals(color));
                std::iter::repeat_n(wound_from(player, card, rival), count)
            })
            .collect(),
        (Spell::MindRead, Some(Effect::GainCrystal(color))) => {
            mind_read_events(after, player, card, color, strong)
        }
        (Spell::EnergyFlow, _) if targets.units.iter().next().is_some() => {
            // Texte : une unité de niveau II au plus, III renforcé.
            let max_level = if strong { 3 } else { 2 };
            let opponents: Vec<PlayerId> = rivals(&after, player)
                .filter(|&rival| spendable_units(&after, rival, max_level).next().is_some())
                .collect();
            if opponents.is_empty() {
                return Vec::new();
            }
            vec![started(
                player,
                card,
                RivalStage::Units {
                    max_level,
                    opponents,
                },
            )]
        }
        _ => Vec::new(),
    }
}

/// Les autres joueurs, dans l'ordre du tour à partir de celui qui suit `player`.
fn rivals(state: &GameState, player: PlayerId) -> impl Iterator<Item = PlayerId> {
    state
        .order_after(player)
        .into_iter()
        .filter(move |&rival| rival != player)
}

fn started(caster: PlayerId, spell: CardId, stage: RivalStage) -> Event {
    Event::RivalEffectStarted {
        effect: RivalEffect {
            caster,
            spell,
            stage,
        },
    }
}

fn wound_from(from: PlayerId, spell: CardId, to: PlayerId) -> Event {
    Event::WoundGiven {
        from,
        to,
        source: RivalSource::Card(spell),
        payment: None,
    }
}

/// Fuite de mana : chaque adversaire perd un cristal tiré parmi tous les siens (Compendium, *Mana
/// Meltdown* S2), ou prend une Blessure ; puis le lanceur choisit un des cristaux perdus.
fn meltdown_events(
    state: &GameState,
    player: PlayerId,
    spell: CardId,
    rngs: &mut GameRngs,
) -> Vec<Event> {
    let mut lost = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    for rival in rivals(state, player) {
        let inventory = state.inventory(rival);
        let crystals: Vec<BasicColor> = BasicColor::ALL
            .into_iter()
            .flat_map(|color| std::iter::repeat_n(color, usize::from(inventory.crystals(color))))
            .collect();
        let Some(&color) = crystals.choose(rngs.rng(RngUsage::LostCrystal)) else {
            events.push(wound_from(player, spell, rival));
            continue;
        };
        events.push(Event::CrystalLost {
            by: player,
            spell,
            player: rival,
            color,
        });
        if !lost.contains(&color) {
            lost.push(color);
        }
    }
    if !lost.is_empty() {
        events.push(started(
            player,
            spell,
            RivalStage::LostCrystals { colors: lost },
        ));
    }
    events
}

/// Lecture d'esprit : chaque adversaire qui a une main répond, dans l'ordre du tour.
fn mind_read_events(
    state: GameState,
    player: PlayerId,
    spell: CardId,
    color: BasicColor,
    steal: bool,
) -> Vec<Event> {
    let victims: Vec<PlayerId> = rivals(&state, player)
        .filter(|&rival| !state.hand(rival).is_empty())
        .collect();
    if victims.is_empty() {
        return Vec::new();
    }
    let event = started(
        player,
        spell,
        RivalStage::Discards {
            color,
            victims,
            discarded: Vec::new(),
            steal,
        },
    );
    let after = apply(state, &event);
    let mut events = vec![event];
    events.extend(forced_answers(after));
    events
}

/// Les réponses sans choix qui suivent : une main sans carte de la couleur est montrée, une seule
/// carte possible est défaussée ; jusqu'à la première victime qui a le choix.
fn forced_answers(mut state: GameState) -> Vec<Event> {
    let mut events = Vec::new();
    while let Some(RivalEffect {
        caster,
        spell,
        stage: RivalStage::Discards { color, victims, .. },
    }) = &state.rival_effect
    {
        let Some(&player) = victims.first() else {
            break;
        };
        let event = match rival_discards(&state, player, *color)[..] {
            [] => Event::HandRevealed {
                by: *caster,
                player,
                cards: state.hand(player).to_vec(),
            },
            [card] => Event::CardDiscardedByOther {
                by: *caster,
                spell: *spell,
                player,
                card,
            },
            _ => break,
        };
        state = apply(state, &event);
        events.push(event);
    }
    events
}

/// Les Blessures données dans `events` : celle d'un paiement déjà puni retirée ; l'assommé ajouté
/// aussitôt si elle atteint la limite de main du jeton de niveau dans un combat (MKUE p. 9, 5.c), et
/// celui qu'un effet de la même action ajouterait encore retiré.
pub(super) fn with_rival_wounds(state: &GameState, events: Vec<Event>) -> Vec<Event> {
    if !events
        .iter()
        .any(|event| matches!(event, Event::WoundGiven { .. }))
    {
        return events;
    }
    let mut current = state.clone();
    let mut result = Vec::with_capacity(events.len());
    for (index, event) in events.iter().enumerate() {
        match event {
            Event::WoundGiven {
                from,
                to,
                source,
                payment: Some(color),
            } if !current
                .mana_punishments(*to, *color)
                .contains(&(*from, *source)) =>
            {
                continue;
            }
            Event::KnockedOut { player, .. }
                if current
                    .combat(*player)
                    .is_some_and(|combat| combat.knocked_out) =>
            {
                continue;
            }
            _ => {}
        }
        current = apply(current, event);
        result.push(event.clone());
        if let Event::WoundGiven { to, .. } = event
            && let Some(knocked_out) = rival_knock_out(&current, *to, &events[index + 1..])
        {
            current = apply(current, &knocked_out);
            result.push(knocked_out);
        }
    }
    result
}

/// L'assommé de `player`, si ses Blessures du combat atteignent sa limite de main : les cartes de sa
/// main qui ne sont ni des Blessures ni utilisées par la suite `rest` de l'action.
fn rival_knock_out(state: &GameState, player: PlayerId, rest: &[Event]) -> Option<Event> {
    let p = state.player(player)?;
    let combat = p.combat.as_ref()?;
    if combat.ended
        || combat.knocked_out
        || combat.wounds_to_hand < u32::from(p.level_token().hand_limit)
    {
        return None;
    }
    let used: Vec<CardId> = rest
        .iter()
        .filter_map(|event| match event {
            Event::CardPlayed {
                player: by, card, ..
            }
            | Event::CardDiscarded { player: by, card }
            | Event::CardDestroyed {
                player: by, card, ..
            }
            | Event::MaximalEffectStarted {
                player: by,
                target: card,
                ..
            } if *by == player => Some(*card),
            _ => None,
        })
        .collect();
    Some(Event::KnockedOut {
        player,
        cards: p
            .hand
            .iter()
            .copied()
            .filter(|card| !card.card().is_wound() && !used.contains(card))
            .collect(),
    })
}
