//! Issues #365 et #386 : ce qui agit sous le bandeau de passage et pendant la pause de
//! l'ordinateur, dans une partie. Les listes sont testées dans `session/consultation.rs`. Les
//! parties viennent de `scripts/parties/`.

use std::path::Path;
use std::time::{Duration, Instant};

use arcanum_core::{Action, CardPlay, Tactic};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{Command, GameSession, Shortcut, repository_assets_dir};

mod support;
use support::play;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("libellés du dépôt")
}

fn prepared(name: &str) -> GameSession {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/parties")
        .join(format!("{name}.json"));
    let mut session = GameSession::from_save(&path).expect("partie préparée");
    session.run_frame();
    session
}

#[track_caller]
fn play_first(session: &mut GameSession, wanted: impl Fn(&Action) -> bool) {
    let action = session
        .legal_actions()
        .into_iter()
        .find(wanted)
        .expect("action légale");
    play(session, &action);
}

/// Images et animations jusqu'à la pause de l'ordinateur.
fn until_ai_pause(session: &mut GameSession) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while session.ai_pause().is_none() {
        assert!(Instant::now() < deadline, "la pause n'est jamais venue");
        if !session.ai_hold().is_zero() {
            session.advance_play_time(session.ai_hold(), true);
        }
        session.run_frame();
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Montre la main, joue une carte de côté et finit le tour : le bandeau du suivant s'affiche.
fn pass_turn(session: &mut GameSession) {
    session.command(Command::RevealHand);
    session.run_frame();
    // Au début d'une manche, le bandeau suit le choix de la tactique.
    if session
        .legal_actions()
        .iter()
        .any(|action| matches!(action, Action::ChooseTactic { .. }))
    {
        // Deux tactiques demandent un choix de plus.
        play_first(session, |action| {
            matches!(action, Action::ChooseTactic { tactic }
                if !matches!(tactic, Tactic::Rethink | Tactic::ManaSteal))
        });
        return;
    }
    play_first(session, |action| {
        matches!(
            action,
            Action::PlayCard {
                play: CardPlay::Sideways(_),
                ..
            }
        )
    });
    play_first(session, |action| matches!(action, Action::EndTurn { .. }));
}

/// Une commande de jeu qui ouvrirait un choix : bloquée, les boutons du Menu ne changent pas.
#[track_caller]
fn assert_game_command_blocked(session: &mut GameSession) {
    let before = session.controls(&french());
    session.command(Command::OpenManaSearch);
    assert_eq!(session.controls(&french()), before);
}

// Spec #192, C17 : aucun choix de jeu sous le bandeau de passage.
#[test]
fn hand_over_blocks_game_commands() {
    let mut session = prepared("conquete-cite-partagee");
    assert!(session.hand_over().is_some());
    assert_game_command_blocked(&mut session);
}

// Spec #192, C17 ; issue #386 : la défausse du joueur qui arrive s'ouvre (D), sa main reste cachée.
#[test]
fn hand_over_opens_the_own_discard() {
    let mut session = prepared("conquete-cite-partagee");
    let player = session.hand_over().expect("le bandeau");
    pass_turn(&mut session);
    pass_turn(&mut session);
    assert_eq!(session.hand_over(), Some(player));
    assert!(!session.view().discard.is_empty());
    session.shortcut(Shortcut::Discard);
    assert!(session.discard_window(&french()).is_some());
    assert!(session.screen(&french()).hand.is_empty());
    session.shortcut(Shortcut::Discard);
    assert!(session.discard_window(&french()).is_none());
}

/// O ouvre puis ferme la fenêtre Offres.
#[track_caller]
fn assert_o_toggles_the_offers(session: &mut GameSession) {
    session.shortcut(Shortcut::Offers);
    assert!(session.offers_window(&french()).is_some());
    session.shortcut(Shortcut::Offers);
    assert!(session.offers_window(&french()).is_none());
}

// Spec #192, C17 ; issue #386.
#[test]
fn hand_over_toggles_the_offers_with_o() {
    let mut session = prepared("conquete-cite-partagee");
    assert!(session.hand_over().is_some());
    assert_o_toggles_the_offers(&mut session);
}

// Spec #313, C10 ; issue #386.
#[test]
fn ai_pause_toggles_the_offers_with_o() {
    let mut session = prepared("ordinateur-solo");
    pass_turn(&mut session);
    until_ai_pause(&mut session);
    assert_o_toggles_the_offers(&mut session);
    assert_game_command_blocked(&mut session);
}

// Spec #192, C17 ; issue #386 : « Offres… » s'ouvre et se ferme sous le bandeau de passage.
#[test]
fn hand_over_opens_and_closes_the_offers() {
    let mut session = prepared("conquete-cite-partagee");
    assert!(session.hand_over().is_some());
    session.command(Command::OpenOffers);
    assert!(session.offers_window(&french()).is_some());
    session.command(Command::CloseOffers);
    assert!(session.offers_window(&french()).is_none());
}

// Spec #192, C17 ; issue #386 : la défausse du joueur fantôme, publique, s'ouvre sous le bandeau.
#[test]
fn hand_over_opens_the_dummy_discard() {
    let mut session = prepared("cooperation-depart");
    for _ in 0..8 {
        let empty = session
            .view()
            .dummy
            .expect("un joueur fantôme")
            .discard
            .is_empty();
        if !empty {
            break;
        }
        pass_turn(&mut session);
    }
    assert!(session.hand_over().is_some());
    session.command(Command::OpenDummyDiscard);
    assert!(session.discard_window(&french()).is_some());
}

// Spec #313, C10 ; issue #386 : sa propre défausse s'ouvre (D) et se ferme pendant la pause.
#[test]
fn ai_pause_opens_the_own_discard() {
    let mut session = prepared("ordinateur-solo");
    pass_turn(&mut session);
    until_ai_pause(&mut session);
    assert!(!session.view().discard.is_empty());
    session.shortcut(Shortcut::Discard);
    assert!(session.discard_window(&french()).is_some());
    session.shortcut(Shortcut::Discard);
    assert!(session.discard_window(&french()).is_none());
}
