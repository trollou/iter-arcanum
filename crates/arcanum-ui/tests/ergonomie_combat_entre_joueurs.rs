//! Spec #252 : l'ergonomie de l'écran du combat entre joueurs. État posé partagé avec les tests
//! d'arcanum-core (spec #194) : Conquête éclair à 2, Léa (A, Arythea) attaque Sam (B, Norowas) sur
//! la plaine (1, 0).

mod support;

use arcanum_core::{Action, BasicAction, DuelTarget, GameState, PlayerId, legal_actions, view};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    Command, DuelAction, DuelScreen, GameScreen, ScreenMode, ScreenPhase, Shortcut, StepState,
    game_screen, repository_assets_dir,
};

// L'état posé des tests d'arcanum-core, partagé plutôt que recopié.
#[path = "../../arcanum-core/tests/duel/mod.rs"]
mod duel;
mod partie_duel;

use duel::*;
use partie_duel::{reveal, session_on_b};
use support::play;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("catalogue du dépôt")
}

/// L'écran de `player` dans l'état posé, avec ses actions légales.
fn screen_of(state: &GameState, player: PlayerId) -> GameScreen {
    let legal = legal_actions(state, player);
    game_screen(
        &view(state, player),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        &ScreenMode::Normal,
        &french(),
    )
}

fn duel_of(state: &GameState, player: PlayerId) -> DuelScreen {
    screen_of(state, player)
        .duel
        .expect("écran du combat entre joueurs")
}

#[track_caller]
fn action_of(state: &GameState, player: PlayerId) -> DuelAction {
    duel_of(state, player).action.expect("bandeau d'action")
}

/// La consigne du bandeau.
#[track_caller]
fn text_of(state: &GameState, player: PlayerId) -> String {
    action_of(state, player).text
}

/// Le libellé, la commande et la touche du bouton principal.
#[track_caller]
fn button_of(state: &GameState, player: PlayerId) -> (String, Command, Option<String>) {
    let button = action_of(state, player).button.expect("bouton principal");
    (button.label, button.command, button.shortcut)
}

/// La commande qui joue `wanted` pour `player`.
#[track_caller]
fn command_of(state: &GameState, player: PlayerId, wanted: &Action) -> Command {
    let index = legal_actions(state, player)
        .iter()
        .position(|action| action == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} doit être légale"));
    Command::Play(index)
}

fn enter() -> Option<String> {
    Some("Entrée".to_string())
}

/// Les deux passes de la mêlée : nul, combat fini.
fn drawn(state: GameState) -> GameState {
    let state = act(&melee(state), Action::PassDuelAttack);
    act(&state, Action::PassDuelAttack)
}

// --- Lot A : bandeau d'action et boutons ---

// C1 — MKUE p. 12, 4 et 5 ; p. 13, 1 et 2 : le bandeau nomme le joueur qui agit et ce qu'il peut
// faire, à chaque étape.
#[test]
fn action_banner_names_player_and_step() {
    assert_eq!(
        text_of(&duel_on(PLAIN, true), B),
        "Sam : attaquez à distance ou de siège, ou passez."
    );
    // MKUE p. 12, 3.a : contre un défenseur fortifié, le siège seul.
    let keep = act(&duel_on(KEEP, true), Action::PassDuelAttack);
    assert_eq!(
        text_of(&keep, A),
        "Léa : attaquez de siège seulement (Sam est fortifié), ou passez."
    );
    assert_eq!(
        text_of(&melee(duel_on(PLAIN, true)), A),
        "Léa : attaquez, ou passez."
    );
    assert_eq!(
        text_of(&b_ranged_three(), A),
        "Léa : parez l'attaque de Sam (Attaque à distance 3), ou ne parez pas."
    );
    assert_eq!(
        text_of(&b_hits_a(true), B),
        "Sam : assignez 2 dégât(s) à Léa ou à ses unités."
    );
    assert_eq!(
        text_of(&a_melee_eight(duel_on(PLAIN, true)), A),
        "Léa : assignez 8 dégât(s) : blessures, vol d'un artefact ou repousser."
    );
    // Le combat fini : plus de bandeau.
    assert_eq!(duel_of(&drawn(duel_on(PLAIN, true)), A).action, None);
}

// C2 — le bouton principal est celui de l'étape ; Entrée le déclenche (la touche en infobulle),
// sauf « Terminer » tant qu'une cible reste abordable.
#[test]
fn action_banner_main_button_and_enter() {
    let state = duel_on(PLAIN, true);
    assert_eq!(
        button_of(&state, B),
        (
            "Passer".to_string(),
            command_of(&state, B, &Action::PassDuelAttack),
            enter()
        )
    );
    let state = b_ranged_three();
    assert_eq!(
        button_of(&state, A),
        (
            "Ne pas parer".to_string(),
            command_of(&state, A, &Action::DeclareDuelBlock),
            enter()
        )
    );
    let (state, determination) = given(&state, A, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    assert_eq!(
        button_of(&state, A),
        (
            "Valider la parade".to_string(),
            command_of(&state, A, &Action::DeclareDuelBlock),
            enter()
        )
    );
    let state = melee(duel_on(PLAIN, true));
    let (state, rage) = given(&state, A, BasicAction::Rage);
    let state = played(&state, rage, false, 0);
    assert_eq!(
        button_of(&state, A),
        (
            "Valider l'attaque".to_string(),
            command_of(&state, A, &Action::DeclareDuelAttack),
            enter()
        )
    );
    // À l'assignation, « Terminer » : à la souris tant que Léa reste abordable (2 sur 3).
    let state = b_hits_a(false);
    assert_eq!(
        button_of(&state, B),
        (
            "Terminer (3 perdu(s))".to_string(),
            command_of(&state, B, &Action::EndDuelDamage),
            None
        )
    );
    let state = act(&state, assign(DuelTarget::Hero));
    assert_eq!(
        button_of(&state, B),
        (
            "Terminer (1 perdu(s))".to_string(),
            command_of(&state, B, &Action::EndDuelDamage),
            enter()
        )
    );
    // Entrée passe, à l'écran partagé : Sam passe, puis Léa ouvre la mêlée.
    let mut session = session_on_b();
    reveal(&mut session);
    play(&mut session, &attack_b());
    reveal(&mut session);
    play(&mut session, &attend(true));
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
    let duel = session.view().duel.expect("combat entre joueurs en cours");
    assert_eq!(duel.phase, arcanum_core::DuelPhase::Melee);
}

// L1 — le joueur de l'écran n'agit pas : le bandeau nomme l'autre, sans bouton.
#[test]
fn action_banner_without_button_when_waiting() {
    let action = action_of(&duel_on(PLAIN, true), A);
    assert_eq!(
        action.text,
        "Sam : attaquez à distance ou de siège, ou passez."
    );
    assert_eq!(action.button, None);
}

// C3 — pas de « Finir le tour… » pendant l'écran du combat entre joueurs ; « Offres… » reste.
#[test]
fn no_end_turn_button_on_duel_screen() {
    let catalog = french();
    let end_turn = catalog.text("end_turn.button");
    let offers = catalog.text("offers.button");
    for (state, player) in [
        (duel_on(PLAIN, true), A),
        (duel_on(PLAIN, true), B),
        (b_hits_a(false), B),
    ] {
        let labels: Vec<String> = screen_of(&state, player)
            .bottom_buttons
            .into_iter()
            .map(|button| button.label)
            .collect();
        assert!(!labels.contains(&end_turn), "{labels:?}");
        assert!(labels.contains(&offers), "{labels:?}");
    }
}

// C4 — MKUE p. 12, 4 ; p. 13, *Combat Outcome* 2.a : « Passer » dit sa suite quand l'autre vient
// de passer.
#[test]
fn pass_button_tells_what_follows() {
    let label = |state: &GameState, player| button_of(state, player).0;
    let state = duel_on(PLAIN, true);
    assert_eq!(label(&state, B), "Passer");
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(label(&state, A), "Passer (fin des attaques à distance)");
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(label(&state, A), "Passer");
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(label(&state, B), "Passer (fin du combat : nul)");
}

fn bar(duel: &DuelScreen) -> Vec<(&str, StepState)> {
    duel.phases
        .iter()
        .map(|step| (step.label.as_str(), step.state))
        .collect()
}

// C5 — la barre des phases et la passe en attente.
#[test]
fn duel_phase_bar() {
    use StepState::*;
    let state = duel_on(PLAIN, true);
    let duel = duel_of(&state, B);
    assert_eq!(
        bar(&duel),
        [
            ("Distance et siège", Current),
            ("Mêlée", Upcoming),
            ("Issue", Upcoming)
        ]
    );
    assert_eq!(duel.passed, None);
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(duel_of(&state, A).passed.as_deref(), Some("Sam a passé"));
    let state = act(&state, Action::PassDuelAttack);
    let duel = duel_of(&state, A);
    assert_eq!(
        bar(&duel),
        [
            ("Distance et siège", Done),
            ("Mêlée", Current),
            ("Issue", Upcoming)
        ]
    );
    assert_eq!(duel.passed, None);
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(duel_of(&state, B).passed.as_deref(), Some("Léa a passé"));
    let state = act(&state, Action::PassDuelAttack);
    let duel = duel_of(&state, A);
    assert_eq!(
        bar(&duel),
        [
            ("Distance et siège", Done),
            ("Mêlée", Done),
            ("Issue", Current)
        ]
    );
    assert_eq!(duel.passed, None);
}

fn acting(duel: &DuelScreen) -> Vec<bool> {
    duel.fighters.iter().map(|fighter| fighter.acting).collect()
}

// C6 — la colonne du joueur qui agit est marquée ; aucune une fois le combat fini.
#[test]
fn acting_fighter_marked() {
    // Léa à gauche (agresseur), Sam à droite.
    assert_eq!(acting(&duel_of(&duel_on(PLAIN, true), A)), [false, true]);
    assert_eq!(acting(&duel_of(&duel_on(PLAIN, true), B)), [false, true]);
    assert_eq!(acting(&duel_of(&b_ranged_three(), B)), [true, false]);
    assert_eq!(acting(&duel_of(&b_hits_a(true), A)), [false, true]);
    assert_eq!(
        acting(&duel_of(&drawn(duel_on(PLAIN, true)), A)),
        [false, false]
    );
}

// C7 — l'étape change sans changer de joueur : Sam pare entièrement l'attaque de Léa, puis
// attaque à son tour.
#[test]
fn same_player_step_flagged() {
    assert!(!action_of(&b_ranged_three(), A).same_player);
    assert!(!action_of(&b_hits_a(true), B).same_player);
    // En mêlée, Léa attaque de 2 (Rage) ; Sam pare de 2 (Détermination) : entièrement paré.
    let state = melee(duel_on(PLAIN, true));
    let (state, rage) = given(&state, A, BasicAction::Rage);
    let state = played(&state, rage, false, 0);
    let state = act(&state, Action::DeclareDuelAttack);
    assert!(!action_of(&state, B).same_player);
    let (state, determination) = given(&state, B, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    let state = act(&state, Action::DeclareDuelBlock);
    let action = action_of(&state, B);
    assert_eq!(action.text, "Sam : attaquez, ou passez.");
    assert!(action.same_player);
}
