//! Spec #192 : écran partagé : nouvelle partie (C6 à C11, L1 à L4), écran de partie, fin de partie
//! et session (C5, C16 à C18, C20, C22, L5, L6). Une
//! partie à 2 ou 3 joueurs construite comme `GameSession::new` (graine fixe), ou rejouée d'un
//! journal posé pour la fin de partie.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use arcanum_audio::{AudioCommand, AudioDirector, Cue, Landscape, SoundSituation};
use arcanum_core::RoundOrder;
use arcanum_core::ScenarioId;
use arcanum_core::{
    Action, CardPlay, DummyRule, Event, EventLog, GameConfig, GameEndReason, GameRunner, Hero, Hex,
    PlayerEvent, PlayerId, RngPositions, Scenario, SidewaysEffect, Tactic, TimeOfDay, new_game,
    view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::scores::{self, SCORES_FILE};
use arcanum_ui::{
    BoardCamera, BoardInput, BoardPlayer, BoardScreen, ClientSession, Command, GameScreen,
    GameSession, KEY_BINDINGS, NewGameContext, NewGameForm, NewGameScreen, NewGameSheet,
    NewGameStep, OverlayKind, PlayerEntry, ScreenMode, ScreenPhase, Shortcut, TurnOrderSection,
    board_players, board_screen, flag_image, form_config, game_screen, hero_figure_image,
    hex_center, human_player, new_game_screen, repository_assets_dir,
};
use eframe::egui::{Rect, pos2, vec2};
use std::collections::BTreeSet;

use Hero::*;
use support::{first_reconnaissance_config, play, started_session};

const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);
const MAX: PlayerId = PlayerId(2);

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn config(names: &[&str], heroes: &[Hero]) -> GameConfig {
    GameConfig {
        heroes: heroes.to_vec(),
        player_names: names.iter().map(|name| name.to_string()).collect(),
        seats: Vec::new(),
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Arythea)
    }
}

/// Léa (Arythea) et Sam (Tovak), juste après la mise en place : Sam, dernier choisi, prend sa
/// tactique le premier (MKUE p. 4, 3.a).
fn two_players() -> GameSession {
    let mut session = GameSession::new(config(&["Léa", "Sam"], &[Arythea, Tovak]));
    session.run_frame();
    session
}

fn reveal(session: &mut GameSession) {
    session.command(Command::RevealHand);
    session.run_frame();
}

/// Le joueur de l'écran demande sa main et prend `tactic`.
fn take(session: &mut GameSession, tactic: Tactic) {
    reveal(session);
    play(session, &Action::ChooseTactic { tactic });
}

/// Sam prend Lève-tôt (1), Léa Planification (4) : Sam joue le premier, derrière son bandeau.
fn in_play() -> GameSession {
    let mut session = two_players();
    take(&mut session, Tactic::EarlyBird);
    take(&mut session, Tactic::Planning);
    session
}

fn legal(session: &GameSession, wanted: impl Fn(&Action) -> bool) -> Option<Action> {
    session
        .legal_actions()
        .into_iter()
        .find(|action| wanted(action))
}

fn sideways(session: &GameSession, effect: SidewaysEffect) -> Option<Action> {
    legal(
        session,
        |action| matches!(action, Action::PlayCard { play: CardPlay::Sideways(e), .. } if *e == effect),
    )
}

/// Le joueur de l'écran finit son tour, après des cartes jouées de côté s'il le faut.
fn end_turn(session: &mut GameSession) {
    for _ in 0..6 {
        if let Some(end) = legal(session, |action| matches!(action, Action::EndTurn { .. })) {
            play(session, &end);
            return;
        }
        let card = sideways(session, SidewaysEffect::Move).expect("une carte à jouer de côté");
        play(session, &card);
    }
    panic!("fin du tour introuvable");
}

// C17 — MKUE p. 3, *Player's hand* : au passage à Sam, sa main reste cachée ; aucune action de
// jeu, ni retour en arrière (L6), ni touche de jeu n'agit.
#[test]
fn hand_hidden_until_revealed() {
    let catalog = french();
    let mut session = in_play();
    assert_eq!(session.screen_player(), SAM);
    assert_eq!(session.hand_over(), Some(SAM));
    let screen = session.screen(&catalog);
    let hand_over = screen.hand_over.expect("bandeau de passage");
    assert_eq!(hand_over.player, SAM);
    assert_eq!(hand_over.hero, Some(Tovak));
    assert_eq!(hand_over.title, "Sam, à vous de jouer");
    assert_eq!(hand_over.reveal.label, "Voir ma main");
    assert_eq!(hand_over.reveal.command, Command::RevealHand);
    // Issue #421 : ni compte ni limite tant que la main est cachée.
    assert_eq!(screen.hand_title, "Main");
    assert_eq!(screen.hand_tooltip, "");
    assert!(screen.hand.is_empty(), "main cachée");
    assert!(session.legal_actions().is_empty());
    let len = session.runner().log().len();
    session.command(Command::Play(0));
    session.command(Command::Undo);
    session.shortcut(Shortcut::EndTurn);
    session.shortcut(Shortcut::Undo);
    session.run_frame();
    assert_eq!(session.runner().log().len(), len, "rien n'a été joué");
    assert_eq!(session.hand_over(), Some(SAM));
}

// C18 : « Voir ma main » (ou Entrée) montre la main ; Sam rejoue après Au bon moment sans
// nouveau bandeau (spec #191, C10).
#[test]
fn reveal_shows_hand_once_per_player() {
    let catalog = french();
    let mut session = two_players();
    take(&mut session, Tactic::TheRightMoment);
    take(&mut session, Tactic::EarlyBird);
    // Léa a demandé sa main la dernière : son tour s'ouvre sans bandeau.
    assert_eq!(session.screen_player(), LEA);
    assert_eq!(session.hand_over(), None);
    end_turn(&mut session);
    assert_eq!(session.hand_over(), Some(SAM));
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
    assert_eq!(session.hand_over(), None);
    let screen = session.screen(&catalog);
    assert!(screen.hand_over.is_none());
    assert!(!screen.hand.is_empty(), "la main de Sam s'affiche");
    assert!(
        !session.legal_actions().is_empty(),
        "les actions reprennent"
    );
    play(&mut session, &Action::AnnounceRightMoment);
    end_turn(&mut session);
    assert_eq!(session.screen_player(), SAM, "tour de plus");
    assert_eq!(session.hand_over(), None, "pas de nouveau bandeau");
}

// C16 : l'écran montre la vue du joueur dont c'est le tour, et ses actions passent par lui.
#[test]
fn screen_follows_current_player() {
    let mut session = in_play();
    reveal(&mut session);
    assert_eq!(session.view().player, SAM);
    end_turn(&mut session);
    assert_eq!(session.screen_player(), LEA);
    let lea = view(session.runner().state(), LEA);
    assert_eq!(session.view().player, LEA);
    assert_eq!(session.view().hand, lea.hand);
    reveal(&mut session);
    let card = sideways(&session, SidewaysEffect::Move).expect("une carte de Léa");
    play(&mut session, &card);
    assert_eq!(
        view(session.runner().state(), LEA).play_area.len(),
        1,
        "jouée par Léa"
    );
}

// C20 : une partie à plusieurs chargée s'ouvre sur le bandeau du joueur de l'écran.
#[test]
fn loaded_multiplayer_game_opens_on_hand_over() {
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = in_play().with_saves_dir(Some(dir.path().to_path_buf()));
    reveal(&mut session);
    assert_eq!(session.hand_over(), None);
    session.command(Command::Save);
    let mut loaded = GameSession::from_save(&only_save(dir.path())).expect("partie chargée");
    loaded.run_frame();
    assert_eq!(loaded.screen_player(), SAM);
    assert_eq!(loaded.hand_over(), Some(SAM));
    assert!(loaded.screen(&catalog).hand.is_empty());
}

/// La sauvegarde de « Sauvegarder », sans la sauvegarde automatique.
fn only_save(dir: &Path) -> PathBuf {
    let saves: Vec<PathBuf> = fs::read_dir(dir)
        .expect("dossier des sauvegardes")
        .map(|entry| entry.expect("entrée").path())
        .filter(|path| path.file_stem().is_some_and(|stem| stem != "auto"))
        .collect();
    assert_eq!(saves.len(), 1, "une sauvegarde : {saves:?}");
    saves[0].clone()
}

// C20 : le solo n'a jamais de bandeau, ni en jouant ni chargé.
#[test]
fn solo_never_hands_over() {
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = started_session(first_reconnaissance_config(3))
        .with_saves_dir(Some(dir.path().to_path_buf()));
    assert_eq!(session.screen_player(), PlayerId::SOLO);
    assert_eq!(session.hand_over(), None);
    end_turn(&mut session);
    assert_eq!(session.hand_over(), None);
    session.command(Command::Save);
    let mut loaded = GameSession::from_save(&only_save(dir.path())).expect("partie chargée");
    loaded.run_frame();
    assert_eq!(loaded.hand_over(), None);
    assert!(!loaded.screen(&catalog).hand.is_empty());
}

/// Une partie à trois finie, posée par événements : Léa et Sam 10 de Gloire, Max 4 ; le dernier
/// tour est celui de Max.
fn finished_three() -> GameSession {
    let config = config(&["Léa", "Sam", "Max"], &[Arythea, Tovak, Goldyx]);
    let mut events = new_game(&config, &mut config.rngs());
    for (player, fame) in [(LEA, 10), (SAM, 10), (MAX, 4)] {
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

/// Une partie de `players` joueurs rejouée d'événements posés.
fn session_of_log(events: Vec<Event>, players: usize) -> GameSession {
    let mut log = EventLog::default();
    for event in events {
        log.push(0, event);
    }
    let (seats, humans): (Vec<_>, Vec<_>) = (0..players)
        .map(|_| {
            let (player, human) = human_player();
            (Box::new(player) as Box<dyn arcanum_core::Player>, human)
        })
        .unzip();
    let runner = GameRunner::resume(log, RngPositions::new(), seats).expect("journal valide");
    GameSession::with_runner_players(runner, humans)
}

/// Spec #197 (C35), bug #276 : Sam, invité d'un assaut coopératif, passe son tour ; l'annonce
/// dit « assaut coopératif », pas « défense complète ».
#[test]
fn skipped_turn_names_cooperative_assault() {
    let config = config(&["Léa", "Sam"], &[Arythea, Tovak]);
    let mut events = new_game(&config, &mut config.rngs());
    events.extend([
        Event::TurnStarted {
            player: LEA,
            turn: 1,
        },
        Event::CooperativeAssaultProposed {
            initiator: LEA,
            city: Hex::new(0, 0),
            shares: vec![(LEA, 1), (SAM, 1)],
        },
        Event::CooperativeAssaultAnswered {
            player: SAM,
            accept: true,
        },
        Event::RoundOrderTokenFlipped { player: SAM },
        Event::TurnEnded { player: LEA },
        Event::RoundOrderTokenFlippedBack { player: SAM },
        Event::TurnStarted {
            player: LEA,
            turn: 2,
        },
    ]);
    let session = session_of_log(events, 2);
    assert_eq!(
        session
            .screen(&french())
            .turn_order
            .and_then(|section| section.skipped)
            .as_deref(),
        Some("Sam passe son tour (assaut coopératif)")
    );
}

// C5 — MKUE p. 15, p. 18 : une ligne par joueur, avec son nom, son héros, son total et sa place ;
// deux ex æquo en tête ont la place 1, le suivant la place 3.
#[test]
fn multiplayer_game_recorded_with_ranks() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = finished_three().with_scores_dir(Some(dir.path().to_path_buf()));
    session.run_frame();
    let standings = session.view().final_scores.expect("décompte à trois");
    let games = scores::load(&dir.path().join(SCORES_FILE))
        .expect("fichier des scores")
        .games;
    assert_eq!(games.len(), 1);
    let record = &games[0];
    assert_eq!(record.dummy_hero, None);
    let mut lines: Vec<(String, Hero, u32)> = record
        .players
        .iter()
        .map(|line| (line.name.clone(), line.hero, line.rank))
        .collect();
    lines.sort_by_key(|(_, _, rank)| *rank);
    assert_eq!(
        lines,
        [
            ("Léa".to_string(), Arythea, 1),
            ("Sam".to_string(), Tovak, 1),
            ("Max".to_string(), Goldyx, 3),
        ]
    );
    for standing in &standings.players {
        let hero = session.runner().state().hero(standing.player);
        let line = record
            .players
            .iter()
            .find(|line| Some(line.hero) == hero)
            .expect("ligne du joueur");
        assert_eq!(line.total, standing.total);
        assert_eq!(line.score, standing.score);
    }
}

// L5 : partie finie, pas de bandeau ; l'écran reste sur le dernier joueur.
#[test]
fn finished_game_has_no_hand_over() {
    let mut session = finished_three();
    session.run_frame();
    assert_eq!(session.hand_over(), None);
    assert_eq!(session.screen_player(), MAX);
    assert_eq!(session.view().player, MAX);
}

fn cues(commands: &[AudioCommand]) -> Vec<Cue> {
    commands
        .iter()
        .filter_map(|command| match *command {
            AudioCommand::Cue { cue, .. } => Some(cue),
            _ => None,
        })
        .collect()
}

fn moved(player: PlayerId) -> PlayerEvent {
    PlayerEvent::HeroMoved {
        player,
        from: Hex::ORIGIN,
        to: Hex::new(1, 0),
        cost: 2,
    }
}

// C22 : les sons suivent le joueur de l'écran au lieu de `PlayerId::SOLO`.
#[test]
fn cues_follow_screen_player() {
    let situation = SoundSituation::Exploration(TimeOfDay::Day, Some(Landscape::Open));
    let mut director = AudioDirector::new(Duration::from_millis(150));
    director.update(situation, &[]);
    director.set_listener(SAM);
    assert_eq!(
        cues(&director.update(situation, &[moved(SAM)])),
        // Deux bruits de pas par case (spec #523, C13).
        [Cue::Footstep, Cue::Footstep]
    );
    assert!(cues(&director.update(situation, &[moved(LEA)])).is_empty());
}

// C22 : le trajet animé de la figurine suit le joueur de l'écran.
#[test]
fn walk_follows_screen_player() {
    let mut session = in_play();
    reveal(&mut session);
    let start = session.view().figure.expect("figurine de Sam");
    let mut step = None;
    for _ in 0..3 {
        step = legal(&session, |action| matches!(action, Action::MoveHero { .. }));
        if step.is_some() {
            break;
        }
        let card = sideways(&session, SidewaysEffect::Move).expect("une carte de Sam");
        play(&mut session, &card);
    }
    let step = step.expect("un pas possible");
    let Action::MoveHero { to } = step else {
        unreachable!()
    };
    play(&mut session, &step);
    let (_, path) = session.last_walk().expect("trajet de Sam");
    assert_eq!(path, [start, to]);
}

// --- Nouvelle partie (C6 à C11, L1, L2, L4) ---

/// L'écran de lancement, tutoriel décoché (spec #156 : coché, il impose un joueur).
fn launch() -> ClientSession {
    let mut client = ClientSession::launch(None).with_seed_source(|| 7);
    client.command(Command::ToggleTutorial);
    client
}

fn form_screen(client: &ClientSession, catalog: &Catalog) -> NewGameScreen {
    client
        .new_game_screen(catalog)
        .expect("écran de nouvelle partie")
}

fn heroes_of(client: &ClientSession) -> Vec<Hero> {
    let form = client.form().expect("formulaire");
    form.players.iter().map(|player| player.hero).collect()
}

/// Léa (Arythea) et Sam, qui a pris Tovak, à l'étape Héros, Léa sélectionnée.
fn lea_and_sam() -> ClientSession {
    let mut client = launch();
    client.command(Command::SetPlayerCount(2));
    client.set_player_name(0, "Léa");
    client.set_player_name(1, "Sam");
    client.command(Command::ChooseStep(NewGameStep::Hero));
    client.command(Command::SelectPlayer(1));
    client.command(Command::ChooseHero(Tovak));
    client.command(Command::SelectPlayer(0));
    client
}

fn form_with(names: &[&str], heroes: &[Hero]) -> NewGameForm {
    NewGameForm {
        players: names
            .iter()
            .zip(heroes)
            .map(|(name, hero)| PlayerEntry {
                name: name.to_string(),
                ..PlayerEntry::new(*hero)
            })
            .collect(),
        tutorial: false,
        ..NewGameForm::default()
    }
}

fn launch_context() -> NewGameContext {
    NewGameContext::Launch { autosave: None }
}

// C6 (D4) : Scénario, Joueurs, Héros, Options ; « Suivant » aux deux premières étapes.
#[test]
fn steps_include_players() {
    let catalog = french();
    let mut client = launch();
    let screen = form_screen(&client, &catalog);
    let labels: Vec<&str> = screen.steps.iter().map(|tab| tab.label.as_str()).collect();
    assert_eq!(labels, ["Scénario", "Joueurs", "Héros", "Options"]);
    let next = screen.next.expect("Suivant");
    assert_eq!(next.label, "Suivant : les joueurs");
    assert_eq!(next.command, Command::ChooseStep(NewGameStep::Players));
    client.command(next.command);
    let screen = form_screen(&client, &catalog);
    assert_eq!(screen.step, NewGameStep::Players);
    assert_eq!(screen.list_title, "Joueurs");
    let active: Vec<bool> = screen.steps.iter().map(|tab| tab.active).collect();
    assert_eq!(active, [false, true, false, false]);
    let next = screen.next.expect("Suivant");
    assert_eq!(next.label, "Suivant : choisir le héros");
    assert_eq!(next.command, Command::ChooseStep(NewGameStep::Hero));
    for step in [NewGameStep::Hero, NewGameStep::Options] {
        client.command(Command::ChooseStep(step));
        assert_eq!(form_screen(&client, &catalog).next, None, "{step:?}");
    }
    // ← / → passent par l'étape Joueurs.
    client.shortcut(Shortcut::PreviousStep);
    client.shortcut(Shortcut::PreviousStep);
    assert_eq!(form_screen(&client, &catalog).step, NewGameStep::Players);
    client.shortcut(Shortcut::NextStep);
    assert_eq!(form_screen(&client, &catalog).step, NewGameStep::Hero);
}

// C7 : un joueur, nom vide en indication « Joueur 1 », Arythea.
#[test]
fn players_step_defaults_to_one() {
    let catalog = french();
    let mut client = launch();
    assert_eq!(heroes_of(&client), [Arythea]);
    client.command(Command::ChooseStep(NewGameStep::Players));
    let players = form_screen(&client, &catalog)
        .players
        .expect("étape Joueurs");
    assert_eq!(players.count_label, "Nombre de joueurs");
    let counts: Vec<(&str, bool, bool)> = players
        .counts
        .iter()
        .map(|count| (count.label.as_str(), count.selected, count.enabled))
        .collect();
    assert_eq!(
        counts,
        [
            ("1", true, true),
            ("2", false, true),
            ("3", false, true),
            ("4", false, true)
        ]
    );
    assert_eq!(players.counts[2].command, Command::SetPlayerCount(3));
    assert_eq!(players.locked, None);
    let rows: Vec<(&str, &str, &str)> = players
        .rows
        .iter()
        .map(|row| (row.label.as_str(), row.hint.as_str(), row.name.as_str()))
        .collect();
    assert_eq!(rows, [("Nom du joueur 1", "Joueur 1", "")]);
}

// C8 : une ligne ajoutée prend le premier héros libre de `Hero::ALL` ; moins de joueurs retire
// la dernière ligne.
#[test]
fn player_count_adds_free_heroes() {
    let mut client = launch();
    // `Hero::ALL` : Arythea, Goldyx, Norowas, Tovak.
    client.command(Command::SetPlayerCount(3));
    assert_eq!(heroes_of(&client), [Arythea, Goldyx, Norowas]);
    client.command(Command::SetPlayerCount(2));
    assert_eq!(heroes_of(&client), [Arythea, Goldyx]);
    client.command(Command::SetPlayerCount(1));
    client.command(Command::ChooseHero(Goldyx));
    client.command(Command::SetPlayerCount(4));
    assert_eq!(heroes_of(&client), [Goldyx, Arythea, Norowas, Tovak]);
    client.command(Command::SetPlayerCount(5));
    assert_eq!(heroes_of(&client).len(), 4, "4 joueurs au plus");
}

// C9 : une pastille par joueur, la sélectionnée reçoit le héros cliqué ; le héros d'un autre
// propose l'échange, « Échanger avec Sam » (issue #364). Touches 1 à 4 : sélectionner un joueur.
#[test]
fn hero_step_assigns_selected_player() {
    let catalog = french();
    let mut client = lea_and_sam();
    let screen = form_screen(&client, &catalog);
    let chips: Vec<(&str, bool)> = screen
        .player_chips
        .iter()
        .map(|chip| (chip.label.as_str(), chip.selected))
        .collect();
    assert_eq!(chips, [("1 Léa : Arythea", true), ("2 Sam : Tovak", false)]);
    assert_eq!(screen.player_chips[1].command, Command::SelectPlayer(1));
    assert_eq!(screen.player_chips[1].shortcut.as_deref(), Some("2"));
    let tovak = screen.heroes.iter().find(|choice| choice.hero == Tovak);
    let tovak = tovak.expect("Tovak");
    assert!(tovak.enabled);
    assert_eq!(tovak.tagline, "Échanger avec Sam");
    client.command(Command::ChooseHero(Goldyx));
    assert_eq!(heroes_of(&client), [Goldyx, Tovak]);
    client.shortcut(Shortcut::Take(2));
    let screen = form_screen(&client, &catalog);
    assert!(screen.player_chips[1].selected);
    let selected: Vec<Hero> = screen
        .heroes
        .iter()
        .filter(|choice| choice.selected)
        .map(|choice| choice.hero)
        .collect();
    assert_eq!(selected, [Tovak]);
    let goldyx = screen.heroes.iter().find(|choice| choice.hero == Goldyx);
    assert_eq!(goldyx.expect("Goldyx").tagline, "Échanger avec Léa");
    client.command(Command::ChooseHero(Norowas));
    assert_eq!(heroes_of(&client), [Goldyx, Norowas]);
}

// L2 (issue #364) : choisir le héros d'un autre joueur échange les deux héros.
#[test]
fn taken_hero_is_swapped() {
    let mut client = lea_and_sam();
    client.command(Command::SelectPlayer(1));
    client.command(Command::ChooseHero(Arythea));
    assert_eq!(heroes_of(&client), [Tovak, Arythea]);
    client.command(Command::SelectPlayer(5));
    client.command(Command::ChooseHero(Goldyx));
    assert_eq!(heroes_of(&client), [Tovak, Goldyx], "sélection inchangée");
}

// L2 (issue #364) : à 4, tous les héros sont pris et chacun peut encore changer, au clic comme
// avec ↑ et ↓.
#[test]
fn four_players_can_still_change_heroes() {
    let mut client = launch();
    client.command(Command::SetPlayerCount(4));
    client.command(Command::ChooseStep(NewGameStep::Hero));
    assert_eq!(heroes_of(&client), [Arythea, Goldyx, Norowas, Tovak]);
    let screen = form_screen(&client, &french());
    assert!(screen.heroes.iter().all(|choice| choice.enabled));
    client.command(Command::ChooseHero(Tovak));
    assert_eq!(heroes_of(&client), [Tovak, Goldyx, Norowas, Arythea]);
    client.shortcut(Shortcut::PreviousChoice);
    assert_eq!(heroes_of(&client), [Norowas, Goldyx, Tovak, Arythea]);
    client.shortcut(Shortcut::NextChoice);
    assert_eq!(heroes_of(&client), [Tovak, Goldyx, Norowas, Arythea]);
}

// L1, L2 (issue #364) : un héros choisi dans un scénario solo, pris par une ligne mise de côté,
// ne se retrouve pas en double au retour à plusieurs.
#[test]
fn solo_choice_never_duplicates_a_kept_row() {
    let mut client = lea_and_sam();
    client.command(Command::ChooseScenario(ScenarioId::Sandbox));
    client.command(Command::ChooseHero(Tovak));
    client.command(Command::ChooseScenario(ScenarioId::FirstReconnaissance));
    assert_eq!(heroes_of(&client), [Tovak, Arythea]);
}

// C10 : la configuration a les héros dans l'ordre des lignes, les noms sans espaces de bord et
// coupés à 20 caractères, pas de joueur fantôme.
#[test]
fn form_config_multiplayer() {
    let form = form_with(
        &[" Léa ", "Sam", "Maximilien-Alexandre le Grand"],
        &[Arythea, Tovak, Goldyx],
    );
    let config = form_config(&form, 5);
    assert_eq!(config.heroes, [Arythea, Tovak, Goldyx]);
    assert_eq!(config.player_names, ["Léa", "Sam", "Maximilien-Alexandre"]);
    assert_eq!(config.scenario.dummy(), DummyRule::None);
    assert_eq!(config.seed, 5);
    let mut client = launch();
    client.command(Command::SetPlayerCount(2));
    client.set_player_name(1, "Maximilien-Alexandre le Grand");
    let name = &client.form().expect("formulaire").players[1].name;
    assert_eq!(name, "Maximilien-Alexandre");
}

// C11 : pas de fantôme à plusieurs ; récapitulatif « Première reconnaissance · 3 joueurs ».
#[test]
fn options_without_dummy_when_several() {
    let catalog = french();
    let form = NewGameForm {
        step: NewGameStep::Options,
        ..form_with(&["Léa", "Sam", "Max"], &[Arythea, Tovak, Goldyx])
    };
    let screen = new_game_screen(&form, &launch_context(), &catalog);
    let NewGameSheet::Options(options) = &screen.sheet else {
        panic!("étape Options attendue");
    };
    assert_eq!(options.dummy, None);
    assert_eq!(
        options.none.as_deref(),
        Some("Pas de joueur fantôme à plusieurs.")
    );
    assert_eq!(screen.recap, "Première reconnaissance · 3 joueurs");
}

/// Nouvelle partie dans `scenario` à `count` joueurs, à l'étape Options.
fn options_client(scenario: ScenarioId, count: usize) -> ClientSession {
    let mut client = launch();
    client.command(Command::ChooseScenario(scenario));
    client.command(Command::SetPlayerCount(count));
    client.command(Command::ChooseStep(NewGameStep::Options));
    client
}

fn options_screen(client: &ClientSession) -> arcanum_ui::OptionsSheet {
    match form_screen(client, &french()).sheet {
        NewGameSheet::Options(options) => options,
        _ => panic!("étape Options attendue"),
    }
}

// C12 (spec #274, D1) — MKUE p. 13, 1 : la case, cochée par défaut, en Conquête éclair ou totale à
// 2, 3 ou 4 joueurs ; la ligne « pas de fantôme » reste.
#[test]
fn competitive_options_offer_cooperative_assault() {
    for scenario in [ScenarioId::BlitzConquest, ScenarioId::FullConquest] {
        for count in 2..=4 {
            let options = options_screen(&options_client(scenario, count));
            let case = options.cooperative_assault.expect("la case");
            assert_eq!(case.label, "Assaut coopératif de cité");
            assert!(case.checked);
            assert_eq!(case.command, Command::ToggleCooperativeAssault);
            assert!(case.help.starts_with("Les joueurs voisins d'une cité"));
            assert_eq!(
                options.none.as_deref(),
                Some("Pas de joueur fantôme à plusieurs.")
            );
        }
    }
}

// C13 — le récapitulatif et la configuration suivent la case.
#[test]
fn cooperative_assault_option_reaches_the_config() {
    let mut client = options_client(ScenarioId::BlitzConquest, 2);
    let catalog = french();
    assert_eq!(
        form_screen(&client, &catalog).recap,
        "Conquête éclair · 2 joueurs · assaut coopératif"
    );
    let form = client.form().expect("formulaire");
    assert!(form_config(form, 7).scenario.cooperative_assault_allowed());
    client.command(Command::ToggleCooperativeAssault);
    assert_eq!(
        form_screen(&client, &catalog).recap,
        "Conquête éclair · 2 joueurs"
    );
    let form = client.form().expect("formulaire");
    assert!(!form_config(form, 7).scenario.cooperative_assault_allowed());
    assert!(
        !options_screen(&client)
            .cooperative_assault
            .expect("la case")
            .checked
    );
}

// C14 — pas de case ailleurs.
#[test]
fn no_cooperative_assault_option_elsewhere() {
    let cases = [
        (ScenarioId::FirstReconnaissance, 3),
        (ScenarioId::FirstReconnaissance, 1),
        (ScenarioId::SoloConquest, 1),
        (ScenarioId::FullCooperation, 2),
        (ScenarioId::BlitzCooperation, 3),
    ];
    for (scenario, count) in cases {
        let client = options_client(scenario, count);
        assert_eq!(options_screen(&client).cooperative_assault, None);
    }
}

// C15 (D2) — « Nouvelle partie… » reprend l'option de la partie ; changer de scénario l'ignore.
#[test]
fn new_game_keeps_the_cooperative_assault_option() {
    let config = |scenario: Scenario| GameConfig {
        heroes: vec![Arythea, Tovak],
        player_names: vec!["Léa".into(), "Sam".into()],
        seats: Vec::new(),
        ..GameConfig::solo(7, scenario, Arythea)
    };
    let without = arcanum_ui::form_of(&config(Scenario::blitz_conquest()));
    assert!(!without.cooperative_assault);
    let with = arcanum_ui::form_of(&config(
        Scenario::blitz_conquest().with_cooperative_assault(),
    ));
    assert!(with.cooperative_assault);
    assert!(form_config(&with, 7).scenario.cooperative_assault_allowed());
    for scenario in [ScenarioId::FirstReconnaissance, ScenarioId::FullCooperation] {
        let form = NewGameForm {
            scenario,
            ..with.clone()
        };
        let ignored = Scenario::of(scenario).cooperative_assault_allowed();
        assert_eq!(
            form_config(&form, 7).scenario.cooperative_assault_allowed(),
            ignored
        );
    }
}

// Issue #217 — MKUE p. 18 : à plusieurs, Première reconnaissance dure trois manches (2 jours et
// 1 nuit), sans joueur fantôme ni solo « pas de titres » ; en solo, la fiche reste celle du solo.
#[test]
fn scenario_sheet_follows_player_count() {
    let catalog = french();
    let solo = new_game_screen(&NewGameForm::default(), &launch_context(), &catalog);
    let NewGameSheet::Scenario(solo) = &solo.sheet else {
        panic!("fiche du scénario attendue");
    };
    assert!(solo.facts[0].value.starts_with("4 manches"));

    let form = NewGameForm {
        step: NewGameStep::Players,
        ..form_with(&["Léa", "Sam"], &[Arythea, Tovak])
    };
    let screen = new_game_screen(&form, &launch_context(), &catalog);
    let NewGameSheet::Scenario(sheet) = &screen.sheet else {
        panic!("fiche du scénario attendue");
    };
    assert_eq!(sheet.facts[0].value, "3 manches (2 jours et 1 nuit)");
    let text: String = sheet
        .sections
        .iter()
        .flat_map(|section| section.bullets.iter())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!text.contains("fantôme"), "{text}");
    assert!(!text.contains("4e manche"), "{text}");
    assert!(!text.contains("Pas de titres"), "{text}");
}

// Issue #217 : les libellés « à plusieurs » existent dans les deux langues.
#[test]
fn several_sheet_texts_exist_in_both_languages() {
    for language in ["fr", "en"] {
        let catalog = Catalog::load(
            &repository_assets_dir().join("i18n"),
            &Language(language.into()),
        )
        .expect("catalogue du dépôt");
        for key in arcanum_ui::sheet_keys_of_scenario_several(ScenarioId::FirstReconnaissance) {
            let text = catalog.text(&key);
            assert!(
                !text.contains('⟦') && !text.trim().is_empty(),
                "{language} : {key}"
            );
        }
    }
}

// L1 : bac à sable, Conquête en solitaire ou tutoriel : un joueur imposé ; les lignes saisies
// reviennent avec Première reconnaissance sans tutoriel.
#[test]
fn solo_scenarios_lock_one_player() {
    let catalog = french();
    let mut client = launch();
    client.command(Command::SetPlayerCount(3));
    client.set_player_name(1, "Sam");
    client.command(Command::ChooseStep(NewGameStep::Players));
    for (scenario, tutorial, locked) in [
        (ScenarioId::Sandbox, false, "Ce scénario se joue seul."),
        (ScenarioId::SoloConquest, false, "Ce scénario se joue seul."),
        (
            ScenarioId::FirstReconnaissance,
            true,
            "Imposé par le tutoriel.",
        ),
    ] {
        client.command(Command::ChooseScenario(scenario));
        if tutorial {
            client.command(Command::ToggleTutorial);
        }
        client.command(Command::SetPlayerCount(2));
        let screen = form_screen(&client, &catalog);
        let players = screen.players.expect("étape Joueurs");
        assert_eq!(players.locked.as_deref(), Some(locked), "{scenario:?}");
        assert!(players.counts.iter().all(|count| !count.enabled));
        assert!(players.counts[0].selected);
        assert_eq!(players.rows.len(), 1);
        assert!(screen.player_chips.is_empty());
        let form = client.form().expect("formulaire");
        assert_eq!(form_config(form, 1).heroes.len(), 1);
        if tutorial {
            client.command(Command::ToggleTutorial);
        }
    }
    client.command(Command::ChooseScenario(ScenarioId::FirstReconnaissance));
    let players = form_screen(&client, &catalog)
        .players
        .expect("étape Joueurs");
    assert_eq!(players.rows.len(), 3);
    assert_eq!(players.rows[1].name, "Sam");
}

// L4 : un nom fait d'espaces est vide, donc « Joueur 2 » à l'affichage.
#[test]
fn blank_name_uses_default() {
    let catalog = french();
    let form = NewGameForm {
        step: NewGameStep::Hero,
        ..form_with(&["Léa", "   "], &[Arythea, Tovak])
    };
    let screen = new_game_screen(&form, &launch_context(), &catalog);
    assert_eq!(screen.player_chips[1].label, "2 Joueur 2 : Tovak");
    assert_eq!(form_config(&form, 1).player_names, ["Léa", ""]);
    let mut session = GameSession::new(form_config(&form, 1));
    session.run_frame();
    let hand_over = session.screen(&catalog).hand_over.expect("bandeau");
    assert_eq!(hand_over.title, "Joueur 2, à vous de jouer");
}

// --- Écran de partie (C12 à C15, C19, C21, L3) ---

/// L'écran calculé depuis une vue posée (encarts, annonce, dernier tour).
fn screen_of(view: &arcanum_core::PlayerView, catalog: &Catalog) -> GameScreen {
    game_screen(
        view,
        ScreenPhase::Playing { legal_actions: &[] },
        &ScreenMode::Normal,
        catalog,
    )
}

fn turn_order_of(screen: &GameScreen) -> &TurnOrderSection {
    screen
        .turn_order
        .as_ref()
        .expect("encarts « Ordre du tour »")
}

fn card_titles(screen: &GameScreen) -> Vec<(&str, bool)> {
    turn_order_of(screen)
        .cards
        .iter()
        .map(|card| (card.title.as_str(), card.current))
        .collect()
}

// C12 — MKUE p. 4, 4.a : un encart par joueur dans l'ordre du tour, liseré sur le joueur de
// l'écran ; « Dernier tour joué » pour qui l'a joué.
#[test]
fn turn_order_cards_follow_round_order() {
    let catalog = french();
    let mut session = in_play();
    reveal(&mut session);
    let screen = session.screen(&catalog);
    let section = turn_order_of(&screen);
    assert_eq!(section.title, "Ordre du tour");
    assert_eq!(
        card_titles(&screen),
        [("Sam · Tovak", true), ("Léa · Arythea", false)]
    );
    let lea = &section.cards[1];
    assert_eq!(lea.player, Some(LEA));
    assert_eq!(lea.tactic.as_deref(), Some("Tactique : 4 Planification"));
    // Issue #468 : le numéro est dans le ruban, l'encart déplié n'a que le nom.
    assert_eq!(lea.tactic_name.as_deref(), Some("Planification"));
    assert_eq!(lea.level.as_deref(), Some("Niv. 1"));
    assert_eq!(lea.reputation.as_deref(), Some("Rép. 0"));
    assert_eq!(lea.cards.as_deref(), Some("Main 5 · Deck 11"));
    assert_eq!(lea.last_turn_played, None);
    assert_eq!(section.announced, None);
    let mut view = session.view();
    view.opponents[0].last_turn_played = true;
    let screen = screen_of(&view, &catalog);
    assert_eq!(
        turn_order_of(&screen).cards[1].last_turn_played.as_deref(),
        Some("Dernier tour joué")
    );
}

// C12 — MKUE p. 6, 3 : la fin de manche annoncée par Sam est nommée aux autres.
#[test]
fn announcer_named_to_others() {
    let catalog = french();
    let session = in_play();
    let mut view = session.view();
    view.round_announced_by = Some(LEA);
    assert_eq!(
        turn_order_of(&screen_of(&view, &catalog))
            .announced
            .as_deref(),
        Some("Léa a annoncé la fin de la manche : c'est votre dernier tour.")
    );
    view.round_announced_by = Some(SAM);
    assert_eq!(turn_order_of(&screen_of(&view, &catalog)).announced, None);
    // Partie finie : plus de dernier tour à annoncer.
    view.round_announced_by = Some(LEA);
    view.game_end = Some(GameEndReason::LastRound);
    assert_eq!(turn_order_of(&screen_of(&view, &catalog)).announced, None);
}

// Spec #369, C2 — MKUE p. 6, 3 : le bandeau du dernier tour nomme qui a annoncé ; rien pour
// l'annonceur, ni sans annonce, ni pendant le tour d'un autre (L3).
#[test]
fn round_last_turn_banner_names_the_announcer() {
    let catalog = french();
    let mut view = in_play().view();
    let banner = |view: &_| screen_of(view, &catalog).round_last_turn;
    assert_eq!(banner(&view), None);
    view.round_announced_by = Some(LEA);
    assert_eq!(
        banner(&view).as_deref(),
        Some("Dernier tour de la manche : Léa a annoncé la fin")
    );
    view.current_player = Some(LEA);
    assert_eq!(banner(&view), None);
    view.current_player = Some(SAM);
    // C5 : la manche finie, la reprise des bannières précède la manche suivante.
    view.banner_reclaim = true;
    assert_eq!(banner(&view), None);
    view.banner_reclaim = false;
    view.round_announced_by = Some(SAM);
    assert_eq!(banner(&view), None);
}

// Spec #369, L3 — MKUE p. 6, 3 : pas de bandeau du dernier tour sous le bandeau de passage.
#[test]
fn no_last_turn_banner_during_the_hand_over() {
    let catalog = french();
    let mut events: Vec<Event> = in_play()
        .runner()
        .log()
        .entries()
        .iter()
        .map(|entry| entry.event.clone())
        .collect();
    events.push(Event::EndOfRoundAnnounced { player: LEA });
    let mut session = session_of_log(events, 2);
    let screen = session.screen(&catalog);
    assert!(screen.hand_over.is_some());
    assert_eq!(screen.round_last_turn, None);
    reveal(&mut session);
    let screen = session.screen(&catalog);
    assert_eq!(
        screen.round_last_turn.as_deref(),
        Some("Dernier tour de la manche : Léa a annoncé la fin")
    );
}

// Issue #470 — MKUE p. 18 : « Dernier tour de la partie » attend « Voir ma main », comme le bandeau
// de la manche.
#[test]
fn no_game_last_turn_banner_during_the_hand_over() {
    let catalog = french();
    let mut events: Vec<Event> = in_play()
        .runner()
        .log()
        .entries()
        .iter()
        .map(|entry| entry.event.clone())
        .collect();
    events.push(Event::LastTurnAnnounced { player: LEA });
    events.push(Event::TurnStarted {
        player: SAM,
        turn: 2,
    });
    let mut session = session_of_log(events, 2);
    let screen = session.screen(&catalog);
    assert!(screen.hand_over.is_some());
    assert_eq!(screen.last_turn, None);
    reveal(&mut session);
    let screen = session.screen(&catalog);
    assert_eq!(
        screen.last_turn.as_deref(),
        Some("Dernier tour de la partie")
    );
}

// C13 — MKUE p. 18 : la ligne du dernier tour de la partie vaut pour le joueur de l'écran ;
// jamais « joueur fantôme » à plusieurs.
#[test]
fn multiplayer_texts_never_mention_dummy() {
    let catalog = french();
    let mut session = in_play();
    reveal(&mut session);
    let mut view = session.view();
    view.last_turn_to_come = true;
    let screen = screen_of(&view, &catalog);
    assert_eq!(
        screen.last_turn_next.as_deref(),
        Some("Cité révélée : après ce tour, encore un dernier tour.")
    );
    let text = format!("{screen:?}").to_lowercase();
    assert!(!text.contains("fantôme"), "{text}");
    assert!(screen.turn_order.is_some());
}

// C14 : en solo avec fantôme, deux encarts dans l'ordre de la manche ; sans fantôme, aucun.
#[test]
fn solo_turn_order_cards() {
    let catalog = french();
    let config = GameConfig::solo(7, Scenario::first_reconnaissance(), Arythea);
    let session = started_session(config);
    let view = session.view();
    let screen = session.screen(&catalog);
    let titles = card_titles(&screen);
    let player = ("Arythea", true);
    let dummy_hero = view.dummy.as_ref().expect("fantôme").hero;
    let dummy_title = format!("Joueur fantôme : {}", catalog.text(dummy_hero.label_key()));
    let dummy = (dummy_title.as_str(), false);
    match view.round_order.expect("ordre de la manche") {
        RoundOrder::PlayerFirst => assert_eq!(titles, [player, dummy]),
        RoundOrder::DummyFirst => assert_eq!(titles, [dummy, player]),
    }
    assert!(screen.dummy.is_some(), "section du fantôme inchangée");
    assert_eq!(
        turn_order_of(&screen).cards[0].player.is_none(),
        titles[0] == dummy
    );
}

#[test]
fn solo_without_dummy_no_cards() {
    let session = started_session(first_reconnaissance_config(7));
    assert_eq!(session.screen(&french()).turn_order, None);
}

// C15 : à plusieurs, l'en-tête de la section détaillée nomme le joueur de l'écran.
#[test]
fn header_names_screen_player() {
    let catalog = french();
    let mut session = in_play();
    reveal(&mut session);
    let portrait = session.screen(&catalog).portrait.expect("en-tête");
    assert_eq!(portrait.name, "Sam · Tovak");
}

// L3 : deux joueurs du même nom, distingués par le héros.
#[test]
fn same_names_allowed() {
    let catalog = french();
    let mut session = GameSession::new(config(&["Léa", "Léa"], &[Arythea, Tovak]));
    session.run_frame();
    take(&mut session, Tactic::EarlyBird);
    take(&mut session, Tactic::Planning);
    reveal(&mut session);
    let screen = session.screen(&catalog);
    assert_eq!(
        card_titles(&screen),
        [("Léa · Tovak", true), ("Léa · Arythea", false)]
    );
}

// C19 — MKUE p. 4, 3 : le choix de la tactique attend « Voir ma main ».
#[test]
fn tactic_choice_behind_hand_over() {
    let catalog = french();
    let mut session = two_players();
    let screen = session.screen(&catalog);
    assert!(screen.hand_over.is_some());
    assert_eq!(screen.tactic_choice, None);
    reveal(&mut session);
    assert!(session.screen(&catalog).tactic_choice.is_some());
}

// C19 : une tactique prise par un autre joueur porte « Prise par Sam ».
#[test]
fn tactic_taken_names_player() {
    let catalog = french();
    let mut session = two_players();
    take(&mut session, Tactic::EarlyBird);
    reveal(&mut session);
    let window = session
        .screen(&catalog)
        .tactic_choice
        .expect("choix de Léa");
    let slots: Vec<(Tactic, Option<&str>)> = window
        .slots
        .iter()
        .flatten()
        .map(|card| (card.tactic, card.taken_by.as_deref()))
        .collect();
    assert!(slots.contains(&(Tactic::EarlyBird, Some("Prise par Sam"))));
    assert!(slots.contains(&(Tactic::Planning, None)));
}

// C18 : Espace vaut « Voir ma main ».
#[test]
fn space_reveals_hand() {
    let binding = KEY_BINDINGS
        .iter()
        .find(|binding| binding.key == eframe::egui::Key::Space);
    assert_eq!(
        binding.map(|binding| binding.shortcut),
        Some(Shortcut::RevealHand)
    );
    let mut session = two_players();
    session.shortcut(Shortcut::RevealHand);
    session.run_frame();
    assert_eq!(session.hand_over(), None);
}

fn board_of(
    view: &arcanum_core::PlayerView,
    others: &[BoardPlayer],
    cursor: Option<Hex>,
) -> BoardScreen {
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
    let camera = BoardCamera::initial(&view.map, area);
    let cursor = cursor.map(|hex| camera.to_screen(area, hex_center(hex)));
    board_screen(
        &BoardInput {
            others,
            ..support::board_input(view, &[], camera, area, cursor)
        },
        &french(),
    )
}

// C21 : une figurine par joueur, côte à côte sur le portail.
#[test]
fn board_shows_every_figure() {
    let mut session = in_play();
    reveal(&mut session);
    let view = session.view();
    let others = board_players(&view, &french());
    assert_eq!(others.len(), 1);
    assert_eq!((others[0].player, others[0].hero), (LEA, Arythea));
    assert_eq!(others[0].figure, view.figure, "tous deux au portail");
    let board = board_of(&view, &others, None);
    let figures: Vec<_> = board
        .overlays
        .iter()
        .filter(|overlay| overlay.kind == OverlayKind::Figure)
        .collect();
    let images: BTreeSet<_> = figures.iter().map(|figure| figure.image).collect();
    assert_eq!(
        images,
        BTreeSet::from([hero_figure_image(Tovak), hero_figure_image(Arythea)])
    );
    assert_ne!(
        figures[0].rect.center(),
        figures[1].rect.center(),
        "côte à côte"
    );
}

// C21 : le drapeau d'un site conquis est celui du héros de son propriétaire.
#[test]
fn flag_follows_owner() {
    let mut session = in_play();
    reveal(&mut session);
    let mut view = session.view();
    let hex = Hex::new(1, 0);
    view.shields.insert(hex, LEA);
    let others = board_players(&view, &french());
    let board = board_of(&view, &others, None);
    let flags: Vec<_> = board
        .overlays
        .iter()
        .filter(|overlay| overlay.kind == OverlayKind::Flag)
        .map(|overlay| overlay.image)
        .collect();
    assert_eq!(flags, [flag_image(Arythea)]);
}

// C21 : l'infobulle d'une case qui porte un autre joueur le nomme.
#[test]
fn hover_names_other_player() {
    let mut session = in_play();
    reveal(&mut session);
    let view = session.view();
    let portal = view.figure.expect("figure de Sam");
    let others = board_players(&view, &french());
    assert_eq!(others[0].label, "Léa (Arythea)");
    let board = board_of(&view, &others, Some(portal));
    assert!(
        board.hover_lines.contains(&"Léa (Arythea)".to_string()),
        "{:?}",
        board.hover_lines
    );
}

// --- Fin de partie (C23) ---

// C23 — MKUE p. 15, p. 18 : le vainqueur, puis une colonne par joueur dans l'ordre des places.
#[test]
fn final_window_lists_every_player() {
    let catalog = french();
    let mut session = finished_three();
    session.run_frame();
    let window = session
        .screen(&catalog)
        .score_window
        .expect("fenêtre de fin");
    assert_eq!(
        window.winner.as_deref(),
        Some("Victoire partagée : Léa (Arythea), Sam (Tovak)")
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
            "Score final"
        ]
    );
    assert_eq!(table.rows[0].cells, ["10", "10", "4"]);
    let standings = session.view().final_scores.expect("décompte");
    let total = |player| {
        standings
            .players
            .iter()
            .find(|standing| standing.player == player)
            .map(|standing| standing.total.to_string())
    };
    let totals: Vec<Option<String>> = [LEA, SAM, MAX].map(total).into();
    let cells: Vec<Option<String>> = table.rows[7].cells.iter().cloned().map(Some).collect();
    assert_eq!(cells, totals);
}

// C23 : un titre se note à côté des points du Haut Fait.
#[test]
fn final_window_notes_titles() {
    let catalog = french();
    let config = config(&["Léa", "Sam"], &[Arythea, Tovak]);
    let mut events = new_game(&config, &mut config.rngs());
    for _ in 0..2 {
        events.push(Event::CrystalGained {
            player: SAM,
            color: arcanum_core::BasicColor::Red,
        });
    }
    events.push(Event::FameGained {
        player: LEA,
        fame: 5,
    });
    events.push(Event::TurnStarted {
        player: SAM,
        turn: 1,
    });
    events.push(Event::GameEnded {
        reason: GameEndReason::LastRound,
    });
    let mut session = session_of_log(events, 2);
    session.run_frame();
    let window = session
        .screen(&catalog)
        .score_window
        .expect("fenêtre de fin");
    assert_eq!(window.winner.as_deref(), Some("Victoire de Léa (Arythea)"));
    let table = window.table.expect("tableau");
    assert_eq!(table.columns, ["Léa (Arythea)", "Sam (Tovak)"]);
    assert_eq!(table.rows[2].cells, ["0", "1 (titre +3)"]);
}

// --- Parcours (C24) ---

// C24 : nouvelle partie à deux par les commandes de l'écran, tactiques derrière les bandeaux, un
// tour de chacun, sauvegarde, chargement sur le bandeau, puis « Voir ma main ».
#[test]
fn two_players_hand_over_round_trip() {
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut client = ClientSession::launch(Some(dir.path().to_path_buf())).with_seed_source(|| 7);
    client.command(Command::ToggleTutorial);
    client.command(Command::ChooseStep(NewGameStep::Players));
    client.command(Command::SetPlayerCount(2));
    client.set_player_name(0, "Léa");
    client.set_player_name(1, "Sam");
    client.command(Command::ChooseStep(NewGameStep::Hero));
    client.command(Command::SelectPlayer(1));
    client.command(Command::ChooseHero(Tovak));
    client.command(Command::StartNewGame);
    client.run_frame();
    let game_screen = |client: &ClientSession| client.game_screen(&catalog).expect("partie");
    // Sam, dernier choisi, prend sa tactique le premier (MKUE p. 4, 3.a).
    let screen = game_screen(&client);
    assert_eq!(
        screen
            .hand_over
            .as_ref()
            .map(|hand_over| hand_over.title.as_str()),
        Some("Sam, à vous de jouer")
    );
    assert_eq!(screen.tactic_choice, None);
    for (tactic, taken) in [
        (Tactic::EarlyBird, None),
        (Tactic::Planning, Some(Tactic::EarlyBird)),
    ] {
        client.command(Command::RevealHand);
        client.run_frame();
        let window = game_screen(&client)
            .tactic_choice
            .expect("choix de la tactique");
        if let Some(taken) = taken {
            let card = window
                .slots
                .iter()
                .flatten()
                .find(|card| card.tactic == taken);
            assert_eq!(
                card.and_then(|card| card.taken_by.as_deref()),
                Some("Prise par Sam")
            );
        }
        client.command(Command::SelectTactic(tactic));
        let take = game_screen(&client)
            .tactic_choice
            .and_then(|window| window.take)
            .map(|take| take.command);
        client.command(take.flatten().expect("Prendre"));
        client.run_frame();
    }
    // Un tour de chacun : Sam (Lève-tôt), puis Léa.
    for (player, name) in [(SAM, "Sam"), (LEA, "Léa")] {
        let screen = game_screen(&client);
        let title = format!("{name}, à vous de jouer");
        assert_eq!(
            screen.hand_over.map(|hand_over| hand_over.title),
            Some(title)
        );
        client.command(Command::RevealHand);
        client.run_frame();
        assert_eq!(client.screen_player(), player);
        let screen = game_screen(&client);
        let current: Vec<bool> = turn_order_of(&screen)
            .cards
            .iter()
            .map(|card| card.current)
            .collect();
        assert_eq!(current.iter().filter(|current| **current).count(), 1);
        let game = client.game().expect("partie");
        let end = legal(game, |action| matches!(action, Action::EndTurn { .. }));
        let index = game
            .legal_actions()
            .iter()
            .position(|action| Some(action) == end.as_ref())
            .expect("fin du tour légale");
        client.command(Command::Play(index));
        client.run_frame();
        let game = client.game().expect("partie");
        if let Some(end) = legal(game, |action| matches!(action, Action::EndTurn { .. })) {
            let index = game
                .legal_actions()
                .iter()
                .position(|action| *action == end);
            client.command(Command::Play(index.expect("fin du tour")));
            client.run_frame();
        }
    }
    // Sauvegarde, chargement sur le bandeau de Sam, puis « Voir ma main ».
    client.command(Command::Save);
    client.run_frame();
    let mut loaded = GameSession::from_save(&only_save(dir.path())).expect("partie chargée");
    loaded.run_frame();
    let hand_over = loaded
        .screen(&catalog)
        .hand_over
        .expect("bandeau au chargement");
    assert_eq!(hand_over.title, "Sam, à vous de jouer");
    loaded.command(hand_over.reveal.command);
    loaded.run_frame();
    let screen = loaded.screen(&catalog);
    assert!(screen.hand_over.is_none());
    assert!(!screen.hand.is_empty());
}
