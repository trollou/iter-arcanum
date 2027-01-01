//! Spec #159 : l'avancement du tour, « Mouvement › Action » dans la barre du haut.

use arcanum_core::{
    Action, BasicAction, BasicColor, Event, GameEndReason, GameState, ManaColor, PlayerView,
    Scenario, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    EndTurnChoice, ScreenMode, ScreenPhase, TurnProgress, TurnStepState, game_screen,
    repository_assets_dir,
};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

// L'état posé du combat entre joueurs (spec #194), pour la barre du défenseur (spec #252, C8).
#[path = "../../arcanum-core/tests/duel/mod.rs"]
mod duel;

mod support;
use support::bar_of;

use BasicAction::*;
use TurnStepState::*;

fn catalog(language: &str) -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language(language.into()),
    )
    .expect("catalogue du dépôt")
}

fn progress_of_view(view: &PlayerView) -> Option<TurnProgress> {
    bar_of(view, &catalog("fr")).turn_progress
}

fn progress_of(state: &GameState) -> Option<TurnProgress> {
    progress_of_view(&view(state, SOLO))
}

/// Les états des étapes Mouvement et Action.
#[track_caller]
fn states(state: &GameState) -> (TurnStepState, TurnStepState) {
    let progress = progress_of(state).expect("avancement du tour");
    (progress.movement.state, progress.action.state)
}

/// Le bac à sable des tests de déplacement, figurine sur le village.
fn on_village() -> GameState {
    Sandbox::moving(Some(VILLAGE)).state()
}

/// Les Rôdeurs défiés depuis la plaine voisine (2, −2), combat pas encore engagé.
fn challenged() -> GameState {
    let state = Sandbox::moving(Some(PLAIN_W)).state();
    done(&state, challenge(ORCS_2))
}

// C1 — MKUE p. 6, 6.a : au début du tour, le mouvement est en cours, l'action à faire.
#[test]
fn turn_starts_with_movement_in_progress() {
    let progress = progress_of(&on_village()).expect("avancement du tour");
    assert_eq!(progress.movement.label, "Mouvement");
    assert_eq!(progress.movement.state, Current);
    assert_eq!(progress.action.label, "Action");
    assert_eq!(progress.action.state, Todo);
}

// C2 — MKUE p. 6, 6.a : un pas loin des Rôdeurs garde le mouvement en cours.
#[test]
fn step_keeps_movement_in_progress() {
    let state = done(&on_village(), basic(card(March, 1)));
    let state = done(&state, Action::MoveHero { to: PLAIN_SW });
    assert_eq!(states(&state), (Current, Todo));
}

// C3 — MKUE p. 6, 6.d : interagir termine le mouvement, l'action est en cours.
#[test]
fn interaction_ends_movement() {
    let state = done(&on_village(), Action::Interact);
    assert_eq!(states(&state), (Done, Current));
}

// C4 — Q4 : après un achat, l'interaction reste en cours.
#[test]
fn interaction_stays_in_progress() {
    let state = arena(
        VILLAGE,
        &[
            card(NobleManners, 1),
            card(Threaten, 1),
            card(Promise, 1),
            card(March, 1),
        ],
        &[],
    );
    let state = done(&state, Action::Interact);
    let state = done(&state, basic(card(Promise, 1)));
    let state = done(&state, basic(card(Threaten, 1)));
    let state = done(&state, Action::BuyHealing);
    assert!(
        view(&state, SOLO).healing_points > 0,
        "point de soin acheté"
    );
    assert_eq!(states(&state), (Done, Current));
}

// C5 — MKUE p. 6, 6.c : défier sans engager le combat commence l'action.
#[test]
fn challenge_starts_action() {
    assert_eq!(states(&challenged()), (Done, Current));
}

// C6 — MKUE p. 6, 6.d : pendant le combat, action en cours.
#[test]
fn combat_in_progress() {
    let state = done(&challenged(), Action::StartCombat);
    assert!(view(&state, SOLO).combat.is_some());
    assert_eq!(states(&state), (Done, Current));
}

// C6 — Q4 : l'action se termine avec le combat (phase d'attaque passée).
#[test]
fn finished_combat_marks_action_taken() {
    let state = to_attack_phase(&done(&challenged(), Action::StartCombat));
    let state = done(&state, Action::EndCombat);
    assert!(view(&state, SOLO).combat.as_ref().is_some_and(|c| c.ended));
    assert_eq!(states(&state), (Done, Done));
}

/// Les boutons dorés du bas du panneau, dans ce mode.
fn golden_in(state: &GameState, mode: &ScreenMode) -> Vec<String> {
    let legal = legal_actions(state, SOLO);
    let screen = game_screen(
        &view(state, SOLO),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        mode,
        &catalog("fr"),
    );
    screen
        .bottom_buttons
        .into_iter()
        .filter(|button| button.primary)
        .map(|button| button.label)
        .collect()
}

fn golden(state: &GameState) -> Vec<String> {
    golden_in(state, &ScreenMode::Normal)
}

// Issue #507 — MKUE p. 6, 6.c : le combat fini, il ne reste qu'à finir le tour.
#[test]
fn end_turn_is_golden_once_combat_is_over() {
    let fighting = to_attack_phase(&done(&challenged(), Action::StartCombat));
    assert!(golden(&fighting).is_empty(), "combat en cours");
    let state = done(&fighting, Action::EndCombat);
    assert_eq!(golden(&state), ["Finir le tour…"]);
}

// Issue #507 : rien de doré tant que l'action est à faire, ni pendant une interaction, où l'on peut
// encore acheter, ni quand l'action est impossible.
#[test]
fn end_turn_is_plain_while_action_is_open() {
    assert!(golden(&on_village()).is_empty(), "début du tour");
    let interacting = done(&on_village(), Action::Interact);
    assert!(golden(&interacting).is_empty(), "interaction");
    let wounded = arena(VILLAGE, &[wound(1), wound(2), wound(3)], &[]);
    assert!(golden(&wounded).is_empty(), "main de Blessures");
}

// Issue #507 : dans le bandeau de défausse, « Finir le tour » est doré dès qu'il est actif.
#[test]
fn end_turn_confirmation_is_golden_when_enabled() {
    let nothing_played = ScreenMode::EndingTurn(EndTurnChoice::default());
    assert!(golden_in(&on_village(), &nothing_played).is_empty());
    let discarding = ScreenMode::EndingTurn(EndTurnChoice {
        discard: vec![card(March, 1)],
        ..EndTurnChoice::default()
    });
    assert_eq!(golden_in(&on_village(), &discarding), ["Finir le tour"]);
}

// C7 — MKUE p. 6, 6.c : l'offrande à l'autel est l'action du tour.
#[test]
fn altar_tribute_marks_action_taken() {
    let blue = ManaColor::Basic(BasicColor::Blue);
    let mut events = Ruins::default().events();
    events.push(Event::CrystalGained {
        player: SOLO,
        color: BasicColor::Blue,
    });
    events.push(Event::ManaTokenGained {
        player: SOLO,
        color: blue,
    });
    let state = events
        .iter()
        .fold(GameState::default(), arcanum_core::apply);
    let tribute = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::PayAltarTribute { .. }))
        .expect("offrande payable");
    let state = done(&state, tribute);
    assert_eq!(states(&state), (Done, Done));
    // Issue #507 : il ne reste qu'à finir le tour.
    assert_eq!(golden(&state), ["Finir le tour…"]);
}

// C8 — MKUE p. 6, 6.b : provoquer les Rôdeurs termine le mouvement, l'action est en cours.
#[test]
fn provocation_starts_action() {
    let state = done(&on_village(), basic(card(March, 1)));
    let state = done(&state, Action::MoveHero { to: PLAIN_W });
    assert!(!view(&state, SOLO).enemies_to_fight.is_empty());
    assert_eq!(states(&state), (Done, Current));
}

// C9 — MKUE p. 6, 7.a : main de Blessures, pas d'action possible.
#[test]
fn wounds_only_hand_makes_action_unavailable() {
    let state = arena(VILLAGE, &[wound(1), wound(2), wound(3)], &[]);
    assert_eq!(states(&state), (Current, Unavailable));
}

// C10 — Le tour suivant repart comme au début.
#[test]
fn next_turn_resets_progress() {
    let state = done(&on_village(), Action::Interact);
    let end = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("fin du tour proposée");
    let state = done(&state, end);
    assert_eq!(states(&state), (Current, Todo));
}

// C11 — Pas d'avancement pendant le choix des tactiques ni après la fin de la partie.
#[test]
fn no_progress_outside_a_turn() {
    let choosing = Sandbox {
        scenario: Scenario::first_reconnaissance(),
        tactic_pending: true,
        figure: Some(VILLAGE),
        ..Sandbox::default()
    }
    .state();
    assert!(!view(&choosing, SOLO).tactic_choice.is_empty());
    assert_eq!(progress_of(&choosing), None);

    let mut ended = view(&on_village(), SOLO);
    ended.game_end = Some(GameEndReason::LastRound);
    assert_eq!(progress_of_view(&ended), None);
}

// C12 — L'infobulle : les deux états, une ligne vide, puis la règle, en fr et en en.
#[test]
fn progress_tooltip_tells_rule() {
    let state = done(&on_village(), Action::Interact);
    let french = bar_of(&view(&state, SOLO), &catalog("fr"))
        .turn_progress
        .expect("avancement");
    assert_eq!(
        french.tooltip,
        "Mouvement terminé\nAction en cours\n\nLe mouvement vient avant l'action : commencer \
         l'action (combat, interaction, site) termine le mouvement."
    );
    let english = bar_of(&view(&on_village(), SOLO), &catalog("en"))
        .turn_progress
        .expect("avancement");
    assert_eq!(english.movement.label, "Movement");
    assert_eq!(
        english.tooltip,
        "Movement in progress\nAction to take\n\nMovement comes before your action: starting it \
         (combat, interaction, site) ends your movement."
    );
    let wounded = arena(VILLAGE, &[wound(1), wound(2), wound(3)], &[]);
    let tooltip = progress_of(&wounded).expect("avancement").tooltip;
    assert!(tooltip.starts_with("Mouvement en cours\nPas d'action possible ce tour\n\n"));
    let fought = done(
        &to_attack_phase(&done(&challenged(), Action::StartCombat)),
        Action::EndCombat,
    );
    let tooltip = progress_of(&fought).expect("avancement").tooltip;
    assert!(tooltip.starts_with("Mouvement terminé\nAction faite\n\n"));
}

// C13 — Les libellés et le séparateur s'affichent avec les polices par défaut d'egui.
#[test]
fn default_fonts_draw_progress() {
    use eframe::egui;
    let ctx = egui::Context::default();
    let mut output = ctx.run_pass(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let progress = progress_of(&on_village()).expect("avancement");
    let text = format!(
        "{} › {} {}",
        progress.movement.label,
        progress.action.label,
        // Les retours à la ligne ne sont pas des glyphes.
        progress.tooltip.replace('\n', " ")
    );
    let found = ctx.fonts_mut(|fonts| fonts.has_glyphs(&egui::FontId::proportional(14.0), &text));
    assert!(found, "{text}");
}

/// L'étape « Défense » de `player`, et son infobulle.
fn defense_of(state: &GameState, player: arcanum_core::PlayerId) -> Option<(String, String)> {
    let progress = progress_of_view(&view(state, player)).expect("avancement du tour");
    progress.defense.map(|step| (step.label, progress.tooltip))
}

// Spec #252, C8 — MKUE p. 12, 3.a : le défenseur voit la seule étape « Défense » pendant le
// combat et, en défense complète, jusqu'à sa fin de tour ; l'agresseur garde « Mouvement › Action ».
#[test]
fn defender_turn_progress_shows_defense() {
    use duel::{A, B, PLAIN, act, duel_on, melee};
    let full = (
        "Défense".to_string(),
        "Vous vous défendez contre Léa : ce tour-ci ne compte pas comme votre tour.".to_string(),
    );
    let partial = (
        "Défense".to_string(),
        "Vous vous défendez contre Léa.".to_string(),
    );
    assert_eq!(defense_of(&duel_on(PLAIN, true), B), Some(full.clone()));
    assert_eq!(defense_of(&duel_on(PLAIN, true), A), None);
    assert_eq!(defense_of(&duel_on(PLAIN, false), B), Some(partial));
    // Le combat fini (deux passes en mêlée) : la défense complète reste jusqu'à la fin du tour.
    let drawn = |full: bool| {
        let state = act(&melee(duel_on(PLAIN, full)), Action::PassDuelAttack);
        act(&state, Action::PassDuelAttack)
    };
    assert_eq!(defense_of(&drawn(true), B), Some(full));
    assert_eq!(defense_of(&drawn(false), B), None);
    assert_eq!(defense_of(&drawn(true), A), None);
}
