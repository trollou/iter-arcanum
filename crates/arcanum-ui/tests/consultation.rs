//! Issue #365 : sous le bandeau de passage et pendant la pause de l'ordinateur, la partie bloque
//! bien ce que la liste du moment n'autorise pas. Les listes sont testées dans
//! `session/consultation.rs` ; ici, leur branchement. Les parties viennent de `scripts/parties/`.

use std::path::Path;
use std::time::{Duration, Instant};

use arcanum_core::{Action, CardPlay};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{Command, GameSession, repository_assets_dir};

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

// Spec #192, C17 : « Offres… » n'agit pas sous le bandeau de passage.
#[test]
fn hand_over_blocks_the_offers() {
    let mut session = prepared("conquete-cite-partagee");
    assert!(session.hand_over().is_some());
    session.command(Command::OpenOffers);
    assert!(session.offers_window(&french()).is_none());
}

// Spec #313, C10 : sa propre défausse ne s'ouvre pas pendant la pause (comportement conservé).
#[test]
fn ai_pause_blocks_the_own_discard() {
    let mut session = prepared("ordinateur-solo");
    play_first(&mut session, |action| {
        matches!(
            action,
            Action::PlayCard {
                play: CardPlay::Sideways(_),
                ..
            }
        )
    });
    play_first(&mut session, |action| {
        matches!(action, Action::EndTurn { .. })
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    while session.ai_pause().is_none() {
        assert!(Instant::now() < deadline, "la pause n'est jamais venue");
        if !session.ai_hold().is_zero() {
            session.advance_play_time(session.ai_hold(), true);
        }
        session.run_frame();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!session.view().discard.is_empty());
    session.command(Command::OpenDiscard);
    assert!(session.discard_window(&french()).is_none());
}
