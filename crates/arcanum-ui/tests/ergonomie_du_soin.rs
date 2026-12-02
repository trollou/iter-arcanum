//! Scénarios de la spec #23 (ergonomie du soin) : les boutons de soin sur les Blessures et les
//! unités blessées, et l'avertissement avant de perdre des points de soin. Aucune règle nouvelle :
//! MKUE p. 11, *Wounds and Healing* 3.c et 3.d (spec 034, spec 042).

use arcanum_core::{
    Action, BasicAction, CardId, CardPlay, Effect, Event, GameState, HealingTarget, SidewaysEffect,
    Unit, UnitCard, apply, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    BoardActionKind, Command, EndTurnChoice, GameScreen, HandCard, HealingButton, ScreenMode,
    ScreenPhase, UnitLine, game_screen, repository_assets_dir,
};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::{
    Adventure, Monastery, ORCS_2, SOLO, Units, basic, card, challenge, done, prowlers, wound,
};

mod support;
use support::{end_turn_button, session_of};

use BasicAction::*;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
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

fn screen_of(state: &GameState, catalog: &Catalog) -> GameScreen {
    screen_in(state, &ScreenMode::Normal, catalog)
}

/// L'index de cette action parmi les actions légales.
fn index_of(state: &GameState, wanted: &Action) -> usize {
    legal_actions(state, SOLO)
        .iter()
        .position(|action| action == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} doit être légale"))
}

fn guardsmen() -> UnitCard {
    UnitCard::new(Unit::UtemGuardsmen, 1)
}

fn peasants() -> UnitCard {
    UnitCard::new(Unit::Peasants, 1)
}

fn heal(on: HealingTarget) -> Action {
    Action::SpendHealing { on }
}

/// `points` points de soin, en jouant `played` (Soin posé comme dans les tests de la spec 042).
fn with_healing(state: GameState, played: CardId, points: u8) -> GameState {
    let events = [Event::CardPlayed {
        player: SOLO,
        card: played,
        play: CardPlay::Sideways(SidewaysEffect::Move),
        effect: Effect::Heal(points),
    }];
    events.iter().fold(state, apply)
}

fn wounded(state: GameState, unit: UnitCard, wounds: u8) -> GameState {
    apply(
        state,
        &Event::UnitWounded {
            player: SOLO,
            unit,
            wounds,
        },
    )
}

fn held(screen: &GameScreen, card: CardId) -> &HandCard {
    screen
        .hand
        .iter()
        .find(|held| held.card == card)
        .unwrap_or_else(|| panic!("{card:?} en main"))
}

fn line(screen: &GameScreen, unit: UnitCard) -> &UnitLine {
    screen
        .units
        .units
        .iter()
        .find(|line| line.card == unit)
        .unwrap_or_else(|| panic!("{unit:?} dans les unités"))
}

fn button(label: &str, command: Option<Command>, tooltip: &str) -> Option<HealingButton> {
    Some(HealingButton {
        label: label.into(),
        command,
        tooltip: tooltip.into(),
    })
}

/// Deux Blessures et la Marche en main, 2 points de soin (Marche jouée).
fn wounds_and_two_points() -> GameState {
    let state = Units {
        hand: vec![wound(1), wound(2), card(March, 1)],
        ..Units::default()
    }
    .state();
    with_healing(state, card(March, 1), 2)
}

/// Gardes d'Utem blessés (niveau 2), `points` points de soin (Marche jouée).
fn wounded_guardsmen(points: u8) -> GameState {
    let state = Units {
        owned: vec![peasants(), guardsmen()],
        ..Units::default()
    }
    .state();
    with_healing(wounded(state, guardsmen(), 1), card(March, 1), points)
}

const LOST_AT_END: &str = "Il vous reste 1 point(s) de soin : ils seront perdus à la fin du tour.";
const LOST_IN_COMBAT: &str = "Vos 1 point(s) de soin seront perdus en entrant en combat.";

// --- Boutons sur les cartes ---

// C1, L1 — MKUE p. 11, 3.c : « Jeter (1) » sur chaque Blessure, qui jette une Blessure.
#[test]
fn wound_cards_offer_throw_away() {
    let catalog = french();
    let state = wounds_and_two_points();
    let screen = screen_of(&state, &catalog);
    let expected = button(
        "Jeter (1)",
        Some(Command::Play(index_of(&state, &heal(HealingTarget::Wound)))),
        "Jeter une Blessure (1)",
    );
    assert_eq!(held(&screen, wound(1)).heal, expected);
    assert_eq!(held(&screen, wound(2)).heal, expected);
    // L1 : après un jet, il reste un point, et le bouton sur la Blessure restante.
    let state = done(&state, heal(HealingTarget::Wound));
    let screen = screen_of(&state, &catalog);
    assert_eq!(screen.hand.len(), 1);
    assert_eq!(
        screen.hand[0]
            .heal
            .as_ref()
            .map(|button| button.label.as_str()),
        Some("Jeter (1)")
    );
}

// C2.
#[test]
fn no_throw_away_without_points() {
    let catalog = french();
    let state = Units {
        hand: vec![wound(1), card(March, 1)],
        ..Units::default()
    }
    .state();
    assert_eq!(held(&screen_of(&state, &catalog), wound(1)).heal, None);
}

// C3 — MKUE p. 11, 3.c : soigner une unité coûte son niveau.
#[test]
fn wounded_unit_offers_healing() {
    let catalog = french();
    let state = wounded_guardsmen(2);
    let screen = screen_of(&state, &catalog);
    assert_eq!(
        line(&screen, guardsmen()).heal,
        button(
            "Soigner (2)",
            Some(Command::Play(index_of(
                &state,
                &heal(HealingTarget::Unit(guardsmen()))
            ))),
            "Soigner Gardes d'Utem (2)",
        )
    );
}

// C4 — Q4 : trop cher, grisé avec le coût en infobulle.
#[test]
fn unit_healing_greyed_when_short() {
    let catalog = french();
    let screen = screen_of(&wounded_guardsmen(1), &catalog);
    assert_eq!(
        line(&screen, guardsmen()).heal,
        button("Soigner (2)", None, "2 points de soin nécessaires")
    );
}

// C5.
#[test]
fn healthy_unit_has_no_healing_button() {
    let catalog = french();
    let screen = screen_of(&wounded_guardsmen(2), &catalog);
    assert_eq!(line(&screen, peasants()).heal, None);
}

// L2 — spec 042, C33 : deux Blessures, deux soins.
#[test]
fn doubly_wounded_unit_keeps_its_button() {
    let catalog = french();
    let state = Units {
        owned: vec![guardsmen()],
        ..Units::default()
    }
    .state();
    let state = with_healing(wounded(state, guardsmen(), 2), card(March, 1), 4);
    let state = done(&state, heal(HealingTarget::Unit(guardsmen())));
    let screen = screen_of(&state, &catalog);
    assert_eq!(
        line(&screen, guardsmen())
            .heal
            .as_ref()
            .and_then(|button| button.command),
        Some(Command::Play(index_of(
            &state,
            &heal(HealingTarget::Unit(guardsmen()))
        )))
    );
}

// C6 — spec 034, *Pas en combat* : aucun bouton pendant le combat, retour après.
#[test]
fn healing_buttons_follow_combat() {
    let catalog = french();
    let state = Units {
        hand: vec![wound(1), card(March, 1), card(Rage, 1)],
        owned: vec![guardsmen()],
        placed: vec![(prowlers(), ORCS_2)],
        ..Units::default()
    }
    .state();
    let state = wounded(state, guardsmen(), 1);
    let state = done(&done(&state, challenge(ORCS_2)), Action::StartCombat);
    let fighting = with_healing(state, card(March, 1), 2);
    let screen = screen_of(&fighting, &catalog);
    assert_eq!(held(&screen, wound(1)).heal, None);
    assert_eq!(line(&screen, guardsmen()).heal, None);
    let after = apply(fighting, &Event::CombatEnded { player: SOLO });
    let screen = screen_of(&after, &catalog);
    assert!(held(&screen, wound(1)).heal.is_some());
    assert!(
        line(&screen, guardsmen())
            .heal
            .as_ref()
            .is_some_and(|button| button.command.is_some())
    );
}

// C7 — issue #22 : en mode fin du tour, le bouton en haut à droite est « Défausser ».
#[test]
fn healing_buttons_only_in_normal_mode() {
    let catalog = french();
    let state = Units {
        hand: vec![wound(1), card(March, 1)],
        owned: vec![guardsmen()],
        ..Units::default()
    }
    .state();
    let state = with_healing(wounded(state, guardsmen(), 1), card(March, 1), 2);
    let ending = ScreenMode::EndingTurn(EndTurnChoice::default());
    let screen = screen_in(&state, &ending, &catalog);
    let wound_card = held(&screen, wound(1));
    assert!(wound_card.discard_toggle.is_some());
    assert_eq!(wound_card.heal, None);
    assert_eq!(line(&screen, guardsmen()).heal, None);
}

// C8 — Q3 : « Soin : 2 » reste sur la ligne des points ; le bouton est sur la Blessure.
#[test]
fn healing_points_stay_on_the_points_line() {
    let catalog = french();
    let screen = screen_of(&wounds_and_two_points(), &catalog);
    assert_eq!(
        screen.points.fallback_text(),
        "Mouvement 0 · Influence 0 · Soin : 2"
    );
    assert!(held(&screen, wound(1)).heal.is_some());
}

// --- Prévenir avant de perdre des points ---

// C9 — MKUE p. 11, 3.d : les points sont perdus à la fin du tour.
#[test]
fn end_turn_warns_of_unspent_healing() {
    let catalog = french();
    let state = Units {
        hand: vec![wound(1), card(March, 1), card(Rage, 1)],
        ..Units::default()
    }
    .state();
    let state = with_healing(state, card(March, 1), 1);
    let ending = ScreenMode::EndingTurn(EndTurnChoice::default());
    let prompt = screen_in(&state, &ending, &catalog)
        .end_turn_prompt
        .expect("bandeau de fin du tour");
    assert_eq!(prompt.healing_lost.as_deref(), Some(LOST_AT_END));
}

// C10 — Q2 : rien à soigner, rien à dire.
#[test]
fn no_warning_when_healing_is_useless() {
    let catalog = french();
    let state = Units {
        hand: vec![card(March, 1), card(Rage, 1)],
        ..Units::default()
    }
    .state();
    let state = with_healing(state, card(March, 1), 1);
    let ending = ScreenMode::EndingTurn(EndTurnChoice::default());
    let prompt = screen_in(&state, &ending, &catalog)
        .end_turn_prompt
        .expect("bandeau de fin du tour");
    assert_eq!(prompt.healing_lost, None);
}

// C11 — issue privée 25 : la main vide ouvre le bandeau tant qu'un soin est possible.
#[test]
fn empty_hand_opens_end_turn_when_healing_left() {
    let catalog = french();
    let mut events = Units {
        hand: vec![card(March, 1)],
        owned: vec![guardsmen()],
        ..Units::default()
    }
    .events();
    events.extend([
        Event::UnitWounded {
            player: SOLO,
            unit: guardsmen(),
            wounds: 1,
        },
        Event::CardPlayed {
            player: SOLO,
            card: card(March, 1),
            play: CardPlay::Sideways(SidewaysEffect::Move),
            effect: Effect::Heal(2),
        },
    ]);
    let mut session = session_of(events);
    assert!(session.view().hand.is_empty());
    let screen = session.screen(&catalog);
    let button = end_turn_button(&screen).expect("bouton de fin du tour");
    assert_eq!(button.label, "Finir le tour…");
    session.command(button.command.expect("actif"));
    assert!(session.is_ending_turn());
    assert_eq!(
        session
            .screen(&catalog)
            .end_turn_prompt
            .and_then(|prompt| prompt.healing_lost)
            .as_deref(),
        Some("Il vous reste 2 point(s) de soin : ils seront perdus à la fin du tour.")
    );
}

// C12 — MKUE p. 11, 3.d : les points sont perdus en entrant en combat. Après Défier, plus aucun
// soin n'est légal (Compendium, *Combat* Q1) : Défier prévient, Engager rappelle la perte (Q5).
#[test]
fn challenge_warns_of_unspent_healing() {
    let catalog = french();
    let state = Units {
        hand: vec![wound(1), card(March, 1), card(Rage, 1)],
        placed: vec![(prowlers(), ORCS_2)],
        ..Units::default()
    }
    .state();
    let state = with_healing(state, card(March, 1), 1);
    let tooltip_of = |state: &GameState, kind| {
        screen_of(state, &catalog)
            .board_actions
            .into_iter()
            .find(|button| button.kind == kind)
            .map(|button| button.tooltip)
            .unwrap_or_else(|| panic!("bouton {kind:?}"))
    };
    assert_eq!(
        tooltip_of(&state, BoardActionKind::Challenge),
        ["Défier Rôdeurs (orques maraudeurs)", LOST_IN_COMBAT]
    );
    let challenged = done(&state, challenge(ORCS_2));
    assert_eq!(
        tooltip_of(&challenged, BoardActionKind::StartCombat),
        [
            "À combattre : Rôdeurs (orques maraudeurs)",
            "Engager le combat",
            LOST_IN_COMBAT,
        ]
    );
}

// C13 — Incendier et Entrer lancent un combat, Interagir non.
#[test]
fn site_buttons_warn_of_unspent_healing() {
    let catalog = french();
    let hand = vec![wound(1), card(March, 1), card(Rage, 1)];
    let tooltip_of = |state: &GameState, kind| {
        screen_of(state, &catalog)
            .board_actions
            .into_iter()
            .find(|button| button.kind == kind)
            .map(|button| button.tooltip)
            .unwrap_or_else(|| panic!("bouton {kind:?}"))
    };
    // Marche jouée (2 points de Mouvement), puis Rage pour le Soin.
    let ready =
        |state: GameState| with_healing(done(&state, basic(card(March, 1))), card(Rage, 1), 1);
    let monastery = ready(
        Monastery {
            hand: hand.clone(),
            ..Monastery::default()
        }
        .state(),
    );
    assert_eq!(
        tooltip_of(&monastery, BoardActionKind::Burn),
        [
            "Incendier le monastère",
            "Incendier fait perdre : 2 mouvement, 0 influence",
            LOST_IN_COMBAT,
        ]
    );
    assert!(
        !tooltip_of(&monastery, BoardActionKind::Interact)
            .iter()
            .any(|line| line == LOST_IN_COMBAT)
    );
    let dungeon = ready(
        Adventure {
            hand,
            ..Adventure::default()
        }
        .state(),
    );
    assert_eq!(
        tooltip_of(&dungeon, BoardActionKind::Enter),
        [
            "Entrer dans : Donjon",
            "Entrer fait perdre : 2 mouvement, 0 influence",
            LOST_IN_COMBAT,
            "Raccourci : E",
        ]
    );
}

// Libellés : chaque clé de la spec existe en français et en anglais.
#[test]
fn every_healing_key_exists() {
    for language in ["fr", "en"] {
        let keys = Catalog::load(
            &repository_assets_dir().join("i18n"),
            &Language(language.into()),
        )
        .expect("catalogue du dépôt")
        .keys();
        for key in [
            "healing.throw_away",
            "healing.heal_unit",
            "healing.short",
            "healing.lost_at_end_turn",
            "healing.lost_in_combat",
        ] {
            assert!(keys.contains(key), "{language} : {key}");
        }
    }
}
