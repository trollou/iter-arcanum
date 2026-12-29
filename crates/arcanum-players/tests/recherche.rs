//! Spec #303 : le joueur des niveaux Difficile et Expert, une recherche entre stratégies sur des états
//! tirés.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use arcanum_core::{
    Action, AiLevel, BasicAction, Event, EventLog, GameConfig, GameRunner, GameState, Hero,
    Interrupt, Player, Scenario, ScenarioId, Simulator, StepOutcome, TileId, apply, decide,
    legal_actions, new_game, pending_decision, simulate, view,
};
use arcanum_players::Threaded;
use arcanum_players::arena::{ArenaConfig, GameOutcome, SeatSpec, every_configuration, run_many};
use arcanum_players::grouping::group_actions;
use arcanum_players::heuristic::{AiParams, AiParamsError, Ruling, plan, rule};
use arcanum_players::search::{
    Campaign, SearchParams, SearchParamsError, SearchPlayer, SearchStats, policy_moves, preferred,
    search_threads,
};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;

use arene::*;

fn normal() -> AiParams {
    let mut params = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
    // Assez pour finir un tour simple, assez peu pour un test.
    params.planner.beam_width = 3;
    params.planner.max_nodes = 80;
    params
}

/// Une petite recherche, pour des tests rapides.
fn small() -> SearchParams {
    let mut params = SearchParams::embedded(AiLevel::Hard).expect("paramètres de Difficile");
    params.rollouts = 12;
    params.rollouts_per_turn = 1_000;
    params.horizon = 1;
    params.margin = 1.0;
    params.policy.max_nodes = 30;
    params
}

fn searcher(params: SearchParams) -> SearchPlayer {
    SearchPlayer::new(5, normal(), params, 1)
}

/// Le choix de `player` dans `state`.
fn chosen(player: &mut SearchPlayer, state: &GameState) -> Action {
    let decision = pending_decision(state).expect("une décision");
    let legal = legal_actions(state, decision.player);
    let simulator = Simulator::new(state).expect("une décision");
    player.request_with_simulator(&view(state, decision.player), &legal, simulator);
    legal[player.poll().expect("réponse immédiate")].clone()
}

fn after(state: &GameState, action: &Action) -> (Vec<Event>, GameState) {
    let player = pending_decision(state).expect("une décision").player;
    let events = decide(state, player, action, &mut arene::config(0).rngs()).expect("légale");
    let next = events.iter().fold(state.clone(), apply);
    (events, next)
}

/// Les coups de `player` depuis `state` jusqu'à la première frontière, et le bilan après chacun.
fn segment(player: &mut SearchPlayer, mut state: GameState) -> Vec<(Action, SearchStats)> {
    let mut moves = Vec::new();
    for _ in 0..30 {
        let action = chosen(player, &state);
        let (events, next) = after(&state, &action);
        moves.push((action, player.stats()));
        if events.iter().any(Event::blocks_undo) {
            return moves;
        }
        state = next;
    }
    panic!("le segment ne finit pas : {moves:?}");
}

fn sandbox() -> Sandbox {
    Sandbox {
        next: vec![TileId::Countryside(3), TileId::Countryside(4)],
        ..Sandbox::moving(Some(PLAIN_W))
    }
}

fn sandbox_state() -> GameState {
    sandbox().events().iter().fold(GameState::default(), apply)
}

// --- Paramètres ---

// Les paramètres embarqués sont valides ; Expert ne dépense pas moins que Difficile.
#[test]
fn embedded_search_params_are_valid() {
    let hard = SearchParams::embedded(AiLevel::Hard).expect("Difficile");
    let expert = SearchParams::embedded(AiLevel::Expert).expect("Expert");
    assert_eq!(hard.validate(), Ok(()));
    assert_eq!(expert.validate(), Ok(()));
    assert!(expert.rollouts >= hard.rollouts && expert.horizon >= hard.horizon);
    assert_eq!(SearchParams::embedded(AiLevel::Normal), None);
    // Spec #304, D1 : Expert seul a des poids de duel.
    assert!(!expert.duel.is_empty());
    assert!(hard.duel.is_empty());
}

// Spec #304, C12 — Un poids de duel inconnu, non fini ou hors bornes est refusé.
#[test]
fn invalid_duel_weights_are_refused() {
    let with = |name: &str, value: f64| {
        let mut params = small();
        params.duel.insert(name.to_string(), value);
        params.validate()
    };
    let refused = |error| Err(SearchParamsError::Duel(error));
    assert_eq!(with("note.units", 2.0), Ok(()));
    assert_eq!(
        with("note.unit", 2.0),
        refused(AiParamsError::Unknown("note.unit".into()))
    );
    assert_eq!(
        with("note.units", f64::INFINITY),
        refused(AiParamsError::NotFinite("note.units".into()))
    );
    assert_eq!(
        with("goals.runner_up", 1.5),
        refused(AiParamsError::OutOfRange("goals.runner_up".into(), 1.5))
    );
}

#[test]
fn invalid_search_params_are_refused() {
    let refused = |change: fn(&mut SearchParams)| {
        let mut params = small();
        change(&mut params);
        params.validate()
    };
    assert_eq!(
        refused(|p| p.destinations = 0),
        Err(SearchParamsError::Zero("destinations"))
    );
    assert_eq!(
        refused(|p| p.horizon = 0),
        Err(SearchParamsError::Zero("horizon"))
    );
    assert_eq!(
        refused(|p| p.margin = f64::NAN),
        Err(SearchParamsError::OutOfRange("margin"))
    );
    assert_eq!(
        refused(|p| p.strategies[0].recruitment = -1.0),
        Err(SearchParamsError::OutOfRange("strategies"))
    );
    assert!(matches!(
        refused(|p| p.policy.max_nodes = 0),
        Err(SearchParamsError::Policy(_))
    ));
    assert!(matches!(
        SearchParams::from_ron("(horizon: ("),
        Err(SearchParamsError::Ron(_))
    ));
}

// --- Reproductibilité ---

fn log_of(player: SearchPlayer, decisions: usize) -> EventLog {
    let config = GameConfig::solo(9, Scenario::first_reconnaissance(), Hero::Goldyx);
    let mut runner = GameRunner::new(config, vec![Box::new(player)]);
    advance(&mut runner, decisions);
    runner.log().clone()
}

fn advance(runner: &mut GameRunner, decisions: usize) {
    for _ in 0..decisions {
        if runner.step().expect("aucune erreur du moteur") == StepOutcome::Finished {
            break;
        }
    }
}

// C4 — Un fil de calcul ou quatre : les mêmes coups (D3).
#[test]
fn choice_does_not_depend_on_threads() {
    let alone = log_of(SearchPlayer::new(5, normal(), small(), 1), 12);
    let four = log_of(SearchPlayer::new(5, normal(), small(), 4), 12);
    assert_eq!(alone, four);
}

// C5 — Spec #200, C6 : rechargée deux fois, la partie joue deux fois la même suite.
#[test]
fn reloaded_search_game_is_reproducible() {
    let config = GameConfig::solo(9, Scenario::first_reconnaissance(), Hero::Goldyx);
    let mut runner = GameRunner::new(config, vec![Box::new(searcher(small()))]);
    advance(&mut runner, 8);
    let suites: Vec<EventLog> = (0..2)
        .map(|_| {
            let mut resumed = GameRunner::resume(
                runner.log().clone(),
                runner.rng_positions(),
                vec![Box::new(SearchPlayer::new(77, normal(), small(), 1))],
            )
            .expect("reprise");
            advance(&mut resumed, 8);
            resumed.log().clone()
        })
        .collect();
    assert!(suites[0].len() > runner.log().len(), "la partie a continué");
    assert_eq!(suites[0], suites[1]);
}

// --- Information cachée ---

// C6 — Spec #201, C23 : l'ordre de la pioche, les tuiles et les jetons cachés ne changent rien aux coups
// du tour.
#[test]
fn search_ignores_hidden_information() {
    let twin = |reverse: bool| {
        let mut sandbox = sandbox();
        if reverse {
            sandbox.next.reverse();
        }
        let mut events = sandbox.events();
        if reverse {
            for event in &mut events {
                match event {
                    Event::DeckShuffled { order, .. } => order[sandbox.hand.len()..].reverse(),
                    // Les jetons encore dans les piles ; ceux du plateau, tirés du dessus, restent.
                    Event::EnemyPileShuffled { order, .. } => {
                        let placed: BTreeSet<_> =
                            sandbox.placed.iter().map(|(token, _)| *token).collect();
                        let from = order.iter().take_while(|t| placed.contains(t)).count();
                        order[from..].reverse();
                    }
                    _ => {}
                }
            }
        }
        let state = events.iter().fold(GameState::default(), apply);
        let moves = segment(&mut searcher(small()), state.clone());
        (state, moves)
    };
    let (first_state, first) = twin(false);
    let (second_state, second) = twin(true);
    assert_ne!(first_state, second_state);
    assert!(first[0].1.rollouts > 0, "la recherche a eu lieu");
    assert_eq!(first, second);
}

// Spec #426, C8 — De même là où un juge entraîné note les simulations : seul en Conquête, et contre un adversaire
// pour Expert.
#[test]
fn judged_search_ignores_hidden_information() {
    let expert = SearchParams::embedded(AiLevel::Expert).expect("paramètres d'Expert");
    for (scenario, players, judges) in [
        (Scenario::solo_conquest(), 1, small().judges),
        (Scenario::blitz_conquest(), 2, expert.judges),
    ] {
        let config = GameConfig {
            heroes: vec![Hero::Goldyx, Hero::Tovak][..players].to_vec(),
            player_names: vec!["A".to_string(); players],
            ..GameConfig::solo(9, scenario, Hero::Goldyx)
        };
        let mut rngs = config.rngs();
        let mut state = new_game(&config, &mut rngs)
            .iter()
            .fold(GameState::default(), apply);
        loop {
            let player = pending_decision(&state).expect("la partie continue").player;
            let legal = legal_actions(&state, player);
            if legal
                .iter()
                .any(|action| matches!(action, Action::PlayCard { .. }))
            {
                break;
            }
            state = simulate(&state, player, &legal[0], &mut rngs).expect("légale");
        }
        let simulator = Simulator::new(&state).expect("une décision");
        let twins = [1, 2].map(|seed| simulator.root().determinize(seed));
        assert_ne!(twins[0], twins[1]);
        let [first, second] = twins.map(|twin| {
            let params = SearchParams { judges, ..small() };
            let mut player = searcher(params).with_campaign(Campaign::embedded());
            assert!(player.judge(&simulator.root().view()).is_some());
            segment(&mut player, twin)
        });
        assert!(first[0].1.rollouts > 0, "la recherche a eu lieu");
        assert_eq!(first, second);
    }
}

// C16 — Un joueur simulé choisit d'après sa vue : dans deux états qui ne diffèrent que par ce qu'il ne
// voit pas, il joue pareil ; ce qu'il voit change ses coups.
#[test]
fn policy_plays_from_each_players_view() {
    let policy = |state: &GameState| policy_moves(state, &normal(), &Interrupt::default());
    let state = sandbox_state();
    let simulator = Simulator::new(&state).expect("une décision");
    let (one, other) = (
        simulator.root().determinize(1),
        simulator.root().determinize(2),
    );
    assert_ne!(one, other);
    let moves = policy(&one);
    assert!(!moves.is_empty());
    assert_eq!(moves, policy(&other));
    let otherwise = Sandbox {
        figure: Some(VILLAGE),
        ..sandbox()
    };
    let otherwise = otherwise.events().iter().fold(GameState::default(), apply);
    assert_ne!(moves, policy(&otherwise));
}

// C16 — L'adversaire simulé non plus ne voit pas ce qui lui est caché, la main du joueur comprise.
#[test]
fn simulated_opponent_plays_from_its_own_view() {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(4, Scenario::of(ScenarioId::BlitzConquest), Hero::Arythea)
    };
    let mut rngs = config.rngs();
    let mut state = new_game(&config, &mut rngs)
        .iter()
        .fold(GameState::default(), apply);
    // Au premier tour du deuxième joueur, tactiques prises.
    let playing = |state: &GameState| {
        let player = pending_decision(state).expect("la partie continue").player;
        let legal = legal_actions(state, player);
        let cards = legal
            .iter()
            .any(|action| matches!(action, Action::PlayCard { .. }));
        (player, legal, cards)
    };
    let first = loop {
        let (player, legal, cards) = playing(&state);
        if cards {
            break player;
        }
        state = simulate(&state, player, &legal[0], &mut rngs).expect("légale");
    };
    let opponent = loop {
        let (player, legal, _) = playing(&state);
        if player != first {
            break player;
        }
        let ending = |action: &&Action| matches!(action, Action::EndTurn { .. });
        let action = legal.iter().find(ending).unwrap_or(&legal[0]);
        state = simulate(&state, player, action, &mut rngs).expect("légale");
    };
    let simulator = Simulator::new(&state).expect("une décision");
    let (one, other) = (
        simulator.root().determinize(1),
        simulator.root().determinize(2),
    );
    assert_ne!(
        view(&one, first).hand,
        view(&other, first).hand,
        "la main cachée diffère"
    );
    assert_eq!(view(&one, opponent), view(&other, opponent));
    let policy = |state: &GameState| policy_moves(state, &normal(), &Interrupt::default());
    assert!(!policy(&one).is_empty());
    assert_eq!(policy(&one), policy(&other));
}

// --- Quand chercher ---

// C7 — Une décision réglée par une règle (la tactique) ou à un seul choix ne lance aucune simulation.
#[test]
fn forced_decisions_are_not_searched() {
    let config = GameConfig::solo(2, Scenario::first_reconnaissance(), Hero::Tovak);
    let mut rngs = config.rngs();
    let mut state = new_game(&config, &mut rngs)
        .iter()
        .fold(GameState::default(), apply);
    let mut player = searcher(small());
    let (mut ruled, mut single, mut searched) = (0, 0, 0);
    while ruled == 0 || single == 0 || searched == 0 {
        let decision = pending_decision(&state).expect("la partie continue");
        let legal = legal_actions(&state, decision.player);
        let seen = view(&state, decision.player);
        let by_rule = matches!(rule(&seen, &legal, &normal()), Ruling::Play(_));
        let alone = group_actions(&seen, &legal).len() == 1;
        let before = player.stats();
        let action = chosen(&mut player, &state);
        if by_rule || alone {
            assert_eq!(player.stats(), before, "{action:?}");
        }
        ruled += usize::from(by_rule);
        single += usize::from(alone && !by_rule);
        searched += usize::from(player.stats() != before);
        let events = decide(&state, decision.player, &action, &mut rngs).expect("légale");
        state = events.iter().fold(state, apply);
    }
}

// C8 — Fermer la partie arrête une vraie recherche, même au budget démesuré. La meilleure de cinq
// mesures : une machine de CI chargée peut suspendre un fil plus de 100 ms.
#[test]
fn a_real_search_is_interrupted() {
    let mut params = small();
    params.rollouts = 10_000;
    params.rollouts_per_turn = 10_000;
    params.horizon = 3;
    let state = sandbox_state();
    let limit = Duration::from_millis(100);
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let search = SearchPlayer::new(5, normal(), params.clone(), 2);
        let mut player = Threaded::new(Box::new(search));
        let simulator = Simulator::new(&state).expect("une décision");
        let legal = legal_actions(&state, SOLO);
        player.request_with_simulator(&view(&state, SOLO), &legal, simulator);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(player.poll(), None, "il réfléchit");
        let start = Instant::now();
        drop(player);
        best = best.min(start.elapsed());
        if best < limit {
            break;
        }
    }
    assert!(best < limit, "{best:?}");
}

// C14 — Entre deux frontières, seul le premier coup lance des simulations.
#[test]
fn one_search_per_segment() {
    let moves = segment(&mut searcher(small()), sandbox_state());
    assert!(moves.len() > 1, "{moves:?}");
    assert_eq!(moves[0].1.searches, 1);
    assert!(moves[0].1.rollouts > 0 && moves[0].1.rollouts <= small().rollouts);
    assert_eq!(moves.last().map(|(_, stats)| *stats), Some(moves[0].1));
}

// C14 — Un état qui n'est pas la suite du coup d'avant (retour en arrière) se cherche de nouveau.
#[test]
fn another_state_is_searched_again() {
    let state = sandbox_state();
    let mut player = searcher(small());
    chosen(&mut player, &state);
    chosen(&mut player, &state);
    assert_eq!(player.stats().searches, 2);
}

/// Les coups de Normal depuis `state` jusqu'à la première frontière.
fn normal_segment(mut state: GameState) -> Vec<Action> {
    let mut moves = Vec::new();
    loop {
        let simulator = Simulator::new(&state).expect("une décision");
        let mut rng = ChaCha8Rng::seed_from_u64(0);
        let choice = plan(simulator.root(), &normal(), &mut rng, &[]).choice;
        let action = simulator.root().legal_actions()[choice].clone();
        let (events, next) = after(&state, &action);
        moves.push(action);
        if events.iter().any(Event::blocks_undo) {
            return moves;
        }
        state = next;
    }
}

// C15 — Le plafond du tour épuisé, il joue les coups de Normal, sans simulation.
#[test]
fn spent_budget_plays_like_normal() {
    let mut params = small();
    params.rollouts_per_turn = 0;
    let moves = segment(&mut searcher(params), sandbox_state());
    let played: Vec<Action> = moves.iter().map(|(action, _)| action.clone()).collect();
    assert_eq!(played, normal_segment(sandbox_state()));
    assert_eq!(
        moves.last().map(|(_, stats)| *stats),
        Some(SearchStats::default())
    );
}

// C15 — Le plafond vaut pour le tour entier : la recherche d'après n'a que ce qui reste.
#[test]
fn turn_budget_is_shared_between_searches() {
    let mut params = small();
    params.rollouts_per_turn = 15;
    let mut player = searcher(params);
    for _ in 0..4 {
        chosen(&mut player, &sandbox_state());
    }
    assert!(player.stats().rollouts > 12, "{:?}", player.stats());
    assert!(player.stats().rollouts <= 15, "{:?}", player.stats());
}

// --- Ce que la recherche préfère ---

// C12, C13 — La meilleure moyenne gagne si elle dépasse celle de Normal d'une erreur type ; les écarts se
// comptent tirage par tirage.
#[test]
fn unclear_gain_keeps_the_normal_line() {
    let normal = vec![1.0, 9.0, 1.0, 9.0];
    // Un point de mieux dans chaque tirage : net, malgré la dispersion des tirages.
    let better = vec![2.0, 10.0, 2.0, 10.0];
    assert_eq!(preferred(&[normal.clone(), better.clone()], 1.0), 1);
    // Un point de mieux en moyenne, mais tantôt mieux, tantôt pire.
    let unclear = vec![6.0, 6.0, 6.0, 6.0];
    assert_eq!(preferred(&[normal.clone(), unclear], 1.0), 0);
    let equal = normal.clone();
    assert_eq!(preferred(&[normal.clone(), equal], 1.0), 0);
    let best = vec![3.0, 11.0, 3.0, 11.0];
    assert_eq!(preferred(&[normal.clone(), better, best], 1.0), 2);
    // Un seul tirage ne mesure pas l'erreur : le gain n'est jamais clair, sauf sans marge.
    assert_eq!(preferred(&[vec![1.0], vec![2.0]], 1.0), 0);
    assert_eq!(preferred(&[vec![1.0], vec![2.0]], 0.0), 1);
    // Écartée en route, après un seul tirage chanceux.
    assert_eq!(preferred(&[normal, vec![50.0]], 1.0), 0);
}

/// Première reconnaissance, au village : explorer rapporte un point de Gloire (MKUE p. 18), mais ce
/// Normal-là, qui craint les tuiles, le classe après.
fn timid() -> (AiParams, GameState) {
    let state = Sandbox {
        scenario: Scenario::first_reconnaissance().without_dummy(),
        figure: Some(VILLAGE),
        hand: vec![card(BasicAction::March, 1)],
        next: vec![TileId::Countryside(3)],
        ..Sandbox::default()
    };
    let mut timid = normal();
    timid.frontier.tile = -50.0;
    timid.goals.exploration = 0.0;
    timid.note.score = 5.0;
    let state = state.events().iter().fold(GameState::default(), apply);
    (timid, state)
}

// C12 — Marche jouée, Normal n'explore pas ; les états tirés lui montrent que c'est mieux.
#[test]
fn clearly_better_line_wins() {
    let (timid, state) = timid();
    let state = done(&state, basic(card(BasicAction::March, 1)));
    let explores = |params: SearchParams| {
        let mut player = SearchPlayer::new(5, timid.clone(), params, 1);
        let action = chosen(&mut player, &state);
        matches!(action, Action::Explore { .. })
    };
    let mut wide = small();
    wide.destinations = 6;
    let mut spent = wide.clone();
    spent.rollouts_per_turn = 0;
    assert!(!explores(spent), "Normal n'explore pas");
    assert!(explores(wide));
}

// C14 — Après le premier coup, les suivants mènent à la destination choisie contre l'avis de Normal.
#[test]
fn next_moves_reach_the_chosen_destination() {
    let (timid, state) = timid();
    let mut wide = small();
    wide.destinations = 20;
    wide.rollouts = 200;
    let mut player = SearchPlayer::new(5, timid, wide, 1);
    let moves = segment(&mut player, state);
    assert!(moves.len() > 1, "{moves:?}");
    assert_eq!(player.stats().searches, 1);
    assert_eq!(player.stats().overruled, 1);
    let last = moves.last().map(|(action, _)| action);
    assert!(matches!(last, Some(Action::Explore { .. })), "{moves:?}");
}

// C17 — La moitié des cœurs, un au moins, quatre au plus (D5).
#[test]
fn search_uses_half_the_cores() {
    let threads: Vec<usize> = [1, 2, 3, 4, 8, 32].map(search_threads).to_vec();
    assert_eq!(threads, [1, 1, 1, 2, 4, 4]);
}

// C9 — Un siège qui cherche, budget minimal, parmi des sièges aléatoires : chaque scénario se joue
// jusqu'à sa fin à chaque nombre de joueurs, sans anomalie.
#[test]
fn hard_plays_every_scenario() {
    let seat = || SeatSpec::Custom {
        name: "hard-minimal".into(),
        make: Arc::new(|seed| {
            let mut weights = normal();
            weights.planner.beam_width = 1;
            weights.planner.combat_beam_width = 2;
            weights.planner.max_nodes = 12;
            let mut params = small();
            params.destinations = 2;
            params.strategies.truncate(1);
            params.strategies[0].destinations = 1;
            params.rollouts = 3;
            params.rollouts_per_turn = 3;
            params.policy.beam_width = 1;
            params.policy.max_nodes = 4;
            // Spec #358, C12 : avec les poids de campagne, comme à l'écran.
            Box::new(
                SearchPlayer::new(seed, weights, params, 1).with_campaign(Campaign::embedded()),
            )
        }),
    };
    let base = ArenaConfig::new(ScenarioId::Sandbox, Vec::new());
    let configs: Vec<ArenaConfig> = every_configuration(AiLevel::Random, &base)
        .into_iter()
        .map(|mut config| {
            config.seats[0] = seat();
            config
        })
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    for (config, report) in configs.iter().zip(run_many(&configs, threads)) {
        let table = format!("{:?} à {}", config.scenario, config.seats.len());
        assert!(
            report.anomalies.is_empty(),
            "{table} : {:?}",
            report.anomalies
        );
        assert_eq!(report.games[0].outcome, GameOutcome::Finished, "{table}");
    }
}
