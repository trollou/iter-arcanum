//! Spec #302 : la déterminisation, un état plausible depuis ce que voit un joueur (C1 à C6, C8 à
//! C10, C12).

use std::collections::BTreeSet;

use arcanum_core::{
    Action, AdvancedAction, AiLevel, AiSeat, Artifact, BasicAction, CardDestination, CardId,
    CardPlay, CommonCard, CommonDeck, DeedCard, Effect, EnemyColor, Event, GameConfig, GameState,
    Hero, ManaColor, Offer, PlayerId, RivalSource, RuinToken, Scenario, Seat, SidewaysEffect,
    Simulator, Skill, SkillTarget, Spell, Tactic, TileDeck, TileId, TileKind, TimeOfDay, apply,
    final_score, legal_actions, new_game, pending_decision, view,
};

mod arene;
mod cooperatif;
mod rivaux;

use arene::SOLO;
use cooperatif::{LEA, SAM};
use rivaux::{A, B, after};

/// Assez de tirages pour qu'une chose cachée bouge.
const SEEDS: std::ops::Range<u64> = 0..40;

// --- Outils ---

/// L'état tiré par `seed` pour le joueur qui décide.
fn drawn(state: &GameState, seed: u64) -> GameState {
    Simulator::new(state)
        .expect("une décision attend")
        .root()
        .determinize(seed)
}

fn draws(state: &GameState) -> Vec<GameState> {
    SEEDS.map(|seed| drawn(state, seed)).collect()
}

/// Vrai si `read` ne rend pas la même chose dans tous les états tirés.
fn varies<T: PartialEq>(states: &[GameState], read: impl Fn(&GameState) -> T) -> bool {
    let first = read(&states[0]);
    states.iter().any(|state| read(state) != first)
}

fn sorted<T: Ord + Clone>(items: &[T]) -> Vec<T> {
    let mut items = items.to_vec();
    items.sort();
    items
}

/// La main puis le deck, triés.
fn owned(state: &GameState, player: PlayerId) -> Vec<CardId> {
    sorted(&[state.hand(player), state.deck(player)].concat())
}

fn started(config: &GameConfig) -> GameState {
    new_game(config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply)
}

/// `player` a pris Provisions et posé dessous la carte du dessus de son deck, `count` fois.
fn storing(state: &GameState, player: PlayerId, count: usize) -> GameState {
    let taken = Event::TacticChosen {
        player,
        tactic: Tactic::SparingPower,
    };
    (0..count).fold(apply(state.clone(), &taken), |state, _| {
        let card = state.deck(player)[0];
        apply(state, &Event::CardStored { player, card })
    })
}

/// Des Provisions, une forteresse au défenseur face cachée, deux joueurs, une coopération et une
/// première manche avec son choix de tactique.
fn games() -> Vec<GameState> {
    let keep = arene::Fortified {
        keep: Some((arene::guardsmen(), false)),
        ..arene::Fortified::default()
    };
    vec![
        started(&GameConfig::solo(
            3,
            Scenario::first_reconnaissance(),
            Hero::Tovak,
        )),
        keep.state(),
        arene::Ruins {
            figure: arene::NEAR_RUINS,
            face_up: false,
            ..arene::Ruins::default()
        }
        .state(),
        rivaux::day(3),
        storing(&storing(&rivaux::night(2), A, 2), B, 1),
        cooperatif::two(),
        cooperatif::proposed_by_max(),
        cooperatif::accepted_two(),
    ]
}

// --- Le tirage ---

// C1 — MKUE p. 3 et 4 : le joueur voit la même partie et peut y faire la même chose.
#[test]
fn drawn_state_looks_the_same_to_the_player() {
    for (n, state) in games().iter().enumerate() {
        let player = pending_decision(state).expect("une décision").player;
        for draw in draws(state) {
            assert_eq!(view(&draw, player), view(state, player), "partie {n}");
            assert_eq!(
                legal_actions(&draw, player),
                legal_actions(state, player),
                "partie {n}"
            );
        }
    }
}

// C2 — Aucune fuite : le tirage ne dépend pas de ce qui est vraiment caché.
#[test]
fn draw_does_not_depend_on_the_hidden_truth() {
    for (n, state) in games().iter().enumerate() {
        for seed in 0..10 {
            let other = drawn(state, seed + 100);
            assert_ne!(&other, state, "partie {n}");
            assert_eq!(drawn(&other, seed), drawn(state, seed), "partie {n}");
        }
    }
    // Un autre caché, posé à la main : la main de B échangée avec le dessus de son deck, les
    // pioches à l'envers.
    let state = rivaux::day(2);
    let cards = [state.deck(B), state.hand(B)].concat();
    let mut events = vec![Event::DeckShuffled {
        player: B,
        order: cards.clone(),
    }];
    events.extend(
        cards[..state.hand(B).len()]
            .iter()
            .map(|&card| Event::CardDrawn { player: B, card }),
    );
    events.extend(CommonDeck::ALL.map(|deck| Event::CommonDeckShuffled {
        deck,
        order: state.common_deck(deck).iter().rev().copied().collect(),
    }));
    events.extend(EnemyColor::ALL.map(|color| Event::EnemyPileShuffled {
        color,
        order: state.enemy_pile(color).iter().rev().copied().collect(),
    }));
    let other = after(&state, &events);
    assert_ne!(other.hand(B), state.hand(B));
    for seed in SEEDS {
        assert_eq!(drawn(&other, seed), drawn(&state, seed));
    }
}

// C3 — Même graine, même état.
#[test]
fn same_seed_same_draw() {
    for state in games() {
        assert_eq!(drawn(&state, 5), drawn(&state, 5));
        assert_ne!(drawn(&state, 5), drawn(&state, 6));
    }
}

// C3 — Chaque carte du deck peut être la prochaine piochée.
#[test]
fn every_card_can_come_on_top() {
    let state = arene::state_with(&[arene::card(BasicAction::March, 1)]);
    let tops: BTreeSet<CardId> = (0..200)
        .map(|seed| drawn(&state, seed).deck(SOLO)[0])
        .collect();
    assert_eq!(tops, state.deck(SOLO).iter().copied().collect());
}

// --- Une réserve, un test (C4) ---

// C4 — Spec 060, Q4 : le deck et les cartes sous Provisions, confondus ; la main ne bouge pas.
#[test]
fn redraws_own_deck() {
    let state = storing(&rivaux::night(2), A, 2);
    let all = [state.deck(A), &stored_cards(&state)].concat();
    let draws = draws(&state);
    for draw in &draws {
        assert_eq!(draw.hand(A), state.hand(A));
        assert_eq!(draw.deck(A).len(), state.deck(A).len());
        assert_eq!(draw.tactic(A).map(|tactic| tactic.stored_count()), Some(2));
        let deck = draw.deck(A);
        assert_eq!(BTreeSet::from_iter(deck).len(), deck.len());
        assert!(deck.iter().all(|card| all.contains(card)));
        let taken = apply(draw.clone(), &Event::StoredCardsTaken { player: A });
        assert_eq!(owned(&taken, A), sorted(&[state.hand(A), &all].concat()));
    }
    assert!(varies(&draws, |draw| draw.deck(A)[0]));
    // Une carte sous Provisions peut être une autre.
    assert!(varies(&draws, |draw| sorted(draw.deck(A))));
}

/// Les cartes sous les Provisions de A : celles qui arrivent en main quand il les reprend.
fn stored_cards(state: &GameState) -> Vec<CardId> {
    let taken = apply(state.clone(), &Event::StoredCardsTaken { player: A });
    taken.hand(A)[state.hand(A).len()..].to_vec()
}

// C4 — MKUE p. 3, *Player's hand* : la main, le deck et les Provisions d'un autre, confondus.
#[test]
fn redraws_rival_hand_and_deck() {
    let state = storing(&rivaux::night(2), B, 1);
    let taken = |state: &GameState| apply(state.clone(), &Event::StoredCardsTaken { player: B });
    let draws = draws(&state);
    for draw in &draws {
        assert_eq!(draw.hand(B).len(), state.hand(B).len());
        assert_eq!(draw.deck(B).len(), state.deck(B).len());
        assert_eq!(owned(&taken(draw), B), owned(&taken(&state), B));
    }
    assert!(varies(&draws, |draw| sorted(draw.hand(B))));
    assert!(varies(&draws, |draw| draw.deck(B)[0]));
    assert!(varies(&draws, |draw| owned(draw, B)), "sous Provisions");
}

// C4 — Le deck et les compétences du fantôme, les piles de compétences : leur ordre seul.
#[test]
fn redraws_dummy() {
    let state = started(&GameConfig::solo(3, Scenario::solo_conquest(), Hero::Tovak));
    let dummy = |state: &GameState| state.dummy().expect("fantôme").clone();
    let draws = draws(&state);
    for draw in &draws {
        assert_eq!(sorted(dummy(draw).deck()), sorted(dummy(&state).deck()));
        assert_eq!(sorted(dummy(draw).skills()), sorted(dummy(&state).skills()));
        assert_eq!(dummy(draw).discard(), dummy(&state).discard());
        assert_eq!(
            sorted(draw.skill_pile(SOLO)),
            sorted(state.skill_pile(SOLO))
        );
    }
    assert!(varies(&draws, |draw| dummy(draw).deck().to_vec()));
    assert!(varies(&draws, |draw| dummy(draw).skills().to_vec()));
    assert!(varies(&draws, |draw| draw.skill_pile(SOLO).to_vec()));
}

// C4 — MKUE p. 4, 2.c à 2.g : les pioches communes, leur ordre seul ; les offres ne bougent pas.
#[test]
fn redraws_common_decks() {
    let state = rivaux::day(2);
    let draws = draws(&state);
    for deck in CommonDeck::ALL {
        for draw in &draws {
            assert_eq!(
                sorted(draw.common_deck(deck)),
                sorted(state.common_deck(deck))
            );
        }
        assert!(
            varies(&draws, |draw| draw.common_deck(deck).to_vec()),
            "{deck:?}"
        );
    }
    for offer in [Offer::AdvancedActions, Offer::Spells, Offer::Units] {
        assert!(
            draws
                .iter()
                .all(|draw| draw.offer(offer) == state.offer(offer))
        );
    }
}

// C4 — La pioche de tuiles : mêmes dos, même nombre de cités, tirées aussi parmi les tuiles écartées ;
// l'ordre par numéro de la Première reconnaissance est public.
#[test]
fn redraws_tiles() {
    let state = rivaux::day(2);
    let tiles = |state: &GameState| state.tile_deck().tiles().to_vec();
    let backs = |state: &GameState| -> Vec<TileKind> {
        tiles(state).iter().map(|tile| tile.kind()).collect()
    };
    let cities = |state: &GameState| tiles(state).iter().filter(|tile| tile.is_city()).count();
    let draws = draws(&state);
    let on_map: Vec<TileId> = state.map().tiles().map(|(_, tile)| tile).collect();
    for draw in &draws {
        assert_eq!(backs(draw), backs(&state));
        assert_eq!(cities(draw), cities(&state));
        assert_eq!(BTreeSet::from_iter(tiles(draw)).len(), tiles(draw).len());
        assert!(tiles(draw).iter().all(|tile| !on_map.contains(tile)));
    }
    assert!(varies(&draws, |draw| tiles(draw)[0]));
    assert!(varies(&draws, |draw| sorted(&tiles(draw))), "écartées");
    // Une cité peut être à une autre place du royaume.
    assert!(varies(&draws, |draw| {
        tiles(draw).iter().position(|tile| tile.is_city())
    }));

    let config = GameConfig::solo(3, Scenario::first_reconnaissance(), Hero::Tovak);
    let state = started(&config);
    let country = |deck: &TileDeck| -> Vec<TileId> {
        let tiles = deck.tiles().iter().copied();
        tiles
            .filter(|tile| tile.kind() == TileKind::Countryside)
            .collect()
    };
    for seed in SEEDS {
        assert_eq!(
            country(drawn(&state, seed).tile_deck()),
            country(state.tile_deck())
        );
    }
}

// C4 — Les piles d'ennemis et les défenseurs face cachée de même couleur, confondus ; un jeton
// visible ne bouge pas.
#[test]
fn redraws_enemies() {
    let state = arene::Fortified {
        keep: Some((arene::guardsmen(), false)),
        placed: vec![(arene::prowlers(), arene::ORCS_2)],
        ..arene::Fortified::default()
    }
    .state();
    let grey = |state: &GameState| {
        sorted(
            &[
                state.enemy_pile(EnemyColor::Grey),
                state.enemy_tokens_at(arene::KEEP),
            ]
            .concat(),
        )
    };
    let draws = draws(&state);
    for draw in &draws {
        assert_eq!(
            draw.enemy_tokens_at(arene::ORCS_2),
            state.enemy_tokens_at(arene::ORCS_2)
        );
        assert!(draw.is_face_down(arene::KEEP));
        assert_eq!(grey(draw), grey(&state));
        for color in EnemyColor::ALL {
            assert_eq!(draw.enemy_pile(color).len(), state.enemy_pile(color).len());
        }
    }
    assert!(varies(&draws, |draw| draw
        .enemy_tokens_at(arene::KEEP)
        .to_vec()));
    assert!(varies(&draws, |draw| draw
        .enemy_pile(EnemyColor::Green)
        .to_vec()));
}

// C4 — MKUE p. 13 : les jetons déjà répartis d'un assaut coopératif sont publics, même face cachée ;
// avant la répartition, ils sont tirés comme les autres.
#[test]
fn shared_defenders_stay() {
    let hidden = cooperatif::GARRISON
        .iter()
        .fold(cooperatif::two_with(&[]), |state, &color| {
            let token = state.enemy_pile(color)[0];
            let hex = arene::CITY;
            apply(state, &Event::DefenderPlaced { token, hex })
        });
    let proposed = cooperatif::act(&hidden, cooperatif::propose(&[(LEA, 2), (SAM, 1)]));
    let shared = cooperatif::act(&proposed, cooperatif::ACCEPT);
    let garrison = |state: &GameState| state.enemy_tokens_at(arene::CITY).to_vec();
    for state in [&hidden, &shared] {
        assert!(state.is_face_down(arene::CITY));
        assert_eq!(garrison(state).len(), 3);
    }
    assert_eq!(cooperatif::share_of(&shared, LEA).len(), 2);
    assert!(varies(&draws(&hidden), garrison));
    assert!(
        draws(&shared)
            .iter()
            .all(|draw| garrison(draw) == garrison(&shared))
    );
}

// C4 — MKUE p. 9 : la pile de ruines et les ruines face cachée, confondues ; une ruine visible reste.
#[test]
fn redraws_ruins() {
    let ruins = |face_up| {
        let state = arene::Ruins {
            figure: arene::NEAR_RUINS,
            face_up,
            ..arene::Ruins::default()
        }
        .state();
        // Quelques jetons de plus dans la pile.
        let order = RuinToken::ALL
            .into_iter()
            .filter(|&token| token != RuinToken::BlueAltar)
            .collect();
        apply(state, &Event::RuinPileShuffled { order })
    };
    let token = |state: &GameState| state.ruins()[&arene::RUINS].token;
    let all = |state: &GameState| sorted(&[state.ruin_pile(), &[token(state)]].concat());
    let hidden = ruins(false);
    let found = draws(&hidden);
    assert!(found.iter().all(|draw| all(draw) == all(&hidden)));
    assert!(varies(&found, token));
    assert!(varies(&found, |draw| draw.ruin_pile().to_vec()));
    let visible = ruins(true);
    assert!(
        draws(&visible)
            .iter()
            .all(|draw| token(draw) == RuinToken::BlueAltar)
    );
}

// C4 — La graine d'un siège automatique n'est pas dans l'état tiré ; son niveau y reste.
#[test]
fn resets_ai_seeds() {
    let seat = |seed| {
        Seat::Ai(AiSeat {
            level: AiLevel::Normal,
            seed,
        })
    };
    let config = GameConfig {
        seats: vec![Seat::Human, seat(41)],
        ..rivaux::config(rivaux::blitz(), 2)
    };
    let state = started(&config);
    assert_eq!(drawn(&state, 1).seats(), [Seat::Human, seat(0)]);
}

// --- Places connues (C5, C6, C12) ---

/// La place de `card` chez `player` : en main ou dans le deck.
fn place(state: &GameState, player: PlayerId, card: CardId) -> Option<(bool, usize)> {
    let find = |cards: &[CardId]| cards.iter().position(|&held| held == card);
    find(state.hand(player))
        .map(|index| (true, index))
        .or_else(|| find(state.deck(player)).map(|index| (false, index)))
}

/// Vrai si `card` garde sa place chez `player` dans tous les états tirés pour A.
fn stays(state: &GameState, player: PlayerId, card: CardId) -> bool {
    let known = place(state, player, card);
    assert!(known.is_some(), "{card:?} est en main ou dans le deck");
    draws(state)
        .iter()
        .all(|draw| place(draw, player, card) == known)
}

fn deed(card: CommonCard) -> CardId {
    card.deed().expect("une carte de deck")
}

/// Le tour de A, de jour, à deux : B a un sort (Lecture d'esprit) sans effet sur les places.
fn duo() -> GameState {
    rivaux::day(2)
}

/// B joue `card` de côté : posée devant tous.
fn played_sideways(card: CardId) -> Event {
    Event::CardPlayed {
        player: B,
        card,
        play: CardPlay::Sideways(SidewaysEffect::Move),
        effect: Effect::Nothing,
    }
}

// C5 — MKUE p. 5, *"Gain" Effects* 3 : une carte posée ou prise devant tous garde sa place.
#[test]
fn known_cards_stay_in_place() {
    let state = duo();
    let spell = deed(state.offer(Offer::Spells)[0]);
    let action = deed(state.offer(Offer::AdvancedActions)[0]);
    let blind = deed(state.common_deck(CommonDeck::AdvancedActions)[0]);
    let artifact = deed(state.common_deck(CommonDeck::Artifacts)[0]);
    let wound = rivaux::wound(1);
    let held = state.hand(B)[0];
    let gained = |to| Event::OfferCardGained {
        player: B,
        offer: Offer::Spells,
        card: CommonCard::Deed(spell),
        to,
    };
    let discarded = Event::CardDiscarded {
        player: B,
        card: held,
    };
    let stolen = CardId::new(held.card(), 9);
    let tempo = |top| {
        vec![
            played_sideways(held),
            Event::SteadyTempoKept {
                player: B,
                card: held,
                top,
            },
        ]
    };
    let meditated = |top| {
        vec![
            discarded.clone(),
            Event::CardsPlacedOnDeck {
                player: B,
                top,
                order: vec![held],
            },
        ]
    };
    let bought = Event::SpellBought {
        player: B,
        card: spell,
        cost: 0,
    };
    let cases: Vec<(&str, CardId, Vec<Event>)> = vec![
        ("sort acheté", spell, vec![bought.clone()]),
        (
            "action avancée achetée",
            action,
            vec![Event::AdvancedActionBought {
                player: B,
                card: action,
                cost: 0,
            }],
        ),
        (
            "carte du dessus de la pioche",
            blind,
            vec![Event::AdvancedActionDrawnBlind {
                player: B,
                card: blind,
                cost: 0,
            }],
        ),
        (
            "artefact pris",
            artifact,
            vec![
                Event::ArtifactsDrawn {
                    player: B,
                    cards: vec![artifact],
                },
                Event::ArtifactTaken {
                    player: B,
                    card: artifact,
                },
            ],
        ),
        (
            "gagnée sur le deck",
            spell,
            vec![gained(CardDestination::DeckTop)],
        ),
        ("gagnée en main", spell, vec![gained(CardDestination::Hand)]),
        (
            "piochée après son achat",
            spell,
            vec![
                bought,
                Event::CardDrawn {
                    player: B,
                    card: spell,
                },
            ],
        ),
        (
            "Blessure d'un ennemi",
            wound,
            vec![Event::WoundsTaken {
                player: B,
                enemy: arene::prowlers(),
                wounds: vec![wound],
            }],
        ),
        (
            "Blessure d'un duel",
            wound,
            vec![Event::DuelWoundsTaken {
                player: B,
                wounds: vec![wound],
            }],
        ),
        (
            "Blessure d'une retraite",
            wound,
            vec![Event::ForcedWithdrawal {
                player: B,
                path: vec![state.figure(B).expect("figurine")],
                wounds: vec![wound],
            }],
        ),
        (
            "Blessure de Coup de sang",
            wound,
            vec![Event::WoundFromCard {
                player: B,
                card: held,
                wound,
            }],
        ),
        (
            "Blessure donnée",
            wound,
            vec![Event::WoundGiven {
                from: A,
                to: B,
                source: RivalSource::Card(spell),
                payment: None,
            }],
        ),
        (
            "carte reprise en main",
            held,
            vec![
                played_sideways(held),
                Event::CardReturnedToHand {
                    player: B,
                    card: held,
                },
            ],
        ),
        (
            "cartes reprises en main",
            held,
            vec![
                played_sideways(held),
                Event::CardsReturnedToHand {
                    player: B,
                    cards: vec![held],
                },
            ],
        ),
        ("Temporisation, dessus", held, tempo(true)),
        ("Temporisation, dessous", held, tempo(false)),
        ("Méditation, dessus", held, meditated(true)),
        ("Méditation, dessous", held, meditated(false)),
        (
            "main montrée",
            held,
            vec![Event::HandRevealed {
                by: A,
                player: B,
                cards: state.hand(B).to_vec(),
            }],
        ),
        (
            "carte volée",
            stolen,
            vec![Event::CardStolen {
                spell,
                from: A,
                to: B,
                card: held,
                gained: stolen,
            }],
        ),
    ];
    assert!(!stays(&state, B, held), "une carte de sa main est cachée");
    for (name, card, events) in cases {
        assert!(stays(&after(&state, &events), B, card), "{name}");
    }
}

// C5 — Compendium, *Miscellaneous* S18 : une carte remise sous sa pioche commune y garde sa place.
#[test]
fn known_common_cards_stay_in_place() {
    let state = duo();
    let unit = state.offer(Offer::Units)[0];
    let artifact = state.common_deck(CommonDeck::Artifacts)[0];
    let returned = [
        (
            unit,
            vec![Event::OfferCardReturned {
                offer: Offer::Units,
                card: unit,
            }],
        ),
        (
            artifact,
            vec![
                Event::ArtifactsDrawn {
                    player: A,
                    cards: vec![deed(artifact)],
                },
                Event::ArtifactReturned {
                    card: deed(artifact),
                },
            ],
        ),
    ];
    for (card, events) in returned {
        let state = after(&state, &events);
        assert_eq!(state.common_deck(card.deck()).last(), Some(&card));
        for draw in draws(&state) {
            assert_eq!(draw.common_deck(card.deck()).last(), Some(&card));
        }
    }
}

// C6 — Un mélange du deck fait oublier la place d'une carte connue.
#[test]
fn shuffle_forgets_known_cards() {
    let state = duo();
    let spell = deed(state.offer(Offer::Spells)[0]);
    let bought = apply(
        state,
        &Event::SpellBought {
            player: B,
            card: spell,
            cost: 0,
        },
    );
    assert!(stays(&bought, B, spell));
    let (hand, deck) = (bought.hand(B).to_vec(), bought.deck(B).to_vec());
    let night = Event::TacticChosen {
        player: B,
        tactic: Tactic::LongNight,
    };
    let cases = [
        (
            "nouvelle manche",
            vec![Event::DeckShuffled {
                player: B,
                order: [deck.clone(), hand.clone()].concat(),
            }],
        ),
        (
            "deck remélangé",
            vec![Event::DeckReshuffled {
                player: B,
                order: deck.clone(),
            }],
        ),
        (
            "Longue Nuit",
            vec![
                night,
                Event::CardDrawn {
                    player: B,
                    card: spell,
                },
                Event::CardDiscarded {
                    player: B,
                    card: spell,
                },
                Event::LongNightUsed {
                    player: B,
                    cards: vec![spell],
                },
            ],
        ),
        (
            "Préparation",
            vec![Event::CardSearched {
                player: B,
                card: deck[3],
            }],
        ),
        (
            "Méditation nocturne",
            vec![Event::CardsShuffledIntoDeck {
                player: B,
                cards: vec![hand[0]],
            }],
        ),
    ];
    for (name, events) in cases {
        assert!(!stays(&after(&bought, &events), B, spell), "{name}");
    }
}

// C12 — Spec #206 : un paiement déjà puni ne donne rien, et aucune place n'est retenue.
#[test]
fn wound_not_given_is_not_known() {
    let color = ManaColor::Basic(arcanum_core::BasicColor::Red);
    let blue = ManaColor::Basic(arcanum_core::BasicColor::Blue);
    let state = rivaux::using(&duo(), Skill::ManaExploit, Some(SkillTarget::Color(blue)));
    let given = rivaux::exploit_wound(B, color);
    let state = apply(state, &given);
    let wound = rivaux::wound(1);
    assert!(stays(&state, B, wound), "donnée une fois");
    // Mélangée avec le reste : sa place est oubliée.
    let order = [state.hand(B), state.deck(B)].concat();
    let count = state.hand(B).len();
    let mut events = vec![Event::DeckShuffled {
        player: B,
        order: order.clone(),
    }];
    events.extend(
        order[..count]
            .iter()
            .map(|&card| Event::CardDrawn { player: B, card }),
    );
    let mixed = after(&state, &events);
    assert!(!stays(&mixed, B, wound));
    let again = apply(mixed.clone(), &given);
    assert_eq!(again, mixed, "rien n'est posé ni retenu");
    assert!(!stays(&again, B, wound));
}

// --- Provisions et décompte (C8, C10) ---

// C8 — Spec 060, Q4 : personne ne sait quelles cartes sont sous Provisions ; la vue les confond avec
// le deck.
#[test]
fn deck_cards_hide_the_stored_ones() {
    let state = rivaux::night(2);
    let before = view(&state, A);
    let after = view(&storing(&state, A, 2), A);
    assert_eq!(after.deck_cards, before.deck_cards);
    assert_eq!(after.deck_size, before.deck_size - 2);
}

// C10 — MKUE p. 15 : le décompte porte sur toutes les cartes du joueur, celles sous Provisions et la
// carte écartée par Distorsion temporelle comprises.
#[test]
fn score_counts_stored_and_set_aside_cards() {
    let spell = CardId::new(DeedCard::Spell(Spell::Fireball), 1);
    let action = CardId::new(DeedCard::Advanced(AdvancedAction::ALL[0]), 1);
    let artifact = CardId::new(DeedCard::Artifact(Artifact::ALL[0]), 1);
    let cards = [spell, action, artifact, rivaux::wound(1)];
    let night = rivaux::night(2);
    let order = [&cards, night.deck(A)].concat();
    let state = apply(night, &Event::DeckShuffled { player: A, order });
    assert_eq!(state.time_of_day(), TimeOfDay::Night);
    let score = final_score(&state, A);
    assert_eq!(score.wounds, 1);
    assert_eq!(final_score(&storing(&state, A, 4), A), score, "Provisions");

    let set_aside = [
        Event::CardDrawn {
            player: A,
            card: spell,
        },
        Event::CardPlayed {
            player: A,
            card: spell,
            play: CardPlay::Sideways(SidewaysEffect::Move),
            effect: Effect::Nothing,
        },
        Event::CardSetAside {
            player: A,
            card: spell,
        },
    ];
    let state = after(&state, &set_aside);
    assert_eq!(state.set_aside(A), [spell]);
    assert_eq!(final_score(&state, A), score, "Distorsion temporelle");
}

// --- Héros invitable (C9) ---

/// Léa et Sam voisins de la cité, au tour de Léa ; Sam a `hand` en main et `deck` derrière.
fn partner(hand: &[CardId], deck: &[CardId]) -> GameState {
    let mut events = vec![Event::DeckShuffled {
        player: SAM,
        order: [hand, deck].concat(),
    }];
    events.extend(
        hand.iter()
            .map(|&card| Event::CardDrawn { player: SAM, card }),
    );
    after(&cooperatif::two(), &events)
}

fn wounds(copies: std::ops::RangeInclusive<u16>) -> Vec<CardId> {
    copies.map(rivaux::wound).collect()
}

fn holds_a_deed(state: &GameState) -> bool {
    state.hand(SAM).iter().any(|card| !card.card().is_wound())
}

fn proposals(state: &GameState) -> Vec<Action> {
    cooperatif::proposals(state, LEA)
}

// C9 — MKUE p. 13, 2.d : Léa peut inviter Sam, elle sait donc qu'il a une carte autre qu'une Blessure.
#[test]
fn drawn_partner_stays_invitable() {
    let march = arene::card(BasicAction::March, 1);
    let state = partner(&[&wounds(1..=3)[..], &[march]].concat(), &wounds(4..=9));
    assert!(!proposals(&state).is_empty());
    for draw in draws(&state) {
        assert!(holds_a_deed(&draw));
        assert_eq!(draw.hand(SAM).len(), 4);
        assert_eq!(owned(&draw, SAM), owned(&state, SAM));
        assert_eq!(proposals(&draw), proposals(&state));
    }
}

// C9 — Sam n'a que des Blessures en main : Léa ne peut pas l'inviter, et le sait.
#[test]
fn drawn_partner_stays_uninvitable() {
    let march = |copy| arene::card(BasicAction::March, copy);
    let deck = [&[march(1), march(2)], &wounds(4..=6)[..]].concat();
    let state = partner(&wounds(1..=3), &deck);
    assert!(proposals(&state).is_empty());
    let draws = draws(&state);
    for draw in &draws {
        assert!(!holds_a_deed(draw));
        assert_eq!(owned(draw, SAM), owned(&state, SAM));
        assert!(proposals(draw).is_empty());
    }
    assert!(varies(&draws, |draw| sorted(draw.hand(SAM))));
}

// --- Proposer de loin (spec #273) ---

/// `state`, Léa n'ayant en main que Voyage souterrain et deux cartes, piochés : personne ne les connaît.
/// Son deck : ses autres cartes.
fn hiding_the_spell(state: &GameState) -> GameState {
    let hand = [
        cooperatif::underground(),
        arene::card(BasicAction::March, 1),
        arene::card(BasicAction::Rage, 1),
    ];
    let deck = (2..=9).map(|copy| arene::card(BasicAction::Rage, copy));
    let mut state = state.clone();
    for card in state.hand(LEA).to_vec() {
        state = apply(state, &Event::CardDiscarded { player: LEA, card });
    }
    let mut events = vec![Event::DeckShuffled {
        player: LEA,
        order: hand.into_iter().chain(deck).collect(),
    }];
    events.extend(hand.map(|card| Event::CardDrawn { player: LEA, card }));
    after(&state, &events)
}

fn keeps_the_spell(draw: &GameState) -> bool {
    draw.hand(LEA).contains(&cooperatif::underground())
}

fn propose_to_sam(state: &GameState) -> GameState {
    let state = cooperatif::act(state, cooperatif::propose(&[(LEA, 2), (SAM, 1)]));
    assert_eq!(cooperatif::picker(&state), SAM);
    state
}

// C15 (spec #273) — MKUE p. 13, 2.c, note : proposer de loin montre le sort ; tout tirage le garde dans la
// main de Léa. Ses autres cartes restent cachées.
#[test]
fn remote_proposal_makes_the_spell_known() {
    let state = propose_to_sam(&hiding_the_spell(&cooperatif::remote()));
    let draws = draws(&state);
    assert!(draws.iter().all(keeps_the_spell));
    assert!(varies(&draws, |draw| sorted(draw.hand(LEA))));
}

// C15 (spec #273) — Même refusée : à son tour suivant, Sam le sait encore.
#[test]
fn refused_remote_proposal_keeps_the_spell_known() {
    let state = propose_to_sam(&hiding_the_spell(&cooperatif::remote()));
    let state = cooperatif::act(&state, cooperatif::REFUSE);
    let march = arene::card(BasicAction::March, 1);
    let sideways = CardPlay::Sideways(SidewaysEffect::Move);
    let state = cooperatif::act(
        &state,
        Action::PlayCard {
            card: march,
            play: sideways,
        },
    );
    let state = cooperatif::end_turn(&state);
    assert_eq!(cooperatif::picker(&state), SAM);
    assert!(keeps_the_spell(&state));
    assert!(draws(&state).iter().all(keeps_the_spell));
}

// C15, L4 (spec #273) — Voisine de la cité, Léa n'a rien montré, même avec le sort en main ; ni quand elle
// vient avec Distorsion spatiale.
#[test]
fn nearby_proposal_does_not_reveal_the_spell() {
    let near = cooperatif::placed(&cooperatif::remote(), LEA, arene::NEAR_CITY);
    let bent = after(
        &cooperatif::remote(),
        &[
            Event::DuelWoundsTaken {
                player: LEA,
                wounds: vec![cooperatif::spell(Spell::SpaceBending)],
            },
            Event::CrystalGained {
                player: LEA,
                color: arcanum_core::BasicColor::Blue,
            },
        ],
    );
    for state in [near, cooperatif::bend_space(&bent)] {
        let state = propose_to_sam(&hiding_the_spell(&state));
        assert!(!draws(&state).iter().all(keeps_the_spell));
    }
}

// C15 (spec #273) — Le sort dans l'offre : elle n'a montré aucune carte de sa main.
#[test]
fn remote_proposal_from_the_offer_reveals_no_card() {
    let state = cooperatif::remote_with_magic_talent();
    let hand = [1, 2, 3].map(|copy| arene::card(BasicAction::Rage, copy));
    let deck = (1..=9).map(|copy| arene::card(BasicAction::March, copy));
    let mut events: Vec<Event> = state
        .hand(LEA)
        .iter()
        .map(|&card| Event::CardDiscarded { player: LEA, card })
        .collect();
    events.push(Event::DeckShuffled {
        player: LEA,
        order: hand.into_iter().chain(deck).collect(),
    });
    events.extend(hand.map(|card| Event::CardDrawn { player: LEA, card }));
    let draws = draws(&propose_to_sam(&after(&state, &events)));
    for card in hand {
        assert!(!draws.iter().all(|draw| draw.hand(LEA).contains(&card)));
    }
}
