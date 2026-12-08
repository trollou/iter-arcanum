//! Spec #192 : écran partagé, partie moteur et session (C5, C16 à C18, C20, C22, L5, L6). Une
//! partie à 2 ou 3 joueurs construite comme `GameSession::new` (graine fixe), ou rejouée d'un
//! journal posé pour la fin de partie.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use arcanum_audio::{AudioCommand, AudioDirector, Cue, Landscape, SoundSituation};
use arcanum_core::{
    Action, CardPlay, Event, EventLog, GameConfig, GameEndReason, GameRunner, Hero, Hex,
    PlayerEvent, PlayerId, RngPositions, Scenario, SidewaysEffect, Tactic, TimeOfDay, new_game,
    view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::scores::{self, SCORES_FILE};
use arcanum_ui::{Command, GameSession, Shortcut, human_player, repository_assets_dir};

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
    let mut log = EventLog::default();
    for event in events {
        log.push(0, event);
    }
    let (seats, humans): (Vec<_>, Vec<_>) = (0..3)
        .map(|_| {
            let (player, human) = human_player();
            (Box::new(player) as Box<dyn arcanum_core::Player>, human)
        })
        .unzip();
    let runner = GameRunner::resume(log, RngPositions::new(), seats).expect("journal valide");
    GameSession::with_runner_players(runner, humans)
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
        [Cue::Footstep]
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
