//! Spec #313 (fil moteur) : la pause de fin de tour de l'ordinateur dans la session. Après le tour
//! d'un ordinateur, l'écran reste sur son côté jusqu'à « Suivant » ; la partie attend. Parties de
//! la spec #200 : Première reconnaissance, graine 7, Léa (Arythea, humain) + Ordinateur 2 (Tovak,
//! Hasard) ; les choix de Léa sont tirés au hasard.

use std::path::Path;
use std::time::{Duration, Instant};

use arcanum_core::{
    AiLevel, AiSeat, Event, GameConfig, Hero, Player, PlayerId, Scenario, Seat, pending_decision,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::preferences::AiSpeed;
use arcanum_players::RandomPlayer;
use arcanum_ui::{AiPace, Command, GameSession, Shortcut, repository_assets_dir};

#[path = "../../arcanum-core/tests/duel/mod.rs"]
mod duel;
mod partie_duel;

const LEA: PlayerId = PlayerId(0);
const AI: PlayerId = PlayerId(1);
const AI_THIRD: PlayerId = PlayerId(2);

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn ai_seat(seed: u64) -> Seat {
    Seat::Ai(AiSeat {
        level: AiLevel::Random,
        seed,
    })
}

fn config() -> GameConfig {
    GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        player_names: vec!["Léa".into(), String::new()],
        seats: vec![Seat::Human, ai_seat(11)],
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
    }
}

/// Léa, Ordinateur 2 et Ordinateur 3.
fn config_two_ai() -> GameConfig {
    GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak, Hero::Goldyx],
        player_names: vec!["Léa".into(), String::new(), String::new()],
        seats: vec![Seat::Human, ai_seat(11), ai_seat(12)],
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
    }
}

fn pace(pause: bool) -> AiPace {
    AiPace {
        pause,
        ..AiPace::default()
    }
}

fn started(config: GameConfig) -> (GameSession, RandomPlayer) {
    let mut session = GameSession::new(config);
    session.run_frame();
    (session, RandomPlayer::new(5))
}

fn decider(session: &GameSession) -> Option<PlayerId> {
    pending_decision(session.runner().state()).map(|decision| decision.player)
}

fn log_len(session: &GameSession) -> usize {
    session.runner().log().len()
}

/// Une image de la session, en laissant finir les animations de l'ordinateur.
fn frame(session: &mut GameSession) {
    if !session.ai_hold().is_zero() {
        session.advance_play_time(session.ai_hold(), true);
    }
    session.run_frame();
}

/// Joue, Léa au hasard et l'ordinateur à son rythme, jusqu'à ce que `stop` dise d'arrêter.
/// Une pause qui ne satisfait pas `stop` est terminée par « Suivant ».
fn play_until(
    session: &mut GameSession,
    lea: &mut RandomPlayer,
    mut stop: impl FnMut(&GameSession) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if stop(session) {
            return;
        }
        assert!(!session.is_finished(), "partie finie avant la condition");
        assert!(
            Instant::now() < deadline,
            "la condition attendue n'est jamais venue"
        );
        if session.ai_pause().is_some() {
            session.command(Command::EndAiPause);
        } else if decider(session) == Some(LEA) && !session.legal_actions().is_empty() {
            let legal = session.legal_actions();
            lea.request(&session.view(), &legal);
            let index = lea.poll().expect("choix immédiat");
            session.command(Command::Play(index));
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
        frame(session);
    }
}

fn paused(session: &GameSession) -> bool {
    session.ai_pause().is_some()
}

/// Des images, du temps qui passe : rien ne doit bouger pendant la pause.
fn idle(session: &mut GameSession) {
    for _ in 0..20 {
        session.advance_play_time(Duration::from_secs(1), true);
        session.run_frame();
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Le dernier `TurnEnded` du journal, et ce qui le suit.
fn since_last_turn_end(session: &GameSession) -> Vec<Event> {
    let entries = session.runner().log().entries();
    let start = entries
        .iter()
        .rposition(|entry| matches!(entry.event, Event::TurnEnded { .. }))
        .unwrap_or(0);
    entries[start..]
        .iter()
        .map(|entry| entry.event.clone())
        .collect()
}

// C7 (session), C8 : après le tour de l'ordinateur, la pause garde son côté à l'écran ; la partie
// attend ; « Suivant » la termine et Léa joue.
#[test]
fn next_ends_pause() {
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, paused);
    assert_eq!(session.ai_pause(), Some(AI));
    assert!(matches!(
        since_last_turn_end(&session).first(),
        Some(Event::TurnEnded { player: AI })
    ));
    assert_eq!(session.shown_player(), AI);
    assert_eq!(session.screen_player(), LEA);
    let len = log_len(&session);
    idle(&mut session);
    assert_eq!(log_len(&session), len, "la partie attend « Suivant »");
    assert_eq!(session.ai_pause(), Some(AI));

    session.command(Command::EndAiPause);
    assert_eq!(session.ai_pause(), None);
    assert_eq!(session.shown_player(), LEA);
    play_until(&mut session, &mut lea, |session| {
        decider(session) == Some(LEA) && !session.legal_actions().is_empty()
    });
}

// C8 : Entrée vaut « Suivant » pendant la pause ; Espace (« Accélérer ») ne la saute pas.
#[test]
fn enter_ends_pause() {
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, paused);
    session.shortcut(Shortcut::RevealHand);
    assert_eq!(session.ai_pause(), Some(AI), "Espace ne saute pas la pause");
    session.shortcut(Shortcut::Confirm);
    assert_eq!(session.ai_pause(), None);
}

// C9 (Q1) : une pause après le tour de chaque ordinateur ; tant qu'elle dure, l'autre ordinateur
// ne joue pas.
#[test]
fn pause_after_each_ai_turn() {
    let (mut session, mut lea) = started(config_two_ai());
    let mut paused_ais = Vec::new();
    for _ in 0..4 {
        play_until(&mut session, &mut lea, paused);
        let ai = session.ai_pause().expect("pause");
        assert!(matches!(
            since_last_turn_end(&session).first(),
            Some(Event::TurnEnded { player }) if *player == ai
        ));
        let len = log_len(&session);
        idle(&mut session);
        assert_eq!(log_len(&session), len, "aucun ordinateur ne joue");
        paused_ais.push(ai);
        session.command(Command::EndAiPause);
        frame(&mut session);
    }
    assert!(paused_ais.contains(&AI), "{paused_ais:?}");
    assert!(paused_ais.contains(&AI_THIRD), "{paused_ais:?}");
}

// C10 : pendant la pause, aucune commande de jeu de Léa n'agit, ni Ctrl+Z ; le Menu et la
// fenêtre Offres restent ; « Accélérer » n'est pas proposé.
#[test]
fn pause_blocks_game_commands() {
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, |session| {
        paused(session) && decider(session) == Some(LEA)
    });
    assert!(session.legal_actions().is_empty());
    let len = log_len(&session);
    session.command(Command::Play(0));
    session.command(Command::Undo);
    session.command(Command::HurryAi);
    session.shortcut(Shortcut::Undo);
    frame(&mut session);
    assert_eq!(log_len(&session), len);
    assert_eq!(session.ai_pause(), Some(AI));
    session.command(Command::OpenOffers);
    assert!(
        session.offers_window(&french()).is_some(),
        "la fenêtre Offres s'ouvre"
    );
}

// C11 : quand le tour de l'ordinateur finit la manche, la pause précède le choix des tactiques
// de la manche suivante.
#[test]
fn pause_before_new_round() {
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, |session| {
        paused(session)
            && since_last_turn_end(session)
                .iter()
                .any(|event| matches!(event, Event::RoundEnded { .. }))
    });
    let len = log_len(&session);
    idle(&mut session);
    assert_eq!(log_len(&session), len, "aucune tactique choisie");
    assert!(
        !since_last_turn_end(&session)
            .iter()
            .any(|event| matches!(event, Event::TacticChosen { .. }))
    );
    assert!(session.legal_actions().is_empty());
    session.command(Command::EndAiPause);
    frame(&mut session);
    assert_eq!(session.ai_pause(), None);
}

fn saves(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    paths.retain(|path| path.extension().is_some_and(|ext| ext == "json"));
    paths.retain(|path| !path.file_stem().is_some_and(|stem| stem == "auto"));
    paths
}

// C13 : sauvegarder pendant la pause est permis ; la partie chargée reprend sans pause.
#[test]
fn load_resumes_without_pause() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let (session, mut lea) = started(config());
    let mut session = session.with_saves_dir(Some(dir.path().to_path_buf()));
    play_until(&mut session, &mut lea, paused);
    session.command(Command::Save);
    let saved = saves(dir.path());
    assert_eq!(saved.len(), 1, "une sauvegarde écrite");
    let mut loaded = GameSession::from_save(&saved[0]).expect("chargement");
    loaded.run_frame();
    assert_eq!(loaded.ai_pause(), None);
    assert_eq!(loaded.shown_player(), loaded.screen_player());
}

// C14 : la pause coupée, les panneaux reviennent au côté de Léa dès la fin du tour de
// l'ordinateur, sans pause.
#[test]
fn no_pause_when_preference_off() {
    let (session, mut lea) = started(config());
    let mut session = session.with_ai_pace(pace(false));
    let mut ai_turns = 0;
    let mut was_ai = false;
    play_until(&mut session, &mut lea, |session| {
        assert_eq!(session.ai_pause(), None);
        let ai = session.shown_player() == AI;
        if was_ai && !ai {
            ai_turns += 1;
        }
        was_ai = ai;
        ai_turns >= 2
    });
}

// C15 : décochée pendant une pause, la pause se termine ; cochée pendant le tour de
// l'ordinateur, la pause vient à la fin de ce tour.
#[test]
fn pause_preference_applies_at_once() {
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, paused);
    session.set_ai_pace(pace(false));
    assert_eq!(session.ai_pause(), None);
    assert_eq!(session.shown_player(), LEA);
    play_until(&mut session, &mut lea, |session| {
        session.shown_player() == AI && decider(session) == Some(AI)
    });
    session.set_ai_pace(pace(true));
    play_until(&mut session, &mut lea, |session| {
        paused(session) || session.shown_player() != AI
    });
    assert_eq!(session.ai_pause(), Some(AI));
}

// C16 : « Accélérer » ou « Animations » décochée ne suppriment pas la pause.
#[test]
fn pause_kept_when_hurried() {
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, |session| {
        session.shown_player() == AI && decider(session) == Some(AI)
    });
    session.command(Command::HurryAi);
    play_until(&mut session, &mut lea, |session| {
        paused(session) || session.shown_player() != AI
    });
    assert_eq!(session.ai_pause(), Some(AI), "accéléré");

    let (session, mut lea) = started(config());
    let mut session = session.with_ai_pace(AiPace {
        animations: false,
        speed: AiSpeed::Fast,
        pause: true,
    });
    play_until(&mut session, &mut lea, |session| {
        paused(session) || (session.shown_player() == LEA && was_ai_turn_end(session))
    });
    assert_eq!(session.ai_pause(), Some(AI), "sans animation");
}

/// Le dernier `TurnEnded` est celui de l'ordinateur, et un tour ou une manche a suivi.
fn was_ai_turn_end(session: &GameSession) -> bool {
    let events = since_last_turn_end(session);
    matches!(events.first(), Some(Event::TurnEnded { player: AI }))
        && events.iter().any(|event| {
            matches!(
                event,
                Event::TurnStarted { .. } | Event::RoundEnded { .. } | Event::GameEnded { .. }
            )
        })
}

// L2 : tous humains, jamais de pause.
#[test]
fn humans_only_never_pause() {
    let (mut session, mut lea) = started(GameConfig {
        seats: vec![Seat::Human, Seat::Human],
        player_names: vec!["Léa".into(), "Sam".into()],
        ..config()
    });
    let mut turn_ends = 0;
    for _ in 0..2_000 {
        if turn_ends >= 3 || session.is_finished() {
            break;
        }
        assert_eq!(session.ai_pause(), None);
        if session.hand_over().is_some() {
            session.command(Command::RevealHand);
        }
        let legal = session.legal_actions();
        if legal.is_empty() {
            frame(&mut session);
            continue;
        }
        lea.request(&session.view(), &legal);
        let index = lea.poll().expect("choix immédiat");
        let before = log_len(&session);
        session.command(Command::Play(index));
        frame(&mut session);
        turn_ends += session.runner().log().entries()[before.min(log_len(&session))..]
            .iter()
            .filter(|entry| matches!(entry.event, Event::TurnEnded { .. }))
            .count();
    }
    assert!(turn_ends >= 3);
}

// C11 (QS2) : quand le tour de l'ordinateur finit la partie, la pause vient avant la fenêtre de
// fin ; « Suivant » la termine.
#[test]
fn pause_before_end_window() {
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, |session| {
        session.is_finished() || paused(session) && finished_by_ai(session)
    });
    assert!(
        finished_by_ai(&session),
        "la partie de la graine 7 finit sur le tour de l'ordinateur"
    );
    assert!(session.is_finished());
    assert_eq!(session.ai_pause(), Some(AI));
    assert_eq!(session.shown_player(), AI);
    session.command(Command::EndAiPause);
    assert_eq!(session.ai_pause(), None);
}

/// La partie a fini sur le tour de l'ordinateur.
fn finished_by_ai(session: &GameSession) -> bool {
    let events = since_last_turn_end(session);
    matches!(events.first(), Some(Event::TurnEnded { player: AI }))
        && events
            .iter()
            .any(|event| matches!(event, Event::GameEnded { .. }))
}

/// Léa sur la case de l'ordinateur (Norowas), à son tour (Conquête éclair, spec #194).
fn duel_session(seed: u64) -> GameSession {
    let posed = partie_duel::log_on_b();
    let mut log = arcanum_core::EventLog::default();
    for (index, entry) in posed.entries().iter().enumerate() {
        let event = match &entry.event {
            Event::GameStarted { config } if index == 0 => Event::GameStarted {
                config: GameConfig {
                    seats: vec![Seat::Human, ai_seat(seed)],
                    ..config.clone()
                },
            },
            event => event.clone(),
        };
        log.push(entry.decision, event);
    }
    let mut session =
        GameSession::from_log(log, arcanum_core::RngPositions::new()).expect("journal valide");
    session.run_frame();
    session
}

// L3 (spec #194) : Léa attaque l'ordinateur, qui se défend complètement et finit son tour pendant
// celui de Léa ; son tour suivant est passé : aucune pause, ni à la fin du tour de Léa ni après.
#[test]
fn skipped_ai_turn_has_no_pause() {
    // Graine 15 : sa défense est complète.
    let mut session = duel_session(15);
    let attack = session
        .legal_actions()
        .iter()
        .position(|action| *action == duel::attack_b())
        .expect("Léa peut attaquer l'ordinateur");
    session.command(Command::Play(attack));
    let full = |session: &GameSession| {
        session.runner().log().entries().iter().any(|entry| {
            matches!(
                entry.event,
                Event::DuelAttended {
                    player: AI,
                    full: true
                }
            )
        })
    };
    let mut lea = RandomPlayer::new(3);
    let deadline = Instant::now() + Duration::from_secs(30);
    // Jusqu'au deuxième tour de Léa qui suit la défense : celui de l'ordinateur est passé.
    let lea_turns = |session: &GameSession| {
        session
            .runner()
            .log()
            .entries()
            .iter()
            .filter(|entry| matches!(entry.event, Event::TurnStarted { player: LEA, .. }))
            .count()
    };
    let start = lea_turns(&session);
    while lea_turns(&session) < start + 1 {
        assert!(Instant::now() < deadline, "le tour de Léa finit");
        assert_eq!(session.ai_pause(), None, "aucune pause");
        // Spec #252 : le résultat du combat, « Continuer ».
        session.command(Command::CloseDuelResult);
        if decider(&session) == Some(LEA) && !session.legal_actions().is_empty() {
            let legal = session.legal_actions();
            let pass = [
                arcanum_core::Action::EndDuelDamage,
                arcanum_core::Action::PassDuelAttack,
            ]
            .iter()
            .find_map(|wanted| legal.iter().position(|action| action == wanted));
            let index = pass.unwrap_or_else(|| {
                lea.request(&session.view(), &legal);
                lea.poll().expect("choix immédiat")
            });
            session.command(Command::Play(index));
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
        frame(&mut session);
    }
    assert!(full(&session), "la défense de l'ordinateur est complète");
    assert_eq!(session.ai_pause(), None);
}
