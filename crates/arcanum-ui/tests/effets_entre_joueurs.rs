//! Spec #228 (effets spéciaux en combat entre joueurs) côté affichage, sans fenêtre (C28 à C31).
//! État posé partagé avec les tests d'arcanum-core : Conquête éclair à 2, Léa (A, Arythea) puis
//! Sam (B, Norowas) ; cartes, unités et mana donnés par des événements.

use arcanum_core::{
    Action, BasicColor, GameState, PlayerId, Spell, Unit, UnitCard, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    Command, DiscardToggle, DuelScreen, GameScreen, ScreenMode, ScreenPhase, duel_effect_targets,
    duel_shown_actions, game_screen, repository_assets_dir,
};

// L'état posé des tests d'arcanum-core, partagé plutôt que recopié.
#[path = "../../arcanum-core/tests/duel/mod.rs"]
mod duel;

use duel::effets::*;
use duel::*;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("catalogue du dépôt")
}

/// L'écran de `player`, les unités `selected` cochées comme cibles des effets.
fn screen_with(
    state: &GameState,
    player: PlayerId,
    selected: &[UnitCard],
    mode: &ScreenMode,
) -> GameScreen {
    let legal = legal_actions(state, player);
    let shown = duel_shown_actions(&legal, selected);
    game_screen(
        &view(state, player),
        ScreenPhase::Playing {
            legal_actions: &shown,
        },
        mode,
        &french(),
    )
}

fn duel_of(state: &GameState, player: PlayerId) -> DuelScreen {
    screen_with(state, player, &[], &ScreenMode::Normal)
        .duel
        .expect("fenêtre du combat entre joueurs")
}

/// Les actions légales que les boutons d'effet de `card` (main, puis bandeau du sort) jouent pour
/// `player`, les unités `selected` cochées.
fn played_by_card(
    state: &GameState,
    player: PlayerId,
    card: arcanum_core::CardId,
    selected: &[UnitCard],
) -> Vec<Action> {
    let legal = legal_actions(state, player);
    let screen = screen_with(state, player, selected, &ScreenMode::Normal);
    let hand = screen
        .hand
        .iter()
        .find(|hand| hand.card == card)
        .expect("la carte en main");
    let mut played = Vec::new();
    for command in hand
        .basic_effects
        .iter()
        .chain(&hand.strong_effects)
        .filter_map(|button| button.command)
    {
        match command {
            Command::Play(index) => played.push(legal[index].clone()),
            Command::ChooseCast(choice) => {
                let casting = screen_with(state, player, selected, &ScreenMode::Casting(choice));
                for button in casting.mana_prompt.map(|p| p.payments).unwrap_or_default() {
                    if let Command::Play(index) = button.command {
                        played.push(legal[index].clone());
                    }
                }
            }
            _ => {}
        }
    }
    played
}

/// A, en mêlée, a Secousse et un jeton vert ; B a les Arbalétriers d'Utem (armure 4), A les
/// Paysans.
fn tremor_state() -> (GameState, UnitCard) {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = with_units(&state, A, &[unit(Unit::Peasants)]);
    let state = token(
        &drawn(&melee(state), A, spell(Spell::Tremor)),
        A,
        BasicColor::Green,
    );
    assert_eq!(picker(&state), A);
    (state, crossbowmen)
}

/// B attaque à distance avec Célérité renforcée (3) et ses Arbalétriers (2) ; A pare, avec
/// Tourbillon et un jeton blanc.
fn whirlwind_state() -> (GameState, UnitCard) {
    let crossbowmen = unit(Unit::UtemCrossbowmen);
    let state = with_units(&duel_on(PLAIN, true), B, &[crossbowmen]);
    let state = b_ranged_with(state, &[(crossbowmen, 1)]);
    let state = token(
        &drawn(&state, A, spell(Spell::Whirlwind)),
        A,
        BasicColor::White,
    );
    (state, crossbowmen)
}

fn unit_line<'a>(duel: &'a DuelScreen, fighter: usize, name: &str) -> &'a str {
    duel.fighters[fighter]
        .units
        .iter()
        .find(|line| line.starts_with(name))
        .map(String::as_str)
        .unwrap_or_else(|| panic!("ligne de {name}"))
}

// --- C28 : le choix de la cible ---

// C28 — MKUE p. 13, 2 : une case par unité de l'autre qu'un effet peut viser, avec son armure ;
// cochée, l'effet qui la vise se joue depuis la carte.
#[test]
fn duel_effect_offers_unit_targets() {
    let (state, crossbowmen) = tremor_state();
    assert_eq!(
        duel_of(&state, A).effect_targets,
        [DiscardToggle {
            label: "Arbalétriers d'Utem de Sam ([[armor]]4)".into(),
            checked: false,
            command: Command::ToggleDuelTarget(crossbowmen),
        }]
    );
    let legal = legal_actions(&state, A);
    let checked = duel_effect_targets(&view(&state, A), &legal, &[crossbowmen], &french());
    assert!(checked.iter().all(|toggle| toggle.checked));
    // Les actions gardent leur place : l'index d'un bouton vise l'action du moteur.
    assert_eq!(
        duel_shown_actions(&legal, &[crossbowmen]).len(),
        legal.len()
    );
    let tremor = against(&state, spell(Spell::Tremor), false, 0, &[crossbowmen])
        .expect("Secousse sur les Arbalétriers");
    assert!(!played_by_card(&state, A, spell(Spell::Tremor), &[]).contains(&tremor));
    assert!(played_by_card(&state, A, spell(Spell::Tremor), &[crossbowmen]).contains(&tremor));
    // Sans effet qui vise une unité, aucune case.
    assert!(duel_of(&duel_on(PLAIN, true), A).effect_targets.is_empty());
}

// --- C29 : les changements des unités ---

// C29 — MKUE p. 13, 2.d : l'armure réduite ; Exposition : résistances et fortification perdues.
#[test]
fn duel_units_show_changes() {
    let (state, crossbowmen) = tremor_state();
    let tremor = against(&state, spell(Spell::Tremor), false, 0, &[crossbowmen]).expect("Secousse");
    let state = act(&state, tremor);
    for player in [A, B] {
        assert_eq!(
            unit_line(&duel_of(&state, player), 1, "Arbalétriers d'Utem"),
            "Arbalétriers d'Utem · [[armor]]Armure 1 (au lieu de 4)"
        );
    }
    // Les Paysans de Léa ne changent pas.
    assert_eq!(
        unit_line(&duel_of(&state, A), 0, "Paysans"),
        "Paysans · [[armor]]Armure 3"
    );
    // Exposition sur les Golems gardiens, Sam passé : à distance.
    let golems = unit(Unit::GuardianGolems);
    let state = with_units(&duel_on(PLAIN, true), B, &[golems]);
    let state = act(&state, Action::PassDuelAttack);
    let state = token(
        &drawn(&state, A, spell(Spell::Expose)),
        A,
        BasicColor::White,
    );
    let expose = against(&state, spell(Spell::Expose), false, 0, &[golems]).expect("Exposition");
    let state = act(&state, expose);
    assert_eq!(
        unit_line(&duel_of(&state, A), 1, "Golems gardiens"),
        "Golems gardiens · [[armor]]Armure 3 · plus de résistances · [[fortified]] perdu"
    );
}

// --- C30 : la part annulée ---

// C30 — MKUE p. 13, 4 : l'attaque en cours montre la part annulée.
#[test]
fn duel_attack_shows_cancelled_part() {
    let (state, crossbowmen) = whirlwind_state();
    assert!(duel_of(&state, A).cancelled.is_empty());
    let whirlwind = against(&state, spell(Spell::Whirlwind), false, 0, &[crossbowmen])
        .expect("Tourbillon sur les Arbalétriers");
    let state = act(&state, whirlwind);
    for player in [A, B] {
        let duel = duel_of(&state, player);
        assert_eq!(
            duel.cancelled,
            ["Arbalétriers d'Utem : attaque annulée (−2)"]
        );
        assert_eq!(duel.attack.as_deref(), Some("Attaque à distance 3"));
    }
}

// --- C31 : l'historique ---

// C31 — MKUE p. 13, 2, 2.c et 4 : une ligne par effet sur une unité, l'effet renforcé nommé.
/// Spec #252 (C20) : les phrases de l'historique, sections mises bout à bout.
fn history_lines(state: &GameState, player: PlayerId) -> Vec<String> {
    duel_of(state, player)
        .history
        .into_iter()
        .flat_map(|section| section.lines)
        .collect()
}

#[test]
fn duel_history_names_unit_effects() {
    let (state, crossbowmen) = tremor_state();
    let tremor = against(&state, spell(Spell::Tremor), false, 0, &[crossbowmen]).expect("Secousse");
    let state = act(&state, tremor);
    assert_eq!(
        history_lines(&state, B).last().map(String::as_str),
        Some("Secousse : Arbalétriers d'Utem, Armure 1")
    );
    // Tourbillon, vu par l'un et l'autre.
    let (state, crossbowmen) = whirlwind_state();
    let whirlwind =
        against(&state, spell(Spell::Whirlwind), false, 0, &[crossbowmen]).expect("Tourbillon");
    let state = act(&state, whirlwind);
    for player in [A, B] {
        assert_eq!(
            history_lines(&state, player).last().map(String::as_str),
            Some("Tourbillon : Arbalétriers d'Utem, attaque annulée (−2)")
        );
    }
    // Tornade, de nuit, en mêlée.
    let state = with_units(&night_duel_on(PLAIN), B, &[crossbowmen]);
    let state = act(&act(&state, Action::PassDuelAttack), Action::PassDuelAttack);
    let state = black(
        &token(
            &drawn(&state, A, spell(Spell::Whirlwind)),
            A,
            BasicColor::White,
        ),
        A,
    );
    let tornado =
        against(&state, spell(Spell::Whirlwind), true, 0, &[crossbowmen]).expect("Tornade");
    let state = act(&state, tornado);
    for player in [A, B] {
        assert!(
            history_lines(&state, player)
                .contains(&"Tornade : Arbalétriers d'Utem, 1 Blessure".to_string())
        );
    }
    // Frisson : une résistance perdue se nomme.
    let fire_golems = unit(Unit::FireGolems);
    let state = with_units(&duel_on(PLAIN, true), B, &[fire_golems]);
    let state = b_ranged_with(state, &[(fire_golems, 1)]);
    let state = token(&drawn(&state, A, spell(Spell::Chill)), A, BasicColor::Blue);
    let chill = against(&state, spell(Spell::Chill), false, 0, &[fire_golems]).expect("Frisson");
    let state = act(&state, chill);
    let history = history_lines(&state, B);
    assert!(history.contains(&"Frisson : Golem de feu, attaque annulée (−4)".to_string()));
    assert!(history.contains(&"Frisson : Golem de feu, plus de résistance au Feu".to_string()));
}

// Issue #239 — un effet grisé faute d'unité cochée dit de cocher une unité, pas qu'il manque du
// mana (le joueur a son jeton blanc) ; une fois la case cochée, le bouton se joue.
#[test]
fn duel_unticked_effect_tooltip_asks_to_tick_a_unit() {
    let (state, crossbowmen) = whirlwind_state();
    let whirlwind = spell(Spell::Whirlwind);
    let tooltip_of = |selected: &[UnitCard]| {
        let screen = screen_with(&state, A, selected, &ScreenMode::Normal);
        let hand = screen
            .hand
            .iter()
            .find(|hand| hand.card == whirlwind)
            .expect("Tourbillon en main");
        let button = hand.basic_effects.first().expect("l'effet de base");
        (button.command, button.tooltip.clone())
    };
    let (command, tooltip) = tooltip_of(&[]);
    assert_eq!(command, None);
    assert!(
        tooltip.contains("Cochez une unité de Sam dans Cibler"),
        "{tooltip}"
    );
    assert!(!tooltip.contains("mana"), "{tooltip}");
    let (command, tooltip) = tooltip_of(&[crossbowmen]);
    assert!(command.is_some());
    assert!(!tooltip.contains("Cochez"), "{tooltip}");
}
