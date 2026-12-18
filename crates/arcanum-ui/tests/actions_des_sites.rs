//! Scénarios de la spec #101 (actions des sites plus visibles) : l'appel des boutons de site, qui
//! pulsent brièvement quand ils apparaissent sur la case du héros. Aucune règle du livret (MKUE
//! p. 6, 6, inchangé) : chaque test cite le cas de la spec.

use arcanum_core::{Action, BasicAction, GameState, Hex, legal_actions, view};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    BOARD_ACTION_DIAMETER, BoardActionButton, BoardActionKind, BoardCamera, BoardInput,
    BoardScreen, Command, EndTurnChoice, GameScreen, HeroWalk, SITE_CALL_SECONDS, ScreenMode,
    ScreenPhase, SiteCall, WALK_STEP_SECONDS, board_animated, board_screen, game_screen,
    hex_center, repository_assets_dir,
};
use eframe::egui::{Rect, pos2, vec2};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::{ORCS_2, PLAIN_W, SOLO, Units, VILLAGE, basic, card, prowlers};

mod support;
use support::{board_input, play, session_of};

/// Rayon d'un bouton d'action de la spec 075.
const RADIUS: f32 = BOARD_ACTION_DIAMETER / 2.0;

/// Début de l'appel dans les tests.
const CALLED: f64 = 10.0;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn area() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0))
}

fn camera() -> BoardCamera {
    BoardCamera {
        center: hex_center(VILLAGE),
        zoom: 60.0,
    }
}

/// L'arène : le héros au village (2, −3), les Rôdeurs voisins en (3, −3).
fn village_with_prowlers() -> GameState {
    Units {
        placed: vec![(prowlers(), ORCS_2)],
        ..Units::default()
    }
    .state()
}

fn screen_in(state: &GameState, mode: &ScreenMode, catalog: &Catalog) -> GameScreen {
    let legal = legal_actions(state, SOLO);
    game_screen(
        &view(state, SOLO),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        mode,
        catalog,
    )
}

/// Les boutons du plateau du village : « Interagir », « Piller », puis « Défier » les Rôdeurs.
fn village_buttons(catalog: &Catalog) -> Vec<BoardActionButton> {
    screen_in(&village_with_prowlers(), &ScreenMode::Normal, catalog).board_actions
}

/// Le plateau du village à l'instant `time`, l'appel commencé à `CALLED`.
fn board_at(time: f64, animations: bool, catalog: &Catalog) -> BoardScreen {
    let state = village_with_prowlers();
    let seen = view(&state, SOLO);
    let legal = legal_actions(&state, SOLO);
    let buttons = village_buttons(catalog);
    board_screen(
        &BoardInput {
            actions: &buttons,
            time,
            animations,
            site_call: Some(CALLED),
            ..board_input(&seen, &legal, camera(), area(), None)
        },
        catalog,
    )
}

/// Rayon du bouton de cette sorte.
#[track_caller]
fn radius_of(screen: &BoardScreen, kind: BoardActionKind) -> f32 {
    screen
        .actions
        .iter()
        .find(|action| action.button.kind == kind)
        .unwrap_or_else(|| panic!("bouton {kind:?}"))
        .radius
}

/// Le début de l'appel que l'application passerait au plateau pour cette image.
fn update(
    call: &mut SiteCall,
    buttons: &[BoardActionButton],
    figure: Hex,
    time: f64,
    walk: Option<HeroWalk<'_>>,
) -> Option<f64> {
    let state = village_with_prowlers();
    let seen = view(&state, SOLO);
    let legal = legal_actions(&state, SOLO);
    call.update(&BoardInput {
        actions: buttons,
        figure: Some(figure),
        time,
        walk,
        ..board_input(&seen, &legal, camera(), area(), None)
    })
}

// Spec #101, C1.
#[test]
fn site_buttons_grow_during_call() {
    let catalog = french();
    let screen = board_at(CALLED + 0.25, true, &catalog);
    assert!(radius_of(&screen, BoardActionKind::Interact) > RADIUS * 1.1);
    assert!(radius_of(&screen, BoardActionKind::Plunder) > RADIUS * 1.1);
}

// Spec #101, C2.
#[test]
fn site_buttons_settle_after_call() {
    let catalog = french();
    for time in [CALLED + SITE_CALL_SECONDS, CALLED + 5.0] {
        let screen = board_at(time, true, &catalog);
        assert_eq!(radius_of(&screen, BoardActionKind::Interact), RADIUS);
        assert_eq!(radius_of(&screen, BoardActionKind::Plunder), RADIUS);
    }
}

// Spec #101, C3.
#[test]
fn challenge_button_is_not_called() {
    let catalog = french();
    let screen = board_at(CALLED + 0.25, true, &catalog);
    assert!(
        radius_of(&screen, BoardActionKind::Interact) > RADIUS,
        "appel en cours"
    );
    assert_eq!(radius_of(&screen, BoardActionKind::Challenge), RADIUS);
}

// Spec #101, C4 (comme C14 de la spec #5).
#[test]
fn no_call_without_animations() {
    let catalog = french();
    let screen = board_at(CALLED + 0.25, false, &catalog);
    assert_eq!(radius_of(&screen, BoardActionKind::Interact), RADIUS);
    assert_eq!(radius_of(&screen, BoardActionKind::Plunder), RADIUS);
}

// Spec #101, C5 (comme C11 de la spec #5) : sans figurine qui respire, seul l'appel anime le plateau.
#[test]
fn call_keeps_board_animated() {
    let catalog = french();
    let state = village_with_prowlers();
    let seen = view(&state, SOLO);
    let legal = legal_actions(&state, SOLO);
    let buttons = village_buttons(&catalog);
    let input = |time, animations| BoardInput {
        actions: &buttons,
        hero: None,
        time,
        animations,
        site_call: Some(CALLED),
        ..board_input(&seen, &legal, camera(), area(), None)
    };
    assert!(board_animated(&input(CALLED + 0.5, true)));
    assert!(!board_animated(&input(CALLED + SITE_CALL_SECONDS, true)));
    assert!(!board_animated(&input(CALLED + 0.5, false)));
}

// Spec #101, C6, L1.
#[test]
fn call_starts_when_site_buttons_appear() {
    let catalog = french();
    let buttons = village_buttons(&catalog);
    let mut call = SiteCall::default();
    assert_eq!(update(&mut call, &[], PLAIN_W, 1.0, None), None);
    assert_eq!(update(&mut call, &buttons, VILLAGE, 2.0, None), Some(2.0));
    // Même ensemble à l'image suivante : l'appel continue, il ne recommence pas.
    assert_eq!(update(&mut call, &buttons, VILLAGE, 3.0, None), Some(2.0));
    assert_eq!(update(&mut call, &buttons, VILLAGE, 30.0, None), Some(2.0));
    // L3 : « Piller » disparaît, « Interagir » reste : pas de nouvel appel.
    let fewer: Vec<_> = buttons
        .iter()
        .filter(|button| button.kind != BoardActionKind::Plunder)
        .cloned()
        .collect();
    assert_eq!(update(&mut call, &fewer, VILLAGE, 31.0, None), Some(2.0));
    // Le défi seul ne déclenche rien (C3).
    let challenge: Vec<_> = buttons
        .iter()
        .filter(|button| button.kind == BoardActionKind::Challenge)
        .cloned()
        .collect();
    let mut other = SiteCall::default();
    assert_eq!(update(&mut other, &challenge, VILLAGE, 1.0, None), None);
}

// Spec #101, C7.
#[test]
fn call_waits_for_the_walk() {
    let catalog = french();
    let buttons = village_buttons(&catalog);
    let path = [PLAIN_W, VILLAGE];
    let walk = Some(HeroWalk {
        path: &path,
        started: 1.0,
        walker: arcanum_core::PlayerId::SOLO,
        step_seconds: arcanum_ui::WALK_STEP_SECONDS,
    });
    let mut call = SiteCall::default();
    assert_eq!(update(&mut call, &[], PLAIN_W, 0.5, None), None);
    let during = 1.0 + WALK_STEP_SECONDS / 2.0;
    assert_eq!(update(&mut call, &buttons, VILLAGE, during, walk), None);
    let arrived = 1.0 + WALK_STEP_SECONDS + 0.01;
    assert_eq!(
        update(&mut call, &buttons, VILLAGE, arrived, walk),
        Some(arrived)
    );
}

// Spec #101, C8.
#[test]
fn site_menu_toggle_is_not_called() {
    let catalog = french();
    let mut session = session_of(Units::default().events());
    play(&mut session, &basic(card(BasicAction::March, 1)));
    play(&mut session, &Action::Interact);
    let buttons = session.screen(&catalog).board_actions;
    assert!(
        buttons
            .iter()
            .any(|button| button.command == Some(Command::ToggleSiteMenu)),
        "bouton bulle du menu"
    );
    let bubble: Vec<_> = buttons
        .into_iter()
        .filter(|button| button.command == Some(Command::ToggleSiteMenu))
        .collect();
    let mut call = SiteCall::default();
    assert_eq!(update(&mut call, &bubble, VILLAGE, 1.0, None), None);
    // Et l'écran ne le fait pas pulser.
    let state = village_with_prowlers();
    let seen = view(&state, SOLO);
    let legal = legal_actions(&state, SOLO);
    let screen = board_screen(
        &BoardInput {
            actions: &bubble,
            time: CALLED + 0.25,
            site_call: Some(CALLED),
            ..board_input(&seen, &legal, camera(), area(), None)
        },
        &catalog,
    );
    assert_eq!(radius_of(&screen, BoardActionKind::Interact), RADIUS);
}

// Spec #101, C9 (spec 075, C33) : pendant la fenêtre de fin du tour, aucun bouton ; à leur retour,
// l'appel recommence.
#[test]
fn call_again_next_turn_on_site() {
    let catalog = french();
    let state = village_with_prowlers();
    let normal = screen_in(&state, &ScreenMode::Normal, &catalog).board_actions;
    let ending = screen_in(
        &state,
        &ScreenMode::EndingTurn(EndTurnChoice::default()),
        &catalog,
    )
    .board_actions;
    assert!(ending.is_empty());
    let mut call = SiteCall::default();
    assert_eq!(update(&mut call, &normal, VILLAGE, 1.0, None), Some(1.0));
    update(&mut call, &ending, VILLAGE, 20.0, None);
    assert_eq!(update(&mut call, &normal, VILLAGE, 40.0, None), Some(40.0));
}
