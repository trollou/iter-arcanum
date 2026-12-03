//! Scénarios de la spec #156 (Tutoriel guidé) côté session, sans fenêtre : partie imposée,
//! filtre des actions légales, avancée des étapes, sortie et sauvegarde.

use arcanum_core::{DummyRule, GameConfig, Hero, ScenarioId};
use arcanum_ui::{ClientSession, Command, GameSession};

/// Graine de l'horloge des tests : jamais celle du tutoriel.
fn clock_seed() -> u64 {
    77
}

fn launch() -> ClientSession {
    ClientSession::launch(None).with_seed_source(clock_seed)
}

fn game(client: &ClientSession) -> &GameSession {
    client.game().expect("une partie en cours")
}

fn config(client: &ClientSession) -> GameConfig {
    game(client).config().expect("partie commencée")
}

/// Lance une partie depuis l'écran de lancement, formulaire tel quel.
fn start(client: &mut ClientSession) {
    client.command(Command::StartNewGame);
    client.run_frame();
}

// ── Nouvelle partie ─────────────────────────────────────────────────────────────────────────

/// C3 : case cochée, la partie est Première reconnaissance, Tovak, graine 4, sans fantôme, quels
/// que soient le héros, la graine et la case du fantôme du formulaire.
#[test]
fn tutorial_imposes_hero_seed_and_no_dummy() {
    let mut client = launch();
    client.command(Command::ChooseHero(Hero::Goldyx));
    client.set_seed_text("123");
    start(&mut client);
    let config = config(&client);
    assert_eq!(config.hero, Hero::Tovak);
    assert_eq!(config.seed, 4);
    assert_eq!(config.scenario.id(), ScenarioId::FirstReconnaissance);
    assert_eq!(
        config.scenario.dummy(),
        DummyRule::None,
        "sans joueur fantôme"
    );
    assert_eq!(game(&client).tutorial_step(), Some(0));
}

/// C3 : une graine saisie invalide n'empêche pas le tutoriel, qui l'ignore.
#[test]
fn tutorial_ignores_an_invalid_seed() {
    let mut client = launch();
    client.set_seed_text("abc");
    start(&mut client);
    assert_eq!(config(&client).seed, 4);
}

/// C5 : case décochée, la partie est celle du formulaire, sans tutoriel.
#[test]
fn unchecked_tutorial_is_a_normal_game() {
    let mut client = launch();
    client.command(Command::ToggleTutorial);
    client.command(Command::ChooseHero(Hero::Goldyx));
    client.set_seed_text("123");
    start(&mut client);
    let config = config(&client);
    assert_eq!(config.hero, Hero::Goldyx);
    assert_eq!(config.seed, 123);
    assert_eq!(
        config.scenario.dummy(),
        DummyRule::Standard,
        "fantôme coché par défaut"
    );
    assert_eq!(game(&client).tutorial_step(), None);
}

/// C7 (partie moteur) : un autre scénario n'a pas de tutoriel, même case cochée.
#[test]
fn other_scenario_has_no_tutorial() {
    let mut client = launch();
    client.command(Command::ChooseScenario(ScenarioId::SoloConquest));
    client.command(Command::ChooseHero(Hero::Goldyx));
    start(&mut client);
    assert_eq!(config(&client).hero, Hero::Goldyx);
    assert_eq!(game(&client).tutorial_step(), None);
}

/// C8 : au lancement, l'étape en cours est B1 (la première).
#[test]
fn tutorial_starts_on_welcome() {
    let mut client = launch();
    start(&mut client);
    assert_eq!(game(&client).tutorial_step(), Some(0));
}
