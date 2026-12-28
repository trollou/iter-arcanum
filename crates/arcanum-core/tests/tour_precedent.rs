//! Scénarios moteur de la spec #313 (tour de l'ordinateur lisible) : la défausse et le tour
//! précédent de chaque autre joueur dans la vue. Aucune règle nouvelle : ces données suivent les
//! événements (MKUE p. 3, *Discard pile (face up)*, *Play Area* ; p. 11, *End of the Turn*).
//! État posé par événements, comme `faits_du_tour.rs` (spec 073) : Léa (Arythea) joue avant Sam
//! (Tovak).

use arcanum_core::{
    BasicAction, BasicColor, CardId, CardPlay, CommonCard, CommonDeck, DeedCard, Event, GameConfig,
    GameState, Hero, OpponentView, PlayedCard, PlayerId, Scenario, Tactic, TurnFact, TurnRecord,
    apply, decide, new_game, pending_decision, view,
};

use BasicAction::*;

const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);

fn card(action: BasicAction, copy: u16) -> CardId {
    CardId::new(DeedCard::Basic(action), copy)
}

fn basic_play() -> CardPlay {
    CardPlay::Basic {
        option: 0,
        discard: None,
        mana: None,
        with: None,
        gain: None,
        die: None,
    }
}

fn applied(state: GameState, events: &[Event]) -> GameState {
    events.iter().fold(state, apply)
}

/// Deux joueurs ; tactiques 1 (Léa) et 4 (Sam) : Léa joue la première.
fn two_players() -> GameState {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
    };
    let state = applied(GameState::default(), &new_game(&config, &mut config.rngs()));
    [Tactic::Planning, Tactic::EarlyBird]
        .into_iter()
        .fold(state, |state, tactic| {
            let player = pending_decision(&state)
                .expect("un choix de tactique")
                .player;
            let events = decide(
                &state,
                player,
                &arcanum_core::Action::ChooseTactic { tactic },
                &mut arcanum_core::GameRngs::new(0),
            )
            .expect("tactique légale");
            applied(state, &events)
        })
}

/// La carte mise dans la main de `player` (état posé), puis jouée avec son effet de base.
fn drawn_and_played(player: PlayerId, card: CardId) -> Vec<Event> {
    let play = basic_play();
    vec![
        Event::CardDrawn { player, card },
        Event::CardPlayed {
            player,
            card,
            play,
            effect: card.effect(play).expect("effet de base"),
        },
    ]
}

fn played(card: CardId) -> PlayedCard {
    let play = basic_play();
    PlayedCard {
        card,
        play,
        effect: card.effect(play).expect("effet de base"),
    }
}

fn opponent(state: &GameState, viewer: PlayerId, other: PlayerId) -> OpponentView {
    view(state, viewer)
        .opponents
        .into_iter()
        .find(|opponent| opponent.player == other)
        .expect("l'autre joueur dans la vue")
}

/// Le tour de Léa : Marche puis Célérité, fin du tour.
fn lea_marches(state: GameState) -> (GameState, CardId, CardId) {
    let (march, swiftness) = (card(March, 9), card(Swiftness, 9));
    let mut events = drawn_and_played(LEA, march);
    events.extend(drawn_and_played(LEA, swiftness));
    events.push(Event::TurnEnded { player: LEA });
    (applied(state, &events), march, swiftness)
}

fn sam_starts(state: GameState, turn: u32) -> GameState {
    apply(state, &Event::TurnStarted { player: SAM, turn })
}

// C1 — MKUE p. 3 (défausse face visible) ; Compendium, Miscellaneous S2.
#[test]
fn opponent_discard_in_view() {
    let (state, march, swiftness) = lea_marches(two_players());
    let state = sam_starts(state, 1);
    assert_eq!(opponent(&state, SAM, LEA).discard, vec![march, swiftness]);
}

// C2 — MKUE p. 11, 3.b.
#[test]
fn previous_turn_cards_kept_after_turn_end() {
    let (state, march, swiftness) = lea_marches(two_players());
    let state = sam_starts(state, 1);
    let lea = opponent(&state, SAM, LEA);
    assert!(lea.play_area.is_empty());
    assert_eq!(
        lea.previous_turn.expect("un tour fini").cards,
        vec![played(march), played(swiftness)]
    );
}

// C2, L5 — MKUE p. 11, 3.b ; spec 025 (Euphorie cristalline), spec 057 (Distorsion temporelle).
#[test]
fn previous_turn_keeps_cards_leaving_play_area() {
    let joy = card(CrystalJoy, 9);
    let (march, swiftness) = (card(March, 9), card(Swiftness, 9));
    let mut events = drawn_and_played(LEA, joy);
    events.extend(drawn_and_played(LEA, march));
    events.extend(drawn_and_played(LEA, swiftness));
    events.extend([
        // Spec 025 : Euphorie cristalline reprise en main avant la défausse de la zone de jeu.
        Event::CardReturnedToHand {
            player: LEA,
            card: joy,
        },
        // Spec 057 : Distorsion temporelle, les cartes jouées reviennent en main.
        Event::CardsReturnedToHand {
            player: LEA,
            cards: vec![march],
        },
        Event::TurnEnded { player: LEA },
    ]);
    let state = sam_starts(applied(two_players(), &events), 1);
    let lea = opponent(&state, SAM, LEA);
    assert_eq!(
        lea.previous_turn.expect("un tour fini").cards,
        vec![played(joy), played(march), played(swiftness)]
    );
    assert_eq!(lea.discard, vec![swiftness]);
}

fn banner() -> CardId {
    CardId::new(DeedCard::Artifact(arcanum_core::Artifact::BannerOfGlory), 1)
}

/// Le tour de Léa : sa réputation baisse de 1, fin du tour, puis un cristal vert et la Bannière
/// de gloire en récompense (après `TurnEnded`, MKUE p. 11, 4 et 5).
fn lea_rewarded(state: GameState) -> GameState {
    applied(
        state,
        &[
            Event::ReputationChanged {
                player: LEA,
                change: -1,
            },
            Event::TurnEnded { player: LEA },
            Event::CommonDeckShuffled {
                deck: CommonDeck::Artifacts,
                order: vec![CommonCard::Deed(banner())],
            },
            Event::ArtifactsDrawn {
                player: LEA,
                cards: vec![banner()],
            },
            Event::CrystalGained {
                player: LEA,
                color: BasicColor::Green,
            },
            Event::ArtifactTaken {
                player: LEA,
                card: banner(),
            },
        ],
    )
}

fn rewarded_facts() -> Vec<TurnFact> {
    vec![
        TurnFact::ReputationChanged { change: -1 },
        TurnFact::CrystalGained {
            color: BasicColor::Green,
        },
        TurnFact::CardGained { card: banner() },
    ]
}

// C3 — MKUE p. 11, 4 et 5 ; spec 073.
#[test]
fn previous_turn_includes_end_of_turn_rewards() {
    let state = lea_rewarded(two_players());
    assert_eq!(
        opponent(&state, SAM, LEA)
            .previous_turn
            .expect("un tour fini")
            .facts,
        rewarded_facts()
    );
    let state = sam_starts(state, 1);
    let lea = opponent(&state, SAM, LEA);
    assert_eq!(
        lea.previous_turn.expect("un tour fini").facts,
        rewarded_facts()
    );
    assert_eq!(lea.turn_facts, rewarded_facts());
    // Un fait de Sam ne s'ajoute pas au tour précédent de Léa ; un fait de Léa pendant le tour
    // de Sam non plus : son tour est clos.
    let state = applied(
        state,
        &[
            Event::FameGained {
                player: SAM,
                fame: 2,
            },
            Event::FameGained {
                player: LEA,
                fame: 1,
            },
        ],
    );
    assert_eq!(
        opponent(&state, SAM, LEA)
            .previous_turn
            .expect("un tour fini")
            .facts,
        rewarded_facts()
    );
}

// C4
#[test]
fn previous_turn_replaced_at_next_turn_end() {
    let (state, march, swiftness) = lea_marches(two_players());
    let state = sam_starts(state, 1);
    let state = applied(
        state,
        &[
            Event::TurnEnded { player: SAM },
            Event::TurnStarted {
                player: LEA,
                turn: 2,
            },
        ],
    );
    let rage = card(Rage, 9);
    let state = applied(state, &drawn_and_played(LEA, rage));
    let first = TurnRecord {
        cards: vec![played(march), played(swiftness)],
        facts: Vec::new(),
    };
    assert_eq!(opponent(&state, SAM, LEA).previous_turn, Some(first));
    let state = apply(state, &Event::TurnEnded { player: LEA });
    assert_eq!(
        opponent(&state, SAM, LEA)
            .previous_turn
            .map(|turn| turn.cards),
        Some(vec![played(rage)])
    );
}

// C5
#[test]
fn previous_turn_empty_at_start() {
    let state = two_players();
    assert_eq!(opponent(&state, SAM, LEA).previous_turn, None);
    assert_eq!(opponent(&state, LEA, SAM).previous_turn, None);
}

// C5 — MKUE p. 4 (nouvelle manche).
#[test]
fn previous_turn_survives_round_end() {
    let (state, march, swiftness) = lea_marches(two_players());
    let state = applied(
        state,
        &[
            Event::RoundEnded { round: 1 },
            // Un fait de Léa après la fin de la manche n'appartient plus à son tour.
            Event::FameGained {
                player: LEA,
                fame: 1,
            },
        ],
    );
    assert_eq!(
        opponent(&state, SAM, LEA).previous_turn,
        Some(TurnRecord {
            cards: vec![played(march), played(swiftness)],
            facts: Vec::new(),
        })
    );
}

// L4 — MKUE p. 6, 3 : à plusieurs, l'annonce de la fin de la manche tient lieu de tour ; ce tour
// sans carte jouée devient le tour précédent de Léa (zone de jeu vide, aucun fait).
#[test]
fn announcement_is_previous_turn() {
    let (state, _, _) = lea_marches(two_players());
    let state = sam_starts(state, 1);
    let state = applied(
        state,
        &[
            Event::TurnEnded { player: SAM },
            Event::TurnStarted {
                player: LEA,
                turn: 2,
            },
            Event::EndOfRoundAnnounced { player: LEA },
            Event::TurnStarted {
                player: SAM,
                turn: 2,
            },
        ],
    );
    assert_eq!(
        opponent(&state, SAM, LEA).previous_turn,
        Some(TurnRecord::default())
    );
}

// Issue #321 (C5) : un tour fini sans carte ni fait (ici la défausse d'une carte seule n'ajoute
// rien) compte comme un tour fini : le tour précédent existe, vide, au lieu de rester absent.
#[test]
fn empty_turn_is_a_previous_turn() {
    let state = applied(two_players(), &[Event::TurnEnded { player: LEA }]);
    assert_eq!(
        opponent(&state, SAM, LEA).previous_turn,
        Some(TurnRecord::default())
    );
    assert_eq!(opponent(&state, LEA, SAM).previous_turn, None);
}

// Issue #421 — MKUE p. 11, 7.b : de quoi détailler la limite de main d'un autre joueur et son
// emplacement de Loyauté, données publiques (boucliers, cartes jouées, unité sous le jeton).
#[test]
fn opponent_view_carries_hand_limit_and_bonds() {
    // La forteresse de la tuile campagne 3, comme le décor de tactiques.rs.
    let (position, keep) = (
        arcanum_core::TilePosition::from_lattice(2, 0),
        arcanum_core::Hex::new(1, -3),
    );
    let unit = arcanum_core::UnitCard {
        unit: arcanum_core::Unit::Peasants,
        copy: 0,
    };
    let meditation = CardId::new(DeedCard::Spell(arcanum_core::Spell::Meditation), 1);
    let play = CardPlay::Cast {
        option: 0,
        mana: arcanum_core::ManaPayment::Crystal,
        black: None,
        extra_mana: None,
        enemy: None,
        from_offer: false,
        targets: arcanum_core::CastTargets::default(),
    };
    let state = applied(
        two_players(),
        &[
            Event::TilePlaced {
                tile: arcanum_core::TileId::Countryside(3),
                position,
            },
            Event::SiteConquered {
                player: SAM,
                hex: keep,
            },
            Event::HeroFigurePlaced {
                player: SAM,
                hex: keep,
            },
            Event::CardDrawn {
                player: SAM,
                card: meditation,
            },
            Event::CardPlayed {
                player: SAM,
                card: meditation,
                play,
                effect: meditation.effect(play).expect("effet de Méditation"),
            },
            Event::UnitUnderBonds { player: SAM, unit },
        ],
    );
    let sam = opponent(&state, LEA, SAM);
    assert_eq!(sam.keep_hand_bonus, 1);
    assert_eq!(sam.city_hand_bonus, 0);
    assert_eq!(sam.draw_bonus, 2);
    assert_eq!(sam.bonds_unit, Some(unit));
}
