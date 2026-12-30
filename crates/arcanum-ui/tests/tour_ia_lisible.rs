//! Spec #313 : la pause de fin de tour de l'ordinateur dans la session et à l'écran, et la défausse
//! et le tour précédent des autres joueurs depuis leur encart. Après le tour d'un ordinateur,
//! l'écran reste sur son côté jusqu'à « Suivant » ; la partie attend. Parties de la spec #200 :
//! Première reconnaissance, graine 7, Léa (Arythea, humain) + Ordinateur 2 (Tovak, Hasard) ; les
//! choix de Léa sont tirés au hasard.

use std::path::Path;
use std::time::{Duration, Instant};

use arcanum_core::{
    AiLevel, AiSeat, Event, GameConfig, Hero, OpponentView, Player, PlayerId, Scenario, Seat,
    pending_decision,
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
    assert_eq!(
        session.screen(&french()).tactic_choice,
        None,
        "aucune fenêtre de choix pendant la pause (C10)"
    );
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
    let screen = session.screen(&french());
    assert_eq!(
        screen.score_window, None,
        "la fenêtre de fin attend « Suivant »"
    );
    assert_eq!(screen.reopen_score, None);
    assert!(screen.ai_pause.is_some());
    session.command(Command::EndAiPause);
    assert_eq!(session.ai_pause(), None);
    assert!(session.screen(&french()).score_window.is_some());

    // C22 : la partie finie, les boutons de l'encart de l'ordinateur restent actifs.
    let card = ai_card(&session, AI);
    assert_eq!(
        card.discard.and_then(|button| button.command),
        Some(Command::OpenPlayerDiscard(AI))
    );
    assert_eq!(
        card.previous_turn.and_then(|button| button.command),
        Some(Command::OpenPreviousTurn(AI))
    );
    session.command(Command::OpenPreviousTurn(AI));
    assert!(session.previous_turn_window(&french()).is_some());
    session.command(Command::OpenPlayerDiscard(AI));
    assert!(session.discard_window(&french()).is_some());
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

// --- Fil écran ---

/// Ce que la vue de Léa montre de l'autre joueur `player`.
fn opponent(session: &GameSession, player: PlayerId) -> OpponentView {
    session
        .view()
        .opponents
        .into_iter()
        .find(|opponent| opponent.player == player)
        .expect("l'autre joueur dans la vue")
}

/// L'encart « Ordre du tour » du joueur `player`.
fn ai_card(session: &GameSession, player: PlayerId) -> arcanum_ui::TurnOrderCard {
    session
        .screen(&french())
        .turn_order
        .expect("encarts")
        .cards
        .into_iter()
        .find(|card| card.player == Some(player))
        .expect("son encart")
}

/// Une pause après un tour de l'ordinateur avec des cartes jouées et une défausse.
fn paused_after_cards(session: &GameSession) -> bool {
    paused(session) && {
        let ai = opponent(session, AI);
        ai.previous_turn
            .as_ref()
            .is_some_and(|turn| !turn.cards.is_empty())
            && !ai.discard.is_empty()
    }
}

// C7 : pendant la pause, l'écran montre le côté de l'ordinateur tel qu'à la fin de son tour (ses
// cartes jouées et ses faits du tour précédent) et le bandeau « a fini son tour. », « Suivant ».
#[test]
fn pause_keeps_ai_side_after_its_turn() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, paused_after_cards);
    let ai = opponent(&session, AI);
    let previous = ai.previous_turn.clone().expect("un tour fini");
    let screen = session.screen(&catalog);
    assert_eq!(screen.shown_player, AI);
    assert!(screen.hand.is_empty(), "aucune carte de Léa à l'écran");
    assert_eq!(screen.play_area_title, "Zone de jeu de Ordinateur 2");
    let cards: Vec<_> = screen.play_area.iter().map(|line| line.card).collect();
    let played: Vec<_> = previous.cards.iter().map(|card| card.card).collect();
    assert_eq!(cards, played, "ses cartes du tour");
    assert_eq!(screen.play_area_empty, None);
    assert_eq!(
        screen.turn_facts.is_empty(),
        previous.facts.is_empty(),
        "ses faits du tour"
    );
    assert_eq!(
        screen.nothing_this_turn.is_some(),
        previous.facts.is_empty()
    );
    assert_eq!(screen.points.icons[0].value, ai.move_points.to_string());
    let banner = screen.ai_pause.expect("bandeau de pause");
    assert_eq!(banner.text, "Ordinateur 2 a fini son tour.");
    assert_eq!(banner.next.label, "Suivant");
    assert_eq!(banner.next.command, Command::EndAiPause);
    assert_eq!(
        banner.next.shortcut,
        arcanum_ui::shortcut_label(Shortcut::Confirm, &catalog)
    );
    assert_eq!(screen.ai_banner, None, "ni « réfléchit… » ni « Accélérer »");

    session.command(Command::EndAiPause);
    let screen = session.screen(&catalog);
    assert_eq!(screen.ai_pause, None);
    assert_eq!(screen.shown_player, LEA);
    assert_eq!(screen.play_area_title, "Zone de jeu");
}

// C12 (QS1) : Léa, Sam et Ordinateur 3 ; quand l'humain qui suit n'avait pas l'écran, la pause et
// le bandeau de passage ne font qu'un : « a fini son tour. » puis « à vous de jouer », « Voir ma
// main » et pas de « Suivant » ; le côté de l'ordinateur reste jusqu'à « Voir ma main ». Sinon,
// la pause seule.
#[test]
fn pause_merges_with_hand_over() {
    let catalog = french();
    let mut session = GameSession::new(GameConfig {
        heroes: vec![Hero::Arythea, Hero::Goldyx, Hero::Tovak],
        player_names: vec!["Léa".into(), "Sam".into(), String::new()],
        seats: vec![Seat::Human, Seat::Human, ai_seat(11)],
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
    });
    session.run_frame();
    let mut humans = RandomPlayer::new(5);
    let (mut merged, mut alone) = (0, 0);
    let deadline = Instant::now() + Duration::from_secs(60);
    while merged == 0 || alone == 0 {
        assert!(Instant::now() < deadline, "pauses fondue et seule");
        assert!(!session.is_finished());
        if paused(&session) {
            let screen = session.screen(&catalog);
            assert_eq!(screen.shown_player, AI_THIRD, "le côté de l'ordinateur");
            if let Some(hand_over) = screen.hand_over {
                assert_eq!(
                    hand_over.turn_over.as_deref(),
                    Some("Ordinateur 3 a fini son tour.")
                );
                let name = if hand_over.player == LEA {
                    "Léa"
                } else {
                    "Sam"
                };
                assert_eq!(hand_over.title, format!("{name}, à vous de jouer"));
                assert_eq!(hand_over.reveal.label, "Voir ma main");
                assert_eq!(screen.ai_pause, None, "pas de « Suivant »");
                // Issue #421 : les panneaux montrent l'ordinateur, sa main reste comptée.
                assert!(
                    screen.hand_title.starts_with("Main de Ordinateur 3 : "),
                    "{}",
                    screen.hand_title
                );
                assert!(!screen.hand_tooltip.is_empty());
                session.command(Command::RevealHand);
                assert_eq!(session.ai_pause(), None);
                assert_eq!(session.shown_player(), hand_over.player);
                merged += 1;
            } else {
                assert!(screen.ai_pause.is_some(), "la pause seule");
                session.command(Command::EndAiPause);
                alone += 1;
            }
        } else if session.hand_over().is_some() {
            session.command(Command::RevealHand);
        } else if decider(&session).is_some_and(|player| player != AI_THIRD)
            && !session.legal_actions().is_empty()
        {
            let legal = session.legal_actions();
            humans.request(&session.view(), &legal);
            let index = humans.poll().expect("choix immédiat");
            session.command(Command::Play(index));
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
        frame(&mut session);
    }
}

// C18 : l'encart de chaque autre joueur porte « Défausse » et « Tour précédent », grisés tant
// que sa défausse est vide et qu'il n'a fini aucun tour ; celui de Léa n'en a pas.
#[test]
fn turn_order_cards_have_discard_and_previous_turn() {
    let (mut session, mut lea) = started(config());
    let card = ai_card(&session, AI);
    let discard = card.discard.expect("« Défausse »");
    assert_eq!(discard.label, "Défausse 0");
    assert_eq!(discard.command, None, "défausse vide");
    let previous = card.previous_turn.expect("« Tour précédent »");
    assert_eq!(previous.label, "Tour préc.");
    assert_eq!(previous.tooltip.as_deref(), Some("Tour précédent"));
    assert_eq!(previous.command, None, "aucun tour terminé");
    let own = ai_card(&session, LEA);
    assert_eq!((own.discard, own.previous_turn), (None, None));

    play_until(&mut session, &mut lea, paused_after_cards);
    let card = ai_card(&session, AI);
    assert_eq!(
        card.discard.and_then(|button| button.command),
        Some(Command::OpenPlayerDiscard(AI))
    );
    assert_eq!(
        card.previous_turn.and_then(|button| button.command),
        Some(Command::OpenPreviousTurn(AI))
    );
}

// C19, C10 : « Défausse » de l'encart ouvre « Défausse de Ordinateur 2 », la dernière carte posée
// en tête, même pendant la pause ; Fermer ou Échap la ferment.
#[test]
fn opponent_discard_window() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, paused_after_cards);
    let pile = opponent(&session, AI).discard;
    session.command(Command::OpenPlayerDiscard(AI));
    let window = session.discard_window(&catalog).expect("sa défausse");
    assert_eq!(window.title, "Défausse de Ordinateur 2");
    assert_eq!(window.cards.len(), pile.len());
    assert_eq!(
        window.cards.first().map(|shown| shown.card.name.clone()),
        pile.last()
            .map(|card| catalog.text(card.card().label_key())),
        "la dernière posée en tête"
    );
    assert_eq!(
        window.close.map(|button| button.command),
        Some(Command::CloseDiscard)
    );
    session.shortcut(Shortcut::Cancel);
    assert_eq!(session.discard_window(&catalog), None);
    assert_eq!(
        session.ai_pause(),
        Some(AI),
        "Échap ne termine pas la pause"
    );
    session.command(Command::OpenPlayerDiscard(AI));
    session.command(Command::CloseDiscard);
    assert_eq!(session.discard_window(&catalog), None);
    session.command(Command::OpenPlayerDiscard(PlayerId(7)));
    assert_eq!(session.discard_window(&catalog), None, "joueur inconnu");
}

// C20 : pendant la pause, « Défausse n » du côté de l'ordinateur ouvre sa défausse.
#[test]
fn ai_side_discard_opens() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, paused_after_cards);
    let count = opponent(&session, AI).discard.len();
    let button = session.screen(&catalog).discard_button;
    assert_eq!(button.label, format!("Défausse {count}"));
    assert_eq!(button.command, Some(Command::OpenPlayerDiscard(AI)));
    // Issue #468 : la touche D ouvre toujours la défausse de Léa, dont l'encart reste affiché.
    assert_eq!(button.shortcut, None);
}

// C21 : « Tour précédent » ouvre « Tour précédent de Ordinateur 2 » : ses cartes jouées puis ses
// faits, comme pendant la pause ; Fermer ou Échap la ferment. Elle s'ouvre aussi pendant le tour
// de Léa et pendant celui de l'ordinateur, où elle montre son tour d'avant (C4).
#[test]
fn previous_turn_window() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    assert_eq!(session.previous_turn_window(&catalog), None);
    session.command(Command::OpenPreviousTurn(AI));
    assert_eq!(
        session.previous_turn_window(&catalog),
        None,
        "aucun tour terminé"
    );
    play_until(&mut session, &mut lea, paused_after_cards);
    let paused_screen = session.screen(&catalog);
    session.command(Command::OpenPreviousTurn(AI));
    let window = session.previous_turn_window(&catalog).expect("la fenêtre");
    assert_eq!(window.title, "Tour précédent de Ordinateur 2");
    assert_eq!(
        window.play_area, paused_screen.play_area,
        "même contenu que la pause"
    );
    assert_eq!(window.turn_facts, paused_screen.turn_facts);
    assert_eq!(window.nothing_this_turn, paused_screen.nothing_this_turn);
    assert_eq!(window.close.label, "Fermer");
    assert_eq!(window.close.command, Command::ClosePreviousTurn);
    session.shortcut(Shortcut::Cancel);
    assert_eq!(session.previous_turn_window(&catalog), None);
    assert_eq!(session.ai_pause(), Some(AI));

    // Pendant le tour de Léa.
    session.command(Command::EndAiPause);
    frame(&mut session);
    session.command(Command::OpenPreviousTurn(AI));
    assert_eq!(
        session
            .previous_turn_window(&catalog)
            .map(|window| window.play_area),
        Some(paused_screen.play_area.clone())
    );
    session.command(Command::ClosePreviousTurn);
    assert_eq!(session.previous_turn_window(&catalog), None);

    // Pendant le tour suivant de l'ordinateur : son tour d'avant.
    play_until(&mut session, &mut lea, |session| {
        session.shown_player() == AI && !paused(session)
    });
    session.command(Command::OpenPreviousTurn(AI));
    assert_eq!(
        session
            .previous_turn_window(&catalog)
            .map(|window| window.play_area),
        Some(paused_screen.play_area)
    );
}

// L1 : en solo, aucun autre joueur, aucun bouton nouveau ; le fantôme garde ses encarts.
#[test]
fn solo_has_no_previous_turn_button() {
    let mut session = GameSession::new(GameConfig::solo(
        7,
        Scenario::first_reconnaissance(),
        Hero::Arythea,
    ));
    session.run_frame();
    let cards = session
        .screen(&french())
        .turn_order
        .expect("le joueur et le fantôme")
        .cards;
    assert_eq!(cards.len(), 2);
    assert!(
        cards
            .iter()
            .all(|card| card.discard.is_none() && card.previous_turn.is_none())
    );
}

// L2 : tous humains, les boutons sont sur l'encart de l'autre joueur.
#[test]
fn humans_only_have_turn_order_buttons() {
    let (session, _) = started(GameConfig {
        seats: vec![Seat::Human, Seat::Human],
        player_names: vec!["Léa".into(), "Sam".into()],
        ..config()
    });
    let screen_player = session.screen_player();
    let other = PlayerId(1 - screen_player.0);
    let card = ai_card(&session, other);
    assert!(card.discard.is_some() && card.previous_turn.is_some());
    let own = ai_card(&session, screen_player);
    assert!(own.discard.is_none() && own.previous_turn.is_none());
}

// L7 : une seule fenêtre de pile à la fois : la défausse de l'ordinateur, son tour précédent et
// la défausse de Léa se remplacent.
#[test]
fn one_pile_window_at_a_time() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, |session| {
        paused_after_cards(session) && !session.view().discard.is_empty()
    });
    session.command(Command::EndAiPause);
    frame(&mut session);
    session.command(Command::OpenPlayerDiscard(AI));
    session.command(Command::OpenPreviousTurn(AI));
    assert_eq!(session.discard_window(&catalog), None);
    assert!(session.previous_turn_window(&catalog).is_some());
    session.command(Command::OpenDiscard);
    assert_eq!(session.previous_turn_window(&catalog), None);
    assert_eq!(
        session.discard_window(&catalog).map(|window| window.title),
        Some("Défausse".to_owned())
    );
    session.command(Command::OpenPlayerDiscard(AI));
    assert_eq!(
        session.discard_window(&catalog).map(|window| window.title),
        Some("Défausse de Ordinateur 2".to_owned())
    );
    session.command(Command::OpenPreviousTurn(AI));
    session.command(Command::OpenPlayerDiscard(AI));
    assert_eq!(session.previous_turn_window(&catalog), None);
}

/// L'ordinateur a annoncé la fin de la manche à son dernier tour.
fn ai_announced(session: &GameSession) -> bool {
    let entries = session.runner().log().entries();
    let Some(start) = entries
        .iter()
        .rposition(|entry| matches!(entry.event, Event::TurnStarted { player: AI, .. }))
    else {
        return false;
    };
    entries[start..]
        .iter()
        .any(|entry| matches!(entry.event, Event::EndOfRoundAnnounced { player: AI }))
}

// L4 (MKUE p. 6, 3) : l'ordinateur qui annonce la fin de la manche au lieu de jouer finit un tour
// sans carte jouée : la pause vient, sa zone de jeu est vide, « Rien de marquant ».
#[test]
fn pause_after_announcement() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, |session| {
        paused(session) && ai_announced(session)
    });
    let screen = session.screen(&catalog);
    assert_eq!(screen.shown_player, AI);
    assert!(screen.play_area.is_empty());
    assert_eq!(
        screen.nothing_this_turn.as_deref(),
        Some("Rien de marquant")
    );
    assert!(screen.ai_pause.is_some());
}

// Spec #369, L3 (MKUE p. 6, 3) : la pause montre le tour de l'ordinateur ; le bandeau du dernier
// tour de Léa attend « Suivant ».
#[test]
fn last_turn_banner_waits_for_the_end_of_the_pause() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, |session| {
        paused(session) && session.view().round_announced_by == Some(AI)
    });
    assert_eq!(session.screen(&catalog).round_last_turn, None);
    session.command(Command::EndAiPause);
    session.run_frame();
    assert_eq!(
        session.screen(&catalog).round_last_turn.as_deref(),
        Some("Dernier tour de la manche : Ordinateur 2 a annoncé la fin")
    );
}

// Issue #470 : « Dernier tour de la partie » attend aussi « Suivant ».
#[test]
fn game_last_turn_banner_waits_for_the_end_of_the_pause() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    // Au début d'un tour de Léa, l'annonce posée : l'ordinateur joue son dernier tour, puis elle.
    play_until(&mut session, &mut lea, |session| {
        matches!(
            session.runner().log().entries().last(),
            Some(entry) if matches!(entry.event, Event::TurnStarted { player: LEA, .. })
        ) && !paused(session)
    });
    let mut log = arcanum_core::EventLog::default();
    let mut decision = 0;
    for entry in session.runner().log().entries() {
        decision = entry.decision;
        log.push(decision, entry.event.clone());
    }
    log.push(decision, Event::LastTurnAnnounced { player: LEA });
    let mut session =
        GameSession::from_log(log, arcanum_core::RngPositions::new()).expect("journal valide");
    session.run_frame();
    play_until(&mut session, &mut lea, paused);
    assert!(session.view().on_last_turn);
    assert_eq!(session.screen(&catalog).last_turn, None);
    session.command(Command::EndAiPause);
    session.run_frame();
    assert_eq!(
        session.screen(&catalog).last_turn.as_deref(),
        Some("Dernier tour de la partie")
    );
}

// Issue #321 : l'annonce de la fin de la manche finit un tour sans carte ni fait ; « Tour
// précédent » de son encart est actif et la fenêtre dit « Rien de marquant ».
#[test]
fn previous_turn_open_after_empty_turn() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    play_until(&mut session, &mut lea, |session| {
        paused(session) && ai_announced(session)
    });
    assert_eq!(
        ai_card(&session, AI)
            .previous_turn
            .and_then(|button| button.command),
        Some(Command::OpenPreviousTurn(AI))
    );
    session.command(Command::OpenPreviousTurn(AI));
    let window = session.previous_turn_window(&catalog).expect("la fenêtre");
    assert!(window.play_area.is_empty());
    assert_eq!(
        window.nothing_this_turn.as_deref(),
        Some("Rien de marquant")
    );
}

// Issue #322 : pendant le bandeau de passage, la défausse et le tour précédent des autres
// s'ouvrent et se ferment (publics), alors que le jeu reste bloqué.
#[test]
fn hand_over_lets_consultation_windows_act() {
    let catalog = french();
    let mut session = GameSession::new(GameConfig {
        heroes: vec![Hero::Arythea, Hero::Goldyx, Hero::Tovak],
        player_names: vec!["Léa".into(), "Sam".into(), String::new()],
        seats: vec![Seat::Human, Seat::Human, ai_seat(11)],
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
    });
    session.run_frame();
    let mut humans = RandomPlayer::new(5);
    let deadline = Instant::now() + Duration::from_secs(60);
    // Un bandeau de passage où Ordinateur 3 a déjà fini un tour.
    while !(session.hand_over().is_some() && opponent(&session, AI_THIRD).previous_turn.is_some()) {
        assert!(Instant::now() < deadline, "un bandeau de passage");
        if session.hand_over().is_some() {
            session.command(Command::RevealHand);
        } else if paused(&session) {
            session.command(Command::EndAiPause);
        } else if decider(&session).is_some_and(|player| player != AI_THIRD)
            && !session.legal_actions().is_empty()
        {
            let legal = session.legal_actions();
            humans.request(&session.view(), &legal);
            let index = humans.poll().expect("choix immédiat");
            session.command(Command::Play(index));
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
        frame(&mut session);
    }
    let other = AI_THIRD;
    session.command(Command::OpenPreviousTurn(other));
    assert!(session.previous_turn_window(&catalog).is_some());
    session.command(Command::ClosePreviousTurn);
    assert_eq!(session.previous_turn_window(&catalog), None);
    session.command(Command::OpenPlayerDiscard(other));
    assert!(session.discard_window(&catalog).is_some());
    session.shortcut(Shortcut::Cancel);
    assert_eq!(session.discard_window(&catalog), None);
    assert!(session.hand_over().is_some(), "le bandeau reste");
}

// Issue #468 : le ruban nomme les ordinateurs en court, et le nom complet reste sur l'encart ; les
// encarts des autres joueurs suivent les sièges, pas l'ordre du tour.
#[test]
fn ribbon_names_and_fixed_places() {
    let (mut session, mut lea) = started(config_two_ai());
    let section = session.screen(&french()).turn_order.expect("ruban");
    let chip = |player: PlayerId| {
        section
            .cards
            .iter()
            .find(|card| card.player == Some(player))
            .map(|card| (card.chip.as_str(), card.own))
    };
    assert_eq!(chip(LEA), Some(("Vous", true)));
    assert_eq!(chip(AI), Some(("Ordi. 2", false)));
    assert_eq!(chip(AI_THIRD), Some(("Ordi. 3", false)));
    let mut orders = std::collections::BTreeSet::new();
    for _ in 0..400 {
        let section = session.screen(&french()).turn_order.expect("ruban");
        let others: Vec<_> = section.others().iter().map(|card| card.player).collect();
        assert_eq!(others, [Some(AI), Some(AI_THIRD)]);
        orders.insert(
            section
                .cards
                .iter()
                .map(|card| card.player)
                .collect::<Vec<_>>(),
        );
        if orders.len() > 1 {
            break;
        }
        let round = session.view().round;
        play_until(&mut session, &mut lea, |session| {
            session.view().round > round || paused(session)
        });
        idle_pause(&mut session);
    }
    assert!(
        orders.len() > 1,
        "l'ordre du tour a changé au moins une fois"
    );
}

// Issue #468 : un ordinateur nommé garde son nom dans le ruban ; un humain sans nom n'est pas un
// ordinateur.
#[test]
fn ribbon_keeps_entered_names() {
    let chip = |session: &GameSession, player: PlayerId| {
        let section = session.screen(&french()).turn_order.expect("ruban");
        let card = section
            .cards
            .into_iter()
            .find(|card| card.player == Some(player));
        card.map(|card| card.chip)
    };
    let mut named = config_two_ai();
    named.player_names[1] = "Hal".into();
    let (session, _) = started(named);
    assert_eq!(chip(&session, AI).as_deref(), Some("Hal"));
    let mut humans = config_two_ai();
    humans.seats[2] = arcanum_core::Seat::Human;
    humans.player_names[0] = String::new();
    let (session, _) = started(humans);
    // Le siège qui choisit sa tactique le premier est « Vous » ; l'autre humain garde sa place.
    assert_eq!(chip(&session, AI_THIRD).as_deref(), Some("Vous"));
    assert_eq!(chip(&session, LEA).as_deref(), Some("Joueur 1"));
}

/// Passe la pause en cours, s'il y en a une.
fn idle_pause(session: &mut GameSession) {
    if paused(session) {
        session.command(Command::EndAiPause);
        frame(session);
    }
}

// Issue #468 ; spec #200, C12 : pendant le tour d'un ordinateur, l'encart de Léa garde ses valeurs,
// sans bouton de tactique, et le liseré passe sur l'ordinateur, pause comprise.
#[test]
fn own_side_stays_during_ai_turn() {
    let catalog = french();
    let (mut session, mut lea) = started(config());
    assert_eq!(session.screen(&catalog).own_side, None);
    play_until(&mut session, &mut lea, paused_after_cards);
    let screen = session.screen(&catalog);
    let own = screen.own_side.expect("l'encart de Léa");
    let view = session.view();
    let name = |portrait: Option<arcanum_ui::HeroPortrait>| portrait.map(|hero| hero.name);
    assert_eq!(name(own.portrait).as_deref(), Some("Léa · Arythea"));
    assert_eq!(
        name(screen.portrait).as_deref(),
        Some("Ordinateur 2 · Tovak")
    );
    assert_eq!(own.deck, format!("Deck {}", view.deck_size));
    assert_eq!(
        own.discard.label,
        format!("Défausse {}", view.discard.len())
    );
    assert!(own.tactic.expect("sa tactique").buttons.is_empty());
    let current: Vec<_> = screen
        .turn_order
        .expect("ruban")
        .cards
        .into_iter()
        .filter(|card| card.current)
        .map(|card| card.player)
        .collect();
    assert_eq!(current, [Some(AI)]);
}
