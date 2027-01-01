//! Spec #299 : l'arène des joueurs IA (C1 à C16, L1 à L3) ; spec #300 : mesures des choix
//! regroupés (C6, C17, C18).

use std::sync::Arc;
use std::time::{Duration, Instant};

use arcanum_core::{
    Action, AiLevel, Event, GameRunner, GameState, Hero, Player, PlayerId, PlayerView, Scenario,
    ScenarioId, Seat, StepOutcome, final_score, final_standings,
};
use arcanum_players::arena::{
    self, ArenaConfig, ArenaReport, GameOutcome, SearchSeatParams, SeatSpec, TraceConfig,
    TraceGames, check_ended, check_legal_actions, check_replay, game_config, merge, replay_command,
    series, summary,
};
use arcanum_players::grouping::group_actions;
use arcanum_players::search::SearchParams;
use arcanum_players::{ai_player, search_player};

fn random(n: usize) -> Vec<SeatSpec> {
    vec![SeatSpec::Level(AiLevel::Random); n]
}

fn series(scenario: ScenarioId, seats: usize, games: u64) -> ArenaConfig {
    ArenaConfig {
        games,
        ..ArenaConfig::new(scenario, random(seats))
    }
}

/// Rejoue la partie k hors de l'arène, avec les mêmes sièges : l'état final et le runner.
fn replay_alone(config: &ArenaConfig, game: u64) -> GameRunner {
    let game_config = game_config(config, game);
    let players = game_config
        .seats
        .iter()
        .map(|seat| match seat {
            Seat::Ai(ai) => ai_player(ai, 0) as Box<dyn Player>,
            Seat::Human => panic!("sièges automatiques"),
        })
        .collect();
    let mut runner = GameRunner::new(game_config, players);
    while runner.step().expect("partie jouable") != StepOutcome::Finished {}
    runner
}

fn final_state(config: &ArenaConfig, game: u64) -> GameState {
    replay_alone(config, game).state().clone()
}

// Spec #299, C1 : 4 parties aux graines 1 à 4, finies ; taux de victoire = parties gagnées / 4
// (MKUE p. 19).
#[test]
fn report_counts_wins_per_seat() {
    let config = series(ScenarioId::BlitzConquest, 2, 4);
    let report = arena::run(&config);
    let seeds: Vec<u64> = report.games.iter().map(|game| game.seed).collect();
    assert_eq!(seeds, [1, 2, 3, 4]);
    assert!(
        report
            .games
            .iter()
            .all(|game| game.outcome == GameOutcome::Finished)
    );
    for seat in 0..2 {
        let wins = (0..4)
            .filter(|&k| {
                final_standings(&final_state(&config, k))
                    .winners
                    .contains(&PlayerId(seat as u8))
            })
            .count();
        assert_eq!(report.seats[seat].win_rate, Some(wins as f64 / 4.0));
        assert!(
            report
                .games
                .iter()
                .all(|game| game.seats[seat].won == Some(wins_in(&config, game.game, seat)))
        );
    }
}

fn wins_in(config: &ArenaConfig, game: u64, seat: usize) -> bool {
    final_standings(&final_state(config, game))
        .winners
        .contains(&PlayerId(seat as u8))
}

// Spec #299, C2 : en coopération, la même victoire pour tous, celle du score d'équipe ; seul ou au
// bac à sable, « sans objet » (MKUE p. 18 à 20).
#[test]
fn victory_follows_scenario_scoring() {
    let config = series(ScenarioId::FullCooperation, 2, 2);
    let report = arena::run(&config);
    for game in &report.games {
        let team = final_standings(&final_state(&config, game.game))
            .team
            .expect("score d'équipe");
        assert_eq!(game.seats[0].won, Some(team.success));
        assert_eq!(game.seats[1].won, Some(team.success));
    }
    for scenario in [ScenarioId::FirstReconnaissance, ScenarioId::Sandbox] {
        let report = arena::run(&series(scenario, 1, 1));
        assert_eq!(report.games[0].seats[0].won, None, "{scenario:?}");
        assert_eq!(report.seats[0].win_rate, None, "{scenario:?}");
    }
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

// Spec #299, C3 : seul, le score est `FinalScore::total` ; à plusieurs, `PlayerStanding::total` ;
// moyennes et écarts types sur les parties finies.
#[test]
fn report_has_continuous_scores() {
    let solo = series(ScenarioId::SoloConquest, 1, 2);
    let report = arena::run(&solo);
    for game in &report.games {
        let state = final_state(&solo, game.game);
        assert_eq!(
            game.seats[0].score,
            Some(final_score(&state, PlayerId(0)).total())
        );
        assert_eq!(game.seats[0].fame, state.fame(PlayerId(0)));
    }
    let several = series(ScenarioId::BlitzConquest, 2, 3);
    let report = arena::run(&several);
    let scores: Vec<f64> = (0..3)
        .map(|k| {
            let standings = final_standings(&final_state(&several, k));
            let seat = standings.players.iter().find(|s| s.player == PlayerId(1));
            seat.expect("siège 2").total as f64
        })
        .collect();
    for (game, score) in report.games.iter().zip(&scores) {
        assert_eq!(game.seats[1].score, Some(*score as i64));
    }
    let m = mean(&scores);
    let sd = mean(&scores.iter().map(|s| (s - m).powi(2)).collect::<Vec<_>>()).sqrt();
    let stats = &report.seats[1];
    assert!((stats.mean_score.expect("moyenne") - m).abs() < 1e-9);
    assert!((stats.sd_score.expect("écart type") - sd).abs() < 1e-9);
    let fames: Vec<f64> = report
        .games
        .iter()
        .map(|g| g.seats[1].fame as f64)
        .collect();
    assert!((stats.mean_fame.expect("gloire") - mean(&fames)).abs() < 1e-9);
}

// Spec #299, C4 : tours = `TurnEnded` du joueur ; manches = numéro de la dernière.
#[test]
fn report_counts_turns_and_rounds() {
    let config = series(ScenarioId::BlitzConquest, 2, 1);
    let report = arena::run(&config);
    let runner = replay_alone(&config, 0);
    let game = &report.games[0];
    assert_eq!(game.rounds, runner.state().round());
    for seat in 0..2u8 {
        let turns = runner
            .log()
            .entries()
            .iter()
            .filter(|e| matches!(e.event, Event::TurnEnded { player } if player == PlayerId(seat)))
            .count() as u32;
        assert!(turns > 0);
        assert_eq!(game.seats[usize::from(seat)].turns, turns);
    }
    assert_eq!(game.decisions as usize, runner.decision_log().len());
}

/// Un joueur aléatoire qui attend 5 ms avant chaque réponse.
struct Slow(Box<dyn Player + Send>);

impl Player for Slow {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        std::thread::sleep(Duration::from_millis(5));
        self.0.request(view, legal_actions);
    }

    fn poll(&mut self) -> Option<usize> {
        self.0.poll()
    }
}

fn custom(
    name: &str,
    make: impl Fn(u64) -> Box<dyn Player + Send> + Send + Sync + 'static,
) -> SeatSpec {
    SeatSpec::Custom {
        name: name.to_string(),
        make: Arc::new(make),
    }
}

fn random_player(seed: u64) -> Box<dyn Player + Send> {
    ai_player(
        &arcanum_core::AiSeat {
            level: AiLevel::Random,
            seed,
        },
        0,
    )
}

// Spec #299, C5 : le temps de réflexion d'un joueur lent est d'au moins 5 ms par décision ; son
// total est la somme de ses décisions.
#[test]
fn thinking_time_is_measured() {
    let config = ArenaConfig::new(
        ScenarioId::FirstReconnaissance,
        vec![custom("slow", |seed| Box::new(Slow(random_player(seed))))],
    );
    let report = arena::run(&config);
    let seat = &report.games[0].seats[0];
    assert!(seat.decisions > 0);
    assert!(seat.thinking_us >= 5_000 * u64::from(seat.decisions));
    assert!(seat.max_thinking_us >= 5_000);
    assert!(report.seats[0].mean_thinking_us.expect("moyenne") >= 5_000.0);
    let fast = arena::run(&series(ScenarioId::FirstReconnaissance, 1, 1));
    assert!(
        fast.games[0].seats[0].thinking_us < u64::from(fast.games[0].seats[0].decisions) * 5_000
    );
}

// Spec #201, C37 : ennemis vaincus et unités recrutées d'un siège, lus dans le journal de la partie ;
// 99e centile du temps de réflexion, au plus le pire.
#[test]
fn arena_reports_fights_recruits_and_p99() {
    let config = series(ScenarioId::BlitzConquest, 2, 12);
    let report = arena::run(&config);
    let (mut fights, mut recruits) = (0, 0);
    for game in &report.games {
        let runner = replay_alone(&config, game.game);
        for (index, seat) in game.seats.iter().enumerate() {
            let player = PlayerId(u8::try_from(index).expect("siège"));
            let mut enemies = 0;
            let mut units = 0;
            for entry in runner.log().entries() {
                match &entry.event {
                    Event::EnemiesDefeated {
                        player: p,
                        enemies: e,
                        ..
                    } if *p == player => enemies += e.len(),
                    Event::UnitRecruited { player: p, .. }
                    | Event::UnitRewardTaken { player: p, .. }
                        if *p == player =>
                    {
                        units += 1;
                    }
                    _ => {}
                }
            }
            assert_eq!(
                seat.enemies_defeated as usize, enemies,
                "partie {}",
                game.game
            );
            assert_eq!(seat.units_recruited as usize, units, "partie {}", game.game);
            fights += enemies;
            recruits += units;
        }
    }
    assert!(
        fights > 0 && recruits > 0,
        "{fights} ennemis, {recruits} unités"
    );
    for seat in &report.seats {
        let p99 = seat.thinking_p99_us.expect("centile");
        assert!(p99 <= seat.max_thinking_us);
        assert!(seat.mean_enemies_defeated.is_some());
        assert!(seat.mean_units_recruited.is_some());
    }
    let text = summary(&report);
    assert!(text.contains("p99"), "{text}");
}

// Issue #333 : combats engagés et gagnés, sites d'aventure délaissés, cités révélées et prises,
// dans le rapport et son résumé.
#[test]
fn arena_reports_fights_won_idle_sites_and_cities() {
    let config = series(ScenarioId::BlitzConquest, 2, 12);
    let report = arena::run(&config);
    let (mut started, mut won) = (0, 0);
    for game in &report.games {
        let runner = replay_alone(&config, game.game);
        let state = runner.state();
        assert_eq!(game.cities_revealed as usize, state.cities().len());
        for (index, seat) in game.seats.iter().enumerate() {
            let player = PlayerId(u8::try_from(index).expect("siège"));
            assert!(seat.fights_won <= seat.fights_started);
            assert!(seat.idle_adventure_turns <= seat.turns);
            let led = state.cities().values().filter(|c| c.leader == Some(player));
            assert_eq!(seat.cities_conquered as usize, led.count());
            started += seat.fights_started;
            won += seat.fights_won;
        }
    }
    assert!(started > won && won > 0, "{won} gagnés sur {started}");
    let reveals = report.games.iter().filter(|g| g.cities_revealed > 0);
    assert_eq!(report.city_reveal_rate, Some(reveals.count() as f64 / 12.0));
    let text = summary(&report);
    for seat in &report.seats {
        let line = format!(
            "{:.1} fights started ({:.0}% won), {:.1} cities taken; {:.1}% of turns end on an \
             adventure site not entered",
            seat.mean_fights_started.expect("combats"),
            seat.fight_win_rate.expect("part gagnée") * 100.0,
            seat.mean_cities_conquered.expect("cités"),
            seat.idle_adventure_rate.expect("part des tours") * 100.0,
        );
        assert!(text.contains(&line), "{line} : {text}");
    }
    let cities = format!(
        "{:.1} cities revealed per game ({:.0}% of games)",
        report.mean_cities_revealed.expect("cités"),
        report.city_reveal_rate.expect("part") * 100.0
    );
    assert!(text.contains(&cities), "{cities} : {text}");
}

/// Un joueur aléatoire qui finit son tour dès qu'il peut entrer dans un site d'aventure, et compte ces
/// refus.
struct Timid {
    inner: Box<dyn Player + Send>,
    refusals: Arc<std::sync::atomic::AtomicU32>,
    end_turn: Option<usize>,
}

impl Player for Timid {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        self.end_turn = legal_actions
            .contains(&Action::EnterAdventureSite)
            .then(|| {
                legal_actions
                    .iter()
                    .position(|action| matches!(action, Action::EndTurn { .. }))
            })
            .flatten();
        if self.end_turn.is_some() {
            self.refusals
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        self.inner.request(view, legal_actions);
    }

    fn poll(&mut self) -> Option<usize> {
        let answer = self.inner.poll()?;
        Some(self.end_turn.take().unwrap_or(answer))
    }
}

// Issue #333 : un tour fini sur un site d'aventure sans y entrer compte une fois ; le joueur
// aléatoire, qui ne finit son tour qu'à défaut d'autre chose, n'en a aucun.
#[test]
fn turns_ending_on_an_ignored_adventure_site_are_counted() {
    let refusals = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let counted = Arc::clone(&refusals);
    let timid = custom("timid", move |seed| {
        Box::new(Timid {
            inner: random_player(seed),
            refusals: Arc::clone(&counted),
            end_turn: None,
        })
    });
    let report = arena::run(&ArenaConfig {
        games: 12,
        ..ArenaConfig::new(
            ScenarioId::BlitzConquest,
            vec![timid, SeatSpec::Level(AiLevel::Random)],
        )
    });
    let idle = |seat: usize| -> u32 {
        let games = report.games.iter();
        games.map(|g| g.seats[seat].idle_adventure_turns).sum()
    };
    let refusals = refusals.load(std::sync::atomic::Ordering::SeqCst);
    assert!(refusals > 0);
    assert_eq!((idle(0), idle(1)), (refusals, 0));
    assert!(report.seats[0].idle_adventure_rate > Some(0.0));
}

/// Un joueur aléatoire qui réfléchit une fois plus d'une seconde, à sa troisième décision.
struct OnceSlow {
    inner: Box<dyn Player + Send>,
    decisions: usize,
}

impl Player for OnceSlow {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        self.decisions += 1;
        if self.decisions == 3 {
            std::thread::sleep(Duration::from_millis(1_050));
        }
        self.inner.request(view, legal_actions);
    }

    fn poll(&mut self) -> Option<usize> {
        self.inner.poll()
    }
}

// Issue #333 : une décision de plus d'une seconde est dans le rapport, avec sa partie, et dans le
// résumé, avec la graine ; elle ne compte pas dans le rapport sans les temps.
#[test]
fn slow_decisions_are_listed_with_their_seed() {
    let slow = custom("slow", |seed| {
        Box::new(OnceSlow {
            inner: random_player(seed),
            decisions: 0,
        })
    });
    let report = arena::run(&ArenaConfig {
        seed: 7,
        max_decisions: 6,
        ..ArenaConfig::new(ScenarioId::FirstReconnaissance, vec![slow])
    });
    let found = &report.games[0].slow_decisions;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].player, found[0].decision), (0, 2));
    assert!(found[0].thinking_us >= arena::SLOW_DECISION_US);
    let text = summary(&report);
    assert!(text.contains("1 decision over 1 s"), "{text}");
    assert!(text.contains("(seed 7), seat 1, decision 2"), "{text}");
    assert!(report.without_timings().games[0].slow_decisions.is_empty());
}

// Spec #299, C6 et L4 : mêmes arguments, même rapport (temps exceptés), quel que soit le nombre de fils.
#[test]
fn arena_is_reproducible_whatever_threads() {
    let config = series(ScenarioId::BlitzConquest, 2, 4);
    let once = arena::run(&config).without_timings();
    let again = arena::run(&config).without_timings();
    assert_eq!(once, again);
    let threaded = arena::run(&ArenaConfig {
        threads: 4,
        ..config.clone()
    });
    assert_eq!(once, threaded.without_timings());
    let lone = arena::run(&ArenaConfig {
        games: 1,
        threads: 8,
        ..config
    });
    assert_eq!(lone.games.len(), 1);
}

// Spec #299, C7 : la partie k de la graine 1 est la partie 0 de la graine 1 + k.
#[test]
fn game_k_replays_alone() {
    let config = series(ScenarioId::BlitzConquest, 2, 3);
    let alone = ArenaConfig {
        seed: 3,
        games: 1,
        ..config.clone()
    };
    assert_eq!(game_config(&config, 2), game_config(&alone, 0));
    assert_eq!(
        replay_alone(&config, 2).log(),
        replay_alone(&alone, 0).log()
    );
    let report = arena::run(&config);
    let lone = arena::run(&alone);
    assert_eq!(report.games[2].heroes, lone.games[0].heroes);
    assert_eq!(report.games[2].decisions, lone.games[0].decisions);
}

// Spec #299, C8 (D3) : héros distincts tirés par la graine de partie, pas toujours les mêmes.
#[test]
fn heroes_drawn_by_game_seed() {
    let config = series(ScenarioId::BlitzConquest, 2, 20);
    let draws: Vec<Vec<Hero>> = (0..20).map(|k| game_config(&config, k).heroes).collect();
    for heroes in &draws {
        assert_eq!(heroes.len(), 2);
        assert_ne!(heroes[0], heroes[1]);
    }
    let again: Vec<Vec<Hero>> = (0..20).map(|k| game_config(&config, k).heroes).collect();
    assert_eq!(draws, again);
    assert!(draws.iter().any(|heroes| heroes != &draws[0]));
}

// Spec #299, C8 : `--heroes tovak,goldyx` fixe les héros de toutes les parties.
#[test]
fn heroes_can_be_fixed() {
    let config = ArenaConfig {
        heroes: Some(vec![Hero::Tovak, Hero::Goldyx]),
        ..series(ScenarioId::BlitzConquest, 2, 3)
    };
    for k in 0..3 {
        assert_eq!(game_config(&config, k).heroes, [Hero::Tovak, Hero::Goldyx]);
    }
    let report = arena::run(&config);
    assert!(
        report
            .games
            .iter()
            .all(|game| game.heroes == ["tovak", "goldyx"])
    );
}

/// Un joueur qui choisit une action hors des légales.
struct OutOfRange;

impl Player for OutOfRange {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {}

    fn poll(&mut self) -> Option<usize> {
        Some(usize::MAX)
    }
}

/// Un joueur qui plante.
struct Crashing;

impl Player for Crashing {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {
        panic!("boom");
    }

    fn poll(&mut self) -> Option<usize> {
        None
    }
}

// Spec #299, C9 : plafond, action hors des légales et plantage sont classés ; la série continue.
#[test]
fn anomalies_are_classified() {
    let capped = arena::run(&ArenaConfig {
        max_decisions: 10,
        ..series(ScenarioId::FirstReconnaissance, 1, 2)
    });
    assert!(
        capped
            .games
            .iter()
            .all(|g| g.outcome == GameOutcome::DecisionCap)
    );
    assert_eq!(capped.anomalies.len(), 2);
    let wrong = arena::run(&ArenaConfig::new(
        ScenarioId::FirstReconnaissance,
        vec![custom("wrong", |_| Box::new(OutOfRange))],
    ));
    assert!(matches!(
        wrong.games[0].outcome,
        GameOutcome::EngineError(_)
    ));
    let crash = arena::run(&ArenaConfig {
        games: 2,
        ..ArenaConfig::new(
            ScenarioId::FirstReconnaissance,
            vec![custom("crash", |_| Box::new(Crashing))],
        )
    });
    assert_eq!(crash.games.len(), 2, "la série continue après un plantage");
    match &crash.games[1].outcome {
        GameOutcome::Panic(message) => assert!(message.contains("boom"), "{message}"),
        other => panic!("plantage attendu : {other:?}"),
    }
}

// Spec #299, C9 : aucune action légale alors qu'une décision attend.
#[test]
fn detects_missing_legal_action() {
    assert_eq!(check_legal_actions(&[]), Some(GameOutcome::NoLegalAction));
    assert_eq!(check_legal_actions(&[Action::Interact]), None);
}

// Spec #299, C9, issue #504 : une partie arrêtée sans fin de partie est bloquée, pas finie.
#[test]
fn detects_game_stopped_before_its_end() {
    let config = series(ScenarioId::FirstReconnaissance, 1, 1);
    assert_eq!(check_ended(&final_state(&config, 0)), None);
    assert_eq!(
        check_ended(&GameState::default()),
        Some(GameOutcome::NoLegalAction)
    );
}

// Spec #299, C9 : le rejeu diffère de l'état joué.
#[test]
fn detects_replay_mismatch() {
    let config = series(ScenarioId::FirstReconnaissance, 1, 1);
    let state = final_state(&config, 0);
    assert_eq!(check_replay(&state, &state), None);
    assert_eq!(
        check_replay(&GameState::default(), &state),
        Some(GameOutcome::ReplayMismatch)
    );
}

// Spec #299, C10 : une anomalie donne sa partie, sa graine et la commande qui la rejoue seule.
#[test]
fn anomaly_gives_replay_command() {
    let config = ArenaConfig {
        seed: 3,
        games: 3,
        max_decisions: 10,
        ..series(ScenarioId::FullConquest, 4, 3)
    };
    assert_eq!(
        replay_command(&config, 2),
        "arena --scenario full-conquest --seats random,random,random,random --seed 5 --games 1"
    );
    let fixed = ArenaConfig {
        heroes: Some(vec![Hero::Tovak, Hero::Goldyx]),
        ..series(ScenarioId::BlitzConquest, 2, 1)
    };
    assert_eq!(
        replay_command(&fixed, 0),
        "arena --scenario blitz-conquest --seats random,random --heroes tovak,goldyx --seed 1 --games 1"
    );
    let report = arena::run(&ArenaConfig {
        scenario: ScenarioId::FirstReconnaissance,
        seats: random(1),
        ..config.clone()
    });
    let anomaly = &report.anomalies[2];
    assert_eq!((anomaly.game, anomaly.seed), (2, 5));
    assert!(anomaly.command.contains("--seed 5 --games 1"));
}

// Spec #299, C11 : le rejeu est contrôlé après chaque partie finie.
#[test]
fn replay_is_checked_after_each_game() {
    let report = arena::run(&series(ScenarioId::FirstReconnaissance, 1, 3));
    assert_eq!(report.replay_checks, 3);
    let capped = arena::run(&ArenaConfig {
        max_decisions: 10,
        ..series(ScenarioId::FirstReconnaissance, 1, 2)
    });
    assert_eq!(capped.replay_checks, 0);
}

// Spec #299, C12 (D5) : la série courte, une partie par configuration retenue, sans anomalie, en
// moins de 10 s (remplace la C8 de la spec #200). Onze configurations sur dix-neuf : chaque scénario et
// chaque nombre de joueurs, sans les plus longues (la limite échouait sur la CI, issue #315).
const SHORT_SERIES: [(ScenarioId, usize); 11] = [
    (ScenarioId::Sandbox, 1),
    (ScenarioId::FirstReconnaissance, 1),
    (ScenarioId::FirstReconnaissance, 4),
    (ScenarioId::SoloConquest, 1),
    (ScenarioId::BlitzConquest, 2),
    (ScenarioId::BlitzConquest, 3),
    (ScenarioId::FullConquest, 2),
    (ScenarioId::BlitzCooperation, 2),
    (ScenarioId::BlitzCooperation, 3),
    (ScenarioId::FullCooperation, 2),
    (ScenarioId::OneToReturn, 2),
];

/// Limite de temps d'une série, sans objet sous `cargo llvm-cov` : le code instrumenté est deux
/// fois plus lent et la mesure de couverture s'arrêterait là (issue #383).
fn assert_in_time(start: Instant, limit: Duration) {
    let elapsed = start.elapsed();
    assert!(cfg!(coverage) || elapsed < limit, "{elapsed:?}");
}

#[test]
fn short_series_has_no_anomaly() {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let base = ArenaConfig {
        threads,
        ..ArenaConfig::new(ScenarioId::Sandbox, Vec::new())
    };
    let configs: Vec<ArenaConfig> = arena::every_configuration(AiLevel::Random, &base)
        .into_iter()
        .filter(|config| SHORT_SERIES.contains(&(config.scenario, config.seats.len())))
        .collect();
    assert_eq!(configs.len(), SHORT_SERIES.len());
    let start = Instant::now();
    for (config, report) in configs.iter().zip(arena::run_many(&configs, threads)) {
        assert!(
            report.anomalies.is_empty(),
            "{:?} à {} : {:?}",
            config.scenario,
            config.seats.len(),
            report.anomalies
        );
    }
    assert_in_time(start, Duration::from_secs(10));
}

// Spec #299, C13 : le JSON du rapport, une ligne, aux clés fixées (lues par #304).
#[test]
fn json_report_has_stable_keys() {
    let report = arena::run(&series(ScenarioId::BlitzConquest, 2, 2));
    let line = serde_json::to_string(&report).expect("JSON");
    assert!(!line.contains('\n'));
    let json: serde_json::Value = serde_json::from_str(&line).expect("JSON valide");
    for key in ["config", "games", "seats", "anomalies"] {
        assert!(!json[key].is_null(), "{key}");
    }
    let game = &json["games"][0];
    for key in [
        "game",
        "seed",
        "heroes",
        "outcome",
        "decisions",
        "rounds",
        "seats",
        // Issue #333.
        "cities_revealed",
        "slow_decisions",
    ] {
        assert!(!game[key].is_null(), "games.{key}");
    }
    for key in [
        "won",
        "fame",
        "score",
        "turns",
        "decisions",
        "thinking_us",
        // Spec #300, D7.
        "legal_total",
        "legal_max",
        "choices_total",
        "choices_max",
        // Spec #201, C37.
        "enemies_defeated",
        "units_recruited",
        // Issue #333.
        "fights_started",
        "fights_won",
        "idle_adventure_turns",
        "cities_conquered",
    ] {
        assert!(game["seats"][0].get(key).is_some(), "games.seats.{key}");
    }
    for key in [
        "level",
        "win_rate",
        "mean_fame",
        "sd_fame",
        "mean_score",
        "sd_score",
        "mean_thinking_us",
        "max_thinking_us",
        // Spec #300, D7.
        "mean_legal",
        "max_legal",
        "mean_choices",
        "max_choices",
        // Spec #201, C37.
        "mean_enemies_defeated",
        "mean_units_recruited",
        "thinking_p99_us",
        // Issue #333.
        "mean_fights_started",
        "fight_win_rate",
        "idle_adventure_rate",
        "mean_cities_conquered",
    ] {
        assert!(json["seats"][0].get(key).is_some(), "seats.{key}");
    }
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("arene-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn traced(dir: &std::path::Path, games: u64, limit: TraceGames) -> ArenaConfig {
    ArenaConfig {
        traces: Some(TraceConfig {
            dir: dir.to_path_buf(),
            games: limit,
        }),
        ..series(ScenarioId::BlitzConquest, 2, games)
    }
}

fn files_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("dossier")
        .map(|entry| {
            entry
                .expect("entrée")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

// Spec #299, C14 : un fichier JSONL par partie, une ligne par décision du `DecisionLog`, puis le
// résultat.
#[test]
fn traces_follow_decision_log() {
    let dir = temp_dir("traces");
    let config = traced(&dir, 2, TraceGames::All);
    arena::run(&config);
    assert_eq!(
        files_in(&dir),
        ["game-0-seed-1.jsonl", "game-1-seed-2.jsonl"]
    );
    let text = std::fs::read_to_string(dir.join("game-1-seed-2.jsonl")).expect("trace");
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("ligne JSON"))
        .collect();
    let runner = replay_alone(&config, 1);
    let log = runner.decision_log().entries();
    assert_eq!(lines.len(), log.len() + 1);
    for (n, (line, record)) in lines.iter().zip(log).enumerate() {
        assert_eq!(line["type"], "decision");
        assert_eq!(line["game"], 1);
        assert_eq!(line["seed"], 2);
        assert_eq!(line["decision"], n);
        assert_eq!(line["player"], usize::from(record.player.0));
        assert_eq!(line["chosen"], record.chosen);
        assert_eq!(
            line["view"],
            serde_json::to_value(&record.view).expect("vue")
        );
        assert_eq!(
            line["legal_actions"],
            serde_json::to_value(&record.legal_actions).expect("actions")
        );
        assert!(line["thinking_us"].is_u64());
    }
    assert_eq!(lines[log.len()]["type"], "result");
    let _ = std::fs::remove_dir_all(&dir);
}

// Spec #299, C14 (D4) : `--trace-games 3` et `25%` sur 10 parties : trois fichiers.
#[test]
fn trace_games_limits_files() {
    for (name, limit) in [
        ("n", TraceGames::First(3)),
        ("p", TraceGames::Percent(25.0)),
    ] {
        let dir = temp_dir(name);
        arena::run(&traced(&dir, 10, limit));
        assert_eq!(
            files_in(&dir),
            [
                "game-0-seed-1.jsonl",
                "game-1-seed-2.jsonl",
                "game-2-seed-3.jsonl"
            ],
            "{name}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// Spec #299, C16 : le résumé donne les nombres de chaque siège, les moyennes et les anomalies.
#[test]
fn summary_lists_seats_and_anomalies() {
    let report = arena::run(&series(ScenarioId::BlitzConquest, 2, 2));
    let text = summary(&report);
    for (i, seat) in report.seats.iter().enumerate() {
        assert!(text.contains(&format!("Seat {} (random)", i + 1)), "{text}");
        let wins = format!("{:.0}% wins", seat.win_rate.expect("taux") * 100.0);
        assert!(text.contains(&wins), "{wins} : {text}");
        let fame = format!("fame {:.1}", seat.mean_fame.expect("gloire"));
        assert!(text.contains(&fame), "{fame} : {text}");
        // Spec #300, D7.
        let choices = format!(
            "choices per decision: legal {:.1} (max {}), grouped {:.1} (max {})",
            seat.mean_legal.expect("moyenne"),
            seat.max_legal,
            seat.mean_choices.expect("moyenne"),
            seat.max_choices
        );
        assert!(text.contains(&choices), "{choices} : {text}");
    }
    assert!(text.contains("2 games"), "{text}");
    let capped = arena::run(&ArenaConfig {
        max_decisions: 10,
        ..series(ScenarioId::FirstReconnaissance, 1, 1)
    });
    let text = summary(&capped);
    assert!(text.contains(&capped.anomalies[0].command), "{text}");
}

// Spec #299, L3 : aucune partie finie, pas de taux ni de moyenne, sans division par zéro.
#[test]
fn no_finished_game_gives_no_rate() {
    let report: ArenaReport = arena::run(&ArenaConfig {
        max_decisions: 10,
        ..series(ScenarioId::BlitzConquest, 2, 2)
    });
    let seat = &report.seats[0];
    assert_eq!(seat.win_rate, None);
    assert_eq!(seat.mean_fame, None);
    assert_eq!(seat.sd_score, None);
    let json = serde_json::to_value(&report).expect("JSON");
    assert!(json["seats"][0]["win_rate"].is_null());
    assert!(summary(&report).contains('—'));
}

// Issue #315 : Conquête totale à 4 joueurs au hasard, graine 3 ; la partie bouclait sur le refus
// de Longue Nuit du défenseur d'un combat entre joueurs (MKUE p. 11, 7.d, note ; spec #194).
#[test]
fn full_conquest_seed_3_with_four_random_players_finishes() {
    let report = arena::run(&ArenaConfig {
        seed: 3,
        ..series(ScenarioId::FullConquest, 4, 1)
    });
    assert_eq!(report.games[0].outcome, GameOutcome::Finished);
}

// --- Spec #300 : choix regroupés ---

/// Les configurations de la série courte (C12 de la spec #299).
fn short_series() -> Vec<ArenaConfig> {
    let base = ArenaConfig::new(ScenarioId::Sandbox, Vec::new());
    arena::every_configuration(AiLevel::Random, &base)
        .into_iter()
        .filter(|config| SHORT_SERIES.contains(&(config.scenario, config.seats.len())))
        .collect()
}

/// Les actions qu'une règle du regroupement peut écarter (règle de défausse, du soin, D8).
fn prunable(action: &Action) -> bool {
    matches!(
        action,
        Action::EndTurn { .. }
            | Action::Challenge { .. }
            | Action::StartCombat
            | Action::EnterAdventureSite
            | Action::BurnMonastery
            | Action::AttackPlayer { .. }
            | Action::ProposeCooperativeAssault { .. }
            | Action::DeclineUnitReward
            | Action::EndDuelDamage
            | Action::PlayCard {
                play: arcanum_core::CardPlay::Sideways(_)
                    | arcanum_core::CardPlay::SidewaysSkill { .. },
                ..
            }
    )
}

// Spec #300, C6 : invariants du regroupement sur toutes les décisions de la série courte. Les
// actions qu'une règle écarte (soin, D8) sont hors de tout choix, comme les fins de tour.
#[test]
fn grouping_invariants_hold_over_short_series() {
    let mut decisions = 0;
    for config in short_series() {
        let runner = replay_alone(&config, 0);
        for record in runner.decision_log().entries() {
            decisions += 1;
            let legal = &record.legal_actions;
            let groups = group_actions(&record.view, legal);
            let mut seen = vec![0usize; legal.len()];
            for group in &groups {
                assert!(group.members.contains(&group.representative));
                assert!(group.members.windows(2).all(|w| w[0] < w[1]));
                for &member in &group.members {
                    seen[member] += 1;
                }
                let debug = format!("{:?}", legal[group.representative]);
                let set_dice =
                    debug.contains("set_dice: [Some") || debug.contains("set_dice: [None, Some");
                if !set_dice {
                    assert_eq!(group.representative, group.members[0], "{group:?}");
                }
            }
            assert!(
                groups
                    .windows(2)
                    .all(|w| w[0].representative < w[1].representative)
            );
            for (index, action) in legal.iter().enumerate() {
                assert!(seen[index] <= 1, "{action:?} dans deux choix");
                if !prunable(action) {
                    assert_eq!(seen[index], 1, "{action:?} hors de tout choix");
                }
            }
            assert_eq!(groups.is_empty(), legal.is_empty());
            let healing = legal
                .iter()
                .any(|a| matches!(a, Action::SpendHealing { .. }));
            if !healing && legal.iter().any(|a| matches!(a, Action::EndTurn { .. })) {
                assert!(
                    groups
                        .iter()
                        .any(|g| matches!(legal[g.representative], Action::EndTurn { .. })),
                    "aucune fin de tour gardée parmi {legal:?}"
                );
            }
        }
    }
    assert!(decisions > 1_000, "{decisions}");
}

// Spec #300, C17 : actions légales et choix regroupés de chaque siège.
#[test]
fn report_measures_choice_sizes() {
    let report = arena::run(&series(ScenarioId::BlitzConquest, 2, 2));
    for game in &report.games {
        for seat in &game.seats {
            assert!(seat.choices_total > 0);
            assert!(seat.legal_total >= seat.choices_total);
            assert!(seat.legal_max >= seat.choices_max);
        }
    }
    for (index, stats) in report.seats.iter().enumerate() {
        let legal: u64 = report
            .games
            .iter()
            .map(|g| g.seats[index].legal_total)
            .sum();
        let decisions: u64 = report
            .games
            .iter()
            .map(|g| u64::from(g.seats[index].decisions))
            .sum();
        let mean = stats.mean_legal.expect("moyenne");
        assert!((mean - legal as f64 / decisions as f64).abs() < 1e-9);
        assert!(stats.mean_choices.expect("moyenne") <= mean);
        assert!(stats.max_choices <= stats.max_legal);
    }
    assert!(summary(&report).contains("choices per decision"));
}

/// Un joueur sans réflexion : la première action légale, aussitôt.
struct Instant0;

impl Player for Instant0 {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {}

    fn poll(&mut self) -> Option<usize> {
        Some(0)
    }
}

// Spec #300, C18 (D7) : le regroupement est calculé hors du temps de réflexion.
#[test]
fn grouping_is_not_thinking_time() {
    let report = arena::run(&ArenaConfig {
        max_decisions: 2_000,
        ..ArenaConfig::new(
            ScenarioId::BlitzConquest,
            vec![custom("instant", |_| Box::new(Instant0)); 2],
        )
    });
    let seat = &report.games[0].seats[0];
    assert!(seat.choices_max > 0, "le regroupement est calculé");
    assert!(seat.max_thinking_us < 1_000, "{}", seat.max_thinking_us);
}

// --- Spec #201 ---

/// Un joueur de test qui simule : il compte les simulateurs reçus et joue la première action.
struct Simulating {
    simulators: Arc<std::sync::atomic::AtomicUsize>,
    answer: Option<usize>,
}

impl Player for Simulating {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {
        self.answer = Some(0);
    }

    fn poll(&mut self) -> Option<usize> {
        self.answer.take()
    }

    fn simulates(&self) -> bool {
        true
    }

    fn request_with_simulator(
        &mut self,
        _view: &PlayerView,
        _legal_actions: &[Action],
        simulator: arcanum_core::Simulator,
    ) {
        assert!(simulator.root().deciding());
        self.simulators
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.answer = Some(0);
    }
}

// Spec #201, C8 — `Threaded` et `Timed` transmettent le simulateur au joueur qu'ils enveloppent.
#[test]
fn wrappers_forward_simulator() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    // Threaded : le simulateur part avec la demande dans le fil du joueur.
    let simulators = Arc::new(AtomicUsize::new(0));
    let threaded = arcanum_players::Threaded::new(Box::new(Simulating {
        simulators: Arc::clone(&simulators),
        answer: None,
    }));
    assert!(threaded.simulates());
    let mut runner = GameRunner::new(
        game_config(&series(ScenarioId::FirstReconnaissance, 1, 1), 0),
        vec![Box::new(threaded)],
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while simulators.load(Ordering::SeqCst) < 3 && Instant::now() < deadline {
        runner.step().expect("pas d'erreur");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(simulators.load(Ordering::SeqCst) >= 3);

    // Timed : un siège de l'arène qui simule reçoit un simulateur à chaque décision.
    let counted = Arc::new(AtomicUsize::new(0));
    let make = {
        let counted = Arc::clone(&counted);
        Arc::new(move |_seed: u64| {
            Box::new(Simulating {
                simulators: Arc::clone(&counted),
                answer: None,
            }) as Box<dyn Player + Send>
        })
    };
    let config = ArenaConfig {
        max_decisions: 20,
        ..ArenaConfig::new(
            ScenarioId::FirstReconnaissance,
            vec![SeatSpec::Custom {
                name: "simulating".to_string(),
                make,
            }],
        )
    };
    let report = arena::run(&config);
    assert!(counted.load(Ordering::SeqCst) >= 20, "{report:?}");
}

// Spec #201, C29 — `--params 2=<fichier>` : le siège 2 joue avec ces paramètres, quel que soit son
// niveau ; le rapport et la commande de rejeu les reprennent.
#[test]
fn params_replace_seat_parameters() {
    let dir = std::env::temp_dir().join(format!("arena-c29-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dossier");
    // Facile sans bruit.
    let mut easy = arcanum_players::heuristic::AiParams::embedded(AiLevel::Easy).expect("Facile");
    easy.planner.noise = 0.0;
    let file = dir.join("facile-sans-bruit.ron");
    std::fs::write(&file, ron::to_string(&easy).expect("RON")).expect("fichier");
    let parsed = |seats: &str| {
        let line = format!(
            "--scenario blitz-conquest --seats {seats} --params 2={} --max-decisions 80",
            file.display()
        );
        let argv: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        match arena::args::parse(&argv) {
            Ok(arena::args::Command::Run { mut configs, .. }) => configs.remove(0),
            other => panic!("{line} : {other:?}"),
        }
    };
    let normal = parsed("normal,normal");
    let as_easy = parsed("normal,easy");
    let played = |config: &ArenaConfig| {
        let report = arena::run(config).without_timings();
        report
            .games
            .iter()
            .map(|game| (game.decisions, game.seats.iter().map(|s| s.fame).collect()))
            .collect::<Vec<(u32, Vec<u32>)>>()
    };
    assert_eq!(played(&normal), played(&as_easy));

    let report = arena::run(&normal);
    let path = file.display().to_string();
    assert_eq!(report.config.params, [None, Some(path.clone())]);
    let json: serde_json::Value = serde_json::to_value(&report).expect("rapport en JSON");
    assert_eq!(
        json["config"]["params"],
        serde_json::json!([null, path.clone()])
    );
    assert!(
        replay_command(&normal, 0).contains(&format!("--params 2={path}")),
        "{}",
        replay_command(&normal, 0)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// Spec #201, C5 — Aucun tirage sans frontière : sur les décisions de la série courte, chaque
// choix regroupé qui ne bloque pas le retour en arrière (que le simulateur joue donc,
// `SimStep::Continue`) laisse son générateur jetable, `GameRngs::new(0)`, à sa position de départ.
// Aucun résultat de simulation ne dépend de ce générateur (contrôle repris de la maquette
// `maquette/201-essai-faisceau`). Les `CHECKED_DECISIONS` premières décisions de chaque partie,
// plusieurs manches : la partie entière doublerait le temps des tests de l'arène, et ferait
// manquer à la série courte, lancée en même temps, sa limite de temps.
#[test]
fn simulation_never_draws_without_frontier() {
    use arcanum_core::{GameRngs, decide, legal_actions, pending_decision, view};
    const CHECKED_DECISIONS: usize = 120;
    let mut checked = 0usize;
    for config in short_series() {
        let mut runner = replay_start(&config);
        for _ in 0..CHECKED_DECISIONS {
            let state = runner.state();
            let Some(decision) = pending_decision(state) else {
                break;
            };
            let player = decision.player;
            let legal = legal_actions(state, player);
            for group in group_actions(&view(state, player), &legal) {
                let action = &legal[group.representative];
                let mut rngs = GameRngs::new(0);
                let before = rngs.positions();
                let events = decide(state, player, action, &mut rngs).expect("action légale");
                if !events.iter().any(Event::blocks_undo) {
                    checked += 1;
                    assert_eq!(rngs.positions(), before, "{action:?} tire sans frontière");
                }
            }
            if runner.step().expect("aucune erreur du moteur") == StepOutcome::Finished {
                break;
            }
        }
    }
    assert!(checked > 1_000, "{checked}");
}

/// La partie 0 de la série, au départ, jouée par ses sièges automatiques.
fn replay_start(config: &ArenaConfig) -> GameRunner {
    let game_config = game_config(config, 0);
    let players = game_config
        .seats
        .iter()
        .map(|seat| match seat {
            Seat::Ai(ai) => ai_player(ai, 0) as Box<dyn Player>,
            Seat::Human => panic!("sièges automatiques"),
        })
        .collect();
    GameRunner::new(game_config, players)
}

// Spec #201, C27 — Série courte heuristique : Facile puis Normal en Première reconnaissance seule,
// une partie chacun, graine 1, paramètres embarqués : partie finie, sans anomalie, en moins de 30 s
// en profil de test.
#[test]
fn heuristic_short_series_has_no_anomaly() {
    let start = Instant::now();
    for level in [AiLevel::Easy, AiLevel::Normal] {
        let report = arena::run(&ArenaConfig {
            seed: 1,
            ..ArenaConfig::new(
                ScenarioId::FirstReconnaissance,
                vec![SeatSpec::Level(level)],
            )
        });
        assert!(
            report.anomalies.is_empty(),
            "{level:?} : {:?}",
            report.anomalies
        );
        assert_eq!(
            report.games[0].outcome,
            GameOutcome::Finished,
            "{level:?} : partie finie"
        );
    }
    assert_in_time(start, Duration::from_secs(30));
}

// Spec #201, C28 — Tous les scénarios à tous les sièges : un siège Normal parmi des sièges
// aléatoires, à chaque place de chaque configuration de la série courte, sans anomalie. Trop long
// pour la CI : `cargo test --release -p arcanum-players --test arene -- --ignored`.
#[test]
#[ignore]
fn heuristic_plays_every_seat_of_every_scenario() {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let configs: Vec<ArenaConfig> = short_series()
        .into_iter()
        .flat_map(|config| {
            (0..config.seats.len()).map(move |place| {
                let mut seats = config.seats.clone();
                seats[place] = SeatSpec::Level(AiLevel::Normal);
                ArenaConfig {
                    seats,
                    threads,
                    ..config.clone()
                }
            })
        })
        .collect();
    for (config, report) in configs.iter().zip(arena::run_many(&configs, threads)) {
        assert!(
            report.anomalies.is_empty(),
            "{:?} à {} : {:?}",
            config.scenario,
            config.seats.len(),
            report.anomalies
        );
    }
}

/// Un dossier de test neuf, propre à `name`.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("arene-371-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dossier");
    dir
}

// Issue #371 : un siège Difficile joue avec les paramètres lus par `--params`, comme le joueur
// construit avec eux.
#[test]
fn search_seat_plays_with_the_given_params() {
    let dir = scratch("search-params");
    let mut params = SearchParams::embedded(AiLevel::Hard).expect("Difficile");
    // Sans simulation, le joueur suit Normal : loin des paramètres embarqués.
    params.rollouts = 0;
    params.rollouts_per_turn = 0;
    let config = ArenaConfig {
        max_decisions: 80,
        search_params: vec![Some(SearchSeatParams {
            path: dir.join("hard.ron"),
            params: params.clone(),
        })],
        traces: Some(TraceConfig {
            dir: dir.clone(),
            games: TraceGames::All,
        }),
        ..ArenaConfig::new(
            ScenarioId::SoloConquest,
            vec![SeatSpec::Level(AiLevel::Hard)],
        )
    };
    let report = arena::run(&config);
    let trace = std::fs::read_to_string(dir.join("game-0-seed-1.jsonl")).expect("trace");
    let chosen: Vec<u64> = trace
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("JSON"))
        .filter(|line| line["type"] == "decision")
        .map(|line| line["chosen"].as_u64().expect("choix"))
        .collect();
    let game = game_config(&config, 0);
    let Seat::Ai(ai) = game.seats[0] else {
        panic!("siège automatique");
    };
    let mut runner = GameRunner::new(game, vec![search_player(&ai, 0, params, 1)]);
    while runner.decision_log().len() < chosen.len() {
        runner.step().expect("partie jouable");
    }
    let played: Vec<u64> = runner
        .decision_log()
        .entries()
        .iter()
        .map(|record| record.chosen as u64)
        .collect();
    assert_eq!(chosen, played);
    let game = game_config(&config, 0);
    let mut embedded = GameRunner::new(game, vec![ai_player(&ai, 0) as Box<dyn Player>]);
    while embedded.decision_log().len() < chosen.len() {
        embedded.step().expect("partie jouable");
    }
    let records = embedded.decision_log().entries().iter();
    let default: Vec<u64> = records.map(|record| record.chosen as u64).collect();
    assert_ne!(chosen, default, "le réglage ne change rien");
    assert_eq!(
        report.config.params[0].as_deref(),
        dir.join("hard.ron").to_str()
    );
    let command = replay_command(&config, 0);
    assert!(command.contains("--params 1="), "{command}");
    let _ = std::fs::remove_dir_all(&dir);
}

// Issue #371 : l'attente d'un tour est la somme des décisions du siège pendant ce tour ; en
// coopération, les tours de deux sièges ne s'additionnent pas.
#[test]
fn waits_are_summed_by_turn_and_seat() {
    let slow = || custom("slow", |seed| Box::new(Slow(random_player(seed))));
    let config = ArenaConfig {
        seed: 4,
        max_decisions: 80,
        ..ArenaConfig::new(ScenarioId::BlitzCooperation, vec![slow(), slow()])
    };
    let report = arena::run(&config);
    let game = game_config(&config, 0);
    let players = game
        .seats
        .iter()
        .map(|seat| match seat {
            Seat::Ai(ai) => ai_player(ai, 0) as Box<dyn Player>,
            Seat::Human => panic!("sièges automatiques"),
        })
        .collect();
    let mut runner = GameRunner::new(game, players);
    while runner.decision_log().len() < 80 {
        runner.step().expect("partie jouable");
    }
    for (index, seat) in report.games[0].seats.iter().enumerate() {
        let player = PlayerId(u8::try_from(index).expect("siège"));
        // Les décisions de chacun de ses tours, d'après une partie rejouée à part.
        let mut turns = std::collections::BTreeMap::new();
        for record in runner.decision_log().entries() {
            if record.player == player && record.view.current_player == Some(player) {
                *turns
                    .entry((record.view.round, record.view.turn))
                    .or_insert(0u64) += 1;
            }
        }
        assert!(turns.len() > 1, "{turns:?}");
        assert_eq!(seat.turn_waits_us.len(), turns.len());
        for (wait, decisions) in seat.turn_waits_us.iter().zip(turns.values()) {
            assert!(*wait >= 5_000 * decisions);
        }
        assert!(seat.turn_waits_us.iter().sum::<u64>() <= seat.thinking_us);
        let worst = *seat.turn_waits_us.iter().max().expect("tours");
        assert_eq!(seat.max_turn_wait_us, worst);
        let stats = &report.seats[index];
        assert_eq!(stats.max_turn_wait_us, worst);
        assert_eq!(stats.turn_wait_p99_us, Some(worst));
        assert_eq!(stats.worst_turn_seed, Some(4));
        let mean = seat.turn_waits_us.iter().sum::<u64>() as f64 / turns.len() as f64;
        assert_eq!(stats.mean_turn_wait_us, Some(mean));
    }
    let text = summary(&report);
    assert!(text.contains("wait per turn"), "{text}");
    assert!(text.contains("(seed 4)"), "{text}");
    let bare = report.without_timings();
    assert_eq!(bare.seats[0].max_turn_wait_us, 0);
    assert_eq!(bare.seats[0].worst_turn_seed, None);
}

// Issue #371 : la ligne d'une partie est écrite dès qu'elle finit, et les séries s'ajoutent au
// même fichier.
#[test]
fn results_are_written_as_each_game_ends() {
    let dir = scratch("results");
    let file = dir.join("results.jsonl");
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (counted, read) = (Arc::clone(&seen), file.clone());
    let watcher = custom("watcher", move |seed| {
        let lines = std::fs::read_to_string(&read).map_or(0, |text| text.lines().count());
        counted.lock().expect("compte").push(lines);
        random_player(seed)
    });
    let config = ArenaConfig {
        games: 3,
        results: Some(file.clone()),
        series: Some("watch".to_string()),
        ..ArenaConfig::new(ScenarioId::FirstReconnaissance, vec![watcher])
    };
    arena::run(&config);
    assert_eq!(*seen.lock().expect("compte"), [0, 1, 2]);
    arena::run(&ArenaConfig {
        games: 1,
        seed: 9,
        ..config
    });
    let lines: Vec<serde_json::Value> = std::fs::read_to_string(&file)
        .expect("résultats")
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON"))
        .collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[3]["series"], "watch");
    assert_eq!(lines[3]["scenario"], "first-reconnaissance");
    assert_eq!(lines[3]["players"][0], "watcher");
    assert_eq!(lines[3]["interactions"], false);
    assert_eq!(lines[3]["seed"], 9);
    assert_eq!(lines[3]["outcome"], "Finished");
    assert!(lines[3]["seats"][0]["fame"].is_u64());
    let _ = std::fs::remove_dir_all(&dir);
}

// Issue #371 : chaque ligne donne une série, avec son nom, ses sièges et ses graines.
#[test]
fn series_file_is_read() {
    let text = "# duels\n\nduel blitz-conquest hard,normal 7000..7009 30\n\
                solo solo-conquest expert 1..2\n";
    let read = series::parse(text).expect("fichier");
    assert_eq!(read.len(), 2);
    assert_eq!(
        (read[0].name.as_str(), read[0].seconds_per_game),
        ("duel", 30)
    );
    assert_eq!((read[0].config.seed, read[0].config.games), (7000, 10));
    assert_eq!(read[0].config.scenario, ScenarioId::BlitzConquest);
    assert_eq!(read[1].seconds_per_game, 1);
    assert_eq!(read[1].config.seats.len(), 1);
    for (line, expected) in [
        ("a solo-conquest normal", "line 1"),
        ("a solo-conquest normal 5..1", "seeds"),
        ("a nowhere normal 1..2", "nowhere"),
        ("a solo-conquest normal=missing.ron 1..2", "missing.ron"),
        ("a solo-conquest normal 1..2 fast", "seconds"),
    ] {
        let error = series::parse(line).expect_err(line);
        assert!(error.contains(expected), "{line} : {error}");
        assert!(error.contains("line 1"), "{line} : {error}");
    }
    // Un même nom réunit ses lignes au bilan : un seul scénario par nom.
    let mixed = "a solo-conquest normal 1..2\na blitz-conquest normal,hard 1..2\n";
    let error = series::parse(mixed).expect_err("deux scénarios");
    assert!(
        error.contains("line 2") && error.contains("scenario"),
        "{error}"
    );
}

// Issue #371 : les lots couvrent chaque partie une fois, avec des durées voisines.
#[test]
fn batches_cover_every_game_and_balance_time() {
    // La série longue en second : sans tri, ses parties iraient toutes au même lot.
    let text = "short solo-conquest normal 1..19 1\nlong solo-conquest normal 1..1 19\n\
                medium solo-conquest normal 1..2 10\n";
    let read = series::parse(text).expect("fichier");
    let batches: Vec<Vec<ArenaConfig>> = (1..=2).map(|i| series::batch(&read, i, 2)).collect();
    let mut games = Vec::new();
    for batch in &batches {
        let mut seconds = 0;
        for config in batch {
            let name = config.series.clone().expect("série");
            seconds += match name.as_str() {
                "long" => 19,
                "medium" => 10,
                _ => 1,
            };
            assert_eq!(config.games, 1);
            games.push((name, config.seed));
        }
        assert_eq!(seconds, 29);
    }
    games.sort();
    games.dedup();
    assert_eq!(games.len(), 22);
}

// Issue #371 : le bilan réunit les lots par série et par joueur, quel que soit son siège, et dit
// les parties manquantes.
#[test]
fn merge_groups_results_by_series_and_player() {
    let line = |seed: u64, players: [&str; 2], fames: [u32; 2], won: usize| {
        serde_json::json!({
            "series": "duel", "scenario": "blitz-conquest", "players": players, "seed": seed,
            "outcome": "Finished",
            "seats": [
                {"fame": fames[0], "score": fames[0], "won": won == 0, "cities_conquered": 1},
                {"fame": fames[1], "score": fames[1], "won": won == 1, "cities_conquered": 0},
            ],
        })
        .to_string()
    };
    let lines = vec![
        line(1, ["hard", "normal"], [30, 10], 0),
        line(1, ["normal", "hard"], [20, 40], 1),
        // La même partie rejouée ne compte qu'une fois.
        line(1, ["normal", "hard"], [20, 40], 1),
        "{\"series\": \"du".to_string(),
    ];
    let expected = series::parse(
        "duel blitz-conquest hard,normal 1..2\nduel blitz-conquest normal,hard 1..2\n\
         lost solo-conquest normal 1..3\n",
    )
    .expect("séries");
    let text = merge::merge(&lines, &expected);
    let row = |series: &str, player: &str| {
        text.lines()
            .find(|line| line.starts_with(&format!("| {series} | {player} |")))
            .unwrap_or_else(|| panic!("{series} {player} : {text}"))
            .to_string()
    };
    assert_eq!(
        row("duel", "hard"),
        "| duel | hard | 2 | 100 % ± 0 | 35.0 ± 5.0 | 35.0 ± 5.0 | 50 % | — | — | — |"
    );
    assert_eq!(
        row("duel", "normal"),
        "| duel | normal | 2 | 0 % ± 0 | 15.0 ± 5.0 | 15.0 ± 5.0 | 50 % | — | — | — |"
    );
    assert!(text.contains("duel: 2 of 4 games"), "{text}");
    assert!(text.contains("lost: 0 of 3 games"), "{text}");
    assert!(text.contains("1 unreadable line"), "{text}");
}

// Issue #371 : le fichier de séries du dépôt, celui que lance le workflow par défaut, se lit. Spec #304,
// C20 : ceux du garde-fou et du classement aussi, assez longs pour ce qu'ils mesurent.
#[test]
fn repository_series_file_is_readable() {
    let load = |name: &str| {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/series")
            .join(name);
        let read = series::load(&file).unwrap_or_else(|error| panic!("{error}"));
        let mut games: std::collections::BTreeMap<String, u64> = Default::default();
        for one in read {
            *games.entry(one.name).or_default() += one.config.games;
        }
        games
    };
    assert!(load("difficile-expert.txt").contains_key("A1-expert"));
    let guard = load("garde-fou.txt");
    // Quatre niveaux seuls, trois contre le niveau en dessous.
    assert_eq!(guard.len(), 7, "{guard:?}");
    assert!(guard.values().all(|&games| games >= 100), "{guard:?}");
    let ranking = load("classement.txt");
    // Chaque paire des cinq niveaux.
    assert_eq!(ranking.len(), 10, "{ranking:?}");
    assert_eq!(ranking.values().sum::<u64>(), 1000);
}

fn result_line(
    scenario: &str,
    players: [&str; 2],
    seed: u64,
    won: [bool; 2],
    fames: [u32; 2],
    cities: [u32; 2],
) -> String {
    let seat = |i: usize| {
        serde_json::json!({"fame": fames[i], "score": fames[i], "won": won[i],
            "cities_conquered": cities[i]})
    };
    serde_json::json!({
        "series": "s", "scenario": scenario, "players": players, "seed": seed,
        "outcome": "Finished", "seats": [seat(0), seat(1)],
    })
    .to_string()
}

// Issue #371 (A2) : le bilan compte des parties, pas des sièges : la cité prise en coopération n'a
// qu'un Seigneur, et les deux sièges d'une partie ne sont pas indépendants.
#[test]
fn merge_counts_games_not_seats() {
    let lines: Vec<String> = (1..=4)
        .map(|seed| {
            let won = seed <= 2;
            let lord = if won { [1, 0] } else { [0, 1] };
            result_line(
                "blitz-cooperation",
                ["hard", "hard"],
                seed,
                [won, won],
                [20, 30],
                lord,
            )
        })
        .collect();
    let text = merge::merge(&lines, &[]);
    assert!(
        text.contains("| s | hard | 4 | 50 % ± 25 | 25.0 ± 0.0 | 25.0 ± 0.0 | 100 % |"),
        "{text}"
    );
}

// Spec #402, C14 : le bilan additionne les combats de cité à deux de tous les sièges d'un joueur ; une
// ligne d'une version qui ne les compte pas encore est laissée de côté.
#[test]
fn city_fights_are_counted() {
    let line = |seed, fights: Option<[[u32; 3]; 2]>| {
        let line = result_line(
            "blitz-cooperation",
            ["hard", "hard"],
            seed,
            [false, false],
            [20, 30],
            [0, 0],
        );
        let mut line: serde_json::Value = serde_json::from_str(&line).expect("JSON");
        for (seat, [started, fruitless, wounds]) in fights.into_iter().flatten().enumerate() {
            line["seats"][seat]["team_city_fights"] = serde_json::json!({
                "started": started, "fruitless": fruitless, "wounds": wounds,
            });
        }
        line.to_string()
    };
    let lines = [
        line(1, Some([[2, 1, 5], [1, 0, 0]])),
        line(2, Some([[1, 0, 1], [0, 0, 0]])),
        line(3, None),
    ];
    let text = merge::merge(&lines, &[]);
    assert!(
        text.contains("| Team city fights | None defeated | Wounds per fight |"),
        "{text}"
    );
    assert!(text.contains(" | 0 % | 4 | 25 % | 1.5 |"), "{text}");
}

// Issue #371 : deux réglages différents ne se confondent pas, même de même nom de fichier, ni avec
// le niveau embarqué.
#[test]
fn players_with_different_params_keep_different_names() {
    let dir = scratch("names");
    let params = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("content/ai/normal.ron"),
    )
    .expect("paramètres");
    for sub in ["a", "b"] {
        std::fs::create_dir_all(dir.join(sub)).expect("dossier");
        std::fs::write(dir.join(sub).join("normal.ron"), &params).expect("fichier");
    }
    let file = dir.join("results.jsonl");
    let (a, b) = (dir.join("a/normal.ron"), dir.join("b/normal.ron"));
    let text = format!(
        "s blitz-conquest normal={},normal={} 1..1\ns blitz-conquest normal,random 2..2\n",
        a.display(),
        b.display()
    );
    let configs: Vec<ArenaConfig> = series::batch(&series::parse(&text).expect("séries"), 1, 1)
        .into_iter()
        .map(|config| ArenaConfig {
            max_decisions: 2,
            results: Some(file.clone()),
            ..config
        })
        .collect();
    arena::run_many(&configs, 1);
    let mut players: Vec<String> = std::fs::read_to_string(&file)
        .expect("résultats")
        .lines()
        .flat_map(|line| {
            let line: serde_json::Value = serde_json::from_str(line).expect("JSON");
            line["players"].as_array().expect("joueurs").clone()
        })
        .map(|name| name.as_str().expect("nom").to_string())
        .collect();
    players.sort();
    players.dedup();
    assert_eq!(players.len(), 4, "{players:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

// Issue #371 : une partie anormale est signalée et ne compte pas dans les moyennes ; les parties
// avec et sans `--interactions` ne se confondent pas.
#[test]
fn merge_leaves_anomalies_out_and_separates_interactions() {
    let line = |seed| {
        result_line(
            "blitz-conquest",
            ["hard", "normal"],
            seed,
            [true, false],
            [30, 10],
            [0, 0],
        )
    };
    let mut capped: serde_json::Value = serde_json::from_str(&line(2)).expect("JSON");
    capped["outcome"] = "DecisionCap".into();
    capped["seats"][0]["fame"] = 900.into();
    let mut interacting: serde_json::Value = serde_json::from_str(&line(1)).expect("JSON");
    interacting["interactions"] = true.into();
    interacting["seats"][0]["fame"] = 50.into();
    let lines = vec![line(1), capped.to_string(), interacting.to_string()];
    let text = merge::merge(&lines, &[]);
    assert!(
        text.contains("| s | hard | 1 | 100 % ± 0 | 30.0 |"),
        "{text}"
    );
    assert!(
        text.contains("| s (interactions) | hard | 1 | 100 % ± 0 | 50.0 |"),
        "{text}"
    );
    assert!(
        text.contains("s: 1 anomalies left out, seeds [2]"),
        "{text}"
    );
}

// Spec #502, A1 et A2 — L'arène joue avec une Mégapole sur demande ; la commande de rejeu et les résultats
// le disent, et le bilan ne mélange pas ces parties aux autres.
#[test]
fn arena_plays_with_a_megapolis() {
    let parse = |line: &str| {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        arena::args::parse(&args)
    };
    let line = "--scenario solo-conquest --seats random";
    let config = |line: &str| match parse(line) {
        Ok(arena::args::Command::Run { mut configs, .. }) => configs.remove(0),
        other => panic!("{line} : {other:?}"),
    };
    let without = config(line);
    let with = config(&format!("{line} --megapolis 22"));
    let scenario = |config: &ArenaConfig| game_config(config, 1).scenario.megapolis();
    assert_eq!((scenario(&without), scenario(&with)), (None, Some(22)));
    assert!(!replay_command(&without, 0).contains("--megapolis"));
    assert!(replay_command(&with, 0).contains(" --megapolis 22"));
    for refused in [
        "--scenario solo-conquest --seats random --megapolis 23",
        "--scenario solo-conquest --seats random --megapolis many",
        "--scenario first-reconnaissance --seats random --megapolis 9",
        "--scenario all --megapolis 9",
        "--series absent.txt --megapolis 9",
    ] {
        let error = parse(refused).expect_err(refused);
        assert!(error.contains("--megapolis"), "{refused} : {error}");
    }

    let file = scratch("megapolis").join("results.jsonl");
    for config in [without, with] {
        let report = arena::run(&ArenaConfig {
            max_decisions: 20,
            results: Some(file.clone()),
            ..config
        });
        assert_eq!(report.games.len(), 1);
    }
    let lines = std::fs::read_to_string(&file).expect("résultats");
    let lines: Vec<String> = lines.lines().map(str::to_string).collect();
    let text = merge::merge(&lines, &[]);
    assert!(text.contains("solo-conquest (megapolis 22)"), "{text}");
}

// Spec #439, A4 — L'arène joue la version épique sur demande ; la commande de rejeu et les résultats le
// disent, et le bilan ne mélange pas ces parties aux autres.
#[test]
fn arena_plays_the_epic_version() {
    let parse = |line: &str| {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        arena::args::parse(&args)
    };
    let config = |line: &str| match parse(line) {
        Ok(arena::args::Command::Run { mut configs, .. }) => configs.remove(0),
        other => panic!("{line} : {other:?}"),
    };
    let line = "--scenario one-to-return --seats random,random";
    let without = config(line);
    let with = config(&format!("{line} --epic"));
    assert_eq!(game_config(&without, 0).scenario, Scenario::one_to_return());
    assert_eq!(
        game_config(&with, 0).scenario,
        Scenario::one_to_return().with_epic_version()
    );
    assert!(!replay_command(&without, 0).contains("--epic"));
    assert!(replay_command(&with, 0).contains(" --epic"));
    // La Mégapole d'une partie épique à 4 aurait quatre cités à jouer : refusée (C41).
    let four = "--scenario one-to-return --seats random,random,random,random --megapolis 9";
    assert_eq!(config(four).megapolis, Some(9));
    for refused in [
        format!("{four} --epic"),
        "--scenario blitz-conquest --seats random,random --epic".to_string(),
        "--scenario all --epic".to_string(),
        "--series absent.txt --epic".to_string(),
        "--merge absent.jsonl --epic".to_string(),
    ] {
        let error = parse(&refused).expect_err(&refused);
        assert!(
            error.contains("--epic") || error.contains("--megapolis"),
            "{refused} : {error}"
        );
    }
    let plain: serde_json::Value = serde_json::from_str(&result_line(
        "one-to-return",
        ["hard", "normal"],
        1,
        [true, false],
        [30, 10],
        [0, 0],
    ))
    .expect("JSON");
    let mut epic = plain.clone();
    epic["epic"] = true.into();
    epic["seats"][0]["fame"] = 50.into();
    let text = merge::merge(&[plain.to_string(), epic.to_string()], &[]);
    assert!(
        text.contains("| s | hard | 1 | 100 % ± 0 | 30.0 |"),
        "{text}"
    );
    assert!(
        text.contains("| s (epic) | hard | 1 | 100 % ± 0 | 50.0 |"),
        "{text}"
    );
}
