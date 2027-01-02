//! Spec #252 : l'ergonomie de l'écran du combat entre joueurs. État posé partagé avec les tests
//! d'arcanum-core (spec #194) : Conquête éclair à 2, Léa (A, Arythea) attaque Sam (B, Norowas) sur
//! la plaine (1, 0).

mod support;

use arcanum_audio::SoundSituation;
use arcanum_core::{
    Action, BasicAction, BasicColor, CardPlay, DuelTarget, Event, GameRunner, GameState, Hex,
    PlayerId, Scenario, SidewaysEffect, Unit, UnitCard, apply, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    Command, DuelAction, DuelResult, DuelScreen, EndTurnChoice, GameScreen, GameSession,
    ScreenMode, ScreenPhase, Shortcut, StepState, game_screen, human_player, repository_assets_dir,
    situation_of,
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
    let button = action_of(state, player).primary.expect("bouton principal");
    (
        button.label,
        button.command.expect("commande"),
        button.shortcut,
    )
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
    // Le combat fini : la consigne est l'issue (spec #284, C7).
    let finished = duel_of(&drawn(duel_on(PLAIN, true)), A);
    assert_eq!(
        finished.action.map(|action| action.text).as_deref(),
        Some("Nul : Léa revient sur sa case de départ")
    );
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
    assert_eq!(action.primary, None);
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

// --- Lot B : conséquences annoncées avant de valider ---

/// En mêlée, Léa attaque Sam de 2 (Rage) ou de 4 (Rage renforcée), validée.
fn a_attacks_in_melee(strong: bool) -> GameState {
    let state = token(&melee(duel_on(PLAIN, true)), A, BasicColor::Red);
    let (state, rage) = given(&state, A, BasicAction::Rage);
    let state = played(&state, rage, strong, 0);
    act(&state, Action::DeclareDuelAttack)
}

/// Sam pare de 2 (Détermination), sans valider.
fn b_blocks_two(state: &GameState) -> GameState {
    let (state, determination) = given(state, B, BasicAction::Determination);
    played(&state, determination, false, 1)
}

// C10 — MKUE p. 12, 4.c ; p. 13, 1.d : la ligne de réduction dit ce qui reste de l'attaque, au
// pareur seulement.
#[test]
fn block_line_tells_remaining_attack() {
    let state = b_ranged_three();
    assert_eq!(duel_of(&state, A).reduction, None);
    let (state, determination) = given(&state, A, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    assert_eq!(
        duel_of(&state, A).reduction.as_deref(),
        Some("Votre parade 2 compte pour 1 : l'attaque passe de 3 à 2.")
    );
    assert_eq!(duel_of(&state, B).reduction, None);
    let state = b_blocks_two(&a_attacks_in_melee(true));
    assert_eq!(
        duel_of(&state, B).reduction.as_deref(),
        Some("Votre parade 2 : l'attaque passe de 4 à 2.")
    );
    let state = b_blocks_two(&a_attacks_in_melee(false));
    assert_eq!(
        duel_of(&state, B).reduction.as_deref(),
        Some("Votre parade 2 : attaque entièrement parée.")
    );
    // Parade validée : la ligne passe dans l'historique.
    assert_eq!(duel_of(&b_hits_a(true), B).reduction, None);
}

// C11 — MKUE p. 12, 5 ; p. 13, 2 : ce que l'autre pourra faire des dégâts restants ; Blessures =
// dégâts ÷ armure, arrondi en dessous.
#[test]
fn block_outcome_line() {
    let state = b_ranged_three();
    assert_eq!(
        duel_of(&state, A).block_outcome,
        [
            "Si vous validez : 3 dégât(s) ; Sam pourra vous infliger jusqu'à 1 Blessure(s) (armure 2)."
        ]
    );
    assert_eq!(duel_of(&state, B).block_outcome, Vec::<String>::new());
    let peasants = UnitCard::new(Unit::Peasants, 1);
    let state = recruited(&b_ranged_three(), A, peasants);
    assert_eq!(
        duel_of(&state, A).block_outcome,
        [
            "Si vous validez : 3 dégât(s) ; Sam pourra vous infliger jusqu'à 1 Blessure(s) (armure 2), ou blesser une de vos unités."
        ]
    );
    let state = a_attacks_in_melee(true);
    assert_eq!(
        duel_of(&state, B).block_outcome,
        [
            "Si vous validez : 4 dégât(s) ; Léa pourra vous infliger jusqu'à 2 Blessure(s) (armure 2).",
            "En mêlée, Léa pourra aussi vous repousser ou voler un de vos artefacts (5)."
        ]
    );
    let state = b_blocks_two(&a_attacks_in_melee(false));
    assert_eq!(
        duel_of(&state, B).block_outcome,
        ["Si vous validez : aucun dégât."]
    );
}

fn row_labels(duel: &DuelScreen) -> Vec<&str> {
    duel.targets.iter().map(|row| row.label.as_str()).collect()
}

/// Les lignes : libellé, commande, « fait ».
fn rows(duel: &DuelScreen) -> Vec<(&str, bool, Option<&str>)> {
    duel.targets
        .iter()
        .map(|row| {
            (
                row.label.as_str(),
                row.command.is_some(),
                row.done.as_deref(),
            )
        })
        .collect()
}

// C12 — MKUE p. 13, 2 : la liste des cibles est fixe ; une cible prise dans l'échange reste à sa
// place, grisée, avec « fait » ; le héros reste actif tant que les dégâts suffisent.
#[test]
fn targets_stay_in_place() {
    let (peasants, state) = b_with_artifacts();
    let before = duel_of(&state, A);
    assert_eq!(
        before.targets[0].command,
        Some(command_of(&state, A, &assign(DuelTarget::Hero)))
    );
    let state = act(&state, assign(DuelTarget::Artifact(ruby_ring())));
    let after = duel_of(&state, A);
    assert_eq!(row_labels(&after), row_labels(&before));
    let ring = after
        .targets
        .iter()
        .find(|row| row.label.starts_with("Anneau de rubis"))
        .expect("ligne de l'anneau");
    assert_eq!((ring.command, ring.done.as_deref()), (None, Some("fait")));
    // 4 dégâts restants : Sam (2) et les Paysans (4) restent actifs.
    let shown = rows(&after);
    assert_eq!(shown[0], ("Sam (héros) : 1 Blessure · 2", true, None));
    assert_eq!(shown[1], ("Paysans : 1 Blessure · 4", true, None));
    // Les Paysans blessés d'abord (9 − 4 = 5) : l'anneau reste abordable.
    let (_, state) = b_with_artifacts();
    let state = act(&state, assign(DuelTarget::Unit(peasants)));
    let wounded = duel_of(&state, A);
    let shown = rows(&wounded);
    assert_eq!(shown[1], ("Paysans : 1 Blessure · 4", false, Some("fait")));
    assert_eq!(shown[2], ("Anneau de rubis : voler · 5", true, None));
    // Plus assez de dégâts (1 sur 2) : le héros est grisé, sans « fait ».
    let state = act(&b_hits_a(false), assign(DuelTarget::Hero));
    assert_eq!(
        rows(&duel_of(&state, B)),
        [("Léa (héros) : 1 Blessure · 2", false, None)]
    );
}

/// Sam a recruté des Golems gardiens (résistance physique), Gloire 10 et niveau 3 (armure 3) ;
/// Léa assigne 8 dégâts en mêlée.
fn golems_state() -> GameState {
    let golems = UnitCard::new(Unit::GuardianGolems, 1);
    let state = recruited(&duel_on(PLAIN, true), B, golems);
    a_melee_eight(progressed(&state, B, 10, 3))
}

// C13 — les libellés des lignes, dans l'ordre héros, unités, artefacts, repousser ; le lieu est
// le site, sinon le terrain.
#[test]
fn target_row_labels() {
    assert_eq!(
        row_labels(&duel_of(&golems_state(), A)),
        [
            "Sam (héros) : 1 Blessure · 3",
            "Golems gardiens : 1 Blessure · 6",
            "Repousser : Forêt · 3",
            "Repousser : Portail · 2",
        ]
    );
    let (_, state) = b_with_artifacts();
    assert!(row_labels(&duel_of(&state, A)).contains(&"Anneau de rubis : voler · 5"));
    assert_eq!(
        row_labels(&duel_of(&b_hits_a(false), B)),
        ["Léa (héros) : 1 Blessure · 2"]
    );
}

// Spec #502, C32 — repoussé dans une moitié d'une Mégapole conquise : c'est elle qui est nommée.
#[test]
fn pushed_back_to_a_megapolis() {
    let state = [
        Event::CityPlaced {
            hex: Hex::new(30, -30),
            color: BasicColor::Blue,
            level: 4,
        },
        Event::MegapolisPlaced {
            city: Hex::new(30, -30),
            hex: PORTAL,
            color: BasicColor::Red,
            level: 4,
        },
        Event::CityConquered {
            hex: Hex::new(30, -30),
            leader: B,
        },
    ]
    .iter()
    .fold(golems_state(), apply);
    let duel = duel_of(&state, A);
    let rows = row_labels(&duel);
    assert!(rows.contains(&"Repousser : Mégapole · 2"), "{rows:?}");
}

// C14, C15 — MKUE p. 13, 2 et *Combat Outcome* 1 : l'effet de chaque ligne ; la carte de
// l'artefact au survol.
#[test]
fn target_row_effects() {
    let duel = duel_of(&golems_state(), A);
    let effects: Vec<&str> = duel.targets.iter().map(|row| row.effect.as_str()).collect();
    assert_eq!(
        effects,
        [
            "3 dégâts par Blessure (armure 3).",
            "Armure 3, doublée : elle résiste à l'élément de l'attaque.",
            "Sam va sur la case voisine : Forêt. Le combat finit : vous l'emportez, +5 gloire.",
            "Sam va sur la case voisine : Portail. Le combat finit : vous l'emportez, +5 gloire.",
        ]
    );
    assert!(duel.targets.iter().all(|row| row.card.is_none()));
    let (_, state) = b_with_artifacts();
    let duel = duel_of(&state, A);
    let peasants = duel
        .targets
        .iter()
        .find(|row| row.label.starts_with("Paysans"))
        .expect("ligne des Paysans");
    assert_eq!(peasants.effect, "Armure 4.");
    let ring = duel
        .targets
        .iter()
        .find(|row| row.label.starts_with("Anneau de rubis"))
        .expect("ligne de l'anneau");
    assert_eq!(ring.effect, "Volé : la carte passe dans votre défausse.");
    assert_eq!(ring.card, Some(ruby_ring()));
}

// C16 — « Voir le plateau » montre le plateau, « Retour au combat » y revient ; les cases où
// repousser sont en évidence.
#[test]
fn duel_board_toggle_and_push_hexes() {
    let duel = duel_of(&a_melee_eight(duel_on(PLAIN, true)), A);
    assert_eq!(duel.board_toggle.label, "Voir le plateau");
    assert_eq!(duel.board_toggle.command, Command::ToggleCombatBoard);
    assert!(!duel.viewing_board);
    let mut hexes = duel.push_hexes.clone();
    hexes.sort_by_key(|hex| (hex.q, hex.r));
    assert_eq!(hexes, [PORTAL, arcanum_core::Hex::new(1, -1)]);
    assert!(duel_of(&b_hits_a(false), B).push_hexes.is_empty());
    // À l'écran partagé, Sam a choisi sa défense.
    let mut session = session_on_b();
    reveal(&mut session);
    play(&mut session, &attack_b());
    reveal(&mut session);
    play(&mut session, &attend(true));
    let catalog = french();
    session.command(Command::ToggleCombatBoard);
    let duel = session.screen(&catalog).duel.expect("écran du combat");
    assert!(duel.viewing_board);
    assert_eq!(duel.board_toggle.label, "Retour au combat");
    session.command(Command::ToggleCombatBoard);
    assert!(!session.screen(&catalog).duel.expect("écran").viewing_board);
}

// C17 — les colonnes disent tout ce qui est public : rôle, Blessures reçues, main, Gloire et
// niveau, unités avec leurs résistances.
#[test]
fn fighter_columns_show_public_state() {
    let state = act(&b_hits_a(false), assign(DuelTarget::Hero));
    let duel = duel_of(&state, A);
    let column = |index: usize| {
        let fighter = &duel.fighters[index];
        [
            fighter.role.clone(),
            fighter.wounds.clone(),
            fighter.hand.clone(),
            fighter.fame.clone(),
        ]
    };
    assert_eq!(
        column(0),
        [
            "Agresseur".to_string(),
            "Blessures reçues : 1".to_string(),
            format!("Main : {}", state.hand(A).len()),
            format!("[[fame]]Gloire {} · niveau 1", state.fame(A)),
        ]
    );
    assert_eq!(
        column(1),
        [
            "Défense complète".to_string(),
            "Blessures reçues : 0".to_string(),
            format!("Main : {}", state.hand(B).len()),
            format!("[[fame]]Gloire {} · niveau 1", state.fame(B)),
        ]
    );
    let state = progressed(&duel_on(PLAIN, false), B, 10, 3);
    let duel = duel_of(&state, A);
    assert_eq!(duel.fighters[1].role, "Défense partielle");
    assert_eq!(
        duel.fighters[1].fame,
        format!("[[fame]]Gloire {} · niveau 3", state.fame(B))
    );
    let golems = UnitCard::new(Unit::GuardianGolems, 1);
    let state = recruited(&duel_on(PLAIN, true), B, golems);
    assert_eq!(
        duel_of(&state, A).fighters[1].units,
        ["Golems gardiens · [[armor]]Armure 3 · Résistances : physique"]
    );
}

// C18 — MKUE p. 13, 2 : une unité blessée dans le combat reste dans la colonne de son joueur.
#[test]
fn wounded_unit_stays_in_column() {
    let peasants = UnitCard::new(Unit::Peasants, 1);
    let state = recruited(&b_ranged_three(), A, peasants);
    let state = act(&state, Action::DeclareDuelBlock);
    let state = act(&state, assign(DuelTarget::Unit(peasants)));
    for player in [A, B] {
        assert_eq!(
            duel_of(&state, player).fighters[0].units,
            ["Paysans · [[armor]]Armure 3 · Blessée (1)"]
        );
    }
}

// C19 — décision Q6 : les artefacts volables ne sont que dans la liste des cibles.
#[test]
fn no_stealable_artifacts_in_columns() {
    let (_, state) = b_with_artifacts();
    for player in [A, B] {
        for fighter in duel_of(&state, player).fighters {
            let lines = [
                fighter.title,
                fighter.armor,
                fighter.role,
                fighter.wounds,
                fighter.hand,
                fighter.fame,
            ]
            .into_iter()
            .chain(fighter.units);
            for line in lines {
                assert!(!line.contains("Anneau de rubis"), "{line}");
                assert!(!line.contains("Bannière"), "{line}");
            }
        }
    }
}

// --- Lot C : historique par phase, en phrases ---

/// Les sections de l'historique vues par `player` : titre et phrases.
fn history_of(state: &GameState, player: PlayerId) -> Vec<(String, Vec<String>)> {
    duel_of(state, player)
        .history
        .into_iter()
        .map(|section| (section.title, section.lines))
        .collect()
}

/// Les phrases de l'historique vues par Léa, sections mises bout à bout.
fn lines_of(state: &GameState) -> Vec<String> {
    history_of(state, A)
        .into_iter()
        .flat_map(|(_, lines)| lines)
        .collect()
}

fn titles_of(state: &GameState) -> Vec<String> {
    history_of(state, A)
        .into_iter()
        .map(|(title, _)| title)
        .collect()
}

const RANGED: &str = "Attaques à distance et de siège";
const MELEE: &str = "Attaques de mêlée";

// C20 — MKUE p. 13, 1 : une section par phase, ouverte par sa première ligne ; deux passes de
// suite à distance ouvrent la mêlée.
#[test]
fn history_by_phase() {
    assert_eq!(titles_of(&duel_on(PLAIN, true)), [RANGED]);
    let state = a_melee_eight(duel_on(PLAIN, true));
    for player in [A, B] {
        assert_eq!(
            history_of(&state, player),
            [
                (
                    RANGED.to_string(),
                    vec![
                        "Sam choisit la défense complète".to_string(),
                        "Sam et Léa passent : fin des attaques à distance".to_string(),
                    ]
                ),
                (
                    MELEE.to_string(),
                    vec![
                        "Léa attaque : 8".to_string(),
                        "Sam ne pare pas : 8 dégât(s)".to_string(),
                    ]
                ),
            ]
        );
    }
}

// C21 — MKUE p. 12, 4 et 5 ; p. 13, 1 et 2 : une phrase par enregistrement, sans doublon.
#[test]
fn history_sentences() {
    let state = act(&b_hits_a(true), assign(DuelTarget::Hero));
    assert_eq!(
        lines_of(&state),
        [
            "Sam choisit la défense complète",
            "Sam attaque à distance : 3",
            "Léa pare 2, qui compte pour 1 : reste 2",
            "Sam blesse Léa (2 dégâts) : 1 Blessure",
        ]
    );
    assert_eq!(
        lines_of(&b_hits_a(false)).last().map(String::as_str),
        Some("Léa ne pare pas : 3 dégât(s)")
    );
    // En mêlée, sans réduction : parade partielle, puis entière.
    let state = act(
        &b_blocks_two(&a_attacks_in_melee(true)),
        Action::DeclareDuelBlock,
    );
    assert_eq!(
        lines_of(&state).last().map(String::as_str),
        Some("Sam pare 2 : reste 2")
    );
    let state = act(
        &b_blocks_two(&a_attacks_in_melee(false)),
        Action::DeclareDuelBlock,
    );
    assert_eq!(
        lines_of(&state).last().map(String::as_str),
        Some("Sam pare 2 : attaque entièrement parée")
    );
    let (_, state) = b_with_artifacts();
    let state = act(&state, assign(DuelTarget::Artifact(ruby_ring())));
    assert!(
        lines_of(&state)
            .contains(&"Léa vole un artefact à Sam : Anneau de rubis (5 dégâts)".to_string())
    );
    let golems = UnitCard::new(Unit::GuardianGolems, 1);
    let state = act(&golems_state(), assign(DuelTarget::Unit(golems)));
    assert!(
        lines_of(&state)
            .contains(&"Léa blesse une unité de Sam : Golems gardiens (6 dégâts)".to_string())
    );
    let state = act(&golems_state(), assign(DuelTarget::PushBack(PORTAL)));
    assert!(lines_of(&state).contains(&"Léa repousse Sam : Portail (2 dégâts)".to_string()));
}

// C22 — MKUE p. 12, 5 : les dégâts non assignés sont perdus, et l'historique le dit.
#[test]
fn history_shows_lost_damage() {
    let state = act(&b_hits_a(false), assign(DuelTarget::Hero));
    let state = act(&state, Action::EndDuelDamage);
    let lines = lines_of(&state);
    assert_eq!(
        lines[lines.len() - 2..],
        [
            "Sam blesse Léa (2 dégâts) : 1 Blessure",
            "1 dégât(s) perdu(s)"
        ]
    );
}

// C23 — MKUE p. 13, 1.a et *Combat Outcome* 2.a : deux passes de suite font une ligne ; une
// passe suivie d'une attaque reste seule.
#[test]
fn history_merges_double_pass() {
    assert_eq!(
        lines_of(&melee(duel_on(PLAIN, true)))
            .last()
            .map(String::as_str),
        Some("Sam et Léa passent : fin des attaques à distance")
    );
    let state = drawn(duel_on(PLAIN, true));
    let history = history_of(&state, A);
    assert_eq!(history[1].0, MELEE);
    assert_eq!(
        history[1].1,
        ["Léa et Sam passent : fin du combat, nul".to_string()]
    );
    // Sam passe, puis Léa attaque à distance.
    let state = act(&duel_on(PLAIN, true), Action::PassDuelAttack);
    let state = token(&state, A, BasicColor::White);
    let (state, swiftness) = given(&state, A, BasicAction::Swiftness);
    let state = act(
        &played(&state, swiftness, true, 0),
        Action::DeclareDuelAttack,
    );
    assert_eq!(
        history_of(&state, B),
        [(
            RANGED.to_string(),
            vec![
                "Sam choisit la défense complète".to_string(),
                "Sam passe".to_string(),
                "Léa attaque à distance : 3".to_string(),
            ]
        )]
    );
}

// C24 — MKUE p. 12, 3 ; p. 13, *Combat Outcome* : le choix de défense ouvre l'historique, l'issue
// le clôt.
#[test]
fn history_opens_and_closes() {
    assert_eq!(
        lines_of(&duel_on(PLAIN, false)),
        ["Sam choisit la défense partielle"]
    );
    let state = act(&golems_state(), assign(DuelTarget::PushBack(PORTAL)));
    let history = history_of(&state, B);
    assert_eq!(
        history.last(),
        Some(&(
            "Issue".to_string(),
            vec!["Léa l'emporte, +5 gloire".to_string()]
        ))
    );
    // Nul : Léa est revenue sur sa case de départ.
    let state = drawn(duel_on(PLAIN, true));
    assert_eq!(
        history_of(&state, B).last(),
        Some(&(
            "Issue".to_string(),
            vec!["Nul : Léa revient sur sa case de départ".to_string()]
        ))
    );
    // Nul, Léa encore sur la case du combat (état posé) : retraite forcée à la fin du tour.
    let state = placed(&state, A, PLAIN);
    for player in [A, B] {
        assert_eq!(
            history_of(&state, player)
                .last()
                .map(|(_, lines)| lines.clone()),
            Some(vec![
                "Nul : Léa reste sur la case, retraite forcée à la fin du tour".to_string()
            ])
        );
    }
}

// --- Lot D : une vraie fin de combat ---

/// Le panneau de résultat de `player`, le combat fini.
#[track_caller]
fn result_of(state: &GameState, player: PlayerId) -> DuelResult {
    duel_of(state, player).result.expect("panneau de résultat")
}

/// Le combat mené jusqu'au nul : Léa ou Sam finit d'assigner, puis chacun passe.
fn finished(mut state: GameState) -> GameState {
    while view(&state, A).duel.and_then(|duel| duel.outcome).is_none() {
        let action = if legal(&state).contains(&Action::EndDuelDamage) {
            Action::EndDuelDamage
        } else {
            Action::PassDuelAttack
        };
        state = act(&state, action);
    }
    state
}

// C25 — MKUE p. 13, *Combat Outcome* : le panneau de résultat, son titre, une ligne par
// conséquence, « Continuer » (Entrée) ; l'historique reste dessous.
#[test]
fn result_panel_lines() {
    // Sam (niveau 3) repoussé par Léa (niveau 1) sur le portail : 5 Gloire.
    let state = a_melee_eight(progressed(&duel_on(PLAIN, true), B, 10, 3));
    let state = act(&state, assign(DuelTarget::PushBack(PORTAL)));
    let result = result_of(&state, A);
    assert_eq!(result.title, "Léa l'emporte");
    assert_eq!(
        result.lines,
        [
            "Léa : +5 [[fame]]Gloire",
            "Léa : aucune Blessure",
            "Sam : aucune Blessure",
            "Sam part sur la case voisine : Portail",
        ]
    );
    assert!(!duel_of(&state, A).history.is_empty());
    assert_eq!(result_of(&state, B), result);
    // Léa blessée à distance, puis nul : pas de Gloire, Léa revient sur sa case de départ.
    let state = finished(act(&b_hits_a(true), assign(DuelTarget::Hero)));
    let result = result_of(&state, B);
    assert_eq!(result.title, "Nul");
    assert_eq!(
        result.lines,
        [
            "Léa : 1 Blessure reçue",
            "Sam : aucune Blessure",
            "Léa revient sur sa case de départ",
        ]
    );
    // Vol d'un artefact et unité blessée, puis nul ; Léa encore sur la case (état posé).
    let (peasants, state) = b_with_artifacts();
    let state = act(&state, assign(DuelTarget::Artifact(ruby_ring())));
    let state = act(&state, assign(DuelTarget::Unit(peasants)));
    let state = placed(&finished(state), A, PLAIN);
    assert_eq!(
        result_of(&state, A).lines,
        [
            "Léa : aucune Blessure",
            "Sam : aucune Blessure",
            "Unité blessée : Paysans (Sam)",
            "Artefact volé par Léa : Anneau de rubis",
            "Léa reste sur la case : retraite forcée à la fin du tour",
        ]
    );
    // Compendium, *PvP* S6 : Sam repoussé de sa forteresse, Léa la prend.
    let state = a_melee_eight(duel_on(KEEP, true));
    let push = legal(&state)
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::AssignDuelDamage {
                    target: DuelTarget::PushBack(_)
                }
            )
        })
        .expect("repousser");
    let lines = result_of(&act(&state, push), A).lines;
    assert_eq!(
        lines.last().map(String::as_str),
        Some("Léa prend la forteresse de Sam")
    );
    // Combat en cours : pas de panneau.
    assert_eq!(duel_of(&duel_on(PLAIN, true), A).result, None);
}

// Spec #284, C7 — « Continuer » est le bouton principal de la barre, mis en avant ; la consigne
// est l'issue ; les deux joueurs le voient.
#[test]
fn result_continue_is_the_primary_button() {
    let state = finished(act(&b_hits_a(true), assign(DuelTarget::Hero)));
    for player in [A, B] {
        let duel = duel_of(&state, player);
        let action = duel.action.expect("barre d'action");
        assert_eq!(action.text, "Nul : Léa revient sur sa case de départ");
        let primary = action.primary.expect("bouton principal");
        assert_eq!(primary.label, "Continuer");
        assert_eq!(primary.command, Some(Command::CloseDuelResult));
        assert_eq!(primary.shortcut, enter());
        assert!(primary.emphasized);
    }
}

// Spec #284, C4 — MKUE p. 12, 4 ; p. 13, *Combat Outcome* 2.a : quand l'autre vient de passer, la
// passe qui finit la phase est aussi l'étape suivante.
#[test]
fn next_phase_step_passes_when_the_other_passed() {
    let step = |state: &GameState, player, index: usize| {
        let step = duel_of(state, player).phases[index].clone();
        (step.command, step.tooltip)
    };
    let state = act(&duel_on(PLAIN, true), Action::PassDuelAttack);
    assert_eq!(
        step(&state, A, 1),
        (
            Some(command_of(&state, A, &Action::PassDuelAttack)),
            Some("Sam a passé : passez aussi pour finir les attaques à distance.".to_string())
        )
    );
    assert_eq!(step(&state, A, 2).0, None);
    assert_eq!(step(&state, A, 0).0, None);
    // La passe de Léa ouvre la mêlée ; Léa passe, Sam finit le combat sur un nul.
    let state = act(&act(&state, Action::PassDuelAttack), Action::PassDuelAttack);
    assert_eq!(
        step(&state, B, 2),
        (
            Some(command_of(&state, B, &Action::PassDuelAttack)),
            Some("Léa a passé : passez aussi pour finir le combat sur un nul.".to_string())
        )
    );
}

// Spec #284, C5 — sinon l'étape suivante n'a pas de commande, et dit pourquoi.
#[test]
fn next_phase_step_explains_why_it_is_locked() {
    let tooltip = |state: &GameState, player, index: usize| {
        let step = duel_of(state, player).phases[index].clone();
        assert_eq!(step.command, None);
        step.tooltip
    };
    let state = duel_on(PLAIN, true);
    assert_eq!(
        tooltip(&state, B, 1).as_deref(),
        Some("La mêlée commence quand les deux joueurs passent l'un après l'autre.")
    );
    assert_eq!(
        tooltip(&melee(duel_on(PLAIN, true)), A, 2).as_deref(),
        Some(
            "Le combat finit quand les deux joueurs passent l'un après l'autre, ou quand l'un repousse l'autre."
        )
    );
    // À la parade : pas de commande non plus.
    assert!(tooltip(&b_ranged_three(), A, 1).is_some());
    // Une attaque en cours : à valider d'abord.
    let state = melee(duel_on(PLAIN, true));
    let (state, rage) = given(&state, A, BasicAction::Rage);
    let state = played(&state, rage, false, 0);
    assert_eq!(
        tooltip(&state, A, 2).as_deref(),
        Some("Validez l'attaque en cours.")
    );
    // Combat fini : aucune infobulle.
    assert_eq!(tooltip(&drawn(duel_on(PLAIN, true)), A, 2), None);
}

/// Joue `wanted` pour le joueur de l'écran, après « Voir ma main » s'il le faut.
#[track_caller]
fn turn(session: &mut GameSession, wanted: &Action) {
    if session.hand_over().is_some() {
        reveal(session);
    }
    play(session, wanted);
}

/// Entrée pour le joueur de l'écran, après « Voir ma main » s'il le faut.
fn confirm(session: &mut GameSession) {
    if session.hand_over().is_some() {
        reveal(session);
    }
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
}

/// La session jusqu'à la mêlée : Léa attaque Sam, défense `full`, deux passes à distance.
fn session_in_melee(full: bool) -> GameSession {
    let mut session = session_on_b();
    turn(&mut session, &attack_b());
    turn(&mut session, &attend(full));
    turn(&mut session, &Action::PassDuelAttack);
    turn(&mut session, &Action::PassDuelAttack);
    session
}

/// Le combat fini par un nul dont Léa joue la seconde passe : en mêlée, Léa attaque d'une carte
/// de côté, Sam ne pare pas, Léa laisse le dégât, Sam passe, puis Léa.
fn session_drawn_by_a(full: bool) -> GameSession {
    let mut session = session_in_melee(full);
    if session.hand_over().is_some() {
        reveal(&mut session);
    }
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
    confirm(&mut session);
    confirm(&mut session);
    turn(&mut session, &Action::EndDuelDamage);
    turn(&mut session, &Action::PassDuelAttack);
    turn(&mut session, &Action::PassDuelAttack);
    session
}

/// Le combat fini par un nul dont Sam joue la seconde passe : Léa passe en mêlée, puis Sam.
fn session_drawn_by_b(full: bool) -> GameSession {
    let mut session = session_in_melee(full);
    turn(&mut session, &Action::PassDuelAttack);
    turn(&mut session, &Action::PassDuelAttack);
    session
}

/// Le titre du panneau de résultat montré par la session, s'il y en a un.
fn shown_result(session: &GameSession) -> Option<String> {
    session
        .screen(&french())
        .duel
        .and_then(|duel| duel.result)
        .map(|result| result.title)
}

fn close_result(session: &mut GameSession) {
    session.command(Command::CloseDuelResult);
    session.run_frame();
}

// C26, C27 — MKUE p. 13, *Combat Outcome* 2.a : Léa, qui joue la seconde passe, voit le résultat
// aussitôt, sans bandeau ; Sam, qui joue ensuite (défense complète), après son bandeau.
#[test]
fn last_mover_sees_result_first() {
    let mut session = session_drawn_by_a(true);
    assert_eq!(session.screen_player(), A);
    assert_eq!(session.hand_over(), None);
    assert_eq!(shown_result(&session).as_deref(), Some("Nul"));
    close_result(&mut session);
    assert_eq!(session.hand_over(), Some(B));
}

// C27 — Sam voit le panneau à son tour, après « Voir ma main » ; « Continuer » lui rend le
// plateau.
#[test]
fn other_player_sees_result_after_hand_over() {
    let mut session = session_drawn_by_a(true);
    close_result(&mut session);
    reveal(&mut session);
    assert_eq!(session.screen_player(), B);
    assert_eq!(shown_result(&session).as_deref(), Some("Nul"));
    close_result(&mut session);
    assert_eq!(session.screen(&french()).duel, None);
    assert_eq!(session.hand_over(), None);
}

// C28 — l'autre joueur, qui ne joue pas ensuite, voit le panneau au prochain passage de l'écran,
// même le combat fermé dans le moteur.
#[test]
fn result_waits_for_other_player() {
    // Défense partielle, seconde passe de Léa : Léa continue son tour, Sam verra plus tard.
    let mut session = session_drawn_by_a(false);
    assert_eq!(shown_result(&session).as_deref(), Some("Nul"));
    close_result(&mut session);
    assert_eq!(session.screen_player(), A);
    assert_eq!(session.hand_over(), None);
    assert_eq!(session.screen(&french()).duel, None);
    finish_turn(&mut session);
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    assert_eq!(session.view().duel, None, "combat fermé dans le moteur");
    assert_eq!(shown_result(&session).as_deref(), Some("Nul"));
    close_result(&mut session);
    assert_eq!(session.screen(&french()).duel, None);
    // Défense complète, seconde passe de Sam : Sam voit le panneau, finit son tour, puis Léa.
    let mut session = session_drawn_by_b(true);
    assert_eq!(session.screen_player(), B);
    assert_eq!(session.hand_over(), None);
    assert_eq!(shown_result(&session).as_deref(), Some("Nul"));
    close_result(&mut session);
    assert_eq!(session.screen_player(), B);
    assert_eq!(shown_result(&session), None);
    finish_turn(&mut session);
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    assert_eq!(shown_result(&session).as_deref(), Some("Nul"));
    close_result(&mut session);
    assert_eq!(shown_result(&session), None);
}

/// « Finir le tour » pour le joueur de l'écran.
#[track_caller]
fn finish_turn(session: &mut GameSession) {
    if session.hand_over().is_some() {
        reveal(session);
    }
    let action = session
        .legal_actions()
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    play(session, &action);
}

// C29 — chacun voit le panneau une fois, même si la vue garde le combat fini.
#[test]
fn result_seen_once() {
    let mut session = session_drawn_by_a(false);
    close_result(&mut session);
    assert!(session.view().duel.is_some(), "le combat reste dans la vue");
    assert_eq!(shown_result(&session), None);
    session.command(Command::CloseDuelResult);
    session.run_frame();
    assert_eq!(shown_result(&session), None);
}

// C30, C3 — « Continuer » rend le plateau, et « Finir le tour… » revient ; pendant le panneau,
// pas de « Finir le tour… ».
#[test]
fn continue_returns_to_board() {
    let catalog = french();
    let end_turn = catalog.text("end_turn.button");
    let labels = |session: &GameSession| -> Vec<String> {
        session
            .screen(&catalog)
            .bottom_buttons
            .into_iter()
            .map(|button| button.label)
            .collect()
    };
    let mut session = session_drawn_by_a(false);
    assert!(session.screen(&catalog).duel.is_some());
    assert!(!labels(&session).contains(&end_turn));
    close_result(&mut session);
    let screen = session.screen(&catalog);
    assert_eq!(screen.duel, None);
    assert_eq!(screen.duel_aftermath, None);
    assert!(labels(&session).contains(&end_turn));
    // Panneau du combat fini dans la vue de Sam (pur) : pas de « Finir le tour… » non plus.
    let state = finished(duel_on(PLAIN, true));
    let buttons: Vec<String> = screen_of(&state, B)
        .bottom_buttons
        .into_iter()
        .map(|button| button.label)
        .collect();
    assert!(!buttons.contains(&end_turn), "{buttons:?}");
}

const AFTERMATH: &str = "Défense finie : vos soins et effets spéciaux, puis Finir le tour";

// C31 — MKUE p. 12, 3.a : après « Continuer », le défenseur en défense complète est guidé vers
// ses soins et sa fin de tour ; l'agresseur, rien.
#[test]
fn full_defender_guided_after_result() {
    let mut session = session_drawn_by_a(true);
    assert_eq!(session.screen(&french()).duel_aftermath, None);
    close_result(&mut session);
    reveal(&mut session);
    close_result(&mut session);
    assert_eq!(session.screen_player(), B);
    assert_eq!(
        session.screen(&french()).duel_aftermath.as_deref(),
        Some(AFTERMATH)
    );
    finish_turn(&mut session);
    reveal(&mut session);
    assert_eq!(session.screen_player(), A);
    assert_eq!(session.screen(&french()).duel_aftermath, None);
    // Défense partielle : pas de guidage.
    let mut session = session_drawn_by_b(false);
    close_result(&mut session);
    if session.hand_over().is_some() {
        reveal(&mut session);
    }
    if shown_result(&session).is_some() {
        close_result(&mut session);
    }
    assert_eq!(session.screen(&french()).duel_aftermath, None);
}

// C32 — la musique de combat tant que l'écran du combat est affiché, panneau de résultat et
// bandeau de passage compris ; l'exploration après « Continuer ».
#[test]
fn duel_music_lasts_until_continue() {
    let situation = |session: &GameSession| {
        situation_of(Some(&session.view()), false, session.duel_screen_shown())
    };
    let combat = |session: &GameSession| matches!(situation(session), SoundSituation::Combat(..));
    let session = session_in_melee(true);
    assert!(combat(&session));
    let mut session = session_drawn_by_a(true);
    assert!(combat(&session), "panneau de Léa");
    close_result(&mut session);
    assert!(
        combat(&session),
        "bandeau de Sam, qui n'a pas vu le résultat"
    );
    reveal(&mut session);
    assert!(combat(&session), "panneau de Sam");
    close_result(&mut session);
    assert!(matches!(
        situation(&session),
        SoundSituation::Exploration(..)
    ));
}

// C34 — le directeur du son reçoit l'écran partagé : plusieurs humains.
#[test]
fn shared_screen_counts_humans() {
    assert!(session_on_b().shared_screen());
    let config = config(Scenario::blitz_conquest());
    let solo = arcanum_core::GameConfig {
        heroes: config.heroes[..1].to_vec(),
        ..config
    };
    let (player, human) = human_player();
    let runner = GameRunner::new(solo, vec![Box::new(player)]);
    assert!(!GameSession::with_runner_players(runner, vec![human]).shared_screen());
}

// L2 — spec 024 ; MKUE p. 5, *Reverting* : la fin du combat est un point de non-retour
// (`DuelEnded`) ; le retour en arrière ne rouvre pas le combat, le panneau reste.
#[test]
fn undo_cannot_reopen_finished_duel() {
    let mut session = session_drawn_by_a(false);
    let before = session.runner().log().len();
    session.command(Command::Undo);
    session.run_frame();
    assert_eq!(session.runner().log().len(), before);
    assert_eq!(shown_result(&session).as_deref(), Some("Nul"));
}

// L3 — la mémoire n'est pas sauvegardée : chargée avec le combat fini dans la vue, la partie
// remontre le panneau au joueur de l'écran.
#[test]
fn load_shows_result_again_while_duel_in_view() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = session_drawn_by_a(false).with_saves_dir(Some(dir.path().to_path_buf()));
    close_result(&mut session);
    session.command(Command::Save);
    let save = std::fs::read_dir(dir.path())
        .expect("dossier des sauvegardes")
        .map(|entry| entry.expect("entrée").path())
        .find(|path| path.file_stem().is_some_and(|stem| stem != "auto"))
        .expect("une sauvegarde");
    let mut loaded = GameSession::from_save(&save).expect("partie chargée");
    loaded.run_frame();
    reveal(&mut loaded);
    assert_eq!(loaded.screen_player(), A);
    assert_eq!(shown_result(&loaded).as_deref(), Some("Nul"));
    close_result(&mut loaded);
    assert_eq!(shown_result(&loaded), None);
}

// L4 — pendant le panneau, la main ne se joue pas ; Entrée vaut « Continuer », « Voir le
// plateau » agit.
#[test]
fn result_blocks_game_actions() {
    let mut session = session_drawn_by_a(false);
    let before = session.runner().log().len();
    let index = session
        .legal_actions()
        .iter()
        .position(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour est légal");
    session.command(Command::Play(index));
    session.run_frame();
    assert_eq!(session.runner().log().len(), before);
    session.command(Command::ToggleCombatBoard);
    assert!(
        session
            .screen(&french())
            .duel
            .is_some_and(|duel| duel.viewing_board)
    );
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
    assert_eq!(shown_result(&session), None);
    assert_eq!(session.runner().log().len(), before);
}

/// Le bandeau de passage montré par la session : sa consigne et son résumé.
#[track_caller]
fn hand_over_of(session: &GameSession) -> (String, Vec<String>) {
    let hand_over = session
        .screen(&french())
        .hand_over
        .expect("bandeau de passage");
    (hand_over.hint, hand_over.since)
}

// C35, C37 — le bandeau de passage situe le joueur dans le combat : attaqué, puis la consigne de
// son étape, puis le combat fini ; hors combat, inchangé.
#[test]
fn hand_over_situates_duel() {
    let mut session = session_on_b();
    assert_eq!(
        hand_over_of(&session),
        (french().text("hand_over.hint"), Vec::new()),
        "C37 : hors combat"
    );
    reveal(&mut session);
    play(&mut session, &attack_b());
    assert_eq!(
        hand_over_of(&session).0,
        "Léa vous attaque : choisissez votre défense."
    );
    turn(&mut session, &attend(true));
    turn(&mut session, &Action::PassDuelAttack);
    assert_eq!(session.hand_over(), Some(A));
    assert_eq!(
        hand_over_of(&session).0,
        "Combat contre Sam : attaquez à distance ou de siège, ou passez."
    );
    let mut session = session_drawn_by_a(true);
    close_result(&mut session);
    assert_eq!(session.hand_over(), Some(B));
    assert_eq!(hand_over_of(&session).0, "Combat contre Léa : fini.");
}

// C36 — MKUE p. 13, 2 : Sam, après l'assignation de Léa qui lui passe la main, lit ce qui s'est
// passé depuis son dernier coup (sa parade, nulle).
#[test]
fn hand_over_summarizes_since_last_move() {
    let mut session = session_in_melee(true);
    if session.hand_over().is_some() {
        reveal(&mut session);
    }
    assert_eq!(session.screen_player(), A);
    for _ in 0..3 {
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
    }
    confirm(&mut session);
    confirm(&mut session);
    assert_eq!(session.screen_player(), A);
    turn(&mut session, &assign(DuelTarget::Hero));
    turn(&mut session, &Action::EndDuelDamage);
    assert_eq!(session.hand_over(), Some(B));
    assert_eq!(
        hand_over_of(&session).1,
        vec![
            "Léa blesse Sam (2 dégâts) : 1 Blessure".to_string(),
            "1 dégât(s) perdu(s)".to_string(),
        ]
    );
}

/// Les lignes de l'infobulle de `hex` pour le joueur dont c'est le tour, autres joueurs compris.
fn hover_of(state: &GameState, hex: arcanum_core::Hex) -> Vec<String> {
    use arcanum_ui::{BoardCamera, board_players, board_screen, hex_center};
    use eframe::egui::{Pos2, Rect, pos2, vec2};
    let player = arcanum_core::pending_decision(state)
        .expect("une décision")
        .player;
    let seen = view(state, player);
    let legal = legal_actions(state, player);
    let catalog = french();
    let others = board_players(&seen, &catalog);
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
    let camera = BoardCamera {
        center: Pos2::ZERO,
        zoom: 30.0,
    };
    let cursor = Some(camera.to_screen(area, hex_center(hex)));
    board_screen(
        &arcanum_ui::BoardInput {
            others: &others,
            ..support::board_input(&seen, &legal, camera, area, cursor)
        },
        &catalog,
    )
    .hover_lines
}

// C38 — MKUE p. 18 et 19 : en Conquête, l'infobulle de la case de Sam prévient du combat, ou de
// la retraite forcée si Sam passe son prochain tour ; en Première reconnaissance, rien.
#[test]
fn hover_warns_player_combat() {
    let fight = "⚔ Combat contre Sam si vous vous arrêtez ici";
    let skip = "Sam passe son prochain tour : retraite forcée si vous vous arrêtez ici";
    let posed = |scenario: Scenario| {
        let state = placed(&start(scenario), B, PLAIN);
        move_points(&state, 2)
    };
    let state = posed(Scenario::blitz_conquest());
    let lines = hover_of(&state, PLAIN);
    assert!(lines.iter().any(|line| line == fight), "{lines:?}");
    assert!(!lines.iter().any(|line| line == skip), "{lines:?}");
    let flipped = arcanum_core::apply(
        state.clone(),
        &arcanum_core::Event::RoundOrderTokenFlipped { player: B },
    );
    let lines = hover_of(&flipped, PLAIN);
    assert!(lines.iter().any(|line| line == skip), "{lines:?}");
    assert!(!lines.iter().any(|line| line == fight), "{lines:?}");
    let lines = hover_of(&posed(Scenario::first_reconnaissance()), PLAIN);
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("si vous vous arrêtez ici")),
        "{lines:?}"
    );
}

// C39 — « Attaquer Sam » est le bouton mis en avant du panneau de droite, et lui seul.
#[test]
fn attack_player_button_is_primary() {
    let buttons = screen_of(&a_on_b(), A).bottom_buttons;
    let primary: Vec<&str> = buttons
        .iter()
        .filter(|button| button.primary)
        .map(|button| button.label.as_str())
        .collect();
    assert_eq!(primary, vec!["Attaquer Sam"]);
    let others = screen_of(&start(Scenario::blitz_conquest()), A).bottom_buttons;
    assert!(others.iter().all(|button| !button.primary));
}

// Issue #540 — MKUE p. 6, 5.a ; p. 12, 3.b : au tour qui suit une défense partielle, rien n'est encore
// joué : l'écran annonce le jeton de la clairière et demande une carte à défausser.
#[test]
fn turn_after_partial_defense_starts_afresh_on_screen() {
    let state = token(&duel_on(GLADE, false), B, BasicColor::White);
    let (state, swiftness) = given(&state, B, BasicAction::Swiftness);
    let state = played(&state, swiftness, true, 0);
    let state = apply(state, &Event::DuelEnded { winner: None });
    let state = act(&state, end_turn(&state));
    assert_eq!(picker(&state), B);
    assert!(!state.play_area(B).is_empty());
    assert!(screen_of(&state, B).glade_token.is_some());

    let prompt = |state: &GameState| {
        game_screen(
            &view(state, B),
            ScreenPhase::Playing {
                legal_actions: &legal(state),
            },
            &ScreenMode::EndingTurn(EndTurnChoice::default()),
            &french(),
        )
        .end_turn_prompt
        .expect("bandeau de fin du tour")
    };
    assert!(prompt(&state).must_discard.is_some());
    assert!(!prompt(&state).confirm_enabled);

    let card = state.hand(B)[0];
    let state = act(
        &state,
        Action::PlayCard {
            card,
            play: CardPlay::Sideways(SidewaysEffect::Move),
        },
    );
    assert!(screen_of(&state, B).glade_token.is_none());
    assert!(prompt(&state).must_discard.is_none());
    assert!(prompt(&state).confirm_enabled);
}
