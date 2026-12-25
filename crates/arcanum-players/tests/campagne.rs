//! Spec #358 : les poids de campagne de Difficile et Expert, là où des cités sont à prendre sans
//! adversaire.

use arcanum_core::{
    Action, AiLevel, AiSeat, BasicAction, BasicColor, EnemyColor, FrontierReason, GameConfig,
    GameRunner, GameState, Hero, Hex, Player, PlayerId, PlayerView, Scenario, ScenarioId, Seat,
    Simulator, apply, legal_actions, new_game, pending_decision, view,
};
use arcanum_players::ai_player;
use arcanum_players::arena::{
    self, ArenaConfig, SearchSeatParams, SeatSpec, TraceConfig, TraceGames, game_config,
};
use arcanum_players::heuristic::{
    AiParams, AiParamsError, HeuristicPlayer, frontier_value, turn_end_note,
};
use arcanum_players::search::{Campaign, Phase, SearchParams, SearchPlayer};

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;

use arene::*;
#[path = "../../arcanum-core/tests/cooperatif/mod.rs"]
mod cooperatif;

fn normal() -> AiParams {
    AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal")
}

fn siege() -> AiParams {
    Campaign::embedded().weights(&normal(), Phase::Siege)
}

/// L'état au début d'une partie de `scenario` à `players` joueurs.
fn opening(scenario: Scenario, players: usize) -> GameState {
    let config = GameConfig {
        heroes: [Hero::Arythea, Hero::Tovak, Hero::Goldyx][..players].to_vec(),
        player_names: vec!["A".to_string(); players],
        ..GameConfig::solo(3, scenario, Hero::Arythea)
    };
    new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply)
}

fn opening_view(scenario: Scenario, players: usize) -> PlayerView {
    view(&opening(scenario, players), PlayerId(0))
}

/// La phase de la campagne à chaque manche de `scenario`.
fn phases(scenario: Scenario, players: usize) -> Vec<Phase> {
    let mut view = opening_view(scenario, players);
    let rounds = view.scenario.expect("un scénario").rounds();
    (1..=u32::from(rounds))
        .map(|round| {
            view.round = round;
            Phase::of(&view)
        })
        .collect()
}

// --- Poids ---

// C1 — Les poids embarqués se lisent, passent la validation et valent ceux de la spec.
#[test]
fn embedded_campaign_weights_are_valid() {
    let campaign = Campaign::embedded();
    let growth = campaign.weights(&normal(), Phase::Growth);
    let siege = siege();
    assert_eq!(growth.validate(), Ok(()));
    assert_eq!(siege.validate(), Ok(()));
    assert_eq!(campaign.weights(&normal(), Phase::Normal), normal());
    // La croissance vaut aussi pendant le siège, qui la complète.
    for params in [&growth, &siege] {
        let (note, goals) = (&params.note, &params.goals);
        assert_eq!((note.level_progress, note.units), (9.33, 2.34));
        assert_eq!((note.reputation, note.round_reserve), (0.7, 0.24));
        assert_eq!((goals.combat, goals.runner_up), (1.06, 0.18));
        assert_eq!((goals.reach, goals.urgency), (17.87, 0.51));
        assert_eq!(goals.deck_share, 0.49);
    }
    let cities = |params: &AiParams| {
        let (note, goals) = (&params.note, &params.goals);
        [
            goals.city_reward,
            goals.exploration,
            goals.besieging,
            note.expected_wound,
            note.defenders,
            note.tiles,
        ]
    };
    assert_eq!(cities(&normal()), [10.0, 2.5, 1.0, -1.5, 0.0, 0.0]);
    assert_eq!(cities(&growth), [15.4, 2.5, 1.0, -1.5, 0.0, 0.0]);
    assert_eq!(cities(&siege), [30.0, 5.0, 0.3, -0.8, 10.0, 2.0]);
}

// C1 — Un poids inconnu, une valeur non finie ou hors bornes, une rubrique en trop : refusés.
#[test]
fn invalid_campaign_weights_are_refused() {
    let read = |growth: &str, siege: &str| {
        Campaign::from_ron(&format!("(growth: {{{growth}}}, siege: {{{siege}}})"))
    };
    assert!(read("\"note.units\": 2.0", "").is_ok());
    let unknown = |name: &str| Err(AiParamsError::Unknown(name.to_string()));
    assert_eq!(read("\"note.unit\": 2.0", ""), unknown("note.unit"));
    assert_eq!(read("", "\"goals.siege\": 2.0"), unknown("goals.siege"));
    assert_eq!(
        read("\"note.tiles\": inf", ""),
        Err(AiParamsError::NotFinite("note.tiles".into()))
    );
    assert_eq!(
        read("", "\"goals.besieging\": NaN"),
        Err(AiParamsError::NotFinite("goals.besieging".into()))
    );
    assert_eq!(
        read("", "\"goals.runner_up\": 1.5"),
        Err(AiParamsError::OutOfRange("goals.runner_up".into(), 1.5))
    );
    // Une valeur de croissance fautive que le siège corrige reste refusée.
    assert!(read("\"goals.runner_up\": 1.5", "\"goals.runner_up\": 0.5").is_err());
    assert!(matches!(
        Campaign::from_ron("(growth: {}, siege: {}, end: {})"),
        Err(AiParamsError::Ron(_))
    ));
}

// --- Manches et scénarios ---

// C2, C3 — MKUE p. 19 et 20 : croissance, puis siège dans les trois dernières manches. L3 : trois
// manches ou moins, siège dès la première.
#[test]
fn siege_weights_start_three_rounds_from_the_end() {
    use Phase::{Growth, Siege};
    assert_eq!(
        phases(Scenario::solo_conquest(), 1),
        [Growth, Growth, Growth, Siege, Siege, Siege]
    );
    assert_eq!(
        phases(Scenario::blitz_cooperation(), 2),
        [Growth, Siege, Siege, Siege]
    );
    // À plusieurs, la Première reconnaissance n'a que trois manches ; ici avec des cités ouvertes, seul.
    let mut short = opening_view(Scenario::solo_conquest(), 1);
    let cities = short.scenario.expect("un scénario").cities();
    short.scenario = Some(
        Scenario::first_reconnaissance()
            .for_players(2)
            .with_cities(cities),
    );
    let rounds = short.scenario.expect("un scénario").rounds();
    assert!(rounds <= 3, "{rounds} manches");
    short.round = 1;
    assert_eq!(Phase::of(&short), Siege);
}

// C4 — Des adversaires, ou aucune cité à prendre : les poids de Normal à toutes les manches.
#[test]
fn campaign_weights_need_cities_and_no_opponent() {
    for (scenario, players) in [
        (Scenario::blitz_conquest(), 2),
        (Scenario::full_conquest(), 3),
        (Scenario::first_reconnaissance(), 1),
        (Scenario::first_reconnaissance(), 2),
    ] {
        let phases = phases(scenario, players);
        assert!(!phases.is_empty());
        assert!(
            phases.iter().all(|&phase| phase == Phase::Normal),
            "{:?} à {players} : {phases:?}",
            scenario.id()
        );
    }
}

/// Difficile sans simulation : il suit Normal, avec les poids du moment.
fn follower() -> SearchParams {
    let mut params = SearchParams::embedded(AiLevel::Hard).expect("paramètres de Difficile");
    params.rollouts = 0;
    params.rollouts_per_turn = 0;
    params
}

// C2, L2 — Le joueur prend les poids de la manche à chaque recherche ; un joueur neuf (partie
// rechargée) aussi, d'après sa seule vue.
#[test]
fn search_player_follows_the_campaign() {
    let campaign = Campaign::embedded();
    let new = || SearchPlayer::new(5, normal(), follower(), 1).with_campaign(Campaign::embedded());
    let state = opening(Scenario::solo_conquest(), 1);
    let legal = legal_actions(&state, PlayerId::SOLO);
    let weights = |player: &mut SearchPlayer, round: u32| {
        let mut view = view(&state, PlayerId::SOLO);
        view.round = round;
        let simulator = Simulator::new(&state).expect("une décision");
        player.request_with_simulator(&view, &legal, simulator);
        player.weights().clone()
    };
    let growth = campaign.weights(&normal(), Phase::Growth);
    assert_ne!(growth, normal());
    let mut player = new();
    assert_eq!(weights(&mut player, 3), growth);
    assert_eq!(weights(&mut player, 4), siege());
    assert_eq!(weights(&mut new(), 5), siege());
    let mut plain = SearchPlayer::new(5, normal(), follower(), 1);
    assert_eq!(weights(&mut plain, 4), normal());
}

/// Les choix de `player` pendant ses `decisions` premières décisions de `config`.
fn choices(config: GameConfig, player: Box<dyn Player>, decisions: usize) -> Vec<usize> {
    let mut runner = GameRunner::new(config, vec![player]);
    while runner.decision_log().len() < decisions {
        runner.step().expect("partie jouable");
    }
    let records = runner.decision_log().entries().iter();
    records.map(|record| record.chosen).collect()
}

// C5 — Facile et Normal gardent leurs poids, là même où Difficile prend ceux de la campagne.
#[test]
fn normal_ignores_campaign_weights() {
    for level in [AiLevel::Easy, AiLevel::Normal] {
        let params = AiParams::embedded(level).expect("paramètres du niveau");
        assert_eq!((params.note.defenders, params.note.tiles), (0.0, 0.0));
        assert_eq!(params.goals.besieging, 1.0);
        let seat = AiSeat { level, seed: 7 };
        let config = GameConfig::solo(7, Scenario::solo_conquest(), Hero::Tovak);
        let level_player = choices(config.clone(), ai_player(&seat, 0), 25);
        let plain = choices(config, Box::new(HeuristicPlayer::new(7, params)), 25);
        assert_eq!(level_player, plain, "{level:?}");
    }
}

// Modèle, « Où » — MKUE p. 13 : proposer un assaut coopératif se juge aussi avec les poids de campagne. Une
// part gagnée au prix de Blessures ne vaut le coup qu'au siège.
#[test]
fn cooperative_proposal_uses_campaign_weights() {
    let state = cooperatif::two_with(&[EnemyColor::Violet, EnemyColor::White]);
    let player = pending_decision(&state).expect("une décision").player;
    let legal = legal_actions(&state, player);
    let mut view = view(&state, player);
    view.round = 4;
    view.hand = (1..=5).map(|copy| card(BasicAction::Rage, copy)).collect();
    let proposes = |mut searcher: SearchPlayer| {
        let simulator = Simulator::new(&state).expect("une décision");
        searcher.request_with_simulator(&view, &legal, simulator);
        let choice = searcher.poll().expect("réponse immédiate");
        matches!(legal[choice], Action::ProposeCooperativeAssault { .. })
    };
    let plain = || SearchPlayer::new(5, normal(), follower(), 1);
    assert!(!proposes(plain()));
    assert!(proposes(plain().with_campaign(Campaign::embedded())));
}

// --- Note ---

/// Une cité à trois défenseurs, le héros au village, dans un scénario où elle est à prendre.
fn city_view() -> PlayerView {
    view(&City::default().state(), SOLO)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

// C6 — MKUE p. 10, 1.a : un défenseur vaincu de plus vaut `defenders`, d'un tour à l'autre.
#[test]
fn defeated_defender_stays_in_the_note() {
    let base = city_view();
    let mut defeated = base.clone();
    let city = defeated.cities.get_mut(&CITY).expect("la cité");
    city.shields.push(SOLO);
    let gain = |params: &AiParams| turn_end_note(&defeated, params) - turn_end_note(&base, params);
    assert!(close(gain(&siege()), 10.0), "{}", gain(&siege()));
    assert!(close(gain(&normal()), 0.0));
}

// C7 — Une tuile de moins dans la pioche vaut `tiles` ; rien si le scénario n'a pas de cité à prendre.
#[test]
fn revealed_tile_stays_in_the_note() {
    let gain = |mut view: PlayerView| {
        // Assez de tuiles pour que l'exploration reste possible des deux côtés.
        view.tile_deck.countryside = 3;
        view.tile_deck.core = 2;
        let mut campaign = view.clone();
        campaign.tile_deck.countryside -= 1;
        let mut core = view.clone();
        core.tile_deck.core -= 1;
        [campaign, core]
            .map(|after| turn_end_note(&after, &siege()) - turn_end_note(&view, &siege()))
    };
    let open = gain(city_view());
    assert!(open.iter().all(|&gain| close(gain, 2.0)), "{open:?}");
    let closed = gain(opening_view(Scenario::first_reconnaissance(), 1));
    assert!(closed.iter().all(|&gain| close(gain, 0.0)), "{closed:?}");
}

// C8, L4 — Une cité connue à prendre : le but d'exploration et la tuile révélée valent `besieging` fois
// moins ; toutes les cités connues prises, tout leur poids, d'autres seraient-elles encore cachées.
#[test]
fn known_city_dampens_exploration() {
    let mut params = siege();
    // L'exploration seule, sans autre but.
    params.goals.cities = 0.0;
    params.goals.combat = 0.0;
    params.goals.recruitment = 0.0;
    let mut full = params.clone();
    full.goals.besieging = 1.0;
    let mut none = params.clone();
    none.goals.exploration = 0.0;
    let mut standing = city_view();
    standing.tile_deck.countryside = 1;
    let mut taken = standing.clone();
    taken.cities.get_mut(&CITY).expect("la cité").leader = Some(SOLO);
    let goal = |view: &PlayerView, params: &AiParams| {
        turn_end_note(view, params) - turn_end_note(view, &none)
    };
    assert!(goal(&standing, &full) > 0.0);
    assert!(close(
        goal(&standing, &params),
        0.3 * goal(&standing, &full)
    ));
    assert!(close(goal(&taken, &params), goal(&taken, &full)));
    // L'une prise, l'autre encore debout : il reste une cité à prendre.
    let mut one_left = standing.clone();
    let mut other = taken.cities[&CITY].clone();
    other.color = BasicColor::Red;
    one_left.cities.insert(Hex::new(20, 20), other);
    assert!(close(
        goal(&one_left, &params),
        0.3 * goal(&one_left, &full)
    ));

    // La valeur d'une tuile révélée, à sa frontière.
    let explore = Action::Explore {
        position: CITY_POSITION,
    };
    let reasons = [FrontierReason::Tile];
    let mut without_tile = params.clone();
    without_tile.frontier.tile = 0.0;
    let tile = |view: &PlayerView| {
        frontier_value(view, &reasons, &explore, &params)
            - frontier_value(view, &reasons, &explore, &without_tile)
    };
    assert!(close(tile(&standing), 0.3 * params.frontier.tile));
    assert!(close(tile(&taken), params.frontier.tile));
}

// --- Arène ---

// C11 — Un siège Difficile ou Expert de l'arène joue avec les poids de campagne, `--params` ou non.
#[test]
fn arena_hard_seat_uses_campaign_weights() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("arene-358");
    for (level, params) in [
        (AiLevel::Hard, Some(follower())),
        (AiLevel::Expert, Some(follower())),
        (AiLevel::Hard, None),
    ] {
        let _ = std::fs::remove_dir_all(&dir);
        let config = ArenaConfig {
            max_decisions: 30,
            search_params: vec![params.clone().map(|params| SearchSeatParams {
                path: dir.join("search.ron"),
                params,
            })],
            traces: Some(TraceConfig {
                dir: dir.clone(),
                games: TraceGames::All,
            }),
            ..ArenaConfig::new(ScenarioId::SoloConquest, vec![SeatSpec::Level(level)])
        };
        arena::run(&config);
        let trace = std::fs::read_to_string(dir.join("game-0-seed-1.jsonl")).expect("trace");
        let chosen: Vec<usize> = trace
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("JSON"))
            .filter(|line| line["type"] == "decision")
            .map(|line| line["chosen"].as_u64().expect("choix") as usize)
            .collect();
        let game = game_config(&config, 0);
        let Seat::Ai(seat) = game.seats[0] else {
            panic!("siège automatique");
        };
        let search = params.or(SearchParams::embedded(level)).expect("recherche");
        let plain = SearchPlayer::new(seat.seed, normal(), search.clone(), 1);
        let campaign =
            SearchPlayer::new(seat.seed, normal(), search, 1).with_campaign(Campaign::embedded());
        let (count, case) = (chosen.len(), format!("{level:?}"));
        assert_eq!(
            chosen,
            choices(game.clone(), Box::new(campaign), count),
            "{case}"
        );
        assert_ne!(chosen, choices(game, Box::new(plain), count), "{case}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
