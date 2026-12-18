//! Spec #200 : la session d'une partie avec un ordinateur (fil moteur) : joueur de l'écran (C11),
//! cadence (C14), Accélérer (C20), rien n'attend l'ordinateur (C21), retour en arrière (C23),
//! résultat d'un combat entre joueurs (C24), chargement, sauvegarde et fin de partie (L4 à L6).
//! Léa (Arythea) joue contre Ordinateur 2 (Tovak, Hasard) ; les choix de Léa sont tirés au hasard.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use arcanum_core::{
    Action, AiLevel, AiSeat, Event, EventLog, GameConfig, Hero, Player, PlayerId, RngPositions,
    Scenario, Seat, pending_decision,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_players::RandomPlayer;
use arcanum_ui::{Command, GameSession, repository_assets_dir};

#[path = "../../arcanum-core/tests/duel/mod.rs"]
mod duel;
mod partie_duel;

const LEA: PlayerId = PlayerId(0);
const AI: PlayerId = PlayerId(1);

/// Le vol d'une carte de l'ordinateur à vitesse Normale (spec #98).
const CARD_FLIGHT: Duration = Duration::from_millis(350);

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn ai_seat() -> Seat {
    Seat::Ai(AiSeat {
        level: AiLevel::Random,
        seed: 11,
    })
}

fn config() -> GameConfig {
    GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        player_names: vec!["Léa".into(), String::new()],
        seats: vec![Seat::Human, ai_seat()],
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
    }
}

/// Le joueur qui doit choisir, s'il y en a un.
fn decider(session: &GameSession) -> Option<PlayerId> {
    pending_decision(session.runner().state()).map(|decision| decision.player)
}

/// Fait tourner la session sans faire passer le temps, jusqu'à ce que Léa décide, que la partie
/// finisse ou que l'ordinateur attende la fin d'une animation.
fn settle(session: &mut GameSession) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        session.run_frame();
        if session.is_finished() || decider(session) == Some(LEA) || !session.ai_hold().is_zero() {
            return;
        }
        assert!(Instant::now() < deadline, "l'ordinateur ne répond pas");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Comme `settle`, en laissant finir chaque animation de l'ordinateur.
fn catch_up(session: &mut GameSession) {
    loop {
        settle(session);
        if session.ai_hold().is_zero() {
            return;
        }
        session.advance_play_time(session.ai_hold(), true);
    }
}

/// Léa choisit au hasard parmi ses actions.
fn lea_plays(session: &mut GameSession, lea: &mut RandomPlayer) {
    let legal = session.legal_actions();
    assert!(!legal.is_empty(), "Léa a une décision");
    lea.request(&session.view(), &legal);
    let index = lea.poll().expect("choix immédiat");
    session.command(Command::Play(index));
    session.run_frame();
}

/// Le dernier coup de l'ordinateur au journal : ses événements, s'il est le dernier à avoir décidé.
fn last_ai_move(session: &GameSession) -> Option<Vec<Event>> {
    let entries = session.runner().log().entries();
    let last = entries.last()?.decision;
    let events: Vec<Event> = entries
        .iter()
        .filter(|entry| entry.decision == last)
        .map(|entry| entry.event.clone())
        .collect();
    let records = session.runner().decision_log().entries();
    (records.last()?.player == AI).then_some(events)
}

fn plays_card(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::CardPlayed { player, .. } if *player == AI))
}

/// Le tour en cours est celui de l'ordinateur.
fn ai_turn(session: &GameSession) -> bool {
    session
        .runner()
        .log()
        .entries()
        .iter()
        .rev()
        .find_map(|entry| match entry.event {
            Event::TurnStarted { player, .. } => Some(player == AI),
            Event::TurnEnded { .. } => Some(false),
            _ => None,
        })
        .unwrap_or(false)
}

/// Joue jusqu'à ce que `stop` dise d'arrêter, Léa au hasard, l'ordinateur à son rythme ; à
/// chaque pas, `check` voit la session.
fn play_until(
    session: &mut GameSession,
    lea: &mut RandomPlayer,
    mut check: impl FnMut(&GameSession),
    mut stop: impl FnMut(&GameSession) -> bool,
) {
    for _ in 0..3_000 {
        check(session);
        if stop(session) || session.is_finished() {
            return;
        }
        if !session.ai_hold().is_zero() {
            session.advance_play_time(session.ai_hold(), true);
        }
        settle(session);
        check(session);
        if stop(session) || session.is_finished() {
            return;
        }
        if decider(session) == Some(LEA) {
            lea_plays(session, lea);
        }
    }
    panic!("la condition attendue n'est jamais venue");
}

fn started() -> (GameSession, RandomPlayer) {
    let mut session = GameSession::new(config());
    session.run_frame();
    (session, RandomPlayer::new(5))
}

// --- Le joueur de l'écran ---

// Spec #200, C11 : la vue lue est toujours celle de Léa ; pendant le tour de l'ordinateur, ses
// panneaux montrent son côté (joueur montré).
#[test]
fn screen_reads_single_human_view() {
    let (mut session, mut lea) = started();
    let mut ai_turn_seen = false;
    play_until(
        &mut session,
        &mut lea,
        |session| {
            assert_eq!(session.screen_player(), LEA);
            assert_eq!(session.view().player, LEA);
            if ai_turn(session) {
                assert_eq!(session.shown_player(), AI);
                ai_turn_seen = true;
            } else {
                assert_eq!(session.shown_player(), LEA);
            }
        },
        |session| session.runner().state().round() > 1,
    );
    assert!(ai_turn_seen, "l'ordinateur a joué des tours");
}

// Spec #200, C11 : jamais de bandeau de passage avec un seul humain.
#[test]
fn single_human_never_hands_over() {
    let (mut session, mut lea) = started();
    play_until(
        &mut session,
        &mut lea,
        |session| assert_eq!(session.hand_over(), None),
        |session| session.runner().state().round() > 1,
    );
}

// --- Cadence ---

// Spec #200, C14 : un coup de l'ordinateur qui fait voler une carte retient le coup suivant
// jusqu'à la fin du vol ; le temps qui passe le libère.
#[test]
fn ai_move_waits_for_animations() {
    let (mut session, mut lea) = started();
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| last_ai_move(session).is_some_and(|events| plays_card(&events)),
    );
    let cards = last_ai_move(&session)
        .map(|events| {
            events
                .iter()
                .filter(|event| matches!(event, Event::CardPlayed { .. }))
                .count()
        })
        .unwrap_or_default();
    assert_eq!(session.ai_hold(), CARD_FLIGHT * cards as u32);
    let len = session.runner().log().len();
    for _ in 0..20 {
        session.run_frame();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(session.runner().log().len(), len, "le coup suivant attend");
    session.advance_play_time(CARD_FLIGHT * cards as u32, true);
    settle(&mut session);
    assert!(
        session.runner().log().len() > len,
        "le coup suivant est joué"
    );
}

// Spec #200, C14 : un coup sans animation (choisir sa tactique) ne retient rien.
#[test]
fn ai_move_without_animation_is_immediate() {
    let mut session = GameSession::new(config());
    // Ordinateur 2, choisi le dernier, prend sa tactique le premier (MKUE p. 4, 3.a).
    assert_eq!(decider(&session), Some(AI));
    settle(&mut session);
    assert_eq!(
        decider(&session),
        Some(LEA),
        "l'ordinateur a pris sa tactique"
    );
    assert!(session.runner().state().tactic(AI).is_some());
    assert_eq!(session.ai_hold(), Duration::ZERO);
}

// --- Accélérer ---

// Spec #200, C20 : « Accélérer » joue le reste du tour de l'ordinateur sans animation ; ses
// animations reviennent à son tour suivant.
#[test]
fn hurry_skips_rest_of_ai_turn() {
    let (mut session, mut lea) = started();
    // Sans ordinateur qui joue son tour, rien à accélérer.
    session.command(Command::HurryAi);
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| ai_turn(session) && !session.ai_hold().is_zero(),
    );
    session.command(Command::HurryAi);
    assert_eq!(session.ai_hold(), Duration::ZERO);
    // Le reste du tour, sans faire passer le temps.
    let deadline = Instant::now() + Duration::from_secs(10);
    while ai_turn(&session) && !session.is_finished() {
        session.run_frame();
        assert!(session.ai_hold().is_zero(), "aucune animation retenue");
        assert!(Instant::now() < deadline, "le tour accéléré se termine");
        std::thread::sleep(Duration::from_millis(1));
    }
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| ai_turn(session) && !session.ai_hold().is_zero(),
    );
}

// --- Rien n'attend l'ordinateur ---

// Spec #200, C21 : pendant une décision de l'ordinateur, aucune fenêtre de choix ne s'ouvre et
// aucune commande de jeu n'agit ; la consultation reste permise.
#[test]
fn no_window_waits_for_ai() {
    let mut session = GameSession::new(config());
    assert_eq!(
        decider(&session),
        Some(AI),
        "l'ordinateur choisit sa tactique"
    );
    let catalog = french();
    let screen = session.screen(&catalog);
    assert_eq!(screen.tactic_choice, None);
    assert!(session.legal_actions().is_empty());
    let len = session.runner().log().len();
    session.command(Command::Play(0));
    assert_eq!(session.runner().log().len(), len);
    session.command(Command::OpenOffers);
    assert!(
        session.offers_window(&catalog).is_some(),
        "la fenêtre Offres s'ouvre"
    );
}

// --- Combat entre joueurs ---

/// Léa sur la case de l'ordinateur (Sam, Norowas), à son tour (Conquête éclair).
fn duel_session() -> GameSession {
    let posed = partie_duel::log_on_b();
    let mut log = EventLog::default();
    for (index, entry) in posed.entries().iter().enumerate() {
        let event = match &entry.event {
            Event::GameStarted { config } if index == 0 => Event::GameStarted {
                config: GameConfig {
                    seats: vec![Seat::Human, ai_seat()],
                    ..config.clone()
                },
            },
            event => event.clone(),
        };
        log.push(entry.decision, event);
    }
    let mut session = GameSession::from_log(log, RngPositions::new()).expect("journal valide");
    session.run_frame();
    assert_eq!(decider(&session), Some(LEA));
    session
}

fn attack_ai(session: &mut GameSession) {
    let index = session
        .legal_actions()
        .iter()
        .position(|action| *action == duel::attack_b())
        .expect("Léa peut attaquer l'ordinateur");
    session.command(Command::Play(index));
}

// Spec #200, C23 (MKUE p. 5, *Reverting*) : pendant une décision de l'ordinateur, le retour en
// arrière est grisé et n'agit pas.
#[test]
fn undo_disabled_while_ai_decides() {
    let mut session = duel_session();
    attack_ai(&mut session);
    session.run_frame();
    assert_eq!(
        decider(&session),
        Some(AI),
        "l'ordinateur choisit sa défense"
    );
    assert!(!session.controls(&french()).undo.enabled);
    let len = session.runner().log().len();
    session.command(Command::Undo);
    assert_eq!(session.runner().log().len(), len);
}

// Spec #200, C23 (MKUE p. 5, *Reverting*) : Ctrl+Z ne reprend jamais une réponse de
// l'ordinateur. Ici sa défense suit le début du combat entre joueurs, point de non-retour (spec
// #194, C33) : la réponse reste, Ctrl+Z est grisé quand l'écran revient au choix de Léa.
#[test]
fn undo_never_takes_back_ai_reply() {
    let mut session = duel_session();
    attack_ai(&mut session);
    settle(&mut session);
    assert_eq!(decider(&session), Some(LEA));
    assert!(
        session
            .runner()
            .decision_log()
            .entries()
            .iter()
            .any(|record| record.player == AI),
        "l'ordinateur a répondu"
    );
    assert!(!session.controls(&french()).undo.enabled);
    let len = session.runner().log().len();
    session.command(Command::Undo);
    assert_eq!(session.runner().log().len(), len, "la réponse reste");
}

// Spec #200, C24 : le résultat du combat entre joueurs n'est jamais adressé à l'ordinateur ;
// l'écran reste sur Léa et la partie continue.
#[test]
fn ai_skips_duel_result_panel() {
    let mut session = duel_session();
    attack_ai(&mut session);
    let ended = |session: &GameSession| {
        session
            .runner()
            .log()
            .entries()
            .iter()
            .any(|entry| matches!(entry.event, Event::DuelEnded { .. }))
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    while !ended(&session) {
        assert!(Instant::now() < deadline, "le combat finit");
        catch_up(&mut session);
        assert_eq!(session.screen_player(), LEA);
        if decider(&session) == Some(LEA) && !ended(&session) {
            let legal = session.legal_actions();
            let pass = [Action::EndDuelDamage, Action::PassDuelAttack]
                .iter()
                .find_map(|wanted| legal.iter().position(|action| action == wanted))
                .unwrap_or(0);
            session.command(Command::Play(pass));
            session.run_frame();
        }
    }
    session.command(Command::CloseDuelResult);
    catch_up(&mut session);
    assert_eq!(session.screen_player(), LEA);
    assert!(
        session
            .screen(&french())
            .duel
            .and_then(|duel| duel.result)
            .is_none()
    );
}

// --- Chargement, sauvegarde, fin de partie ---

fn saves(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    paths.retain(|path| path.extension().is_some_and(|ext| ext == "json"));
    paths.retain(|path| !path.file_stem().is_some_and(|stem| stem == "auto"));
    paths
}

// Spec #200, L5 : sauvegarder pendant une décision de l'ordinateur est permis ; la décision en
// cours n'est pas au journal et sera redemandée au chargement.
#[test]
fn save_during_ai_decision() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = GameSession::new(config()).with_saves_dir(Some(dir.path().to_path_buf()));
    assert_eq!(decider(&session), Some(AI));
    session.command(Command::Save);
    let saved = saves(dir.path());
    assert_eq!(saved.len(), 1, "une sauvegarde écrite");
    let loaded = GameSession::from_save(&saved[0]).expect("chargement");
    assert_eq!(decider(&loaded), Some(AI));
}

// Spec #200, L4 : une partie chargée au tour de l'ordinateur reprend sur la vue de Léa ;
// l'ordinateur reprend son tour, son côté à l'écran.
#[test]
fn loaded_game_resumes_ai_turn() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let (session, mut lea) = started();
    let mut session = session.with_saves_dir(Some(dir.path().to_path_buf()));
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| ai_turn(session) && decider(session) == Some(AI),
    );
    session.command(Command::Save);
    let saved = saves(dir.path());
    let mut loaded = GameSession::from_save(&saved[0]).expect("chargement");
    let len = loaded.runner().log().len();
    assert_eq!(loaded.screen_player(), LEA);
    assert_eq!(loaded.shown_player(), AI);
    catch_up(&mut loaded);
    assert!(
        loaded.runner().log().len() > len,
        "l'ordinateur reprend son tour"
    );
}

// Spec #200, L6 : la partie finie, plus rien de l'ordinateur ; l'écran reste sur Léa.
#[test]
fn finished_game_stops_ai() {
    let (mut session, mut lea) = started();
    play_until(&mut session, &mut lea, |_| {}, |_| false);
    assert!(session.is_finished());
    assert_eq!(session.screen_player(), LEA);
    assert_eq!(session.ai_hold(), Duration::ZERO);
    assert!(!session.run_frame(), "plus d'image à redemander");
}
