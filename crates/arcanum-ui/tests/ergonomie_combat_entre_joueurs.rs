//! Spec #252 : l'ergonomie de l'écran du combat entre joueurs. État posé partagé avec les tests
//! d'arcanum-core (spec #194) : Conquête éclair à 2, Léa (A, Arythea) attaque Sam (B, Norowas) sur
//! la plaine (1, 0).

mod support;

use arcanum_core::{
    Action, BasicAction, BasicColor, DuelTarget, GameState, PlayerId, Unit, UnitCard,
    legal_actions, view,
};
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
