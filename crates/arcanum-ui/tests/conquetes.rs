//! Spec #193 (Conquête éclair et Conquête totale) côté affichage, sans fenêtre : écran de nouvelle
//! partie (C26, C27), fenêtre de fin (C28), panneau de droite et bandeaux (C29, C30). Parties posées
//! par événements à partir de la mise en place d'une graine fixe.

mod support;

use support::scenarios::{
    assert_sheets_complete, end_window_and_score_row, form_screen, french, launch, session_of_log,
};

use arcanum_core::{
    BasicColor, Event, GameConfig, GameEndReason, GameState, Hero, Hex, PlayerId, Scenario,
    ScenarioId, UndoStatus, apply, new_game, view,
};
use arcanum_i18n::Catalog;
use arcanum_persistance::scores::{self, Outcome, SCORES_FILE};
use arcanum_ui::{
    BoardCamera, Command, GameScreen, GameSession, MenuState, NewGameSheet, NewGameStep,
    ScreenMode, ScreenPhase, board_players, board_screen, controls_screen, game_screen, hex_center,
    menu_bar,
};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;

use Hero::*;

const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);
const MAX: PlayerId = PlayerId(2);

const CONQUESTS: [ScenarioId; 2] = [ScenarioId::BlitzConquest, ScenarioId::FullConquest];

/// Cases hors du plateau de jeu pour les cités, posées par événements : seul leur état compte.
const CITIES: [Hex; 3] = [Hex::new(30, -30), Hex::new(32, -32), Hex::new(34, -34)];

// --- Nouvelle partie (C26, C27) ---

// C26 — MKUE p. 19 : les deux conquêtes dans la liste ; de 2 à 4 joueurs, le bouton « 1 » grisé.
#[test]
fn conquest_scenarios_need_two_players() {
    let catalog = french();
    let mut client = launch();
    let names: Vec<String> = form_screen(&client, &catalog)
        .scenarios
        .iter()
        .map(|choice| choice.name.clone())
        .collect();
    assert_eq!(
        names,
        [
            "Première reconnaissance",
            "Conquête en solitaire",
            "Conquête éclair",
            "Conquête totale",
            // Spec #198 (D7) : les deux coopérations.
            "Coopération éclair",
            "Coopération totale",
            "Un seul reviendra",
            "Bac à sable"
        ]
    );
    client.command(Command::ChooseScenario(ScenarioId::BlitzConquest));
    client.command(Command::ChooseStep(NewGameStep::Players));
    let form = client.form().expect("formulaire");
    let first = form.players[0].hero;
    let heroes: Vec<Hero> = form.players.iter().map(|player| player.hero).collect();
    let free = Hero::ALL
        .into_iter()
        .find(|hero| *hero != first)
        .expect("un héros libre");
    assert_eq!(heroes, [first, free]);
    let players = form_screen(&client, &catalog)
        .players
        .expect("étape Joueurs");
    assert_eq!(
        players.locked.as_deref(),
        Some("Ce scénario se joue de 2 à 4 joueurs.")
    );
    let enabled: Vec<bool> = players.counts.iter().map(|count| count.enabled).collect();
    assert_eq!(enabled, [false, true, true, true]);
    assert!(players.counts[1].selected);
    assert_eq!(players.rows.len(), 2);
    // Le bouton grisé ne change rien.
    client.command(Command::SetPlayerCount(1));
    assert_eq!(client.form().expect("formulaire").players.len(), 2);
    // Les autres nombres restent permis.
    client.command(Command::SetPlayerCount(4));
    assert_eq!(client.form().expect("formulaire").players.len(), 4);
}

// C27 — spec 078 : chaque rubrique de la fiche existe dans les deux langues ; à plusieurs, ce sont
// les mêmes, sans variante `several_`.
#[test]
fn conquest_sheets_are_complete() {
    assert_sheets_complete(&CONQUESTS);
    let catalog = french();
    let mut client = launch();
    client.command(Command::ChooseScenario(ScenarioId::FullConquest));
    let screen = form_screen(&client, &catalog);
    let NewGameSheet::Scenario(sheet) = &screen.sheet else {
        panic!("fiche du scénario attendue");
    };
    assert_eq!(sheet.name, "Conquête totale");
    let length = &sheet.facts[0].value;
    assert_eq!(length, "6 manches (3 jours et 3 nuits)");
    let rules = &sheet.sections[1].bullets;
    assert_eq!(
        rules.join("\n"),
        catalog.text("scenario.full_conquest.special_rules")
    );
}

// --- Partie posée ---

fn config(scenario: Scenario, names: &[&str], heroes: &[Hero]) -> GameConfig {
    GameConfig {
        heroes: heroes.to_vec(),
        player_names: names.iter().map(|name| name.to_string()).collect(),
        seats: Vec::new(),
        ..GameConfig::solo(7, scenario, Arythea)
    }
}

/// Les événements de la mise en place de `scenario` pour Léa (Arythea), Sam (Tovak) et Max
/// (Goldyx), les `players` premiers.
fn setup(scenario: Scenario, players: usize) -> Vec<Event> {
    let config = config(
        scenario,
        &["Léa", "Sam", "Max"][..players],
        &[Arythea, Tovak, Goldyx][..players],
    );
    new_game(&config, &mut config.rngs())
}

fn city(hex: Hex, color: BasicColor, level: u8) -> Event {
    Event::CityPlaced { hex, color, level }
}

fn shield(player: PlayerId, hex: Hex) -> Event {
    Event::CityShieldPlaced {
        player,
        hex,
        enemy: arene::guardsmen(),
    }
}

/// L'exemple de C20 (Conquête totale à 3), finie sans la dernière cité.
fn failed_full_conquest() -> GameSession {
    let [blue, red, green] = CITIES;
    let mut events = setup(Scenario::full_conquest(), 3);
    events.extend([
        city(blue, BasicColor::Blue, 4),
        shield(LEA, blue),
        shield(LEA, blue),
        shield(SAM, blue),
        Event::CityConquered {
            hex: blue,
            leader: LEA,
        },
        city(red, BasicColor::Red, 4),
        shield(LEA, red),
        shield(LEA, red),
        shield(LEA, red),
        Event::CityConquered {
            hex: red,
            leader: LEA,
        },
        city(green, BasicColor::Green, 4),
        shield(SAM, green),
    ]);
    for (player, fame) in [(LEA, 10), (SAM, 8), (MAX, 4)] {
        events.push(Event::FameGained { player, fame });
    }
    events.push(Event::TurnStarted {
        player: MAX,
        turn: 1,
    });
    events.push(Event::GameEnded {
        reason: GameEndReason::LastRound,
    });
    session_of_log(events, 3)
}

// C28 — MKUE p. 19, *Scoring* ; carte de score : l'exemple de C20, dans la fenêtre de fin.
#[test]
fn final_window_lists_city_points() {
    let catalog = french();
    let mut session = failed_full_conquest();
    session.run_frame();
    let window = session
        .screen(&catalog)
        .score_window
        .expect("fenêtre de fin");
    assert_eq!(
        window.outcome.as_deref(),
        Some("Mission échouée : des cités restent à conquérir.")
    );
    let table = window.table.expect("tableau à plusieurs");
    assert_eq!(
        table.columns,
        ["Léa (Arythea)", "Sam (Tovak)", "Max (Goldyx)"]
    );
    let labels: Vec<&str> = table.rows.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Gloire",
            "Le Savant",
            "Le Collectionneur",
            "Le Commandant",
            "Le Conquérant",
            "L'Aventurier",
            "La Victime",
            "Cités",
            "Score final"
        ]
    );
    assert_eq!(
        table.rows[7].cells,
        [
            "Seigneur de 2, contributeur de 0 : 14 (titre +5)",
            "Seigneur de 0, contributeur de 1 : 4",
            "Seigneur de 0, contributeur de 0 : 0",
        ]
    );
    let standings = session.view().final_scores.expect("décompte");
    let totals: Vec<String> = [LEA, SAM, MAX]
        .iter()
        .map(|player| {
            standings
                .players
                .iter()
                .find(|standing| standing.player == *player)
                .map(|standing| standing.total.to_string())
                .expect("un décompte par joueur")
        })
        .collect();
    assert_eq!(table.rows[8].cells, totals);
}

/// Conquête éclair à deux, toutes les cités conquises, chacun Seigneur d'une.
fn accomplished_blitz() -> GameSession {
    let mut events = setup(Scenario::blitz_conquest(), 2);
    for (hex, leader) in [(CITIES[0], LEA), (CITIES[1], SAM)] {
        events.extend([
            city(hex, BasicColor::Green, 3),
            shield(leader, hex),
            Event::CityConquered { hex, leader },
        ]);
    }
    events.push(Event::TurnStarted {
        player: SAM,
        turn: 1,
    });
    events.push(Event::GameEnded {
        reason: GameEndReason::AllCitiesConquered,
    });
    session_of_log(events, 2)
}

// C28 — MKUE p. 19 : toutes les cités conquises, « Mission accomplie ! » au-dessus du tableau.
#[test]
fn final_window_shows_accomplished_mission() {
    let catalog = french();
    let mut session = accomplished_blitz();
    session.run_frame();
    let window = session
        .screen(&catalog)
        .score_window
        .expect("fenêtre de fin");
    assert_eq!(window.outcome.as_deref(), Some("Mission accomplie !"));
    let table = window.table.expect("tableau à plusieurs");
    let cities = table
        .rows
        .iter()
        .find(|row| row.label == "Cités")
        .expect("ligne Cités");
    // 7 chacun : à égalité, +2 chacun (MKUE p. 19).
    assert!(
        cities
            .cells
            .iter()
            .all(|cell| cell == "Seigneur de 1, contributeur de 0 : 7 (titre +2)"),
        "{:?}",
        cities.cells
    );
}

// Spec #307, C3 — MKUE p. 19 : une conquête compétitive inscrit son issue ; Première
// reconnaissance à plusieurs n'en a pas.
#[test]
fn competitive_conquest_has_outcome() {
    let recorded = |session: GameSession| {
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let mut session = session.with_scores_dir(Some(dir.path().to_path_buf()));
        session.run_frame();
        scores::load(&dir.path().join(SCORES_FILE))
            .expect("fichier des scores")
            .games
            .remove(0)
            .outcome
    };
    assert_eq!(recorded(accomplished_blitz()), Some(Outcome::Accomplished));
    assert_eq!(recorded(failed_full_conquest()), Some(Outcome::Failed));
    let mut events = setup(Scenario::first_reconnaissance(), 2);
    events.push(Event::GameEnded {
        reason: GameEndReason::LastRound,
    });
    assert_eq!(recorded(session_of_log(events, 2)), None);
}

// Spec #307, C10 — MKUE p. 15, p. 19 : le détail d'une partie compétitive a les points, les titres
// et les totaux de sa fenêtre de fin.
#[test]
fn competitive_detail_matches_end_window() {
    let catalog = french();
    let (end, row) = end_window_and_score_row(failed_full_conquest(), &catalog);
    let table = end.table.expect("tableau à plusieurs");
    let detail = row.detail.expect("ligne dépliée");
    let names: Vec<String> = detail
        .columns
        .iter()
        .map(|column| format!("{} ({})", column.name, column.subtitle))
        .collect();
    assert_eq!(names, table.columns);
    let (cities, achievements) = detail.rows.split_last().expect("des lignes");
    assert_eq!(achievements.len(), 7);
    for (row, end) in achievements.iter().zip(&table.rows) {
        assert_eq!(row.label, end.label);
        let cells: Vec<String> = row
            .cells
            .iter()
            .map(|cell| match &cell.title {
                Some(title) => format!("{} ({title})", cell.points),
                None => cell.points.clone(),
            })
            .collect();
        assert_eq!(cells, end.cells, "{}", row.label);
    }
    assert_eq!(cities.label, table.rows[7].label);
    let cities: Vec<(&str, Option<&str>, Option<&str>)> = cities
        .cells
        .iter()
        .map(|cell| {
            (
                cell.points.as_str(),
                cell.title.as_deref(),
                cell.note.as_deref(),
            )
        })
        .collect();
    // Les valeurs de `final_window_lists_city_points`.
    assert_eq!(
        cities,
        [
            ("14", Some("titre +5"), Some("Seigneur 2 · contributeur 0")),
            ("4", None, Some("Seigneur 0 · contributeur 1")),
            ("0", None, Some("Seigneur 0 · contributeur 0")),
        ]
    );
    assert_eq!(detail.total_label, table.rows[8].label);
    assert_eq!(detail.totals, table.rows[8].cells);
}

// --- Panneau et bandeaux (C29, C30) ---

/// L'écran de `player` dans l'état posé.
fn screen_of(state: &GameState, player: PlayerId, catalog: &Catalog) -> GameScreen {
    game_screen(
        &view(state, player),
        ScreenPhase::Playing { legal_actions: &[] },
        &ScreenMode::Normal,
        catalog,
    )
}

/// Conquête éclair à deux, Léa à son tour, `conquered` des deux cités conquises par Léa.
fn blitz_with(conquered: usize) -> GameState {
    blitz_of(2, conquered)
}

fn blitz_of(players: usize, conquered: usize) -> GameState {
    let mut events = setup(Scenario::blitz_conquest(), players);
    events.push(Event::TurnStarted {
        player: LEA,
        turn: 1,
    });
    for (index, hex) in CITIES[..2].iter().enumerate() {
        events.push(city(*hex, BasicColor::Green, 3));
        if index < conquered {
            events.push(shield(LEA, *hex));
            events.push(Event::CityConquered {
                hex: *hex,
                leader: LEA,
            });
        }
    }
    events.iter().fold(GameState::default(), apply)
}

// C29 — spec 064, C28 : « Cités conquises : n/N » pour chaque joueur, dans la barre du haut
// (issue #464).
#[test]
fn conquest_progress_for_every_player() {
    let catalog = french();
    let state = blitz_with(1);
    for player in [LEA, SAM] {
        assert_eq!(
            menu_bar(
                &view(&state, player),
                &controls_screen(UndoStatus::NothingSinceTurnStart, false, None, &catalog),
                MenuState::default(),
                &catalog,
            )
            .cities_progress
            .as_deref(),
            Some("Cités conquises : 1/2"),
            "{player:?}"
        );
    }
}

// C30 — MKUE p. 19, *Scenario End* : après la dernière cité, le bandeau, jusqu'au dernier
// tour de la partie, pour chacun.
#[test]
fn conquest_last_turn_banners() {
    let catalog = french();
    let state = apply(blitz_with(2), &Event::LastTurnAnnounced { player: LEA });
    for player in [LEA, SAM] {
        let screen = screen_of(&state, player, &catalog);
        assert_eq!(
            screen.last_turn_next.as_deref(),
            Some("Toutes les cités sont conquises : après ce tour, encore un dernier tour."),
            "{player:?}"
        );
    }
    // Sam joue son dernier tour, puis Léa, le conquérant, le sien : le dernier de la partie.
    let state = [SAM, LEA].into_iter().fold(state, |state, player| {
        apply(state, &Event::TurnStarted { player, turn: 2 })
    });
    for player in [LEA, SAM] {
        let screen = screen_of(&state, player, &catalog);
        assert_eq!(screen.last_turn_next, None, "{player:?}");
    }
    // Issue #470 : le bandeau du dernier tour, pour celle qui le joue seulement.
    let last_turn = |state: &GameState, player| screen_of(state, player, &catalog).last_turn;
    assert_eq!(
        last_turn(&state, LEA).as_deref(),
        Some("Dernier tour de la partie")
    );
    assert_eq!(last_turn(&state, SAM), None);
    let ended = apply(
        state,
        &Event::GameEnded {
            reason: GameEndReason::AllCitiesConquered,
        },
    );
    assert_eq!(last_turn(&ended, LEA), None);
}

// Issue #223 — MKUE p. 10, *City Assaults* 2 : à plusieurs, l'infobulle d'une cité parle au
// joueur de l'écran : ses Boucliers seuls, et le Seigneur par son nom quand ce n'est pas lui.
#[test]
fn shared_city_tooltip_speaks_to_the_viewer() {
    let catalog = french();
    let mut events = setup(Scenario::blitz_conquest(), 2);
    events.push(Event::TurnStarted {
        player: SAM,
        turn: 1,
    });
    let state = events.iter().fold(GameState::default(), apply);
    // La cité sur la case de Sam : une case du plateau, pour que l'infobulle existe.
    let hex = view(&state, SAM).figure.expect("figurine de Sam");
    let state = [
        city(hex, BasicColor::Green, 3),
        shield(LEA, hex),
        shield(LEA, hex),
        shield(LEA, hex),
        Event::CityConquered { hex, leader: LEA },
    ]
    .iter()
    .fold(state, apply);
    let hover = |viewer: PlayerId| {
        let seen = view(&state, viewer);
        let area = eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(0.0, 0.0),
            eframe::egui::vec2(1000.0, 700.0),
        );
        let camera = BoardCamera::initial(&seen.map, area);
        let others = board_players(&seen, &catalog);
        board_screen(
            &arcanum_ui::BoardInput {
                others: &others,
                ..support::board_input(
                    &seen,
                    &[],
                    camera,
                    area,
                    Some(camera.to_screen(area, hex_center(hex))),
                )
            },
            &catalog,
        )
        .hover_lines
    };
    let sam = hover(SAM);
    assert!(
        !sam.iter().any(|line| line.starts_with("Vos Boucliers")),
        "{sam:?}"
    );
    assert!(
        !sam.iter().any(|line| line.contains("vous en êtes")),
        "{sam:?}"
    );
    assert!(
        sam.iter()
            .any(|line| line == "Conquise : Léa (Arythea) en est le Seigneur"),
        "{sam:?}"
    );
    let lea = hover(LEA);
    assert!(lea.contains(&"Vos Boucliers : 3".to_string()), "{lea:?}");
    assert!(
        lea.contains(&"Conquise : vous en êtes le Seigneur".to_string()),
        "{lea:?}"
    );
}

// Issues #223 et #470 — MKUE p. 18 : à plusieurs, pendant son propre dernier tour, un joueur lit
// « Dernier tour de la partie », même si d'autres jouent encore après lui ; avant, l'annonce.
#[test]
fn own_last_turn_replaces_the_announcement() {
    let catalog = french();
    let state = apply(blitz_with(2), &Event::LastTurnAnnounced { player: LEA });
    // Léa vient d'annoncer : ce n'est pas encore son dernier tour.
    assert!(!view(&state, LEA).on_last_turn);
    let lea = screen_of(&state, LEA, &catalog);
    assert!(lea.last_turn_next.is_some());
    assert_eq!(lea.last_turn, None);
    // Sam joue son dernier tour, Léa jouera le sien ensuite.
    let state = apply(
        state,
        &Event::TurnStarted {
            player: SAM,
            turn: 2,
        },
    );
    let sam = screen_of(&state, SAM, &catalog);
    assert_eq!(sam.last_turn_next, None);
    assert_eq!(sam.last_turn.as_deref(), Some("Dernier tour de la partie"));
    // Léa, qui attend, lit encore l'annonce.
    let lea = screen_of(&state, LEA, &catalog);
    assert!(lea.last_turn_next.is_some());
    assert_eq!(lea.last_turn, None);
}

// Issue #470 — MKUE p. 18, *Scenario End* : à trois, celui qui a joué son dernier tour n'en attend
// plus, même si la partie continue ; la partie finie, plus d'annonce pour personne.
#[test]
fn no_last_turn_promised_once_played() {
    let catalog = french();
    let next = |state: &GameState, player| screen_of(state, player, &catalog).last_turn_next;
    let state = apply(blitz_of(3, 2), &Event::LastTurnAnnounced { player: LEA });
    let state = [SAM, MAX].into_iter().fold(state, |state, player| {
        apply(state, &Event::TurnStarted { player, turn: 2 })
    });
    assert_eq!(next(&state, SAM), None);
    assert_eq!(next(&state, MAX), None);
    assert!(next(&state, LEA).is_some());
    let ended = apply(
        state,
        &Event::GameEnded {
            reason: GameEndReason::AllCitiesConquered,
        },
    );
    assert_eq!(next(&ended, LEA), None);
}

// Issue #470 — MKUE p. 4, 4.d : à plusieurs, la fin de la manche annoncée avant celle de la partie.
#[test]
fn no_last_turn_promised_after_the_end_of_round_announcement() {
    let catalog = french();
    let state = [
        Event::EndOfRoundAnnounced { player: SAM },
        Event::LastTurnAnnounced { player: LEA },
    ]
    .iter()
    .fold(blitz_with(2), apply);
    for player in [LEA, SAM] {
        let screen = screen_of(&state, player, &catalog);
        assert_eq!(screen.last_turn_next, None, "{player:?}");
    }
}
