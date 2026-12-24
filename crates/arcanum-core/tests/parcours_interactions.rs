//! Parties entières jouées au hasard avec les effets contre les autres joueurs (spec #206) : une
//! décision a toujours une action légale, chaque action légale s'applique, et la partie finit.

use std::collections::HashSet;

use arcanum_core::{
    Action, BasicColor, CardId, CardPlay, DeedCard, Event, GameRngs, GameState, ManaColor,
    PlayerId, Skill, Spell, Unit, apply, decide, legal_actions, pending_decision, view,
};
use rand::seq::IndexedRandom;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

mod rivaux;

use rivaux::{blitz, recruited, set_up, spent, unit, with_tactics};

/// Borne des décisions d'une partie : au-delà, elle ne finit pas.
const MAX_DECISIONS: usize = 20_000;

const SPELLS: [Spell; 4] = [
    Spell::ManaMeltdown,
    Spell::MindRead,
    Spell::EnergyFlow,
    Spell::ManaClaim,
];

const SKILLS: [Skill; 4] = [
    Skill::HealingRitual,
    Skill::PrayerOfWeather,
    Skill::ManaExploit,
    Skill::SourceFreeze,
];

/// Une partie où chacun a déjà une compétence et deux sorts contre les autres, et de quoi les payer.
fn armed_game(players: usize, seed: u64) -> GameState {
    let mut state = with_tactics(set_up(blitz(), players));
    for (index, player) in (0u8..).map(PlayerId).take(players).enumerate() {
        let shift = usize::try_from(seed).expect("petite graine") + index;
        let cards = [SPELLS[shift % 4], SPELLS[(shift + 1) % 4]];
        let mut events = vec![Event::SkillGained {
            player,
            skill: SKILLS[shift % 4],
        }];
        events.extend(cards.map(|spell| Event::CardDrawn {
            player,
            card: CardId::new(DeedCard::Spell(spell), 1),
        }));
        for color in BasicColor::ALL {
            events.push(Event::CrystalGained { player, color });
            events.push(Event::ManaTokenGained {
                player,
                color: ManaColor::Black,
            });
        }
        state = events.iter().fold(state, apply);
        // Une unité épuisée et une prête, pour Flux d'énergie.
        let copy = u8::try_from(index).expect("quatre joueurs") + 1;
        let tired = unit(Unit::Peasants, copy);
        state = recruited(&state, player, tired);
        state = recruited(&state, player, unit(Unit::Foresters, copy));
        state = spent(&state, player, tired);
    }
    state
}

/// Les actions de cette spec d'abord, une fois sur deux ; sinon n'importe laquelle.
fn chosen(actions: &[Action], rng: &mut ChaCha8Rng) -> Action {
    let rival: Vec<&Action> = actions
        .iter()
        .filter(|action| match action {
            Action::UseSkill { skill, .. } => SKILLS.contains(skill),
            Action::PlayCard {
                play: CardPlay::Cast { .. },
                ..
            } => true,
            _ => false,
        })
        .collect();
    let any = if rng.random_bool(0.5) {
        rival.choose(rng).copied()
    } else {
        None
    };
    any.or_else(|| actions.choose(rng))
        .expect("une action légale")
        .clone()
}

/// Aucune carte en double chez un joueur : une carte volée a son propre numéro.
fn assert_unique_cards(state: &GameState, player: PlayerId) {
    let mut seen = HashSet::new();
    for card in state.hand(player).iter().chain(state.discard_pile(player)) {
        assert!(
            card.card().is_wound() || seen.insert(*card),
            "{card:?} en double chez {player:?}"
        );
    }
}

/// Joue la partie jusqu'au bout ; les effets contre les autres joueurs vus en route.
fn played(players: usize, seed: u64) -> Vec<Event> {
    let mut state = armed_game(players, seed);
    let mut rngs = GameRngs::new(seed);
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut seen = Vec::new();
    for _ in 0..MAX_DECISIONS {
        let Some(decision) = pending_decision(&state) else {
            return seen;
        };
        let actions = legal_actions(&state, decision.player);
        assert!(
            !actions.is_empty(),
            "graine {seed} : {:?} n'a rien à jouer",
            decision.player
        );
        let action = chosen(&actions, &mut rng);
        let events = decide(&state, decision.player, &action, &mut rngs)
            .unwrap_or_else(|error| panic!("graine {seed} : {action:?} : {error}"));
        state = events.iter().fold(state, apply);
        for player in (0u8..).map(PlayerId).take(players) {
            assert_unique_cards(&state, player);
        }
        let _ = view(&state, decision.player);
        seen.extend(events.into_iter().filter(|event| {
            matches!(
                event,
                Event::WoundGiven { .. }
                    | Event::CrystalLost { .. }
                    | Event::HandRevealed { .. }
                    | Event::CardDiscardedByOther { .. }
                    | Event::CardStolen { .. }
                    | Event::UnitSpentByOther { .. }
                    | Event::LostCrystalTaken { .. }
                    | Event::CenterSkillReturned { .. }
            )
        }));
    }
    panic!("graine {seed} : la partie à {players} ne finit pas");
}

// Spec #206 — de deux à quatre joueurs.
#[test]
fn random_games_with_interactions_finish() {
    let mut kinds = HashSet::new();
    for seed in 12..24 {
        for players in 2..=4 {
            kinds.extend(
                played(players, seed)
                    .iter()
                    .map(std::mem::discriminant::<Event>),
            );
        }
    }
    // Tous les effets sont apparus : le parcours les exerce vraiment.
    assert!(kinds.len() == 8, "{} effets différents", kinds.len());
}
