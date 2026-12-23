//! Scénarios de la spec #206 : l'option des interactions et une décision en attente se
//! sauvegardent.

use arcanum_core::{
    Action, BasicAction, BasicColor, CardId, DeedCard, Event, GameConfig, GameRunner, Hero, Player,
    PlayerId, PlayerView, RivalEffect, RivalSource, RivalStage, Scenario, Skill, Spell,
    pending_decision, view,
};
use arcanum_persistance::{SaveGame, load, save};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

/// Joueur qui prend la première action.
struct First;

impl Player for First {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {}

    fn poll(&mut self) -> Option<usize> {
        Some(0)
    }
}

fn seats() -> Vec<Box<dyn Player>> {
    vec![Box::new(First), Box::new(First)]
}

/// Conquête éclair à deux, les tactiques prises.
fn started(scenario: Scenario) -> GameRunner {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(11, scenario, Hero::Arythea)
    };
    let mut runner = GameRunner::new(config, seats());
    while !runner
        .log()
        .entries()
        .iter()
        .any(|entry| matches!(entry.event, Event::TurnStarted { .. }))
    {
        runner.step().expect("pas sans erreur");
    }
    runner
}

// Spec #206 : une sauvegarde d'avant l'option joue sans interactions, avec les effets de solo.
#[test]
fn old_save_loads_without_interactions() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let runner = started(Scenario::blitz_conquest());
    let game = SaveGame::from_runner(&runner, "2026-12-23T00:00:00+01:00").expect("partie");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("lecture")).expect("JSON");
    let fields = json["events"][0]["event"]["GameStarted"]["config"]["scenario"]
        .as_object_mut()
        .expect("le scénario de la mise en place");
    assert!(fields.remove("interactions").is_some());
    std::fs::write(&path, json.to_string()).expect("écriture");
    let reloaded = load(&path)
        .expect("sauvegarde lue")
        .resume(seats())
        .expect("partie reprise");
    assert_eq!(reloaded.state(), runner.state());
    assert!(!reloaded.state().interactions());

    let with = started(Scenario::blitz_conquest().with_interactions());
    let game = SaveGame::from_runner(&with, "2026-12-23T00:00:00+01:00").expect("partie");
    let path = save(dir.path(), "avec", &game).expect("sauvegarde écrite");
    let reloaded = load(&path)
        .expect("sauvegarde lue")
        .resume(seats())
        .expect("partie reprise");
    assert!(reloaded.state().interactions());
}

// Spec #206 : la décision d'une victime, un effet subi et une compétence au centre.
#[test]
fn pending_mind_read_survives_a_save() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let original = started(Scenario::blitz_conquest().with_interactions());
    let mut log = original.log().clone();
    let blue = |action| CardId::new(DeedCard::Basic(action), 1);
    let events = [
        Event::SkillGained {
            player: A,
            skill: Skill::ManaExploit,
        },
        Event::SkillPlacedInCenter {
            player: A,
            skill: Skill::ManaExploit,
            color: Some(arcanum_core::ManaColor::Basic(BasicColor::Red)),
        },
        Event::WoundGiven {
            from: A,
            to: B,
            source: RivalSource::Skill(Skill::HealingRitual),
            payment: None,
        },
        Event::CardDrawn {
            player: B,
            card: blue(BasicAction::Stamina),
        },
        Event::CardDrawn {
            player: B,
            card: blue(BasicAction::Determination),
        },
        Event::RivalEffectStarted {
            effect: RivalEffect {
                caster: A,
                spell: CardId::new(DeedCard::Spell(Spell::MindRead), 1),
                stage: RivalStage::Discards {
                    color: BasicColor::Blue,
                    victims: vec![B],
                    discarded: Vec::new(),
                    steal: true,
                },
            },
        },
    ];
    let decision = log.entries().last().map_or(0, |entry| entry.decision);
    for event in events {
        log.push(decision, event);
    }
    let posed = GameRunner::resume(log, original.rng_positions(), seats()).expect("reprise");
    assert_eq!(
        pending_decision(posed.state()).map(|decision| decision.player),
        Some(B)
    );
    let game = SaveGame::from_runner(&posed, "2026-12-23T00:00:00+01:00").expect("partie");
    let path = save(dir.path(), "partie", &game).expect("sauvegarde écrite");
    let mut reloaded = load(&path)
        .expect("sauvegarde lue")
        .resume(seats())
        .expect("partie reprise");
    assert_eq!(reloaded.state(), posed.state());
    assert_eq!(view(reloaded.state(), B), view(posed.state(), B));
    assert_eq!(view(reloaded.state(), B).suffered.len(), 1);
    // La réponse de B après la reprise.
    reloaded.step().expect("la défausse de B");
    assert_eq!(reloaded.state().discard_pile(B).len(), 1);
}
