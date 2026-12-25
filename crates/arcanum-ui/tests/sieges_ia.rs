//! Spec #200 : la session d'une partie avec un ordinateur (fil moteur) : joueur de l'écran (C11),
//! cadence (C14), Accélérer (C20), rien n'attend l'ordinateur (C21), retour en arrière (C23),
//! résultat d'un combat entre joueurs (C24), chargement, sauvegarde et fin de partie (L4 à L6).
//! Léa (Arythea) joue contre Ordinateur 2 (Tovak, Hasard) ; les choix de Léa sont tirés au hasard.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use arcanum_core::{
    Action, AiLevel, AiSeat, Event, EventLog, GameConfig, Hero, Player, PlayerId, RngPositions,
    Scenario, ScenarioId, Seat, pending_decision,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_players::RandomPlayer;
use arcanum_players::ai_seed;
use arcanum_ui::{
    ClientSession, Command, GameSession, NewGameStep, PlayerRow, SeatChoice, form_config,
    repository_assets_dir,
};

#[path = "../../arcanum-core/tests/duel/mod.rs"]
mod duel;
mod partie_duel;

mod animations_ia;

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

/// Le tour en cours est celui de l'ordinateur ; l'annonce de la fin de la manche tient lieu de
/// tour (MKUE p. 6, 3).
fn ai_turn(session: &GameSession) -> bool {
    session
        .runner()
        .log()
        .entries()
        .iter()
        .rev()
        .find_map(|entry| match entry.event {
            Event::TurnStarted { player, .. } => Some(player == AI),
            Event::TurnEnded { .. } | Event::EndOfRoundAnnounced { .. } => Some(false),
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

/// Spec #313 : la pause de fin de tour coupée, pour que l'ordinateur enchaîne comme dans la spec
/// #200 ; elle a ses propres tests (`tour_ia_lisible.rs`).
fn no_pause() -> arcanum_ui::AiPace {
    arcanum_ui::AiPace {
        pause: false,
        ..arcanum_ui::AiPace::default()
    }
}

fn started() -> (GameSession, RandomPlayer) {
    let mut session = GameSession::new(config()).with_ai_pace(no_pause());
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

/// La partie posée `posed`, avec ces sièges.
fn seated_session(posed: &EventLog, seats: &[Seat]) -> GameSession {
    let mut log = EventLog::default();
    for (index, entry) in posed.entries().iter().enumerate() {
        let event = match &entry.event {
            Event::GameStarted { config } if index == 0 => Event::GameStarted {
                config: GameConfig {
                    seats: seats.to_vec(),
                    ..config.clone()
                },
            },
            event => event.clone(),
        };
        log.push(entry.decision, event);
    }
    let mut session = GameSession::from_log(log, RngPositions::new()).expect("journal valide");
    session.run_frame();
    session
}

/// Léa sur la case de l'ordinateur (Sam, Norowas), à son tour (Conquête éclair).
fn duel_session() -> GameSession {
    let session = seated_session(&partie_duel::log_on_b(), &[Seat::Human, ai_seat()]);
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

// --- Écran : le côté de l'ordinateur (fil écran) ---

/// Sam, humain, attaqué par l'ordinateur (à la place de Léa) pendant le tour de celui-ci.
const SAM: PlayerId = PlayerId(1);
const AGGRESSOR: PlayerId = PlayerId(0);

fn attacked_session() -> GameSession {
    let session = seated_session(&partie_duel::log_attacking_b(), &[ai_seat(), Seat::Human])
        .with_ai_pace(no_pause());
    assert_eq!(decider(&session), Some(SAM), "Sam choisit sa défense");
    session
}

fn logged(session: &GameSession, wanted: impl Fn(&Event) -> bool) -> bool {
    let log = session.runner().log();
    log.entries().iter().any(|entry| wanted(&entry.event))
}

/// L'écran est celui de Sam : sa main, ses panneaux, et rien à accélérer.
fn assert_own_side(session: &GameSession) {
    let screen = session.screen(&french());
    assert_eq!(session.shown_player(), SAM);
    assert_eq!(screen.shown_player, SAM);
    assert_eq!(
        screen.hidden_hand, None,
        "pas la main masquée de l'ordinateur"
    );
    assert_eq!(screen.hand.len(), session.view().hand.len());
    assert_eq!(screen.ai_banner, None, "ni « réfléchit… » ni « Accélérer »");
}

/// Sam laisse passer chaque étape du combat, l'ordinateur joue, jusqu'à la fin du combat ;
/// `check` voit la session à chaque décision de Sam.
fn sam_lets_duel_end(session: &mut GameSession, full: bool, check: impl Fn(&GameSession)) {
    check(session);
    let mut wanted = duel::attend(full);
    let deadline = Instant::now() + Duration::from_secs(20);
    let ended =
        |session: &GameSession| logged(session, |event| matches!(event, Event::DuelEnded { .. }));
    loop {
        assert!(Instant::now() < deadline, "le combat finit");
        let legal = session.legal_actions();
        let index = legal
            .iter()
            .position(|action| *action == wanted)
            .or_else(|| {
                [
                    Action::EndDuelDamage,
                    Action::PassDuelAttack,
                    Action::DeclareDuelBlock,
                ]
                .iter()
                .find_map(|pass| legal.iter().position(|action| action == pass))
            })
            .unwrap_or(0);
        session.command(Command::Play(index));
        session.run_frame();
        wanted = Action::PassDuelAttack;
        while decider(session) != Some(SAM) || !session.ai_hold().is_zero() {
            assert!(Instant::now() < deadline, "l'ordinateur ne répond pas");
            session.run_frame();
            session.advance_play_time(session.ai_hold(), true);
            if ended(session) {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        if ended(session) {
            return;
        }
        check(session);
    }
}

// Spec #200, C12 et C20 (MKUE p. 12, 3) : attaqué par l'ordinateur, Sam voit sa main et ses
// panneaux à chacune de ses décisions, défense complète ou partielle.
#[test]
fn attacked_human_sees_own_side() {
    for full in [true, false] {
        let mut session = attacked_session();
        sam_lets_duel_end(&mut session, full, assert_own_side);
    }
}

// Spec #200, C12 (MKUE p. 12, 3.a) : après une défense complète, Sam finit son tour depuis son
// écran ; puis l'ordinateur reprend le sien, et ses panneaux avec « Accélérer ».
#[test]
fn full_defender_ends_turn_then_ai_resumes() {
    let mut session = attacked_session();
    sam_lets_duel_end(&mut session, true, |_| {});
    session.command(Command::CloseDuelResult);
    let deadline = Instant::now() + Duration::from_secs(10);
    while decider(&session) != Some(SAM) {
        assert!(Instant::now() < deadline, "Sam finit son tour");
        session.advance_play_time(session.ai_hold(), true);
        session.run_frame();
    }
    assert_own_side(&session);
    let index = session
        .legal_actions()
        .iter()
        .position(|action| matches!(action, Action::EndTurn { .. }))
        .expect("Sam peut finir son tour");
    session.command(Command::Play(index));
    session.run_frame();
    assert_eq!(
        decider(&session),
        Some(AGGRESSOR),
        "l'ordinateur reprend son tour"
    );
    assert_eq!(session.shown_player(), AGGRESSOR);
    let banner = session.screen(&french()).ai_banner;
    assert!(banner.is_some_and(|banner| banner.hurry.is_some()));
}

// Spec #200, C20 : pendant une décision de Sam, Espace n'accélère pas l'ordinateur, dont les
// coups suivants restent animés.
#[test]
fn space_never_hurries_during_human_decision() {
    let mut session = attacked_session();
    session.shortcut(arcanum_ui::Shortcut::RevealHand);
    sam_lets_duel_end(&mut session, true, |_| {});
    assert!(session.ai_move().is_some(), "un coup animé de l'ordinateur");
}

// Spec #200, C12 (MKUE p. 13, spec #197) : entraîné par l'ordinateur dans un assaut coopératif,
// Sam mène le sien depuis son écran.
#[test]
fn cooperative_invitee_sees_own_side() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/parties/assaut-cooperatif-echec.json");
    let players = (0..2)
        .map(|_| Box::new(RandomPlayer::new(1)) as Box<dyn Player>)
        .collect();
    let posed = arcanum_persistance::load(&path)
        .expect("partie préparée")
        .resume(players)
        .expect("journal valide");
    let session = seated_session(posed.log(), &[ai_seat(), Seat::Human]);
    assert_eq!(decider(&session), Some(SAM), "à Sam d'attaquer");
    assert_own_side(&session);
}

fn ai_side(session: &GameSession) -> arcanum_core::OpponentView {
    session
        .view()
        .opponents
        .into_iter()
        .find(|opponent| opponent.player == AI)
        .expect("l'ordinateur dans la vue de Léa")
}

// Spec #200, C12 : pendant le tour de l'ordinateur, les panneaux montrent son côté (main masquée,
// unités, compétences, en-tête, points, jetons, zone de jeu, faits du tour), sans bouton de jeu
// actif ; à la fin de son tour, ils reviennent au côté de Léa.
#[test]
fn panels_show_ai_side_during_its_turn() {
    let catalog = french();
    let (mut session, mut lea) = started();
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| ai_turn(session) && !ai_side(session).play_area.is_empty(),
    );
    let screen = session.screen(&catalog);
    let ai = ai_side(&session);
    assert_eq!(screen.shown_player, AI);
    assert_eq!(screen.hidden_hand, Some(ai.hand_size));
    assert!(screen.hand.is_empty(), "aucune carte de Léa à l'écran");
    assert_eq!(
        screen.hand_title,
        format!("Main de Ordinateur 2 : {} carte(s)", ai.hand_size)
    );
    assert_eq!(
        screen
            .portrait
            .as_ref()
            .map(|portrait| portrait.name.as_str()),
        Some("Ordinateur 2 · Tovak")
    );
    assert_eq!(screen.play_area_title, "Zone de jeu de Ordinateur 2");
    assert_eq!(screen.play_area.len(), ai.play_area.len());
    assert_eq!(screen.points.icons[0].value, ai.move_points.to_string());
    assert_eq!(screen.units.units.len(), ai.units.len());
    assert_eq!(screen.skills.is_some(), !ai.skills.is_empty());
    assert_eq!(
        screen.tokens.is_some(),
        !ai.mana_tokens.is_empty(),
        "ses jetons de mana"
    );
    assert_eq!(screen.turn_facts.is_empty(), ai.turn_facts.is_empty());
    // Aucun bouton de jeu actif : seule la fenêtre Offres reste ouvrable (C21).
    assert!(screen.interact.is_none() && screen.plunder.is_none());
    assert!(screen.units.units.iter().all(|unit| {
        unit.abilities
            .iter()
            .all(|ability| ability.command.is_none())
    }));
    assert!(
        screen
            .bottom_buttons
            .iter()
            .filter_map(|button| button.command)
            .all(|command| command == Command::OpenOffers),
        "{:?}",
        screen.bottom_buttons
    );

    // La fin de son tour : retour au côté de Léa.
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| !ai_turn(session) && decider(session) == Some(LEA),
    );
    let screen = session.screen(&catalog);
    assert_eq!(screen.shown_player, LEA);
    assert_eq!(screen.hidden_hand, None);
    assert_eq!(screen.play_area_title, "Zone de jeu");
    assert_eq!(
        screen
            .portrait
            .as_ref()
            .map(|portrait| portrait.name.as_str()),
        Some("Léa · Arythea")
    );
}

const AI_THIRD: PlayerId = PlayerId(2);

// Spec #200, C13 : Léa, Sam et Ordinateur 3 ; pendant le tour de l'ordinateur, aucune main humaine
// à l'écran ; ensuite, le bandeau de passage pour l'humain qui suit, s'il n'avait pas l'écran.
#[test]
fn two_humans_and_ai_hand_over() {
    let catalog = french();
    let mut session = GameSession::new(GameConfig {
        heroes: vec![Hero::Arythea, Hero::Goldyx, Hero::Tovak],
        player_names: vec!["Léa".into(), "Sam".into(), String::new()],
        seats: vec![Seat::Human, Seat::Human, ai_seat()],
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
    })
    .with_ai_pace(no_pause());
    session.run_frame();
    let mut humans = RandomPlayer::new(5);
    let mut handed_over = 0;
    let mut previous_screen = session.screen_player();
    let mut was_ai_turn = false;
    for _ in 0..3_000 {
        if session.is_finished() || handed_over >= 2 {
            break;
        }
        let ai_on_turn = session.shown_player() == AI_THIRD;
        if ai_on_turn {
            let screen = session.screen(&catalog);
            assert!(screen.hand.is_empty(), "pas de main humaine");
            assert!(screen.hidden_hand.is_some(), "sa main masquée");
            assert_eq!(screen.hand_over, None);
        }
        let deciding = decider(&session);
        if was_ai_turn
            && !ai_on_turn
            && let Some(human) = deciding.filter(|&player| player != AI_THIRD)
            && human != previous_screen
        {
            assert_eq!(session.hand_over(), Some(human), "bandeau pour {human:?}");
            let shown = session
                .screen(&catalog)
                .hand_over
                .expect("bandeau à l'écran");
            let name = if human == LEA { "Léa" } else { "Sam" };
            assert_eq!(shown.title, format!("{name}, à vous de jouer"));
            handed_over += 1;
        }
        if ai_on_turn {
            previous_screen = session.screen_player();
        }
        was_ai_turn = ai_on_turn;
        if !session.ai_hold().is_zero() {
            session.advance_play_time(session.ai_hold(), true);
        }
        if session.hand_over().is_some() {
            session.command(Command::RevealHand);
        }
        match decider(&session) {
            Some(player) if player != AI_THIRD => {
                let legal = session.legal_actions();
                humans.request(&session.view(), &legal);
                let index = humans.poll().expect("choix immédiat");
                session.command(Command::Play(index));
                session.run_frame();
            }
            _ => {
                session.run_frame();
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
    assert!(handed_over > 0, "un passage après le tour de l'ordinateur");
}

// --- Écran : la barre d'action ---

/// Répète les images jusqu'à la réponse que l'ordinateur réfléchit dans son fil, et s'arrête à
/// l'image qui la joue. `settle` irait plus loin, là où « réfléchit » n'est jamais affiché.
fn wait_for_ai_reply(session: &mut GameSession) {
    let replies = |session: &GameSession| {
        let records = session.runner().decision_log().entries();
        records.iter().filter(|record| record.player == AI).count()
    };
    let before = replies(session);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        session.run_frame();
        if replies(session) > before {
            return;
        }
        assert!(Instant::now() < deadline, "l'ordinateur ne répond pas");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Joue jusqu'à ce que Léa vienne de rendre la main à l'ordinateur, qui n'a pas encore répondu.
fn ai_just_asked(session: &mut GameSession, lea: &mut RandomPlayer) {
    for _ in 0..3_000 {
        if !session.ai_hold().is_zero() {
            session.advance_play_time(session.ai_hold(), true);
        }
        settle(session);
        assert!(!session.is_finished(), "partie finie trop tôt");
        if decider(session) == Some(LEA) {
            lea_plays(session, lea);
            if decider(session) == Some(AI) && session.ai_hold().is_zero() {
                return;
            }
        }
    }
    panic!("l'ordinateur n'a jamais pris la main");
}

// Issue #309 : egui nomme la touche « Space » ; le libellé suit la langue (« Espace » / « Space »).
#[test]
fn space_key_label_follows_language() {
    let english = Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("en".into()),
    )
    .expect("en.json du dépôt");
    assert_eq!(
        arcanum_ui::shortcut_label(arcanum_ui::Shortcut::RevealHand, &french()).as_deref(),
        Some("Espace")
    );
    assert_eq!(
        arcanum_ui::shortcut_label(arcanum_ui::Shortcut::RevealHand, &english).as_deref(),
        Some("Space")
    );
}

// Spec #200, C22 : « Ordinateur 2 réfléchit… » tant que l'ordinateur n'a pas répondu (une
// réflexion longue : le temps passe sans image) ; « Accélérer » (Espace) pendant son tour ; rien
// pendant la décision de Léa.
#[test]
fn action_bar_names_thinking_ai() {
    let catalog = french();
    let (mut session, mut lea) = started();
    assert_eq!(session.screen(&catalog).ai_banner, None);
    ai_just_asked(&mut session, &mut lea);
    session.advance_play_time(Duration::from_secs(2), true);
    let banner = session
        .screen(&catalog)
        .ai_banner
        .expect("barre de l'ordinateur");
    assert_eq!(banner.thinking.as_deref(), Some("Ordinateur 2 réfléchit…"));
    if ai_turn(&session) {
        let hurry = banner.hurry.expect("Accélérer pendant son tour");
        assert_eq!(hurry.label, "Accélérer");
        assert_eq!(hurry.command, Command::HurryAi);
        // La touche de « Voir ma main » (Espace), jamais affichées ensemble.
        assert_eq!(
            hurry.shortcut,
            arcanum_ui::shortcut_label(arcanum_ui::Shortcut::RevealHand, &catalog)
        );
    } else {
        assert_eq!(banner.hurry, None, "Accélérer seulement pendant son tour");
    }
    // Sa réponse venue, plus de « réfléchit » tant que l'animation joue.
    wait_for_ai_reply(&mut session);
    let banner = session.screen(&catalog).ai_banner;
    assert!(banner.is_none_or(|banner| banner.thinking.is_none()));
}

// Spec #200, C20 (raccourci) : Espace pendant le tour de l'ordinateur vaut « Accélérer ».
#[test]
fn space_hurries_ai_turn() {
    let (mut session, mut lea) = started();
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| ai_turn(session) && !session.ai_hold().is_zero(),
    );
    session.shortcut(arcanum_ui::Shortcut::RevealHand);
    assert_eq!(session.ai_hold(), Duration::ZERO);
}

// --- Écran : les encarts de l'ordre du tour ---

// Spec #200, C25 : l'encart de l'ordinateur porte « Ordinateur, niveau Hasard » et son nom par
// défaut « Ordinateur 2 » ; le liseré entoure le joueur qui décide, humain ou ordinateur.
#[test]
fn turn_order_marks_ai() {
    let catalog = french();
    let (mut session, mut lea) = started();
    let card = |session: &GameSession, player: PlayerId| {
        session
            .screen(&catalog)
            .turn_order
            .expect("encarts à deux")
            .cards
            .into_iter()
            .find(|card| card.player == Some(player))
            .expect("encart du joueur")
    };
    let ai = card(&session, AI);
    assert_eq!(ai.title, "Ordinateur 2 · Tovak");
    assert_eq!(ai.seat.as_deref(), Some("Ordinateur, niveau Hasard"));
    assert_eq!(card(&session, LEA).seat, None);
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| decider(session) == Some(AI),
    );
    assert!(
        card(&session, AI).current,
        "le liseré sur l'ordinateur qui décide"
    );
    assert!(!card(&session, LEA).current);
    play_until(
        &mut session,
        &mut lea,
        |_| {},
        |session| decider(session) == Some(LEA),
    );
    assert!(card(&session, LEA).current);
    assert!(!card(&session, AI).current);
}

// --- Fin de partie ---

/// Une partie Léa + Ordinateur 2 menée à sa fin : son décompte et ce que le fichier en garde.
fn finished_against_ai() -> (
    arcanum_core::Standings,
    arcanum_persistance::scores::ScoreRecord,
) {
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut config = config();
    arcanum_ui::name_ai_seats(&mut config, &catalog);
    assert_eq!(config.player_names, ["Léa", "Ordinateur 2"]);
    let mut session = GameSession::new(config)
        .with_ai_pace(no_pause())
        .with_scores_dir(Some(dir.path().to_path_buf()));
    session.run_frame();
    let mut lea = RandomPlayer::new(5);
    play_until(&mut session, &mut lea, |_| {}, |_| false);
    assert!(session.is_finished());
    let standings = session.view().final_scores.expect("décompte à deux");
    let mut games = arcanum_persistance::scores::load(
        &dir.path().join(arcanum_persistance::scores::SCORES_FILE),
    )
    .expect("fichier des scores")
    .games;
    assert_eq!(games.len(), 1);
    (standings, games.remove(0))
}

// Spec #307, C1 : le fichier garde le numéro et le niveau de chacun, ses titres et leur bonus.
#[test]
fn record_keeps_seats_and_titles() {
    let (standings, game) = finished_against_ai();
    let seats: Vec<_> = game.players.iter().map(|p| (p.player, p.ai)).collect();
    assert_eq!(
        seats,
        [(Some(LEA), None), (Some(AI), Some(AiLevel::Random))]
    );
    for (line, standing) in game.players.iter().zip(&standings.players) {
        assert_eq!(line.titles, standing.titles);
        assert_eq!(line.city_title, standing.city_title);
    }
    assert!(game.players.iter().any(|line| !line.titles.is_empty()));
}

// Spec #200, C29 : la fin d'une partie Léa + Ordinateur 2 les classe comme deux joueurs ; le
// tableau des scores garde les deux, l'ordinateur sous le nom « Ordinateur 2 ».
#[test]
fn score_records_ai_like_a_player() {
    let (standings, game) = finished_against_ai();
    assert_eq!(standings.players.len(), 2);
    let mut names: Vec<&str> = game.players.iter().map(|line| line.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["Léa", "Ordinateur 2"]);
}

// --- Écran de nouvelle partie ---

/// L'étape Joueurs au lancement, tutoriel décoché, à `count` joueurs.
fn players_form(count: usize) -> ClientSession {
    let mut client = ClientSession::launch(None).with_seed_source(|| 7);
    client.command(Command::ToggleTutorial);
    client.command(Command::SetPlayerCount(count));
    client.command(Command::ChooseStep(NewGameStep::Players));
    client
}

fn rows(client: &ClientSession, catalog: &Catalog) -> Vec<PlayerRow> {
    client
        .new_game_screen(catalog)
        .expect("écran de nouvelle partie")
        .players
        .expect("étape Joueurs")
        .rows
}

fn seats_of(client: &ClientSession) -> Vec<SeatChoice> {
    let form = client.form().expect("formulaire");
    form.players.iter().map(|player| player.seat).collect()
}

const RANDOM_AI: SeatChoice = SeatChoice::Ai(AiLevel::Random);
const NORMAL_AI: SeatChoice = SeatChoice::Ai(AiLevel::Normal);

// Spec #201, C31 (D3) ; spec #303, C1 : un siège passé à l'ordinateur propose Facile, Normal,
// Difficile, Expert, Hasard, dans cet ordre, Normal sélectionné ; choisir Facile le met dans la configuration.
#[test]
fn ai_levels_in_new_game_menu() {
    let catalog = french();
    let mut client = players_form(2);
    let row = &rows(&client, &catalog)[1];
    let command = row.seat.as_ref().expect("boutons du siège").ai.command;
    client.command(command);
    let row = &rows(&client, &catalog)[1];
    let seat = row.seat.as_ref().expect("boutons du siège");
    let levels: Vec<(&str, bool)> = seat
        .levels
        .iter()
        .map(|level| (level.label.as_str(), level.selected))
        .collect();
    assert_eq!(
        levels,
        [
            ("Facile", false),
            ("Normal", true),
            ("Difficile", false),
            ("Expert", false),
            ("Hasard", false)
        ]
    );
    client.command(seat.levels[0].command);
    assert_eq!(
        seats_of(&client),
        [SeatChoice::Human, SeatChoice::Ai(AiLevel::Easy)]
    );
}

// Spec #201, C32 : l'encart d'un siège Normal porte « Ordinateur, niveau Normal » ; spec #303, C2 :
// de même pour Difficile et Expert.
#[test]
fn ai_seat_shows_its_level() {
    let catalog = french();
    let seat = |level| seat_text(&catalog, level);
    assert_eq!(seat(AiLevel::Normal), "Ordinateur, niveau Normal");
    assert_eq!(seat(AiLevel::Hard), "Ordinateur, niveau Difficile");
    assert_eq!(seat(AiLevel::Expert), "Ordinateur, niveau Expert");
}

/// Ce que l'encart d'un ordinateur de ce niveau dit de son siège.
fn seat_text(catalog: &Catalog, level: AiLevel) -> String {
    let config = GameConfig {
        seats: vec![Seat::Human, Seat::Ai(AiSeat { level, seed: 11 })],
        ..config()
    };
    let mut session = GameSession::new(config).with_ai_pace(no_pause());
    session.run_frame();
    let ai = session
        .screen(catalog)
        .turn_order
        .expect("encarts à deux")
        .cards
        .into_iter()
        .find(|card| card.player == Some(AI))
        .expect("encart de l'ordinateur");
    ai.seat.expect("le niveau du siège")
}

// Spec #200, C26 : sous chaque nom, « Humain » et « Ordinateur » ; « Ordinateur » montre la liste
// des niveaux et l'indication « Ordinateur n ». Spec #201 (D3) : le bouton passe le siège en
// Normal ; spec #303 (C1) : la liste a cinq niveaux.
#[test]
fn seat_choice_per_line() {
    let catalog = french();
    let mut client = players_form(2);
    let row = &rows(&client, &catalog)[1];
    let seat = row.seat.as_ref().expect("boutons du siège");
    assert_eq!(seat.human.label, "Humain");
    assert!(seat.human.selected);
    assert_eq!(seat.ai.label, "Ordinateur");
    assert!(!seat.ai.selected && seat.ai.enabled);
    assert_eq!(seat.ai.command, Command::SetSeat(1, NORMAL_AI));
    assert!(seat.levels.is_empty());
    assert_eq!(row.hint, "Joueur 2");

    client.command(Command::SetSeat(1, RANDOM_AI));
    assert_eq!(seats_of(&client), [SeatChoice::Human, RANDOM_AI]);
    let row = &rows(&client, &catalog)[1];
    let seat = row.seat.as_ref().expect("boutons du siège");
    assert!(seat.ai.selected && !seat.human.selected);
    assert_eq!(seat.level_label, "Niveau");
    let levels: Vec<(&str, bool)> = seat
        .levels
        .iter()
        .map(|level| (level.label.as_str(), level.selected))
        .collect();
    assert_eq!(
        levels,
        [
            ("Facile", false),
            ("Normal", false),
            ("Difficile", false),
            ("Expert", false),
            ("Hasard", true)
        ]
    );
    assert_eq!(
        seat.levels[4].command,
        Command::SetAiLevel(1, AiLevel::Random)
    );
    assert_eq!(row.hint, "Ordinateur 2");
}

// Spec #200, C27 : Léa, Ordinateur 2 (Hasard), Sam en Conquête éclair, graine 12 : la
// configuration porte les sièges, la graine de l'ordinateur tirée de 12 et de sa place ; le
// récapitulatif compte les ordinateurs.
#[test]
fn start_passes_seats() {
    let catalog = french();
    let mut client = players_form(3);
    client.command(Command::ChooseScenario(ScenarioId::BlitzConquest));
    client.set_player_name(0, "Léa");
    client.set_player_name(2, "Sam");
    client.command(Command::SetSeat(1, RANDOM_AI));
    let form = client.form().expect("formulaire");
    let config = form_config(form, 12);
    assert_eq!(
        config.seats,
        [
            Seat::Human,
            Seat::Ai(AiSeat {
                level: AiLevel::Random,
                seed: ai_seed(12, 1),
            }),
            Seat::Human,
        ]
    );
    // La formule fixe : 10 × graine + place.
    assert_eq!(ai_seed(12, 1), 121);
    assert_ne!(ai_seed(13, 1), ai_seed(12, 1));
    assert_eq!(
        client.new_game_screen(&catalog).expect("écran").recap,
        // Issue #310 : l'assaut coopératif, coché par défaut, reste mentionné.
        "Conquête éclair · 3 joueurs, dont 1 ordinateur(s) · assaut coopératif"
    );
    // Tous humains : la configuration garde ses sièges vides (format d'avant).
    client.command(Command::SetSeat(1, SeatChoice::Human));
    let form = client.form().expect("formulaire");
    assert!(form_config(form, 12).seats.is_empty());
}

// Issue #310 : avec un ordinateur à la table, le récapitulatif garde l'assaut coopératif (coché par
// défaut en Conquête à plusieurs) ; décoché, il ne le mentionne plus.
#[test]
fn recap_with_ai_keeps_cooperative_assault() {
    let catalog = french();
    let mut client = players_form(3);
    client.command(Command::ChooseScenario(ScenarioId::BlitzConquest));
    client.command(Command::SetSeat(1, RANDOM_AI));
    assert_eq!(
        client.new_game_screen(&catalog).expect("écran").recap,
        "Conquête éclair · 3 joueurs, dont 1 ordinateur(s) · assaut coopératif"
    );
    client.command(Command::ToggleCooperativeAssault);
    assert_eq!(
        client.new_game_screen(&catalog).expect("écran").recap,
        "Conquête éclair · 3 joueurs, dont 1 ordinateur(s)"
    );
}

// Spec #200, L1 : bac à sable, Conquête en solitaire, tutoriel : un seul joueur, humain, sans
// boutons de siège.
#[test]
fn solo_scenarios_have_no_ai_seat() {
    let catalog = french();
    let mut client = players_form(2);
    client.command(Command::SetSeat(1, RANDOM_AI));
    for (scenario, tutorial) in [
        (ScenarioId::Sandbox, false),
        (ScenarioId::SoloConquest, false),
        (ScenarioId::FirstReconnaissance, true),
    ] {
        client.command(Command::ChooseScenario(scenario));
        if tutorial {
            client.command(Command::ToggleTutorial);
        }
        let rows = rows(&client, &catalog);
        assert_eq!(rows.len(), 1, "{scenario:?}");
        assert_eq!(rows[0].seat, None, "{scenario:?}");
        let form = client.form().expect("formulaire");
        assert!(form_config(form, 1).seats.is_empty(), "{scenario:?}");
        if tutorial {
            client.command(Command::ToggleTutorial);
        }
    }
}

// Spec #200, L2 : le dernier humain ne passe pas à l'ordinateur (bouton grisé, infobulle) ; passer
// de 3 à 2 joueurs quand le seul humain est le troisième fait du premier un humain.
#[test]
fn at_least_one_human() {
    let catalog = french();
    let mut client = players_form(2);
    client.command(Command::SetSeat(0, RANDOM_AI));
    let seat = rows(&client, &catalog)[1].seat.clone().expect("boutons");
    assert!(!seat.ai.enabled, "le dernier humain");
    assert_eq!(
        seat.ai.tooltip.as_deref(),
        Some("Il faut au moins un joueur humain.")
    );
    client.command(Command::SetSeat(1, RANDOM_AI));
    assert_eq!(seats_of(&client), [RANDOM_AI, SeatChoice::Human], "refusé");

    client.command(Command::SetPlayerCount(3));
    client.command(Command::SetSeat(2, SeatChoice::Human));
    client.command(Command::SetSeat(1, RANDOM_AI));
    assert_eq!(seats_of(&client), [RANDOM_AI, RANDOM_AI, SeatChoice::Human]);
    client.command(Command::SetPlayerCount(2));
    assert_eq!(seats_of(&client), [SeatChoice::Human, RANDOM_AI]);
}

// Spec #200, L3 : repasser une ligne à « Humain » garde son nom ; changer le nombre de joueurs
// garde les sièges des lignes qui restent.
#[test]
fn seat_kept_with_name() {
    let mut client = players_form(3);
    client.set_player_name(1, "Bob");
    client.command(Command::SetSeat(1, RANDOM_AI));
    client.command(Command::SetSeat(1, SeatChoice::Human));
    assert_eq!(client.form().expect("formulaire").players[1].name, "Bob");
    client.command(Command::SetSeat(1, RANDOM_AI));
    client.command(Command::SetPlayerCount(4));
    client.command(Command::SetPlayerCount(2));
    assert_eq!(seats_of(&client), [SeatChoice::Human, RANDOM_AI]);
    assert_eq!(client.form().expect("formulaire").players[1].name, "Bob");
}
