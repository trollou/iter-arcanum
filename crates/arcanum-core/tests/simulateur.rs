//! Spec #201 (ADR 0011) : le simulateur scellé, le trait `Player` qui le reçoit, et les deux champs
//! de vue du joueur heuristique.

use std::cell::RefCell;
use std::rc::Rc;

use arcanum_core::{
    Action, BasicAction, BasicColor, CardId, DeedCard, Enemy, EnemyColor, Event, FrontierReason,
    GameConfig, GameRngs, GameRunner, GameState, Hero, ManaColor, Player, PlayerView, RuinToken,
    Scenario, ScenarioId, SimNode, SimStep, Simulator, Spell, StepOutcome, TileId, TimeOfDay,
    apply, final_score, legal_actions, simulate, view,
};

use BasicAction::*;

mod arene;
use arene::*;

// --- Outils ---

fn root(state: &GameState) -> SimNode {
    Simulator::new(state)
        .expect("une décision attend")
        .root()
        .clone()
}

/// Joue `action` dans le simulateur : le nœud d'après, qui doit exister.
#[track_caller]
fn next(node: &SimNode, action: &Action) -> SimNode {
    match node.play(action) {
        Ok(SimStep::Continue(next)) => next,
        other => panic!("{action:?} : {other:?}"),
    }
}

#[track_caller]
fn frontier(node: &SimNode, action: &Action) -> Vec<FrontierReason> {
    match node.play(action) {
        Ok(SimStep::Frontier(reasons)) => reasons,
        other => panic!("{action:?} devait rendre une frontière : {other:?}"),
    }
}

fn first_end_turn(node: &SimNode) -> Action {
    node.legal_actions()
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour est légal")
}

// --- Simulateur ---

// C2 — Un coup simulé est le coup joué ; la partie, elle, ne bouge pas.
#[test]
fn simulated_steps_match_runner() {
    let events = arena_events(VILLAGE, &[card(March, 1)], &[], &[]);
    let (mut runner, puppet) = runner(events);
    let before = runner.state().clone();
    let simulator = Simulator::new(runner.state()).expect("décision");
    let node = next(simulator.root(), &basic(card(March, 1)));
    let node = next(&node, &Action::MoveHero { to: PLAIN_W });
    assert_eq!(
        runner.state(),
        &before,
        "le simulateur ne touche pas la partie"
    );

    play(&mut runner, &puppet, basic(card(March, 1)));
    play(&mut runner, &puppet, Action::MoveHero { to: PLAIN_W });
    assert_eq!(node.view(), view(runner.state(), SOLO));
    assert_eq!(node.legal_actions(), legal_actions(runner.state(), SOLO));
    assert!(node.deciding());
}

// C3 — MKUE p. 5, Reverting 2 : la simulation s'arrête avant le premier point de non-retour.
#[test]
fn simulator_stops_at_point_of_no_return() {
    // Avenant 3 : quelle que soit la tuile du dessus (une forteresse, un monastère, une cité et ses
    // défenseurs), la frontière ne dit que « une tuile ».
    let explored = |tile: TileId| {
        let state = state_of(&arena_events(VILLAGE, &[card(March, 1)], &[], &[tile]));
        let node = next(&root(&state), &basic(card(March, 1)));
        let explore = Action::Explore {
            position: CITY_POSITION,
        };
        let reasons = frontier(&node, &explore);
        (node, reasons)
    };
    let (node, reasons) = explored(TileId::Countryside(3));
    assert_eq!(reasons, [FrontierReason::Tile]);
    for tile in [TileId::Countryside(5), TileId::Core(6)] {
        assert_eq!(explored(tile).1, [FrontierReason::Tile], "{tile:?}");
    }
    let end = frontier(&node, &first_end_turn(&node));
    assert!(end.contains(&FrontierReason::TurnEnd), "{end:?}");
}

// C4 — Les raisons ne disent que la sorte : un défenseur révélé, sa couleur de pile seule.
#[test]
fn frontier_reasons_hide_content() {
    let state = Fortified {
        figure: NEAR_KEEP,
        time: TimeOfDay::Night,
        ..Fortified::default()
    }
    .state();
    let node = next(&root(&state), &basic(card(March, 1)));
    let node = next(&node, &basic(card(March, 2)));
    // L'assaut ne s'engage pas seul : l'engagement révélerait le défenseur (issue #117).
    let node = next(&node, &Action::MoveHero { to: KEEP });
    assert_eq!(
        frontier(&node, &Action::StartCombat),
        [FrontierReason::Enemies {
            colors: vec![EnemyColor::Grey]
        }]
    );
}

// C4 — Chaque événement qui bloque le retour en arrière a sa sorte de frontière, et seulement lui.
#[test]
fn every_blocking_event_has_reason() {
    use FrontierReason::*;
    let march = card(March, 1);
    let cases = [
        (Event::TurnEnded { player: SOLO }, Some(TurnEnd)),
        (Event::RoundEnded { round: 1 }, Some(TurnEnd)),
        (Event::EndOfRoundAnnounced { player: SOLO }, Some(TurnEnd)),
        (
            Event::TileRevealed {
                tile: TileId::Countryside(3),
                position: CITY_POSITION,
            },
            Some(Tile),
        ),
        (
            Event::EnemyTokenRevealed {
                hex: KEEP,
                token: guardsmen(),
            },
            Some(Enemies {
                colors: vec![EnemyColor::Grey],
            }),
        ),
        (
            Event::EnemyTokenPlaced {
                token: token(Enemy::Prowlers, 2),
                hex: ORCS_2,
            },
            Some(Enemies {
                colors: vec![EnemyColor::Green],
            }),
        ),
        (
            Event::CardDrawn {
                player: SOLO,
                card: march,
            },
            Some(Cards { count: 1 }),
        ),
        (
            Event::ArtifactsDrawn {
                player: SOLO,
                cards: vec![march, march],
            },
            Some(Cards { count: 2 }),
        ),
        (
            Event::DeckShuffled {
                player: SOLO,
                order: vec![march],
            },
            Some(Random),
        ),
        (
            Event::SourceRolled {
                dice: vec![ManaColor::Basic(BasicColor::Red)],
            },
            Some(Random),
        ),
        (
            Event::DieRerolled {
                die: 0,
                color: ManaColor::Gold,
            },
            Some(Random),
        ),
        (
            Event::SkillPileShuffled {
                player: SOLO,
                order: vec![],
            },
            Some(Random),
        ),
        (
            Event::RuinTokenRevealed {
                hex: RUINS,
                token: RuinToken::ALL[0],
            },
            Some(Random),
        ),
        (Event::DuelPhaseEnded, Some(OtherPlayer)),
        (Event::CooperativeAssaultCombatsEnded, Some(OtherPlayer)),
        // Ce qui ne bloque pas n'a pas de frontière.
        (
            Event::CardDiscarded {
                player: SOLO,
                card: march,
            },
            None,
        ),
        (
            Event::HeroMoved {
                player: SOLO,
                from: VILLAGE,
                to: PLAIN_W,
                cost: 2,
            },
            None,
        ),
    ];
    for (event, reason) in cases {
        assert_eq!(event.blocks_undo(), reason.is_some(), "{event:?}");
        assert_eq!(event.frontier_reason(), reason, "{event:?}");
    }
}

// C6 — MKUE p. 9 : un combat contre un ennemi visible se simule en entier, jusqu'à sa fin.
#[test]
fn visible_combat_is_fully_simulated() {
    let state = arena(HILL, &move_hand(), &[(prowlers(), ORCS_2)]);
    let mut node = next(&root(&state), &challenge(ORCS_2));
    // Plus personne à défier : le défi engage le combat dans la même décision (issue #117).
    if node.legal_actions().contains(&Action::StartCombat) {
        node = next(&node, &Action::StartCombat);
    }
    assert!(node.view().combat.is_some());
    for _ in 0..10 {
        let legal = node.legal_actions();
        if legal.contains(&Action::EndCombat) {
            node = next(&node, &Action::EndCombat);
            assert!(node.deciding());
            assert!(!node.legal_actions().contains(&Action::EndCombat));
            return;
        }
        assert!(legal.contains(&Action::NextCombatPhase), "{legal:?}");
        node = next(&node, &Action::NextCombatPhase);
    }
    panic!("le combat ne finit pas");
}

// Spec #303, C3 — `simulate` rend l'état de la boucle de partie : un défi qui ne laisse que « Engager
// le combat » l'engage dans la même décision (issue #117).
#[test]
fn simulate_engages_forced_combats() {
    let events = arena_events(HILL, &move_hand(), &[(prowlers(), ORCS_2)], &[]);
    let (mut runner, puppet) = runner(events);
    let mut rngs = GameRngs::new(0);
    let simulated = simulate(runner.state(), SOLO, &challenge(ORCS_2), &mut rngs).expect("défi");
    play(&mut runner, &puppet, challenge(ORCS_2));
    assert!(
        view(runner.state(), SOLO).combat.is_some(),
        "le défi engage le combat"
    );
    assert_eq!(&simulated, runner.state());
}

// Spec #303, C8 — Un retour en arrière dit aux joueurs que la demande en cours n'a plus cours.
#[test]
fn undo_cancels_the_pending_request() {
    struct Cancelled(Rc<RefCell<usize>>);
    impl Player for Cancelled {
        fn request(&mut self, _view: &PlayerView, _legal: &[Action]) {}
        fn poll(&mut self) -> Option<usize> {
            None
        }
        fn cancel(&mut self) {
            *self.0.borrow_mut() += 1;
        }
    }
    let state = arena_events(VILLAGE, &[card(March, 1)], &[], &[]);
    let (mut started, puppet) = runner(state);
    play(&mut started, &puppet, basic(card(March, 1)));
    let count = Rc::new(RefCell::new(0));
    let mut resumed = GameRunner::resume(
        started.log().clone(),
        started.rng_positions(),
        vec![Box::new(Cancelled(Rc::clone(&count)))],
    )
    .expect("reprise");
    resumed.step().expect("demande");
    assert_eq!(*count.borrow(), 0);
    resumed.undo().expect("une carte jouée se reprend");
    assert_eq!(*count.borrow(), 1);
}

// C35 — Deux cartes jouées dans les deux ordres mènent au même état (à l'ordre près de la zone de
// jeu) ; jouer une autre carte mène à un autre état.
#[test]
fn transposed_cards_share_state() {
    let (march, stamina, promise) = (card(March, 1), card(Stamina, 1), card(Promise, 1));
    let state = arena(HILL, &[march, stamina, promise], &[]);
    let start = root(&state);
    let one = next(&next(&start, &basic(march)), &basic(stamina));
    let other = next(&next(&start, &basic(stamina)), &basic(march));
    assert_eq!(one.fingerprint(), other.fingerprint());
    assert!(one.same_state(&other));
    assert!(other.same_state(&one));
    let third = next(&next(&start, &basic(march)), &basic(promise));
    assert!(!one.same_state(&third));
    assert!(!one.same_state(&start));
}

// C35, complété (avenant 3, A6) — La même case par deux chemins, la même attaque contre deux cibles :
// deux états, donc deux empreintes. Les états égaux par empreinte se comparent un à un : les centaines
// de groupes de cibles d'un assaut à neuf ennemis y prenaient dix secondes.
#[test]
fn frequent_differences_change_the_fingerprint() {
    let state = arena(PLAIN_W, &[card(March, 1), card(March, 2)], &[]);
    let start = next(&root(&state), &basic(card(March, 1)));
    let start = next(&start, &basic(card(March, 2)));
    let walk = |first| {
        let there = next(&start, &Action::MoveHero { to: first });
        next(&there, &Action::MoveHero { to: PLAIN_W })
    };
    let (east, west) = (walk(PLAIN_SW), walk(VILLAGE));
    assert_eq!(east.view().move_points, west.view().move_points);
    assert!(!east.same_state(&west));
    assert_ne!(east.fingerprint(), west.fingerprint());

    let placed = [(prowlers(), ORCS_2), (wolf_riders(), GREEN_MINE)];
    let combat = fight(HILL, &[card(Rage, 1)], &placed, &[ORCS_2, GREEN_MINE]);
    let combat = root(&skip_to_attack_phase(&combat));
    let aim = |token| next(&combat, &declare(&[token]));
    let (one, other) = (aim(prowlers()), aim(wolf_riders()));
    assert!(!one.same_state(&other));
    assert_ne!(one.fingerprint(), other.fingerprint());

    // Transe (Méditation renforcée) remet sous le deck deux cartes choisies de la défausse : les
    // vingt paires se comparaient une à une à chaque suite, six secondes pour un seul choix.
    let discarded = [card(March, 1), card(Rage, 1), card(Stamina, 1)];
    let state = discarded
        .iter()
        .map(|&card| Event::CardDiscarded { player: SOLO, card })
        .fold(arena(HILL, &discarded, &[]), |state, event| {
            apply(state, &event)
        });
    let place = |order: [CardId; 2]| {
        let placed = Event::CardsPlacedOnDeck {
            player: SOLO,
            order: order.to_vec(),
            top: false,
        };
        root(&apply(state.clone(), &placed))
    };
    let one = place([discarded[0], discarded[1]]);
    let other = place([discarded[0], discarded[2]]);
    assert!(!one.same_state(&other));
    assert_ne!(one.fingerprint(), other.fingerprint());
}

// C11 — Spec #302 : deux états qui ne diffèrent que par les places connues sont le même nœud. Le sort
// acheté est connu sur le deck ; remis dans le même ordre par un mélange, il ne l'est plus.
#[test]
fn known_cards_do_not_split_duplicates() {
    let spells = vec![CardId::new(DeedCard::Spell(Spell::ALL[0]), 1)];
    let bought = Fortified {
        figure: NEAR_KEEP,
        spells: spells.clone(),
        ..Fortified::default()
    }
    .state();
    let bought = apply(
        bought,
        &Event::SpellBought {
            player: SOLO,
            card: spells[0],
            cost: 0,
        },
    );
    assert_eq!(bought.deck(SOLO)[0], spells[0]);
    let order = bought.deck(SOLO).to_vec();
    let mixed = apply(
        bought.clone(),
        &Event::DeckReshuffled {
            player: SOLO,
            order,
        },
    );
    let draw = |state: &GameState, seed| root(state).determinize(seed).deck(SOLO)[0];
    assert!((0..40).all(|seed| draw(&bought, seed) == spells[0]));
    assert!((0..40).any(|seed| draw(&mixed, seed) != spells[0]));
    let (bought, mixed) = (root(&bought), root(&mixed));
    assert_eq!(bought.fingerprint(), mixed.fingerprint());
    assert!(bought.same_state(&mixed));
}

// C46 — Spec #201 (D9) : les cases entrées pendant le tour, remises à 0 au tour suivant.
#[test]
fn view_counts_turn_steps() {
    let state = arena(VILLAGE, &[card(March, 1), card(March, 2)], &[]);
    assert_eq!(view(&state, SOLO).turn_steps, 0);
    let state = done(&state, basic(card(March, 1)));
    let state = done(&state, basic(card(March, 2)));
    let state = done(&state, Action::MoveHero { to: PLAIN_W });
    assert_eq!(view(&state, SOLO).turn_steps, 1);
    let state = done(&state, Action::MoveHero { to: PLAIN_SW });
    assert_eq!(view(&state, SOLO).turn_steps, 2);
    let end = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    let state = done(&state, end);
    assert_eq!(view(&state, SOLO).turn_steps, 0);
}

// --- Trait `Player` et runner ---

/// Une vue et ses actions légales.
type Decision = (PlayerView, Vec<Action>);

/// Ce qu'a reçu un joueur de test : les demandes, avec ou sans simulateur.
#[derive(Default)]
struct Received {
    plain: usize,
    /// Vue et actions légales de la demande, puis celles de la racine du simulateur.
    simulated: Vec<(Decision, Decision)>,
}

/// Un joueur de test qui joue toujours la première action et note ce qu'il reçoit.
struct Recorder {
    simulates: bool,
    received: Rc<RefCell<Received>>,
}

impl Player for Recorder {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {
        self.received.borrow_mut().plain += 1;
    }

    fn poll(&mut self) -> Option<usize> {
        Some(0)
    }

    fn simulates(&self) -> bool {
        self.simulates
    }

    fn request_with_simulator(
        &mut self,
        view: &PlayerView,
        legal_actions: &[Action],
        simulator: Simulator,
    ) {
        let root = simulator.root();
        self.received.borrow_mut().simulated.push((
            (view.clone(), legal_actions.to_vec()),
            (root.view(), root.legal_actions()),
        ));
    }
}

fn recorder(simulates: bool) -> (Box<dyn Player>, Rc<RefCell<Received>>) {
    let received = Rc::new(RefCell::new(Received::default()));
    let player = Recorder {
        simulates,
        received: Rc::clone(&received),
    };
    (Box::new(player), received)
}

// C1 — La racine du simulateur est la demande : même vue, mêmes actions légales.
#[test]
fn simulator_root_matches_request() {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(4, Scenario::of(ScenarioId::BlitzConquest), Hero::Arythea)
    };
    let (first, received) = recorder(true);
    let (second, other) = recorder(true);
    let mut runner = GameRunner::new(config, vec![first, second]);
    assert_eq!(runner.step(), Ok(StepOutcome::Advanced));
    // La première décision est à l'un ou l'autre, selon l'ordre tiré.
    let (received, other) = (received.borrow(), other.borrow());
    let (request, root) = received
        .simulated
        .first()
        .or(other.simulated.first())
        .expect("une demande simulée");
    assert_eq!(request, root);
    assert!(!request.1.is_empty());
}

// C7 — Le runner ne copie l'état que pour un joueur qui simule.
#[test]
fn only_simulating_players_get_simulator() {
    for simulates in [true, false] {
        let (player, received) = recorder(simulates);
        let mut runner = GameRunner::new(config(3), vec![player]);
        for _ in 0..5 {
            assert_eq!(runner.step(), Ok(StepOutcome::Advanced));
        }
        let received = received.borrow();
        let (plain, simulated) = (received.plain, received.simulated.len());
        assert_eq!(
            (plain, simulated),
            if simulates { (0, 5) } else { (5, 0) },
            "simulates = {simulates}"
        );
    }
}

// --- Vue ---

// C9 — La pioche du joueur dans sa vue, triée : ses cartes, jamais leur ordre.
#[test]
fn view_lists_deck_cards_sorted() {
    let hand = [card(March, 1), card(Determination, 1)];
    let state = arena(VILLAGE, &hand, &[]);
    let mut expected: Vec<_> = Hero::Arythea
        .starting_deck()
        .into_iter()
        .filter(|card| !hand.contains(card))
        .collect();
    expected.sort();
    assert_eq!(expected.len(), 14);
    let seen = view(&state, SOLO);
    assert_eq!(seen.deck_cards, expected);

    // L'ordre de la pioche ne se voit pas.
    let mut reordered = expected.clone();
    reordered.reverse();
    let shuffled = apply(
        state.clone(),
        &Event::DeckShuffled {
            player: SOLO,
            order: reordered,
        },
    );
    assert_eq!(view(&shuffled, SOLO).deck_cards, seen.deck_cards);

    // Les cartes piochées quittent la pioche.
    let drawn = state.deck(SOLO)[0];
    let after = apply(
        state,
        &Event::CardDrawn {
            player: SOLO,
            card: drawn,
        },
    );
    let deck = view(&after, SOLO).deck_cards;
    assert_eq!(deck.len(), 13);
    assert!(!deck.contains(&drawn));
}

// C10 — Le décompte provisoire est celui de la fin de partie ; une Blessure le baisse (spec 063).
#[test]
fn view_has_provisional_score() {
    let state = arena(VILLAGE, &[card(March, 1)], &[]);
    let seen = view(&state, SOLO);
    assert_eq!(seen.provisional_score, final_score(&state, SOLO));
    let wounded = apply(state.clone(), &deck_with(&state, SOLO, 0, 1));
    assert_eq!(
        view(&wounded, SOLO).provisional_score.total(),
        seen.provisional_score.total() - 2
    );
}
