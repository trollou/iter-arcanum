//! Spec #439 (Un seul reviendra) côté affichage, sans fenêtre : nouvelle partie (C26 à C29), portail et
//! éliminés pendant la partie (C30 à C36), fenêtre de fin, tableau des scores et son (C37 à C40).
//! Parties posées par événements à partir de la mise en place d'une graine fixe.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use arcanum_audio::{Outcome as SoundOutcome, SoundSituation};
use arcanum_core::{
    AiLevel, AiSeat, Event, EventLog, GameConfig, GameEndReason, Hero, Hex, PlayerId, RngPositions,
    Scenario, ScenarioId, Seat, TimeOfDay, new_game, pending_decision,
};
use arcanum_persistance::scores::{PortalPlace, SCORES_FILE, ScoreRecord, load};
use arcanum_ui::{
    AiPace, BoardCamera, BoardInput, BoardScreen, CheckedOption, ClientSession, Command,
    GameSession, ImageId, NewGameSheet, NewGameStep, OptionsSheet, ScoreColumn, ScoreWindow,
    TurnOrderCard, board_players, board_screen, form_config, form_of, game_outcome, hex_center,
};
use eframe::egui::{Rect, pos2, vec2};
use support::scenarios::{
    assert_sheets_complete, end_window_and_score_row, form_screen, french, launch, session_of_log,
};
use support::{bar_of, board_input};

const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);
const ZOE: PlayerId = PlayerId(2);

const PORTAL: Hex = Hex::ORIGIN;
const PLAIN: Hex = Hex::new(1, 0);
const FOREST: Hex = Hex::new(1, -1);

fn one_to_return() -> Scenario {
    Scenario::one_to_return()
}

// --- Nouvelle partie ---

/// Nouvelle partie d'Un seul reviendra à `count` joueurs, à l'étape Options.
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

fn epic(client: &ClientSession) -> CheckedOption {
    *options(client).epic.expect("la case « Version épique »")
}

fn levels(client: &ClientSession) -> String {
    options(client)
        .city_level
        .expect("le niveau des cités")
        .result
}

/// Le scénario de la partie que le formulaire lancerait.
fn scenario_of(client: &ClientSession) -> Scenario {
    form_config(client.form().expect("formulaire"), 7).scenario
}

// C26 — MKUE p. 22 ; spec 078 : la fiche.
#[test]
fn one_to_return_sheet_is_complete() {
    assert_sheets_complete(&[ScenarioId::OneToReturn]);
    let catalog = french();
    let mut client = launch();
    client.command(Command::ChooseScenario(ScenarioId::OneToReturn));
    let screen = form_screen(&client, &catalog);
    let names: Vec<&str> = screen
        .scenarios
        .iter()
        .map(|choice| choice.name.as_str())
        .collect();
    assert_eq!(
        names[names.len() - 3..],
        ["Coopération totale", "Un seul reviendra", "Bac à sable"]
    );
    let NewGameSheet::Scenario(sheet) = screen.sheet else {
        panic!("fiche du scénario attendue");
    };
    let facts: Vec<&str> = sheet.facts.iter().map(|fact| fact.value.as_str()).collect();
    assert_eq!(
        facts,
        [
            "4 manches (2 jours et 2 nuits) ; 6 en version épique",
            "2 à 4",
            "Compétitif"
        ]
    );
}

// C27 — MKUE p. 22, *Variants* : la case, décochée, et ce qu'elle change aux niveaux.
#[test]
fn epic_option_changes_the_levels() {
    let mut client = options_client(ScenarioId::OneToReturn, 2);
    let sheet = options(&client);
    assert!(sheet.dummy.is_none());
    for (case, name) in [
        (sheet.cooperative_assault, "assaut coopératif"),
        (sheet.interactions, "interactions"),
        (sheet.random_cities, "cités aléatoires"),
        (
            sheet.megapolis.map(|option| Box::new(option.case)),
            "Mégapole",
        ),
    ] {
        assert!(case.is_some(), "{name}");
    }
    let case = epic(&client);
    assert_eq!(case.label, "Version épique");
    assert!(case.help.starts_with("Trois jours et trois nuits"));
    assert!(!case.checked);
    assert_eq!(levels(&client), "Niveaux : 3");
    assert!(!scenario_of(&client).epic_version());

    client.command(case.command);
    assert!(epic(&client).checked);
    assert_eq!(levels(&client), "Niveaux : 4, 4");
    assert!(scenario_of(&client).epic_version());
    // Spec #502, C28 : quatre cités, pas de Mégapole ; à trois joueurs, elle est encore là.
    client.command(Command::SetPlayerCount(3));
    assert!(options(&client).megapolis.is_some());
    client.command(Command::SetPlayerCount(4));
    assert!(options(&client).megapolis.is_none());
    client.command(Command::ToggleEpic);
    assert!(options(&client).megapolis.is_some());

    for other in [ScenarioId::FullConquest, ScenarioId::BlitzCooperation] {
        assert!(options(&options_client(other, 2)).epic.is_none());
    }
}

// C27 — specs #274 et #206 : les deux cases à plusieurs arrivent à la partie.
#[test]
fn one_to_return_form_passes_the_other_options() {
    let mut client = options_client(ScenarioId::OneToReturn, 2);
    let played = scenario_of(&client);
    assert!(played.cooperative_assault_allowed() && played.interactions());
    client.command(Command::ToggleCooperativeAssault);
    client.command(Command::ToggleInteractions);
    let played = scenario_of(&client);
    assert!(!played.cooperative_assault_allowed() && !played.interactions());
    let config = form_config(client.form().expect("formulaire"), 7);
    let again = form_of(&config);
    assert!(!again.cooperative_assault && !again.interactions);
}

// C28
#[test]
fn epic_option_survives_the_form() {
    let mut client = options_client(ScenarioId::OneToReturn, 2);
    client.command(Command::ToggleEpic);
    client.command(Command::ChooseScenario(ScenarioId::FullConquest));
    assert!(!scenario_of(&client).epic_version());
    assert!(options(&client).epic.is_none());
    client.command(Command::ChooseScenario(ScenarioId::OneToReturn));
    assert!(epic(&client).checked);
    // « Nouvelle partie… » depuis cette partie.
    let config = form_config(client.form().expect("formulaire"), 7);
    let form = form_of(&config);
    assert!(form.epic);
    assert_eq!(form_config(&form, 7), config);
}

// C29 — comme les cités aléatoires (spec #438, C17).
#[test]
fn recap_tells_the_epic_version() {
    let mut client = options_client(ScenarioId::OneToReturn, 2);
    let recap = |client: &ClientSession| form_screen(client, &french()).recap;
    let base = "Un seul reviendra · 2 joueurs · assaut coopératif";
    assert_eq!(recap(&client), base);
    client.command(Command::ToggleEpic);
    assert_eq!(recap(&client), format!("{base} · version épique"));
    client.command(Command::ToggleRandomCities);
    assert_eq!(
        recap(&client),
        format!("{base} · version épique · cités aléatoires")
    );
    // Cochée, elle ne se dit pas d'un autre scénario.
    client.command(Command::ChooseScenario(ScenarioId::FullConquest));
    assert!(!recap(&client).contains("version épique"));
}

// --- Partie posée ---

/// La mise en place pour Léa (Arythea), Sam (Tovak) et Zoé (Norowas), les `players` premiers, tous sur le
/// portail.
fn setup(scenario: Scenario, players: usize) -> Vec<Event> {
    let config = GameConfig {
        heroes: [Hero::Arythea, Hero::Tovak, Hero::Norowas][..players].to_vec(),
        player_names: ["Léa", "Sam", "Zoé"][..players]
            .iter()
            .map(|name| name.to_string())
            .collect(),
        ..GameConfig::solo(7, scenario, Hero::Arythea)
    };
    new_game(&config, &mut config.rngs())
}

fn to(player: PlayerId, to: Hex) -> Event {
    Event::HeroMoved {
        player,
        from: PORTAL,
        to,
        cost: 0,
    }
}

/// La manche `round` commence ; `out` éliminés à la fin de la première.
fn rounds(mut events: Vec<Event>, round: u32, out: &[PlayerId]) -> Vec<Event> {
    for next in 2..=round {
        events.push(Event::RoundEnded { round: next - 1 });
        if next == 2 {
            events.extend(out.iter().map(|&player| Event::HeroEliminated { player }));
        }
        events.push(Event::RoundStarted {
            round: next,
            time_of_day: if next % 2 == 0 {
                TimeOfDay::Night
            } else {
                TimeOfDay::Day
            },
        });
    }
    events
}

/// À trois, manche `round`, Léa sur `lea`, Sam ailleurs et Zoé éliminée dès la manche 2.
fn three_at(round: u32, lea: Hex) -> GameSession {
    let mut events = setup(one_to_return(), 3);
    events.extend([to(SAM, FOREST), to(LEA, PLAIN)]);
    let mut events = rounds(events, round, &[ZOE]);
    events.push(Event::HeroMoved {
        player: LEA,
        from: PLAIN,
        to: lea,
        cost: 0,
    });
    session_of_log(events, 3)
}

/// À deux, manche 1 (`round` 1) ou suivante, Léa et Sam sur ces cases.
fn two_at(scenario: Scenario, round: u32, lea: Hex, sam: Hex) -> GameSession {
    let mut events = setup(scenario, 2);
    events.extend([to(LEA, lea), to(SAM, sam)]);
    session_of_log(rounds(events, round, &[]), 2)
}

// --- Pendant la partie ---

// C30
#[test]
fn menu_bar_shows_the_portal() {
    let catalog = french();
    for (session, expected) in [
        (two_at(one_to_return(), 1, PORTAL, PORTAL), "Portail ouvert"),
        (two_at(one_to_return(), 2, PLAIN, FOREST), "Portail : libre"),
        (two_at(one_to_return(), 2, PORTAL, FOREST), "Portail : Léa"),
        (two_at(one_to_return(), 4, PLAIN, PORTAL), "Portail : Sam"),
    ] {
        let bar = bar_of(&session.view(), &catalog);
        assert_eq!(bar.portal.as_deref(), Some(expected));
        assert_eq!(bar.cities_progress, None);
    }
    let blitz = two_at(Scenario::blitz_conquest(), 2, PORTAL, PLAIN);
    let bar = bar_of(&blitz.view(), &catalog);
    assert_eq!((bar.portal, bar.portal_tooltip), (None, None));
    assert!(bar.cities_progress.is_some());
}

// C31
#[test]
fn portal_tooltip_lists_city_levels() {
    let tooltip = |scenario, round| {
        let session = two_at(scenario, round, PLAIN, FOREST);
        bar_of(&session.view(), &french())
            .portal_tooltip
            .expect("une infobulle")
    };
    let levels = |levels| format!("Niveaux des cités, dans l'ordre de révélation : {levels}");
    assert_eq!(
        tooltip(one_to_return(), 1),
        format!(
            "Il se ferme à la fin du premier jour : qui s'y trouve est éliminé.\n{}",
            levels("3")
        )
    );
    assert_eq!(
        tooltip(one_to_return().with_epic_version().with_random_cities(), 2),
        format!(
            "Le héros sur le portail à la fin de la dernière nuit gagne.\n{}\nCouleur des cités tirée au hasard",
            levels("4, 4")
        )
    );
}

fn note(session: &GameSession) -> Option<String> {
    session.screen(&french()).portal_note
}

// C32, L4
#[test]
fn portal_warning_while_standing_on_it() {
    let warning = "Le portail se ferme à la fin du Jour : quittez-le, ou vous êtes éliminé.";
    let session = two_at(one_to_return(), 1, PORTAL, PORTAL);
    assert_eq!(note(&session).as_deref(), Some(warning));
    // Sa figurine seule compte, pas celle de l'autre.
    let (lea, sam) = match session.view().player {
        LEA => (PLAIN, PORTAL),
        _ => (PORTAL, PLAIN),
    };
    assert_eq!(note(&two_at(one_to_return(), 1, lea, sam)), None);
    // Aucun portail ne se ferme ailleurs.
    let blitz = two_at(Scenario::blitz_conquest(), 1, PORTAL, PORTAL);
    assert_eq!(note(&blitz), None);
}

// C33
#[test]
fn last_night_reminds_the_goal() {
    let goal = "Dernière Nuit : soyez sur le portail à la fin pour gagner.";
    let keep = "Vous tenez le portail : gardez-le jusqu'à la fin de la Nuit.";
    let scenario = one_to_return();
    assert_eq!(
        note(&two_at(scenario, 4, PLAIN, FOREST)).as_deref(),
        Some(goal)
    );
    for (lea, sam) in [(PORTAL, PLAIN), (PLAIN, PORTAL)] {
        let session = two_at(scenario, 4, lea, sam);
        let on_portal = session.view().figure == Some(PORTAL);
        assert_eq!(
            note(&session).as_deref(),
            Some(if on_portal { keep } else { goal })
        );
    }
    // Pas avant la dernière manche, la sixième en version épique.
    assert_eq!(note(&two_at(scenario, 3, PORTAL, PLAIN)), None);
    let epic = scenario.with_epic_version();
    assert_eq!(note(&two_at(epic, 4, PLAIN, FOREST)), None);
    assert_eq!(note(&two_at(epic, 6, PLAIN, FOREST)).as_deref(), Some(goal));
    // Ni une fois la partie finie, ni pour un éliminé.
    assert_eq!(note(&finished(one_to_return(), PLAIN, &[])), None);
}

// C30, C33 : entrée sur le portail que Sam occupe, Léa ne le tient pas.
#[test]
fn portal_still_held_by_the_other_hero() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/parties/portail-dispute.json");
    let prepared = GameSession::from_save(&path).expect("partie préparée");
    let mut events: Vec<Event> = prepared
        .runner()
        .log()
        .entries()
        .iter()
        .map(|entry| entry.event.clone())
        .collect();
    events.push(Event::HeroMoved {
        player: LEA,
        from: PLAIN,
        to: PORTAL,
        cost: 0,
    });
    let session = session_of_log(events, 2);
    assert_eq!(session.view().player, LEA);
    assert_eq!(
        note(&session).as_deref(),
        Some("Dernière Nuit : soyez sur le portail à la fin pour gagner.")
    );
    let bar = bar_of(&session.view(), &french());
    assert_eq!(bar.portal.as_deref(), Some("Portail : Sam"));
}

/// Le plateau d'une session, la souris sur le portail.
fn hovered_portal(session: &GameSession) -> BoardScreen {
    let catalog = french();
    let seen = session.view();
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
    let camera = BoardCamera::initial(&seen.map, area);
    let others = board_players(&seen, &catalog);
    let cursor = camera.to_screen(area, hex_center(PORTAL));
    board_screen(
        &BoardInput {
            others: &others,
            ..board_input(&seen, &[], camera, area, Some(cursor))
        },
        &catalog,
    )
}

// C34 — MKUE p. 22, *Special Rules* ; ADR 0009 pour l'image.
#[test]
fn closed_portal_hover_and_image() {
    let (open, closed) = (
        ("Portail en plaine", ImageId::new("site", "portal")),
        (
            "Portail fermé en plaine",
            ImageId::new("site", "portal_closed"),
        ),
    );
    for (scenario, round, (line, image)) in [
        (one_to_return(), 1, open),
        (one_to_return(), 2, closed),
        (Scenario::blitz_conquest(), 2, open),
    ] {
        let board = hovered_portal(&two_at(scenario, round, PLAIN, FOREST));
        assert!(
            board.hover_lines.iter().any(|shown| shown == line),
            "{line} : {:?}",
            board.hover_lines
        );
        let images: Vec<ImageId> = board
            .overlays
            .iter()
            .filter(|overlay| overlay.hex == PORTAL)
            .map(|overlay| overlay.image)
            .collect();
        assert_eq!(images, [image]);
    }
}

fn card_of(session: &GameSession, player: PlayerId) -> TurnOrderCard {
    let section = session.screen(&french()).turn_order.expect("à plusieurs");
    section
        .cards
        .into_iter()
        .find(|card| card.player == Some(player))
        .expect("un encart par joueur")
}

// C35
#[test]
fn eliminated_player_card() {
    let session = three_at(2, PLAIN);
    let card = card_of(&session, ZOE);
    assert_eq!(card.eliminated.as_deref(), Some("Éliminé"));
    assert_eq!(card.title, "Zoé · Norowas");
    for player in [LEA, SAM] {
        assert_eq!(card_of(&session, player).eliminated, None);
    }
    let section = session.screen(&french()).turn_order.expect("à plusieurs");
    let in_ribbon: Vec<_> = section.ribbon().iter().map(|card| card.player).collect();
    assert_eq!(in_ribbon.len(), 2);
    assert!(!in_ribbon.contains(&Some(ZOE)));
    assert!(section.others().iter().any(|card| card.player == Some(ZOE)));
    assert_eq!(
        board_players(&session.view(), &french())
            .iter()
            .find(|other| other.player == ZOE)
            .map(|other| other.figure),
        Some(None)
    );
    assert_eq!(
        note(&session).as_deref(),
        Some("Portail fermé. Hors jeu : Zoé.")
    );
    // La manche 2 seulement, et seulement s'il y a un éliminé.
    assert_eq!(note(&three_at(3, PLAIN)), None);
    assert_eq!(note(&two_at(one_to_return(), 2, PLAIN, FOREST)), None);
}

// C35 : il n'a pas de dernier tour à jouer.
#[test]
fn eliminated_card_has_no_last_turn() {
    let mut events = setup(one_to_return(), 3);
    events.extend([to(LEA, PLAIN), to(SAM, FOREST)]);
    let mut events = rounds(events, 2, &[ZOE]);
    events.push(Event::EndOfRoundAnnounced { player: SAM });
    let session = session_of_log(events, 3);
    assert_eq!(session.view().round_announced_by, Some(SAM));
    let card = card_of(&session, ZOE);
    assert_eq!(card.eliminated.as_deref(), Some("Éliminé"));
    assert_eq!(card.last_turn_played, None);
}

// C35, D2 : le seul survivant voit toujours les autres, et leurs noms.
#[test]
fn last_survivor_still_sees_the_others() {
    let mut events = setup(one_to_return(), 3);
    events.push(to(LEA, PLAIN));
    let session = session_of_log(rounds(events, 2, &[SAM, ZOE]), 3);
    assert_eq!(card_of(&session, LEA).title, "Léa · Arythea");
    assert_eq!(
        card_of(&session, SAM).eliminated.as_deref(),
        Some("Éliminé")
    );
    assert_eq!(
        note(&session).as_deref(),
        Some("Portail fermé. Hors jeu : Sam, Zoé.")
    );
}

/// Léa, seule humaine, éliminée ; deux ordinateurs au Hasard jouent la suite sans pause.
fn watched_by_lea(scenario: Scenario) -> GameSession {
    let mut posed = setup(scenario, 3);
    if let Some(Event::GameStarted { config }) = posed.first_mut() {
        let ai = |seed| {
            Seat::Ai(AiSeat {
                level: AiLevel::Random,
                seed,
            })
        };
        config.seats = vec![Seat::Human, ai(11), ai(12)];
    }
    posed.extend([to(SAM, PLAIN), to(ZOE, FOREST)]);
    let mut log = EventLog::default();
    for event in rounds(posed, 2, &[LEA]) {
        log.push(0, event);
    }
    GameSession::from_log(log, RngPositions::new())
        .expect("journal valide")
        .with_ai_pace(AiPace {
            pause: false,
            ..AiPace::default()
        })
}

// C36 — spec #200, C11.
#[test]
fn eliminated_human_watches_the_computers() {
    let catalog = french();
    let mut session = watched_by_lea(one_to_return());
    let deadline = Instant::now() + Duration::from_secs(50);
    let mut steps = 0;
    while !session.is_finished() {
        assert!(Instant::now() < deadline, "la partie ne finit pas");
        session.advance_play_time(session.ai_hold(), true);
        session.run_frame();
        assert_eq!(session.screen_player(), LEA);
        assert_eq!(session.hand_over(), None);
        assert!(session.legal_actions().is_empty());
        if let Some(decision) = pending_decision(session.runner().state()) {
            assert_ne!(decision.player, LEA);
        }
        // Une image sur vingt suffit : l'écran se calcule sans figurine ni action. Pas la dernière, qui
        // montre le tableau des scores.
        steps += 1;
        if steps % 20 == 0 && !session.is_finished() {
            let screen = session.screen(&catalog);
            assert!(screen.tactic_choice.is_none() && screen.score_window.is_none());
            assert!(
                screen
                    .bottom_buttons
                    .iter()
                    .all(|button| !matches!(button.command, Some(Command::Play(_)))),
                "{:?}",
                screen.bottom_buttons
            );
            assert_eq!(
                card_of(&session, LEA).eliminated.as_deref(),
                Some("Éliminé")
            );
            assert_ne!(
                screen.portal_note.as_deref(),
                Some("Dernière Nuit : soyez sur le portail à la fin pour gagner.")
            );
        }
        std::thread::yield_now();
    }
    let window = session
        .screen(&catalog)
        .score_window
        .expect("fenêtre de fin");
    assert!(
        window
            .lines
            .contains(&"Léa (Arythea) : éliminé à la fin du premier Jour".to_string())
    );
}

// --- Après la partie ---

/// La dernière manche finie à trois : Léa sur `lea`, Sam ailleurs, `out` éliminés.
fn finished(scenario: Scenario, lea: Hex, out: &[PlayerId]) -> GameSession {
    finished_by(scenario, (LEA, PLAIN, lea), out)
}

/// De même, `player` allant à la fin de `from` à `hex`.
fn finished_by(
    scenario: Scenario,
    (player, from, hex): (PlayerId, Hex, Hex),
    out: &[PlayerId],
) -> GameSession {
    let mut events = setup(scenario, 3);
    events.extend([to(SAM, FOREST), to(LEA, PLAIN)]);
    if !out.contains(&ZOE) {
        events.push(to(ZOE, Hex::new(0, -1)));
    }
    // Sam a le plus de points : ils ne comptent pas.
    events.push(Event::FameGained {
        player: SAM,
        fame: 120,
    });
    let mut events = rounds(events, scenario.rounds().into(), out);
    events.extend([
        Event::HeroMoved {
            player,
            from,
            to: hex,
            cost: 0,
        },
        Event::RoundEnded {
            round: scenario.rounds().into(),
        },
        Event::GameEnded {
            reason: GameEndReason::LastRound,
        },
    ]);
    session_of_log(events, 3)
}

/// Les deux joueurs restés sur le portail : tous éliminés à la fin de la manche 1.
fn everyone_out() -> GameSession {
    let mut events = setup(one_to_return(), 2);
    events.extend([
        Event::RoundEnded { round: 1 },
        Event::HeroEliminated { player: LEA },
        Event::HeroEliminated { player: SAM },
        Event::GameEnded {
            reason: GameEndReason::EveryoneEliminated,
        },
    ]);
    session_of_log(events, 2)
}

fn end_window(mut session: GameSession) -> ScoreWindow {
    session.run_frame();
    session
        .screen(&french())
        .score_window
        .expect("fenêtre de fin")
}

// C37 — MKUE p. 22, *The Winner* : ni décompte ni Hauts Faits.
#[test]
fn one_to_return_end_window() {
    let window = end_window(finished(one_to_return(), PORTAL, &[SAM]));
    assert_eq!(window.reason, "La dernière manche est jouée.");
    assert_eq!(window.winner.as_deref(), Some("Victoire de Léa (Arythea)"));
    assert_eq!(
        window.lines,
        [
            "Léa (Arythea) : sur le portail",
            "Zoé (Norowas) : loin du portail",
            "Sam (Tovak) : éliminé à la fin du premier Jour",
        ]
    );
    assert!(window.table.is_none() && window.outcome.is_none());
    assert_eq!((window.total.as_str(), window.no_titles.as_str()), ("", ""));
}

// C37, C39 : le vainqueur d'abord, l'éliminé à la fin, quel que soit l'ordre des joueurs.
#[test]
fn places_list_the_winner_first() {
    let session = finished_by(one_to_return(), (ZOE, Hex::new(0, -1), PORTAL), &[LEA]);
    let (end, row) = end_window_and_score_row(session, &french());
    let places = [
        "Zoé (Norowas) : sur le portail",
        "Sam (Tovak) : loin du portail",
        "Léa (Arythea) : éliminé à la fin du premier Jour",
    ];
    assert_eq!(end.lines, places);
    assert_eq!(row.detail.expect("ligne dépliée").places, places);
}

// C38
#[test]
fn end_window_without_a_winner() {
    let no_winner = Some("Personne sur le portail : pas de vainqueur.");
    let window = end_window(finished(one_to_return(), PLAIN, &[]));
    assert_eq!(window.winner.as_deref(), no_winner);
    assert_eq!(window.reason, "La dernière manche est jouée.");
    assert!(
        window
            .lines
            .iter()
            .all(|line| line.ends_with("loin du portail"))
    );
    let window = end_window(everyone_out());
    assert_eq!(window.winner.as_deref(), no_winner);
    assert_eq!(window.reason, "Tous les héros ont été éliminés.");
    assert_eq!(window.lines.len(), 2);
    // C35 : l'encart de l'éliminé qui regarde n'a pas le liseré du joueur en cours.
    let session = everyone_out();
    assert!(!card_of(&session, LEA).current && !card_of(&session, SAM).current);
}

/// La partie finie `session`, inscrite au fichier des scores.
fn recorded(session: GameSession) -> ScoreRecord {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    session
        .with_scores_dir(Some(dir.path().to_path_buf()))
        .run_frame();
    load(&dir.path().join(SCORES_FILE))
        .expect("fichier des scores")
        .games
        .remove(0)
}

// C39 — spec #307 : la ligne et le détail, sans point.
#[test]
fn scores_of_one_to_return_have_no_points() {
    let catalog = french();
    let score = ScoreColumn::Score as usize;
    let winner = ScoreColumn::Winner as usize;
    let epic = one_to_return().with_epic_version();
    let (end, row) = end_window_and_score_row(finished(epic, PORTAL, &[SAM]), &catalog);
    assert_eq!(
        (row.cells[winner].as_str(), row.cells[score].as_str()),
        ("Léa", "—")
    );
    let detail = row.detail.expect("ligne dépliée");
    assert_eq!(detail.places, end.lines);
    assert_eq!(detail.cities, ["Version épique"]);
    assert!(detail.columns.is_empty() && detail.rows.is_empty() && detail.totals.is_empty());

    let (end, row) = end_window_and_score_row(finished(one_to_return(), PLAIN, &[ZOE]), &catalog);
    assert_eq!(
        (row.cells[winner].as_str(), row.cells[score].as_str()),
        ("—", "—")
    );
    let detail = row.detail.expect("ligne dépliée");
    assert_eq!(detail.places, end.lines);
    assert!(detail.cities.is_empty());
}

// C39 : ce qu'écrit le fichier.
#[test]
fn record_keeps_the_portal_and_the_epic_version() {
    let places = |record: &ScoreRecord| {
        let mut places: Vec<_> = record
            .players
            .iter()
            .map(|player| (player.name.clone(), player.portal, player.rank))
            .collect();
        places.sort_by(|a, b| a.0.cmp(&b.0));
        places
    };
    let line = |name: &str, place, rank| (name.to_string(), Some(place), rank);
    let record = recorded(finished(
        one_to_return().with_epic_version(),
        PORTAL,
        &[SAM],
    ));
    assert!(record.epic_version);
    assert_eq!(record.outcome, None);
    assert_eq!(
        places(&record),
        [
            line("Léa", PortalPlace::OnPortal, 1),
            line("Sam", PortalPlace::Eliminated, 2),
            line("Zoé", PortalPlace::Away, 2),
        ]
    );
    let record = recorded(finished(one_to_return(), PLAIN, &[]));
    assert!(!record.epic_version);
    assert!(
        record
            .players
            .iter()
            .all(|player| player.portal == Some(PortalPlace::Away) && player.rank == 2)
    );
}

// C39 : rangée après les autres dans les deux sens, et écartée par un seuil de score.
#[test]
fn scores_without_points_sort_last() {
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let scores = || Some(dir.path().to_path_buf());
    for session in [
        finished(one_to_return(), PORTAL, &[]),
        finished(Scenario::full_conquest(), PLAIN, &[]),
    ] {
        session.with_scores_dir(scores()).run_frame();
    }
    let mut client = ClientSession::launch(None).with_scores_dir(scores());
    client.command(Command::OpenScores);
    let cells = |client: &ClientSession| -> Vec<String> {
        let window = client.scores_window(&catalog).expect("tableau ouvert");
        window
            .rows
            .iter()
            .map(|row| row.cells[ScoreColumn::Score as usize].clone())
            .collect()
    };
    for _ in 0..2 {
        client.command(Command::SortScores(ScoreColumn::Score));
        let cells = cells(&client);
        assert_eq!(cells.len(), 2);
        assert_ne!(cells[0], "—");
        assert_eq!(cells[1], "—");
    }
    // Les autres colonnes la trient comme les autres : par scénario, elle passe d'un bout à l'autre.
    let mut firsts = Vec::new();
    for _ in 0..2 {
        client.command(Command::SortScores(ScoreColumn::Scenario));
        firsts.push(cells(&client)[0] == "—");
    }
    firsts.sort_unstable();
    assert_eq!(firsts, [false, true]);
    // Sam a plus de 100 points dans les deux parties.
    client.command(Command::FilterScores(ScoreColumn::Score, Some(0)));
    let cells = cells(&client);
    assert_eq!(cells.len(), 1);
    assert_ne!(cells[0], "—");
}

// C40 — spec 081, C28.
#[test]
fn one_to_return_sound_follows_the_winner() {
    for (human_won, expected) in [(true, SoundOutcome::Victory), (false, SoundOutcome::Defeat)] {
        assert_eq!(
            game_outcome(
                Some(ScenarioId::OneToReturn),
                GameEndReason::LastRound,
                human_won
            ),
            expected
        );
    }
    let situation = |session| {
        ClientSession::launch(None)
            .with_game(session)
            .sound_situation()
    };
    let over = |outcome| SoundSituation::GameOver(TimeOfDay::Night, outcome);
    assert_eq!(
        situation(finished(one_to_return(), PORTAL, &[])),
        over(SoundOutcome::Victory)
    );
    assert_eq!(
        situation(finished(one_to_return(), PLAIN, &[])),
        over(SoundOutcome::Defeat)
    );
    // L'ordinateur sur le portail : personne n'a gagné à l'écran.
    let mut events = setup(one_to_return(), 2);
    if let Some(Event::GameStarted { config }) = events.first_mut() {
        config.seats = vec![
            Seat::Human,
            Seat::Ai(AiSeat {
                level: AiLevel::Random,
                seed: 1,
            }),
        ];
    }
    events.push(to(LEA, PLAIN));
    let mut events = rounds(events, 4, &[]);
    events.extend([
        Event::RoundEnded { round: 4 },
        Event::GameEnded {
            reason: GameEndReason::LastRound,
        },
    ]);
    assert_eq!(
        situation(session_of_log(events, 2)),
        over(SoundOutcome::Defeat)
    );
}
