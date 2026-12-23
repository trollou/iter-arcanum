//! Issue #333 : les oracles du diagnostic des ordinateurs.

use std::sync::Mutex;

use arcanum_core::{AiLevel, ScenarioId};
use arcanum_players::arena::{self, ArenaConfig, SeatSpec};
use arcanum_players::heuristic::AiParams;
use arcanum_players::oracle::{
    FightEnd, Finding, OracleConfig, OracleReport, Question, run, summary,
};

/// Le joueur observé : Facile, au plus petit budget, pour des parties courtes en debug.
fn quick() -> AiParams {
    let mut params = AiParams::embedded(AiLevel::Easy).expect("Facile");
    params.planner.beam_width = 1;
    params.planner.combat_beam_width = 1;
    params.planner.max_nodes = 20;
    params
}

fn config(question: Question) -> OracleConfig {
    let mut config = OracleConfig::new(question, quick());
    config.strong = AiParams::embedded(AiLevel::Easy).expect("Facile");
    config.scenario = ScenarioId::SoloConquest;
    config.max_decisions = 150;
    config.games = 4;
    config
}

/// Le rapport, et les lignes reçues au fil de l'eau.
fn observed(config: &OracleConfig) -> (OracleReport, Vec<Finding>) {
    let lines = Mutex::new(Vec::new());
    let report = run(config, &|finding| {
        lines.lock().expect("verrou").push(finding.clone());
    });
    (report, lines.into_inner().expect("verrou"))
}

fn json(finding: &Finding) -> serde_json::Value {
    serde_json::to_value(finding).expect("JSON")
}

// Issue #333 : l'oracle ne change pas la partie : même Gloire que l'arène aux mêmes graines.
#[test]
fn oracle_leaves_the_game_unchanged() {
    let config = config(Question::Fights);
    let (report, _) = observed(&config);
    let arena = arena::run(&ArenaConfig {
        games: config.games,
        max_decisions: config.max_decisions,
        params: vec![Some(arena::SeatParams {
            path: "quick.ron".into(),
            params: quick(),
        })],
        ..ArenaConfig::new(config.scenario, vec![SeatSpec::Level(AiLevel::Easy)])
    });
    let fames: Vec<u32> = arena.games.iter().map(|game| game.seats[0].fame).collect();
    assert_eq!(report.fames, fames);
}

// Issue #333 : chaque ligne est émise pendant la série, et le rapport ne dépend pas du nombre de fils.
#[test]
fn findings_are_emitted_and_reproducible() {
    for question in [Question::Fights, Question::Sites] {
        let one = config(question.clone());
        let (report, lines) = observed(&one);
        assert!(!report.findings.is_empty(), "{question:?}");
        assert_eq!(report.findings, lines, "{question:?}");
        let (threaded, _) = observed(&OracleConfig { threads: 4, ..one });
        assert_eq!(report, threaded, "{question:?}");
        for finding in &report.findings {
            let line = json(finding);
            for key in [
                "seed", "round", "turn", "enemies", "fame", "wounds", "end", "chosen",
            ] {
                assert!(line.get(key).is_some(), "{key} : {line}");
            }
        }
    }
}

// Issue #333 : une occasion saisie plus tard dans le même tour n'est pas refusée ; un site n'est
// compté qu'une fois par partie. Contrôlé sur les traces de l'arène.
#[test]
fn accepted_opportunities_are_not_refusals() {
    use std::collections::BTreeSet;
    let config = config(Question::Fights);
    let (report, _) = observed(&config);
    let dir = std::env::temp_dir().join(format!("oracle-refus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    arena::run(&ArenaConfig {
        games: config.games,
        max_decisions: config.max_decisions,
        traces: Some(arena::TraceConfig {
            dir: dir.clone(),
            games: arena::TraceGames::All,
        }),
        params: vec![Some(arena::SeatParams {
            path: "quick.ron".into(),
            params: quick(),
        })],
        ..ArenaConfig::new(config.scenario, vec![SeatSpec::Level(AiLevel::Easy)])
    });
    let (mut offered, mut taken) = (BTreeSet::new(), BTreeSet::new());
    for entry in std::fs::read_dir(&dir).expect("traces") {
        let text = std::fs::read_to_string(entry.expect("trace").path()).expect("trace");
        for line in text.lines() {
            let line: serde_json::Value = serde_json::from_str(line).expect("JSON");
            if line["type"] != "decision" {
                continue;
            }
            let key = [&line["seed"], &line["view"]["round"], &line["view"]["turn"]]
                .map(|n| n.as_u64().expect("nombre"));
            let legal = line["legal_actions"].as_array().expect("actions");
            let chosen = usize::try_from(line["chosen"].as_u64().expect("choix")).expect("choix");
            if legal.iter().any(|action| action.get("Challenge").is_some()) {
                offered.insert(key);
            }
            if legal[chosen].get("Challenge").is_some() {
                taken.insert(key);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    let refused: BTreeSet<_> = report
        .findings
        .iter()
        .map(|finding| {
            let line = json(finding);
            ["seed", "round", "turn"].map(|key| line[key].as_u64().expect("nombre"))
        })
        .collect();
    let expected: BTreeSet<_> = offered.difference(&taken).copied().collect();
    assert_eq!(refused, expected);
    assert!(!expected.is_empty());
}

// Issue #333 : l'assaut d'une cité ajoutée à la partie, avec un seul défenseur puis tous.
#[test]
fn city_assaults_use_the_real_hand() {
    let cities = |defenders| {
        config(Question::Cities {
            levels: vec![5],
            defenders,
            from_round: 1,
        })
    };
    let (alone, _) = observed(&cities(Some(1)));
    let (whole, _) = observed(&cities(None));
    assert_eq!(alone.findings.len(), whole.findings.len());
    let mut entered = 0;
    for (alone, whole) in alone.findings.iter().zip(&whole.findings) {
        let (Finding::Assault(alone), Finding::Assault(whole)) = (alone, whole) else {
            panic!("{alone:?} {whole:?}");
        };
        assert_eq!((alone.garrison, alone.city_level), (1, 5));
        assert!(whole.garrison > 1);
        assert_eq!(alone.entered, whole.entered);
        assert!(alone.defeated <= 1 && whole.defeated <= whole.garrison);
        assert!(alone.entered || alone.defeated == 0);
        entered += usize::from(alone.entered);
    }
    assert!(entered > 0);
}

// Issue #333 : le résumé remplace les scripts des maquettes : occasions, gagnées, cibles distinctes.
#[test]
fn summary_counts_what_the_oracle_wins() {
    let refusal = |turn, enemy: &str, fame, wounds| {
        Finding::Refusal(arcanum_players::oracle::Refusal {
            seed: 1,
            round: 1,
            turn,
            level: 1,
            units: 0,
            hand: 5,
            enemies: vec![enemy.to_string()],
            fame,
            wounds,
            end: FightEnd::Finished,
            chosen: "EndTurn".to_string(),
        })
    };
    let report = OracleReport {
        fames: vec![10, 20],
        findings: vec![
            // La même cible, refusée deux tours de suite.
            refusal(1, "Prowlers", 2, 0),
            refusal(2, "Prowlers", 2, 1),
            refusal(3, "Diggers", 2, 2),
            refusal(4, "CursedHags", 0, 3),
        ],
    };
    let text = summary(&config(Question::Fights), &report);
    for expected in [
        "2 games, fame 15.0",
        "4 refused opportunities, 3 won by the oracle",
        "at most 0 wounds: 1, at most 1: 2, at most 2: 3",
        "distinct targets won with at most 1 wound: 1 of 3",
        "EndTurn 4",
    ] {
        assert!(text.contains(expected), "{expected} : {text}");
    }
}
