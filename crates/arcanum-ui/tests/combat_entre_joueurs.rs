//! Spec #194 (combat entre joueurs) côté affichage, sans fenêtre (C35 à C44). État posé partagé
//! avec les tests d'arcanum-core : Conquête éclair à 2, Léa (A, Arythea) puis Sam (B, Norowas).

mod support;

use arcanum_core::{
    Action, BasicAction, BasicColor, CardId, CardPlay, DeedCard, DuelTarget, Enemy, EnemyToken,
    Event, GameState, SidewaysEffect, UndoStatus, Unit, UnitCard, apply, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    CombatChoice, Command, GameScreen, GameSession, ScreenMode, ScreenPhase, Shortcut,
    combat_screen, game_screen, repository_assets_dir,
};

// L'état posé des tests d'arcanum-core, partagé plutôt que recopié.
#[path = "../../arcanum-core/tests/duel/mod.rs"]
mod duel;
mod partie_duel;

use duel::*;
use partie_duel::{reveal, session_on_b};
use support::play;

fn catalog(language: &str) -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language(language.into()),
    )
    .expect("catalogue du dépôt")
}

fn french() -> Catalog {
    catalog("fr")
}

/// L'écran de `player` dans l'état posé, avec ses actions légales.
fn screen_of(state: &GameState, player: arcanum_core::PlayerId) -> GameScreen {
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

fn duel_of(state: &GameState, player: arcanum_core::PlayerId) -> arcanum_ui::DuelScreen {
    screen_of(state, player)
        .duel
        .expect("fenêtre du combat entre joueurs")
}

/// La commande qui joue `wanted` pour `player`.
fn command_of(state: &GameState, player: arcanum_core::PlayerId, wanted: &Action) -> Command {
    let index = legal_actions(state, player)
        .iter()
        .position(|action| action == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} doit être légale"));
    Command::Play(index)
}

// --- Bouton d'attaque et choix de défense ---

// C35 — MKUE p. 6, 6.b : sur la case d'un autre, « Attaquer Sam » à la place de « Finir le tour ».
#[test]
fn attack_button_on_player_space() {
    let state = a_on_b();
    let screen = screen_of(&state, A);
    let end_turn = french().text("end_turn.button");
    assert!(
        !screen
            .bottom_buttons
            .iter()
            .any(|button| button.label == end_turn)
    );
    let attack = screen.bottom_buttons.last().expect("boutons du bas");
    assert_eq!(attack.label, "Attaquer Sam");
    assert_eq!(attack.command, Some(command_of(&state, A, &attack_b())));
}

// C36, L7 — MKUE p. 12, 3 : le choix de défense, l'aide de chaque option ; la défense complète
// grisée sans carte autre qu'une Blessure.
#[test]
fn attendance_choice_shows_options() {
    let catalog = french();
    let state = attacked_on(VILLAGE);
    assert!(screen_of(&state, A).attendance.is_none());
    let window = screen_of(&state, B).attendance.expect("choix de défense");
    assert_eq!(window.title, "Léa vous attaque");
    assert_eq!(
        window.plunder.map(|button| button.command),
        Some(command_of(&state, B, &Action::PlunderVillage))
    );
    let labels: Vec<_> = window.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Défense complète", "Défense partielle"]);
    assert_eq!(window.options[0].hint, catalog.text("duel.full_hint"));
    assert_eq!(window.options[1].hint, catalog.text("duel.partial_hint"));
    assert_eq!(
        window.options[0].command,
        Some(command_of(&state, B, &attend(true)))
    );
    assert_eq!(window.options[0].refused, None);
    assert_eq!(
        window.options[1].command,
        Some(command_of(&state, B, &attend(false)))
    );
    // Une main de Blessures seulement.
    let state = attacked_on(PLAIN);
    let hand = state.hand(B).to_vec();
    let state = hand.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDiscarded { player: B, card })
    });
    let state = apply(
        state,
        &Event::WoundsTaken {
            player: B,
            enemy: EnemyToken::new(Enemy::Prowlers, 1),
            wounds: vec![CardId::new(DeedCard::Wound, 1)],
        },
    );
    let window = screen_of(&state, B).attendance.expect("choix de défense");
    assert_eq!(window.plunder, None);
    assert_eq!(window.options[0].command, None);
    assert_eq!(
        window.options[0].refused.as_deref(),
        Some("Il faut une carte autre qu'une Blessure en main.")
    );
    assert!(window.options[1].command.is_some());
    // Choisie, la défense ne se propose plus.
    assert!(screen_of(&duel_on(PLAIN, true), B).attendance.is_none());
}

// --- Fenêtre du combat ---

// C37 — la fenêtre « Combat contre … », sa phase et son étape, à la place de l'écran de combat.
#[test]
fn duel_window_title_and_step() {
    let state = duel_on(PLAIN, true);
    assert!(screen_of(&attacked_on(PLAIN), B).duel.is_none());
    let duel = duel_of(&state, B);
    assert_eq!(duel.title, "Combat contre Léa");
    assert_eq!(duel.fighters.len(), 2);
    assert_eq!(duel.fighters[0].title, "Léa · Arythea");
    assert_eq!(duel.fighters[1].title, "Sam · Norowas");
    assert_eq!(duel_of(&state, A).title, "Combat contre Sam");
    let legal = legal_actions(&state, B);
    assert_eq!(
        combat_screen(
            &view(&state, B),
            &legal,
            &CombatChoice::default(),
            UndoStatus::Possible,
            &french(),
        ),
        None
    );
}

// C38 — MKUE p. 12, 4.c ; p. 13, 1.d : l'attaque par élément, la parade et sa réduction.
#[test]
fn duel_window_shows_reduction() {
    let state = duel_on(PLAIN, true);
    let duel = duel_of(&state, B);
    assert_eq!(duel.attack, None);
    let pass = main_button(&duel).expect("Passer");
    assert_eq!(pass.label, "Passer");
    assert_eq!(
        pass.command,
        Some(command_of(&state, B, &Action::PassDuelAttack))
    );
    // À distance : Attaque à distance 3, parade 2 comptée pour 1 (spec #252, C10).
    let state = b_ranged_three();
    let duel = duel_of(&state, A);
    assert_eq!(duel.attack.as_deref(), Some("Attaque à distance 3"));
    assert_eq!(
        main_button(&duel).map(|button| button.label).as_deref(),
        Some("Ne pas parer")
    );
    let (state, determination) = given(&state, A, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    let duel = duel_of(&state, A);
    assert_eq!(
        duel.reduction.as_deref(),
        Some("Votre parade 2 compte pour 1 : l'attaque passe de 3 à 2.")
    );
    assert_eq!(duel.cards, ["Détermination"]);
    let resolve = main_button(&duel).expect("Valider la parade");
    assert_eq!(resolve.label, "Valider la parade");
    assert_eq!(
        resolve.command,
        Some(command_of(&state, A, &Action::DeclareDuelBlock))
    );
    // En mêlée : Attaque 4 (Rage renforcée), parade 2 (spec #252, C10).
    let state = token(&melee(duel_on(PLAIN, true)), A, BasicColor::Red);
    let (state, rage) = given(&state, A, BasicAction::Rage);
    let state = played(&state, rage, true, 0);
    let duel = duel_of(&state, A);
    assert_eq!(duel.attack.as_deref(), Some("Attaque 4"));
    assert_eq!(
        main_button(&duel).map(|button| button.label).as_deref(),
        Some("Valider l'attaque")
    );
    let state = act(&state, Action::DeclareDuelAttack);
    let (state, determination) = given(&state, B, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    assert_eq!(
        duel_of(&state, B).reduction.as_deref(),
        Some("Votre parade 2 : l'attaque passe de 4 à 2.")
    );
}

/// Spec #252 (C2) : le bouton de l'étape, dans le bandeau d'action.
fn main_button(duel: &arcanum_ui::DuelScreen) -> Option<arcanum_ui::PrimaryButton> {
    duel.action
        .as_ref()
        .and_then(|action| action.primary.clone())
}

fn target_labels(duel: &arcanum_ui::DuelScreen) -> Vec<(String, bool)> {
    duel.targets
        .iter()
        .map(|target| (target.label.clone(), target.command.is_some()))
        .collect()
}

// C39 — MKUE p. 12, 5 ; p. 13, 2 : un bouton par cible avec son coût, grisé au-delà des dégâts
// restants ; « Terminer (n perdu(s)) ».
#[test]
fn duel_damage_buttons_with_cost() {
    let state = b_hits_a(false);
    let duel = duel_of(&state, B);
    assert_eq!(duel.damage_left.as_deref(), Some("Dégâts à assigner : 3"));
    assert_eq!(
        target_labels(&duel),
        [("Léa (héros) : 1 Blessure · 2".to_string(), true)]
    );
    assert_eq!(
        duel.targets[0].command,
        Some(command_of(&state, B, &assign(DuelTarget::Hero)))
    );
    let end = main_button(&duel).expect("Terminer");
    assert_eq!(end.label, "Terminer (3 perdu(s))");
    assert_eq!(
        end.command,
        Some(command_of(&state, B, &Action::EndDuelDamage))
    );
    let state = act(&state, assign(DuelTarget::Hero));
    let duel = duel_of(&state, B);
    assert_eq!(
        target_labels(&duel),
        [("Léa (héros) : 1 Blessure · 2".to_string(), false)]
    );
    assert_eq!(
        main_button(&duel).map(|button| button.label).as_deref(),
        Some("Terminer (1 perdu(s))")
    );
    // En mêlée : unité résistante, vol d'un artefact, repousser.
    let golems = UnitCard::new(Unit::GuardianGolems, 1);
    let state = a_melee_eight(recruited(&duel_on(PLAIN, true), B, golems));
    let labels = target_labels(&duel_of(&state, A));
    assert!(labels.contains(&("Sam (héros) : 1 Blessure · 2".to_string(), true)));
    assert!(labels.contains(&("Golems gardiens : 1 Blessure · 6".to_string(), true)));
    assert!(labels.contains(&("Repousser : Forêt · 3".to_string(), true)));
    let (_, state) = b_with_artifacts();
    let labels = target_labels(&duel_of(&state, A));
    assert!(labels.contains(&("Anneau de rubis : voler · 5".to_string(), true)));
}

/// Spec #252 (C20) : les phrases de l'historique vues par `player`, sections mises bout à bout.
fn history_lines(state: &GameState, player: arcanum_core::PlayerId) -> Vec<String> {
    duel_of(state, player)
        .history
        .into_iter()
        .flat_map(|section| section.lines)
        .collect()
}

// C41 — l'historique nomme chaque attaque, passe, parade, dégât, vol, repousser, et l'issue ;
// phrases de la spec #252 (C21 à C24).
#[test]
fn duel_history_lines() {
    let state = act(&b_hits_a(true), assign(DuelTarget::Hero));
    assert_eq!(
        history_lines(&state, A),
        [
            "Sam choisit la défense complète",
            "Sam attaque à distance : 3",
            "Léa pare 2, qui compte pour 1 : reste 2",
            "Sam blesse Léa (2 dégâts) : 1 Blessure",
        ]
    );
    let state = act(&duel_on(PLAIN, true), Action::PassDuelAttack);
    assert_eq!(
        history_lines(&state, A).last().map(String::as_str),
        Some("Sam passe")
    );
    let (_, state) = b_with_artifacts();
    let state = act(&state, assign(DuelTarget::Artifact(ruby_ring())));
    assert!(
        history_lines(&state, A)
            .contains(&"Léa vole un artefact à Sam : Anneau de rubis (5 dégâts)".to_string())
    );
    // Sam (niveau 3) repoussé par Léa (niveau 1) : 5 Gloire.
    let state = a_melee_eight(progressed(&duel_on(PLAIN, true), B, 10, 3));
    let state = act(&state, assign(DuelTarget::PushBack(PORTAL)));
    let duel = duel_of(&state, A);
    assert_eq!(
        duel.action.map(|action| action.text).as_deref(),
        Some("Léa l'emporte, +5 gloire")
    );
    assert_eq!(
        history_lines(&state, A).last().map(String::as_str),
        Some("Léa l'emporte, +5 gloire")
    );
    // Deux passes en mêlée : nul.
    let state = act(&melee(duel_on(PLAIN, true)), Action::PassDuelAttack);
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(
        duel_of(&state, A)
            .action
            .map(|action| action.text)
            .as_deref(),
        Some("Nul : Léa revient sur sa case de départ")
    );
}

// --- Ordre du tour, bandeau, fiches ---

fn flipped_line(
    state: &GameState,
    seen_by: arcanum_core::PlayerId,
    of: arcanum_core::PlayerId,
) -> Option<String> {
    screen_of(state, seen_by)
        .turn_order
        .expect("ordre du tour")
        .cards
        .into_iter()
        .find(|card| card.player == Some(of))
        .and_then(|card| card.flipped)
}

// C42 — MKUE p. 12, 3.a : l'encart du joueur au jeton retourné.
#[test]
fn turn_order_card_shows_flipped_token() {
    let state = duel_on(PLAIN, true);
    let line = Some("Défense complète : passe son prochain tour".to_string());
    assert_eq!(flipped_line(&state, A, B), line);
    assert_eq!(flipped_line(&state, B, B), line);
    assert_eq!(flipped_line(&state, A, A), None);
    assert_eq!(flipped_line(&duel_on(PLAIN, false), A, B), None);
}

fn end_turn(session: &mut GameSession) {
    let action = session
        .legal_actions()
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    play(session, &action);
}

// C43 — spec #192 : le bandeau de passage à chaque changement de joueur pendant le combat ; puis
// le tour passé de Sam annoncé à Léa.
#[test]
fn hand_over_between_duel_steps() {
    let mut session = session_on_b();
    reveal(&mut session);
    play(&mut session, &attack_b());
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    play(&mut session, &attend(true));
    assert_eq!(session.hand_over(), None);
    play(&mut session, &Action::PassDuelAttack);
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    play(&mut session, &Action::PassDuelAttack);
    // La mêlée : Léa attaque de côté et valide par Entrée.
    assert_eq!(session.hand_over(), None);
    let sideways = session
        .legal_actions()
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: CardPlay::Sideways(SidewaysEffect::Attack),
                    ..
                }
            )
        })
        .expect("une carte de côté");
    play(&mut session, &sideways);
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    // Sam ne pare pas, par Entrée ; Léa laisse le dégât, puis Sam passe et Léa aussi : nul.
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    play(&mut session, &Action::EndDuelDamage);
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    play(&mut session, &Action::PassDuelAttack);
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    play(&mut session, &Action::PassDuelAttack);
    // Spec #252 (C26, C27) : Léa voit d'abord le résultat, puis Sam (défense complète) le voit
    // après son bandeau, et finit son tour, puis Léa.
    assert_eq!(session.hand_over(), None);
    session.command(Command::CloseDuelResult);
    session.run_frame();
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    session.command(Command::CloseDuelResult);
    session.run_frame();
    end_turn(&mut session);
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    end_turn(&mut session);
    // Le tour de Sam est passé : Léa rejoue.
    assert_eq!(session.screen_player(), A);
    let screen = session.screen(&french());
    assert_eq!(
        screen
            .turn_order
            .and_then(|section| section.skipped)
            .as_deref(),
        Some("Sam passe son tour (défense complète)")
    );
}

// C44 — MKUE p. 19 : la fiche des deux conquêtes énonce la règle du combat entre joueurs.
#[test]
fn conquest_sheets_state_player_combat() {
    for (language, line) in [
        (
            "fr",
            "Finir sur la case d'un autre, hors cité et portail, oblige à l'attaquer.",
        ),
        (
            "en",
            "Ending on another player's space, outside cities and the portal, means attacking them.",
        ),
    ] {
        let catalog = catalog(language);
        for key in [
            "scenario.blitz_conquest.special_rules",
            "scenario.full_conquest.special_rules",
        ] {
            assert_eq!(
                catalog.text(key).lines().last(),
                Some(line),
                "{language} : {key}"
            );
        }
    }
}
