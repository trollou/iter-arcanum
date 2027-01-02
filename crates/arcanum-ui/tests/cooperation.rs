//! Spec #198 (Coopération totale et Coopération éclair) côté affichage : nouvelle partie (C33 à
//! C35), encarts dans l'ordre du tour (C36), retrait de tactique (C37), fenêtre de fin (C38),
//! bandeau de l'annonce du fantôme (C39) et tableau des scores (C32). Parties posées à partir de
//! la mise en place d'une graine fixe, comme `conquetes.rs`.
//!
//! Joueurs des exemples : Léa (Arythea), Sam (Tovak), Max (Goldyx).

mod support;

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;

use support::scenarios::{
    assert_sheets_complete, catalog, end_window_and_score_row, form_screen, french, launch,
    session_of_log,
};

use arcanum_audio::{Outcome as Heard, SoundSituation};
use arcanum_core::Action;
use arcanum_core::{
    DummyHeroChoice, DummyRule, Event, GameConfig, GameEndReason, GameRngs, GameState, Hero, Hex,
    PlayerId, Scenario, ScenarioId, Tactic, TimeOfDay, TurnSeat, apply, decide, legal_actions,
    new_game, pending_decision, view,
};
use arcanum_i18n::Catalog;
use arcanum_persistance::scores::{self, Outcome, SCORES_FILE};
use arcanum_ui::{
    ClientSession, Command, GameScreen, GameSession, NewGameSheet, NewGameStep, ScreenMode,
    ScreenPhase, form_config, game_screen,
};

use Hero::*;

const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);
const MAX: PlayerId = PlayerId(2);

const COOPERATIONS: [ScenarioId; 2] = [ScenarioId::BlitzCooperation, ScenarioId::FullCooperation];

/// Cases hors du plateau de jeu pour les cités, posées par événements : seul leur état compte.
const CITIES: [Hex; 3] = [Hex::new(30, -30), Hex::new(32, -32), Hex::new(34, -34)];

// --- Nouvelle partie (C33 à C35) ---

fn player_count(client: &ClientSession) -> usize {
    client.form().expect("formulaire").players.len()
}

// C33 — MKUE p. 20, *Players: 2 or 3* ; D1, D7 : les deux coopérations après les conquêtes ; 2 ou
// 3 joueurs, les boutons « 1 » et « 4 » grisés.
#[test]
fn cooperation_needs_two_or_three_players() {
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
            "Coopération éclair",
            "Coopération totale",
            "Un seul reviendra",
            "Bac à sable"
        ]
    );
    // Un joueur : la coopération passe à 2.
    assert_eq!(player_count(&client), 1);
    client.command(Command::ChooseScenario(ScenarioId::FullCooperation));
    assert_eq!(player_count(&client), 2);
    client.command(Command::ChooseStep(NewGameStep::Players));
    let players = form_screen(&client, &catalog)
        .players
        .expect("étape Joueurs");
    assert_eq!(
        players.locked.as_deref(),
        Some("Ce scénario se joue à 2 ou 3 joueurs.")
    );
    let enabled: Vec<bool> = players.counts.iter().map(|count| count.enabled).collect();
    assert_eq!(enabled, [false, true, true, false]);
    // Les boutons grisés ne changent rien ; 3 reste permis.
    client.command(Command::SetPlayerCount(1));
    assert_eq!(player_count(&client), 2);
    client.command(Command::SetPlayerCount(4));
    assert_eq!(player_count(&client), 2);
    client.command(Command::SetPlayerCount(3));
    assert_eq!(player_count(&client), 3);
    // Quatre joueurs en Conquête totale : la coopération passe à 3.
    client.command(Command::ChooseScenario(ScenarioId::FullConquest));
    client.command(Command::SetPlayerCount(4));
    assert_eq!(player_count(&client), 4);
    client.command(Command::ChooseScenario(ScenarioId::BlitzCooperation));
    assert_eq!(player_count(&client), 3);
}

// C34 — D5 ; MKUE p. 15, *Dummy Player* : pas de case du fantôme, obligatoire ; son héros « Au
// hasard » ou parmi les héros libres, et la partie lancée le garde.
#[test]
fn cooperation_options_dummy_hero() {
    let catalog = french();
    let mut client = launch();
    client.command(Command::ChooseScenario(ScenarioId::FullCooperation));
    client.command(Command::ChooseStep(NewGameStep::Options));
    let form = client.form().expect("formulaire").clone();
    let taken: Vec<Hero> = form.players.iter().map(|player| player.hero).collect();
    let screen = form_screen(&client, &catalog);
    let NewGameSheet::Options(options) = &screen.sheet else {
        panic!("étape Options attendue");
    };
    let dummy = options.dummy.as_ref().expect("l'option du fantôme");
    assert_eq!(
        dummy.required.as_deref(),
        Some("Ce scénario se joue avec le joueur fantôme.")
    );
    assert!(dummy.hero_enabled);
    let free: Vec<Hero> = Hero::ALL
        .into_iter()
        .filter(|hero| !taken.contains(hero))
        .collect();
    let choices: Vec<DummyHeroChoice> = dummy.heroes.iter().map(|item| item.choice).collect();
    let expected: Vec<DummyHeroChoice> = std::iter::once(DummyHeroChoice::Random)
        .chain(free.iter().copied().map(DummyHeroChoice::Hero))
        .collect();
    assert_eq!(choices, expected);
    // Le héros choisi part dans la partie, avec le fantôme.
    client.command(Command::ChooseDummyHero(DummyHeroChoice::Hero(free[0])));
    let config = form_config(client.form().expect("formulaire"), 7);
    assert_eq!(config.dummy_hero, DummyHeroChoice::Hero(free[0]));
    assert_eq!(config.scenario.dummy(), DummyRule::Standard);
    assert_eq!(config.validate(), Ok(()));
}

// C35 — spec 078 : chaque rubrique de la fiche existe dans les deux langues.
#[test]
fn cooperation_sheets_are_complete() {
    assert_sheets_complete(&COOPERATIONS);
    let catalog = french();
    let mut client = launch();
    client.command(Command::ChooseScenario(ScenarioId::FullCooperation));
    let screen = form_screen(&client, &catalog);
    let NewGameSheet::Scenario(sheet) = &screen.sheet else {
        panic!("fiche du scénario attendue");
    };
    assert_eq!(sheet.name, "Coopération totale");
    assert_eq!(sheet.facts[0].value, "6 manches (3 jours et 3 nuits)");
}

// --- Partie posée ---

fn config(scenario: Scenario, players: usize) -> GameConfig {
    GameConfig {
        heroes: [Arythea, Tovak, Goldyx][..players].to_vec(),
        player_names: ["Léa", "Sam", "Max"][..players]
            .iter()
            .map(|name| name.to_string())
            .collect(),
        seats: Vec::new(),
        ..GameConfig::solo(7, scenario, Arythea)
    }
}

/// Les événements de la mise en place, et l'état qui en sort.
fn setup(scenario: Scenario, players: usize) -> (Vec<Event>, GameState) {
    let config = config(scenario, players);
    let events = new_game(&config, &mut config.rngs());
    let state = events.iter().fold(GameState::default(), apply);
    (events, state)
}

fn picker(state: &GameState) -> PlayerId {
    pending_decision(state).expect("une décision attend").player
}

fn act(state: &GameState, action: &Action) -> GameState {
    decide(state, picker(state), action, &mut GameRngs::new(0))
        .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"))
        .iter()
        .fold(state.clone(), apply)
}

/// `player` prend `tactic` ; Faux départ sans défausser.
fn take(state: &GameState, player: PlayerId, tactic: Tactic) -> GameState {
    assert_eq!(picker(state), player, "{tactic:?}");
    let state = act(state, &Action::ChooseTactic { tactic });
    if tactic == Tactic::Rethink {
        act(&state, &Action::RethinkDiscard { cards: Vec::new() })
    } else {
        state
    }
}

/// C8 de la spec : Coopération totale à 3, le fantôme Planification (4), Léa Lève-tôt (1), Max
/// Faux départ (2), Sam Départ flamboyant (5) ; ordre du tour Léa, Max, fantôme, Sam.
fn ordered() -> GameState {
    let (_, state) = setup(Scenario::full_cooperation(), 3);
    let state = apply(
        state,
        &Event::DummyTacticDrawn {
            tactic: Tactic::Planning,
        },
    );
    let state = take(&state, MAX, Tactic::Rethink);
    let state = take(&state, SAM, Tactic::GreatStart);
    take(&state, LEA, Tactic::EarlyBird)
}

fn screen_of(
    state: &GameState,
    player: PlayerId,
    legal: &[Action],
    catalog: &Catalog,
) -> GameScreen {
    game_screen(
        &view(state, player),
        ScreenPhase::Playing {
            legal_actions: legal,
        },
        &ScreenMode::Normal,
        catalog,
    )
}

// C36 — MKUE p. 4, 3.c ; spec #192, #21 : l'encart du fantôme à sa place dans l'ordre du tour.
#[test]
fn dummy_panel_in_turn_order() {
    let catalog = french();
    let state = ordered();
    assert_eq!(
        view(&state, LEA).turn_seats,
        [
            TurnSeat::Player(LEA),
            TurnSeat::Player(MAX),
            TurnSeat::Dummy,
            TurnSeat::Player(SAM)
        ]
    );
    for player in [LEA, SAM, MAX] {
        let screen = screen_of(&state, player, &[], &catalog);
        let section = screen.turn_order.expect("encarts");
        let seats: Vec<Option<PlayerId>> = section.cards.iter().map(|card| card.player).collect();
        assert_eq!(seats, [Some(LEA), Some(MAX), None, Some(SAM)], "{player:?}");
        assert_eq!(section.cards[2].title, "Joueur fantôme : Norowas");
        // Issue #468 : le fantôme a sa section ; les autres joueurs suivent, dans l'ordre des sièges.
        let others: Vec<_> = section.others().iter().map(|card| card.player).collect();
        let expected: Vec<_> = [LEA, SAM, MAX]
            .into_iter()
            .filter(|&other| other != player)
            .map(Some)
            .collect();
        assert_eq!(others.len(), 2, "{player:?}");
        assert!(expected.iter().all(|other| others.contains(other)));
        assert_eq!(
            section.cards[2].tactic.as_deref(),
            Some("Tactique : 4 Planification")
        );
    }
}

// Issue #269 — spec #192, C19 : dans la grille du choix, la tactique du fantôme porte « Prise par le
// joueur fantôme », comme celle d'un joueur porte « Prise par Sam ».
#[test]
fn dummy_tactic_says_who_took_it() {
    let (_, state) = setup(Scenario::full_cooperation(), 3);
    let state = apply(
        state,
        &Event::DummyTacticDrawn {
            tactic: Tactic::Planning,
        },
    );
    let state = take(&state, MAX, Tactic::Rethink);
    for (language, expected) in [
        ("fr", "Prise par le joueur fantôme"),
        ("en", "Taken by the dummy player"),
    ] {
        let screen = screen_of(
            &state,
            picker(&state),
            &legal_actions(&state, picker(&state)),
            &catalog(language),
        );
        let window = screen.tactic_choice.expect("choix de la tactique");
        let taken: Vec<(Tactic, Option<&str>)> = window
            .slots
            .iter()
            .flatten()
            .map(|card| (card.tactic, card.taken_by.as_deref()))
            .collect();
        assert!(
            taken.contains(&(Tactic::Planning, Some(expected))),
            "{language}"
        );
        assert!(
            taken.contains(&(
                Tactic::Rethink,
                Some(&format!(
                    "{} Max",
                    if language == "fr" {
                        "Prise par"
                    } else {
                        "Taken by"
                    }
                ))
            )),
            "{language}"
        );
    }
}

// C37 — MKUE p. 20, *Special Rules* ; D3 : à la fin du jour, le bandeau et la grille ; seules les
// tactiques des joueurs se cliquent, et un clic retire et ouvre la manche suivante.
#[test]
fn team_removal_screen() {
    let catalog = french();
    let (_, state) = setup(Scenario::blitz_cooperation(), 2);
    let dummy = state
        .dummy()
        .and_then(|dummy| dummy.tactic())
        .expect("tactique du fantôme");
    // Les deux joueurs prennent les deux premières tactiques libres.
    let mut state = state;
    let mut chosen = Vec::new();
    while !view(&state, LEA).tactic_choice.is_empty() || !view(&state, SAM).tactic_choice.is_empty()
    {
        let player = picker(&state);
        let tactic = legal_actions(&state, player)
            .into_iter()
            .find_map(|action| match action {
                Action::ChooseTactic { tactic } if tactic != Tactic::Rethink => Some(tactic),
                _ => None,
            })
            .expect("une tactique à prendre");
        chosen.push(tactic);
        state = take(&state, player, tactic);
    }
    let state = apply(state, &Event::RoundEnded { round: 1 });
    let remover = picker(&state);
    let legal = legal_actions(&state, remover);
    let window = screen_of(&state, remover, &legal, &catalog)
        .tactic_choice
        .expect("la grille du retrait");
    assert_eq!(
        window.title,
        "Fin du jour : retirez de la partie une des tactiques prises par les joueurs. Celle du \
         joueur fantôme reste."
    );
    assert_eq!(window.take, None);
    let mut clickable = Vec::new();
    for card in window.slots.iter().flatten() {
        if let Some(command) = card.select {
            clickable.push(card.tactic);
            let Command::Play(index) = command else {
                panic!("un clic joue l'action : {command:?}");
            };
            assert_eq!(
                legal[index],
                Action::RemoveTactic {
                    tactic: card.tactic
                }
            );
        }
    }
    chosen.sort();
    clickable.sort();
    assert_eq!(clickable, chosen);
    assert!(!clickable.contains(&dummy));
    // Le clic retire, et la manche 2 (Nuit) commence.
    let Some(Command::Play(index)) = window.slots.iter().flatten().find_map(|card| card.select)
    else {
        panic!("une tactique à retirer");
    };
    let state = act(&state, &legal[index]);
    assert_eq!(state.round(), 2);
    assert_eq!(state.time_of_day(), TimeOfDay::Night);
    assert_eq!(state.removed_tactics().len(), 1);
}

// C39 — MKUE p. 15 : le fantôme annonce la fin de la manche ; chaque joueur, à son tour, lit
// l'annonce dans la section du fantôme.
#[test]
fn dummy_announcement_banner_in_multiplayer() {
    let catalog = french();
    let state = apply(ordered(), &Event::DummyAnnouncedEndOfRound);
    for player in [LEA, MAX, SAM] {
        let screen = screen_of(&state, player, &[], &catalog);
        assert_eq!(
            screen.dummy.and_then(|dummy| dummy.announced).as_deref(),
            Some("A annoncé la fin de la manche : c'est votre dernier tour."),
            "{player:?}"
        );
    }
}

// --- Fin de partie (C38, C32) ---

/// L'exemple C25 de la spec : Coopération totale à 2 ; Léa 40 Gloire, Sam 33 ; Le Savant Léa 6,
/// Sam 9 ; La Victime Léa 2 Blessures, Sam 4 ; les cités de `leaders` conquises ; deck du
/// fantôme à 5 cartes ; fin à la manche 5 pour `reason`, fin de manche non annoncée.
fn team_game(leaders: &[PlayerId], reason: GameEndReason) -> GameSession {
    let (mut events, state) = setup(Scenario::full_cooperation(), 2);
    let deck = state.dummy().expect("un fantôme").deck()[5..].to_vec();
    events.extend([
        Event::FameGained {
            player: LEA,
            fame: 40,
        },
        Event::FameGained {
            player: SAM,
            fame: 33,
        },
        arene::deck_with(&state, LEA, 6, 2),
        arene::deck_with(&state, SAM, 9, 4),
        Event::DummyTurnPlayed { cards: deck },
    ]);
    for (&hex, &leader) in CITIES.iter().zip(leaders) {
        events.extend(arene::leader_city(hex, leader));
    }
    events.push(Event::RoundStarted {
        round: 5,
        time_of_day: TimeOfDay::Day,
    });
    events.push(Event::GameEnded { reason });
    session_of_log(events, 2)
}

fn accomplished() -> GameSession {
    team_game(&[LEA, LEA, SAM], GameEndReason::AllCitiesConquered)
}

// Issue #534 — MKUE p. 20, *Scoring* : la mission accomplie fait sonner la victoire, l'échec la
// défaite.
#[test]
fn team_result_is_heard() {
    for (session, expected) in [
        (accomplished(), Heard::Victory),
        (
            team_game(&[LEA, SAM], GameEndReason::LastRound),
            Heard::Defeat,
        ),
    ] {
        let client = ClientSession::launch(None).with_game(session);
        let SoundSituation::GameOver(_, outcome) = client.sound_situation() else {
            panic!("partie finie");
        };
        assert_eq!(outcome, expected);
    }
}

// C38 — MKUE p. 20, *Scoring* ; carte de score : le tableau par joueur et la colonne Équipe, les
// lignes de conquête, le total d'équipe et la victoire de l'équipe.
#[test]
fn final_window_shows_team_score() {
    let catalog = french();
    let mut session = accomplished();
    session.run_frame();
    let window = session
        .screen(&catalog)
        .score_window
        .expect("fenêtre de fin");
    assert_eq!(window.outcome.as_deref(), Some("Victoire de l'équipe !"));
    assert_eq!(window.winner, None);
    let table = window.table.expect("tableau par joueur");
    assert_eq!(table.columns, ["Léa (Arythea)", "Sam (Tovak)", "Équipe"]);
    let rows: Vec<(&str, Vec<&str>)> = table
        .rows
        .iter()
        .map(|row| {
            (
                row.label.as_str(),
                row.cells.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("Gloire", vec!["40", "33", "33 (Sam)"]),
            ("Le Savant", vec!["6", "9", "9 (Sam)"]),
            ("Le Collectionneur", vec!["0", "0", "0 (Léa)"]),
            ("Le Commandant", vec!["0", "0", "0 (Léa)"]),
            ("Le Conquérant", vec!["0", "0", "0 (Léa)"]),
            ("L'Aventurier", vec!["0", "0", "0 (Léa)"]),
            ("La Victime", vec!["-4", "-8", "-8 (Sam)"]),
        ]
    );
    assert_eq!(
        window.lines,
        [
            "Gloire de base (la plus faible, Sam) : 33",
            "Cités conquises (3) : 30",
            "Toutes les cités conquises : 15",
            "Chaque joueur Seigneur d'une cité : 10",
            "Manches non jouées (1) : 30",
            "Deck du joueur fantôme (5 carte(s)) : 5",
            "Fin de manche non annoncée : 5",
        ]
    );
    assert_eq!(window.total, "Score final : 129");
    assert_eq!(
        window.no_titles,
        "Coopération : pas de bonus de titre ; pour chaque Haut Fait, seul le meilleur compte."
    );
}

// C38 — D4 : mission échouée, l'échec au-dessus du tableau.
#[test]
fn final_window_shows_team_failure() {
    let catalog = french();
    let mut session = team_game(&[LEA, SAM], GameEndReason::LastRound);
    session.run_frame();
    let window = session
        .screen(&catalog)
        .score_window
        .expect("fenêtre de fin");
    assert_eq!(
        window.outcome.as_deref(),
        Some("Mission échouée : des cités restent à conquérir.")
    );
    assert_eq!(window.winner, None);
}

// C32 — spec #74 : une ligne par joueur, place 1, le total d'équipe, l'issue et le héros du
// fantôme.
#[test]
fn cooperation_score_record() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = accomplished().with_scores_dir(Some(dir.path().to_path_buf()));
    session.run_frame();
    let dummy = session.view().dummy.expect("le fantôme").hero;
    let games = scores::load(&dir.path().join(SCORES_FILE))
        .expect("fichier des scores")
        .games;
    assert_eq!(games.len(), 1);
    let record = &games[0];
    assert_eq!(record.scenario, ScenarioId::FullCooperation);
    assert_eq!(record.outcome, Some(Outcome::Accomplished));
    assert_eq!(record.dummy_hero, Some(dummy));
    let lines: Vec<(String, Hero, u32, i64)> = record
        .players
        .iter()
        .map(|line| (line.name.clone(), line.hero, line.rank, line.total))
        .collect();
    assert_eq!(
        lines,
        [
            ("Léa".to_string(), Arythea, 1, 129),
            ("Sam".to_string(), Tovak, 1, 129),
        ]
    );
}

// Spec #307, C2 : le score d'équipe et les numéros des joueurs sont inscrits.
#[test]
fn record_keeps_team_score() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = accomplished().with_scores_dir(Some(dir.path().to_path_buf()));
    session.run_frame();
    let standings = session.view().final_scores.expect("décompte");
    let games = scores::load(&dir.path().join(SCORES_FILE))
        .expect("fichier des scores")
        .games;
    assert!(standings.team.is_some());
    assert_eq!(games[0].team, standings.team);
    let players: Vec<Option<PlayerId>> = games[0].players.iter().map(|p| p.player).collect();
    assert_eq!(players, [Some(LEA), Some(SAM)]);
}

// Spec #307, C11 — MKUE p. 20, *Scoring* : le détail d'une coopération a les valeurs de sa fenêtre
// de fin, la colonne Équipe et le bloc « Conquête ».
#[test]
fn cooperative_detail_matches_end_window() {
    let catalog = french();
    let (end, row) = end_window_and_score_row(accomplished(), &catalog);
    let table = end.table.expect("tableau par joueur");
    let detail = row.detail.expect("ligne dépliée");
    let names: Vec<&str> = detail.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Léa", "Sam", "Équipe"]);
    assert!(detail.columns.iter().all(|column| column.rank.is_none()));
    let winners: Vec<bool> = detail.columns.iter().map(|c| c.winner).collect();
    assert_eq!(winners, [false, false, true]);
    assert_eq!(detail.rows.len(), table.rows.len());
    for (row, end) in detail.rows.iter().zip(&table.rows) {
        assert_eq!(row.label, end.label);
        let cells: Vec<String> = row
            .cells
            .iter()
            .map(|cell| match &cell.note {
                Some(player) => format!("{} ({player})", cell.points),
                None => cell.points.clone(),
            })
            .collect();
        assert_eq!(cells, end.cells, "{}", row.label);
    }
    // Les lignes de conquête suivent la « Gloire de base » de la fenêtre de fin.
    let conquest = detail.conquest.expect("bloc Conquête");
    assert_eq!(conquest.title, "Conquête");
    let lines: Vec<String> = conquest
        .lines
        .iter()
        .map(|(label, points)| format!("{label} : {points}"))
        .collect();
    assert_eq!(lines, end.lines[1..]);
    assert_eq!(detail.totals, ["", "", "129"]);
    assert_eq!(end.total, format!("{} : 129", detail.total_label));
    assert!(
        detail
            .dummy
            .is_some_and(|dummy| dummy.starts_with("Joueur fantôme : "))
    );

    // Mission échouée : l'équipe n'est pas marquée.
    let failed = team_game(&[LEA, SAM], GameEndReason::LastRound);
    let (_, row) = end_window_and_score_row(failed, &catalog);
    let detail = row.detail.expect("ligne dépliée");
    assert!(detail.columns.iter().all(|column| !column.winner));
}
