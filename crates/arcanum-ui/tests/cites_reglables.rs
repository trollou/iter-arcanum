//! Scénarios de la spec #438 côté affichage, sans fenêtre : niveau des cités et cités au hasard à
//! l'étape Options, pendant la partie et dans le tableau des scores ; ceux de la Mégapole (spec #502,
//! C25 à C30, C34 et C35).

use arcanum_core::{
    BasicColor, Event, GameConfig, GameEndReason, GameState, Hero, Hex, Scenario, ScenarioId,
    apply, new_game, view,
};
use arcanum_persistance::scores::{CityLevelRecord, SCORES_FILE, ScoreRecord, load};
use arcanum_ui::{
    CheckedOption, CityLevelOption, ClientSession, Command, GameSession, MegapolisLevel,
    MegapolisOption, NewGameForm, NewGameSheet, NewGameStep, OptionsSheet, ScoreDetail,
    form_config, form_of,
};

mod support;
use support::scenarios::{form_screen, french, launch, session_of_log};
use support::{bar_of, session_of};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

// --- Étape Options ---

/// Nouvelle partie dans `scenario`, à `count` joueurs, à l'étape Options.
fn options_client(scenario: ScenarioId, count: usize) -> ClientSession {
    let mut client = launch();
    client.command(Command::ChooseScenario(scenario));
    client.command(Command::SetPlayerCount(count));
    client.command(Command::ChooseStep(NewGameStep::Options));
    client
}

fn options(client: &ClientSession) -> OptionsSheet {
    match form_screen(client, &french()).sheet {
        NewGameSheet::Options(options) => options,
        _ => panic!("étape Options attendue"),
    }
}

fn city_level(client: &ClientSession) -> CityLevelOption {
    *options(client).city_level.expect("le niveau des cités")
}

fn random_cities(client: &ClientSession) -> CheckedOption {
    *options(client).random_cities.expect("la case des cités")
}

/// « + » cliqué `times` fois, « − » si négatif.
fn click(client: &mut ClientSession, times: i32) {
    for _ in 0..times.abs() {
        let option = city_level(client);
        let button = if times > 0 {
            option.raise
        } else {
            option.lower
        };
        assert!(button.enabled, "bouton grisé à {}", option.change);
        client.command(button.command);
    }
}

fn recap(client: &ClientSession) -> String {
    form_screen(client, &french()).recap
}

fn form(client: &ClientSession) -> &NewGameForm {
    client.form().expect("formulaire")
}

// C11 (D1, D4) — MKUE p. 18, *City Levels* : un seul réglage pour toutes les cités.
#[test]
fn options_offer_a_global_city_level() {
    let client = options_client(ScenarioId::SoloConquest, 1);
    let option = city_level(&client);
    assert_eq!(option.label, "Niveau des cités");
    assert_eq!(option.change, "0");
    assert_eq!(option.result, "Niveaux : 5, 8");
    assert!(option.help.starts_with("S'ajoute au niveau de toutes"));
    let case = random_cities(&client);
    assert_eq!(case.label, "Cités au hasard");
    assert!(!case.checked);
    assert_eq!(case.command, Command::ToggleRandomCities);
    assert!(case.help.starts_with("La couleur de chaque cité est tirée"));
    assert!(options(&client).dummy.is_some());
}

// C12 — MKUE p. 18 à 20 : un niveau par cité, selon le scénario et les joueurs ; rien en Première
// reconnaissance, dont les cités sont fermées.
#[test]
fn city_options_follow_scenario_and_players() {
    for (scenario, count, expected) in [
        (ScenarioId::FullConquest, 4, "Niveaux : 4, 4, 4, 4"),
        (ScenarioId::BlitzConquest, 2, "Niveaux : 3, 3"),
        (ScenarioId::BlitzCooperation, 3, "Niveaux : 5, 8, 11"),
        (ScenarioId::Sandbox, 1, "Niveaux : 5"),
    ] {
        let client = options_client(scenario, count);
        assert_eq!(city_level(&client).result, expected, "{scenario:?}");
        assert!(!random_cities(&client).checked, "{scenario:?}");
    }
    for count in [1, 3] {
        let options = options(&options_client(ScenarioId::FirstReconnaissance, count));
        assert_eq!((options.city_level, options.random_cities), (None, None));
    }
}

// C13
#[test]
fn city_level_buttons_show_the_result() {
    let mut client = options_client(ScenarioId::SoloConquest, 1);
    click(&mut client, 2);
    let option = city_level(&client);
    assert_eq!(option.change, "+2");
    assert_eq!(option.result, "Niveaux : 7, 10");
    click(&mut client, -1);
    assert_eq!(city_level(&client).change, "+1");
    click(&mut client, -2);
    assert_eq!(city_level(&client).change, "\u{2212}1");
}

// C14 — MKUE p. 18 : de 1 à 11, ce que montre la figurine.
#[test]
fn city_level_buttons_stop_at_the_bounds() {
    let mut client = options_client(ScenarioId::SoloConquest, 1);
    click(&mut client, 6);
    let top = city_level(&client);
    assert_eq!((top.change.as_str(), top.raise.enabled), ("+6", false));
    assert_eq!(top.result, "Niveaux : 11, 11");
    assert!(top.lower.enabled);
    click(&mut client, -13);
    let bottom = city_level(&client);
    assert_eq!(bottom.change, "\u{2212}7");
    assert_eq!(bottom.result, "Niveaux : 1, 1");
    assert!(!bottom.lower.enabled && bottom.raise.enabled);
}

// C15, L3 : le réglage et la case survivent au changement de scénario ou de joueurs.
#[test]
fn changing_scenario_keeps_and_bounds_the_adjustment() {
    let mut client = options_client(ScenarioId::BlitzConquest, 2);
    click(&mut client, 8);
    client.command(Command::ToggleRandomCities);
    client.command(Command::SetPlayerCount(3));
    assert_eq!(city_level(&client).change, "+8");

    client.command(Command::ChooseScenario(ScenarioId::SoloConquest));
    let option = city_level(&client);
    assert_eq!(
        (option.change.as_str(), option.raise.enabled),
        ("+6", false)
    );
    assert!(random_cities(&client).checked);
    assert_eq!(
        form_config(form(&client), 7).scenario.city_level_change(),
        6
    );
    // « − » part du réglage ramené à la borne.
    click(&mut client, -1);
    assert_eq!(city_level(&client).change, "+5");

    // L3 : Première reconnaissance ne les porte pas, le formulaire s'en souvient.
    client.command(Command::ChooseScenario(ScenarioId::FirstReconnaissance));
    let config = form_config(form(&client), 7);
    assert_eq!(config.scenario.city_level_change(), 0);
    assert!(!config.scenario.random_cities());
    assert!(!recap(&client).contains("cités"));
    client.command(Command::ChooseScenario(ScenarioId::SoloConquest));
    assert_eq!(city_level(&client).change, "+5");
    assert!(random_cities(&client).checked);
}

// C16
#[test]
fn default_city_options_leave_the_config_unchanged() {
    let mut client = options_client(ScenarioId::SoloConquest, 1);
    assert_eq!(
        form_config(form(&client), 7),
        GameConfig::solo(7, Scenario::solo_conquest(), Hero::Arythea)
    );
    click(&mut client, -3);
    client.command(Command::ToggleRandomCities);
    assert_eq!(
        form_config(form(&client), 7).scenario,
        Scenario::solo_conquest()
            .with_city_level_change(-3)
            .with_random_cities()
    );
}

// C17 — le récapitulatif dit ce qui change, rien au réglage du livret.
#[test]
fn recap_tells_city_options() {
    let mut client = options_client(ScenarioId::SoloConquest, 1);
    assert_eq!(recap(&client), "Conquête en solitaire · Arythea");
    click(&mut client, 2);
    client.command(Command::ToggleRandomCities);
    assert_eq!(
        recap(&client),
        "Conquête en solitaire · Arythea · niveau des cités +2 · cités au hasard"
    );
    let mut client = options_client(ScenarioId::BlitzConquest, 2);
    click(&mut client, -1);
    assert_eq!(
        recap(&client),
        "Conquête éclair · 2 joueurs · assaut coopératif · niveau des cités \u{2212}1"
    );
}

// C18 — « Nouvelle partie… » reprend les options de la partie.
#[test]
fn new_game_keeps_the_city_options() {
    let scenario = Scenario::solo_conquest()
        .with_city_level_change(2)
        .with_random_cities();
    let config = GameConfig::solo(7, scenario, Hero::Arythea);
    let form = form_of(&config);
    assert_eq!((form.city_level_change, form.random_cities), (2, true));
    assert_eq!(form_config(&form, 7), config);
}

// --- Étape Options : la Mégapole (spec #502) ---

fn megapolis(client: &ClientSession) -> MegapolisOption {
    *options(client).megapolis.expect("la case de la Mégapole")
}

fn megapolis_level(client: &ClientSession) -> MegapolisLevel {
    megapolis(client).level.expect("la case est cochée")
}

/// L'étape Options de `scenario` à `count` joueurs, la case « Mégapole » cochée.
fn megapolis_client(scenario: ScenarioId, count: usize) -> ClientSession {
    let mut client = options_client(scenario, count);
    client.command(megapolis(&client).case.command);
    client
}

/// « + » du compteur de la Mégapole cliqué `times` fois, « − » si négatif.
fn click_megapolis(client: &mut ClientSession, times: i32) {
    for _ in 0..times.abs() {
        let level = megapolis_level(client);
        let button = if times > 0 { level.raise } else { level.lower };
        assert!(button.enabled, "bouton grisé à {}", level.value);
        client.command(button.command);
    }
}

// Spec #502, C25 — MKUE p. 18, *Megapolis* : la case décochée, puis son compteur et les niveaux.
#[test]
fn options_offer_a_megapolis() {
    let mut client = options_client(ScenarioId::SoloConquest, 1);
    let option = megapolis(&client);
    assert_eq!(option.case.label, "Mégapole");
    assert!(
        option
            .case
            .help
            .starts_with("La dernière cité révélée devient une Mégapole")
    );
    assert!(!option.case.checked);
    assert_eq!(option.level, None);
    assert_eq!(city_level(&client).result, "Niveaux : 5, 8");

    client.command(option.case.command);
    assert!(megapolis(&client).case.checked);
    assert_eq!(megapolis_level(&client).value, "8");
    assert_eq!(city_level(&client).result, "Niveaux : 5, Mégapole 8");
    client.command(option.case.command);
    assert!(!megapolis(&client).case.checked);
}

// Spec #502, C26 (D1) : le niveau de la dernière cité, jusqu'à ce qu'on y touche.
#[test]
fn megapolis_level_follows_the_last_city_until_changed() {
    for (scenario, count, change, expected) in [
        (ScenarioId::SoloConquest, 1, 0, "8"),
        (ScenarioId::SoloConquest, 1, 2, "10"),
        (ScenarioId::BlitzConquest, 2, 0, "3"),
        (ScenarioId::BlitzCooperation, 3, 0, "11"),
        (ScenarioId::Sandbox, 1, 0, "5"),
        // 2 au moins.
        (ScenarioId::BlitzConquest, 2, -2, "2"),
    ] {
        let mut client = megapolis_client(scenario, count);
        click(&mut client, change);
        assert_eq!(
            megapolis_level(&client).value,
            expected,
            "{scenario:?} {change}"
        );
        let config = form_config(form(&client), 7);
        assert_eq!(
            config.scenario.megapolis().map(|level| level.to_string()),
            Some(expected.to_string())
        );
    }

    let mut client = megapolis_client(ScenarioId::SoloConquest, 1);
    click_megapolis(&mut client, 1);
    click(&mut client, 2);
    assert_eq!(megapolis_level(&client).value, "9");
    assert_eq!(city_level(&client).result, "Niveaux : 7, Mégapole 9");
    // L3 : les bornes du réglage global sont celles de #438.
    assert_eq!(
        form_config(form(&client), 7).scenario,
        Scenario::solo_conquest()
            .with_city_level_change(2)
            .with_megapolis(9)
            .expect("deux cités")
    );
    // Au bac à sable, sa seule cité.
    let client = megapolis_client(ScenarioId::Sandbox, 1);
    assert_eq!(city_level(&client).result, "Niveaux : Mégapole 5");
}

// Spec #502, C27 (D3) — MKUE p. 18 : de 2 à 22, 11 par moitié.
#[test]
fn megapolis_level_stops_at_the_bounds() {
    let mut client = megapolis_client(ScenarioId::SoloConquest, 1);
    click_megapolis(&mut client, 14);
    let top = megapolis_level(&client);
    assert_eq!(top.value, "22");
    assert!(top.lower.enabled && !top.raise.enabled);
    click_megapolis(&mut client, -20);
    let bottom = megapolis_level(&client);
    assert_eq!(bottom.value, "2");
    assert!(!bottom.lower.enabled && bottom.raise.enabled);
}

// Spec #502, C28 — MKUE p. 18 : trois cités au plus ; le formulaire se souvient de la case.
#[test]
fn megapolis_needs_three_cities_or_less() {
    let mut client = megapolis_client(ScenarioId::BlitzConquest, 3);
    click_megapolis(&mut client, 4);
    client.command(Command::SetPlayerCount(4));
    for scenario in [ScenarioId::BlitzConquest, ScenarioId::FirstReconnaissance] {
        client.command(Command::ChooseScenario(scenario));
        assert_eq!(options(&client).megapolis, None, "{scenario:?}");
        assert!(!recap(&client).contains("Mégapole"), "{scenario:?}");
        let config = form_config(form(&client), 7);
        assert_eq!(config.scenario.megapolis(), None, "{scenario:?}");
    }
    client.command(Command::ChooseScenario(ScenarioId::BlitzConquest));
    assert!(!city_level(&client).result.contains("Mégapole"));
    client.command(Command::SetPlayerCount(3));
    assert_eq!(megapolis_level(&client).value, "7");
    for (scenario, count) in [
        (ScenarioId::FullConquest, 4),
        (ScenarioId::FullCooperation, 3),
    ] {
        assert_eq!(options(&options_client(scenario, count)).megapolis, None);
    }
    for (scenario, count) in [
        (ScenarioId::FullConquest, 3),
        (ScenarioId::FullCooperation, 2),
    ] {
        assert!(
            options(&options_client(scenario, count))
                .megapolis
                .is_some()
        );
    }
}

// Spec #502, C29 — le récapitulatif dit la Mégapole ; la case décochée ne change rien à la partie.
#[test]
fn recap_tells_the_megapolis() {
    let mut client = megapolis_client(ScenarioId::SoloConquest, 1);
    click_megapolis(&mut client, 1);
    click(&mut client, 2);
    let base = "Conquête en solitaire · Arythea · niveau des cités +2";
    assert_eq!(recap(&client), format!("{base} · Mégapole 9"));
    client.command(Command::ToggleMegapolis);
    assert_eq!(recap(&client), base);
    assert_eq!(
        form_config(form(&client), 7).scenario,
        Scenario::solo_conquest().with_city_level_change(2)
    );
}

// Spec #502, C30 — « Nouvelle partie… » reprend la case et le niveau.
#[test]
fn new_game_keeps_the_megapolis() {
    let scenario = Scenario::solo_conquest()
        .with_megapolis(13)
        .expect("deux cités");
    let config = GameConfig::solo(7, scenario, Hero::Arythea);
    let form = form_of(&config);
    assert_eq!((form.megapolis, form.megapolis_level), (true, Some(13)));
    assert_eq!(form_config(&form, 7), config);
    let plain = GameConfig::solo(7, Scenario::solo_conquest(), Hero::Arythea);
    assert!(!form_of(&plain).megapolis);
}

// --- Pendant la partie ---

/// L'état après la vraie mise en place de `scenario` à `players` joueurs.
fn started(scenario: Scenario, players: usize) -> GameState {
    let config = GameConfig {
        heroes: Hero::ALL[..players].to_vec(),
        ..GameConfig::solo(7, scenario, Hero::Arythea)
    };
    new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply)
}

// C19 — MKUE p. 18 : l'infobulle de « Cités conquises » dit un niveau par cité.
#[test]
fn cities_progress_tooltip_lists_levels() {
    let catalog = french();
    let tooltip = |scenario, players| {
        bar_of(&view(&started(scenario, players), SOLO), &catalog).cities_tooltip
    };
    let solo = Scenario::solo_conquest();
    let levels = |levels| format!("Niveaux des cités, dans l'ordre de révélation : {levels}");
    assert_eq!(tooltip(solo, 1), Some(levels("5, 8")));
    assert_eq!(tooltip(Scenario::blitz_conquest(), 2), Some(levels("3, 3")));
    assert_eq!(
        tooltip(solo.with_city_level_change(2).with_random_cities(), 1),
        Some(format!(
            "{}\nCouleur des cités tirée au hasard",
            levels("7, 10")
        ))
    );
    // Pas de compteur, pas d'infobulle.
    assert_eq!(tooltip(Scenario::sandbox(), 1), None);
}

// Spec #502, C34 — MKUE p. 18 : la Mégapole, la dernière, avec son niveau.
#[test]
fn cities_progress_tooltip_tells_the_megapolis() {
    let scenario = Scenario::solo_conquest()
        .with_megapolis(8)
        .expect("deux cités");
    assert_eq!(
        bar_of(&view(&started(scenario, 1), SOLO), &french()).cities_tooltip,
        Some("Niveaux des cités, dans l'ordre de révélation : 5, Mégapole 8".to_string())
    );
}

// --- Tableau des scores ---

/// La partie `session`, déjà finie, inscrite : sa ligne du fichier et son détail déplié.
fn recorded(session: GameSession) -> (ScoreRecord, ScoreDetail) {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let scores = dir.path().join("scores");
    session.with_scores_dir(Some(scores.clone())).run_frame();
    let mut games = load(&scores.join(SCORES_FILE)).expect("fichier").games;
    assert_eq!(games.len(), 1);
    let mut client = ClientSession::launch(None).with_scores_dir(Some(scores));
    client.command(Command::OpenScores);
    client.command(Command::ToggleScoreDetail(0));
    let window = client.scores_window(&french()).expect("tableau ouvert");
    let detail = window.rows[0].detail.clone().expect("partie dépliée");
    (games.remove(0), detail)
}

/// `scenario` en solitaire, mission échouée.
fn solo_finished(scenario: Scenario) -> GameSession {
    let mut events = Sandbox {
        scenario: scenario.without_dummy(),
        figure: Some(VILLAGE),
        ..Sandbox::default()
    }
    .events();
    events.push(Event::CityPlaced {
        hex: Hex::new(30, -30),
        color: BasicColor::Green,
        level: 7,
    });
    events.push(Event::GameEnded {
        reason: GameEndReason::LastRound,
    });
    session_of(events)
}

// C20 (D3) — MKUE p. 18, *Scoring does not take city level into account* : le décompte ne le dit pas, le
// détail si ; en solitaire comme à plusieurs.
#[test]
fn score_records_city_options() {
    let options = |scenario: Scenario| scenario.with_city_level_change(2).with_random_cities();
    let (record, detail) = recorded(solo_finished(options(Scenario::solo_conquest())));
    let kept = |levels: &[u8]| {
        Some(CityLevelRecord {
            change: 2,
            levels: levels.to_vec(),
        })
    };
    assert_eq!(record.city_level, kept(&[7, 10]));
    assert!(record.random_cities);
    assert_eq!(
        detail.cities,
        ["Niveau des cités +2 : 7, 10", "Cités au hasard"]
    );

    let config = GameConfig {
        heroes: Hero::ALL[..2].to_vec(),
        ..GameConfig::solo(7, options(Scenario::blitz_conquest()), Hero::Arythea)
    };
    let mut events = new_game(&config, &mut config.rngs());
    events.push(Event::GameEnded {
        reason: GameEndReason::LastRound,
    });
    let (record, _) = recorded(session_of_log(events, 2));
    assert_eq!(record.city_level, kept(&[5, 5]));
    assert!(record.random_cities);
}

// Spec #502, C35 — MKUE p. 18 : le niveau de la Mégapole est inscrit à part ; le réglage ne donne que
// les autres cités ; en solitaire comme à plusieurs.
#[test]
fn score_records_the_megapolis() {
    let megapolis = |scenario: Scenario| {
        let scenario = scenario.with_city_level_change(2);
        scenario.with_megapolis(9).expect("deux cités")
    };
    let other = |level| {
        Some(CityLevelRecord {
            change: 2,
            levels: vec![level],
        })
    };
    let (record, detail) = recorded(solo_finished(megapolis(Scenario::solo_conquest())));
    assert_eq!((record.megapolis, record.city_level), (Some(9), other(7)));
    assert_eq!(
        detail.cities,
        ["Niveau des cités +2 : 7", "Mégapole de niveau 9"]
    );

    let config = GameConfig {
        heroes: Hero::ALL[..2].to_vec(),
        ..GameConfig::solo(7, megapolis(Scenario::blitz_conquest()), Hero::Arythea)
    };
    let mut events = new_game(&config, &mut config.rngs());
    events.push(Event::GameEnded {
        reason: GameEndReason::LastRound,
    });
    let (record, _) = recorded(session_of_log(events, 2));
    assert_eq!((record.megapolis, record.city_level), (Some(9), other(5)));

    // Au bac à sable, la Mégapole est la seule cité : le réglage global n'a rien à montrer.
    let (_, detail) = recorded(solo_finished(megapolis(Scenario::sandbox())));
    assert_eq!(detail.cities, ["Mégapole de niveau 9"]);

    let (record, detail) = recorded(solo_finished(Scenario::solo_conquest()));
    assert_eq!(record.megapolis, None);
    assert!(detail.cities.is_empty());
}

// C21 — sans option, ou inscrite avant la spec : aucune ligne.
#[test]
fn score_without_city_options_shows_nothing() {
    let (record, detail) = recorded(solo_finished(Scenario::solo_conquest()));
    assert_eq!((&record.city_level, record.random_cities), (&None, false));
    assert!(detail.cities.is_empty());

    // Une partie de la v0.7.0 : les champs n'existent pas dans le fichier.
    let json = serde_json::to_value(&record).expect("JSON");
    let fields = json.as_object().expect("objet");
    assert!(!fields.contains_key("city_level") && !fields.contains_key("random_cities"));
    let old: ScoreRecord = serde_json::from_value(json).expect("ancienne partie");
    assert_eq!(old, record);
}
