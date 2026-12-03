//! Scénarios de la spec #6 côté affichage (Effet maximum complet) : la cible choisie sans son
//! option, la fenêtre de répétition (C27) et la ligne de la zone de jeu (C14, C29). MKUE p. 5,
//! *"Composite" Effects* 1.a et 1.b ; FAQ p1.

use arcanum_core::{
    Action, AdvancedAction, BasicAction, BoostTarget, CardId, CardPlay, Event, GameState,
    ManaPayment, TimeOfDay, apply, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    BoostChoice, Command, GameScreen, HandCard, RepetitionWindow, ScreenMode, ScreenPhase,
    game_screen, repository_assets_dir,
};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

use BasicAction::{Concentration, Improvisation, Instinct, March, Rage, Stamina, Tranquility};

// --- Outils ---

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

/// Le bac à sable de jour, hors combat, sur la plaine à l'O du village, avec la main `hand`,
/// puis les événements `extra`.
fn decor(hand: Vec<CardId>, extra: Vec<Event>) -> GameState {
    let mut events = Sandbox {
        time: TimeOfDay::Day,
        figure: Some(PLAIN_W),
        hand,
        ..Sandbox::default()
    }
    .events();
    events.extend(extra);
    events.iter().fold(GameState::default(), apply)
}

fn effect() -> CardId {
    advanced(AdvancedAction::MaximalEffect)
}

/// Effet maximum joué avec `target` : de base, ou renforcé payé par le dé rouge.
fn maximal(target: CardId, strong: bool) -> Action {
    let with = Some(BoostTarget {
        card: target,
        option: 0,
        discard: None,
        set_dice: [None, None],
    });
    let play = if strong {
        CardPlay::Strong {
            option: 0,
            discard: None,
            mana: ManaPayment::Die(RED_DIE),
            set_dice: [None, None],
            with,
            extra_mana: None,
            gain: None,
        }
    } else {
        CardPlay::Basic {
            option: 0,
            discard: None,
            mana: None,
            with,
            gain: None,
            die: None,
        }
    };
    Action::PlayCard {
        card: effect(),
        play,
    }
}

/// Une répétition renforcée : l'option, la carte jouée avec Concentration et son option.
fn boosted(option: u8, with: Option<(CardId, u8)>) -> Action {
    Action::PlayRepetition {
        play: CardPlay::Boosted {
            option,
            discard: None,
            set_dice: [None, None],
            with: with.map(|(card, option)| BoostTarget {
                card,
                option,
                discard: None,
                set_dice: [None, None],
            }),
            extra_mana: None,
            gain: None,
        },
        unit: None,
    }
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

fn window(state: &GameState, catalog: &Catalog) -> RepetitionWindow {
    screen_of(state, catalog)
        .repetition
        .expect("fenêtre de répétition")
}

/// L'action légale que joue `command`, si c'est `Command::Play`.
fn played(state: &GameState, command: Command) -> Option<Action> {
    match command {
        Command::Play(index) => legal_actions(state, SOLO).get(index).cloned(),
        _ => None,
    }
}

fn hand_card(screen: &GameScreen, card: CardId) -> &HandCard {
    screen
        .hand
        .iter()
        .find(|shown| shown.card == card)
        .expect("carte en main")
}

/// Instinct (Tovak) en main avec Effet maximum, renforcé, avant toute répétition.
fn on_instinct() -> GameState {
    let state = decor(
        vec![effect(), card(Instinct, 1), card(March, 1)],
        Vec::new(),
    );
    done(&state, maximal(card(Instinct, 1), true))
}

// --- Choix de la cible (C27) ---

// Spec #6, Interface : la cible se choisit sans son option, un seul bouton par carte, qui joue
// Effet maximum avec elle ; l'option se choisit à chaque répétition.
#[test]
fn maximal_target_is_chosen_without_its_option() {
    let catalog = french();
    let instinct = card(Instinct, 1);
    let state = decor(vec![effect(), instinct, card(March, 1)], Vec::new());
    let start = BoostChoice {
        card: effect(),
        option: 0,
        basic: true,
        target: None,
        target_option: 0,
        discard: None,
        settings: [None, None],
        die: None,
    };
    let screen = screen_in(&state, &ScreenMode::Boosting(start), &catalog);
    let held = hand_card(&screen, instinct);
    let enabled: Vec<_> = held
        .basic_effects
        .iter()
        .chain(&held.strong_effects)
        .filter(|button| button.command.is_some())
        .collect();
    let [button] = enabled.as_slice() else {
        panic!("un seul bouton pour la cible : {enabled:?}");
    };
    assert_eq!(button.fallback_text(), "Répéter 3 fois");
    assert_eq!(
        button.command.and_then(|command| played(&state, command)),
        Some(maximal(instinct, false))
    );
}

// --- Fenêtre de répétition (C27) ---

// Spec #6 C27 : titre « Instinct : répétition 1 sur 2 », un bouton par option d'Instinct
// renforcée, qui joue la répétition.
#[test]
fn repetition_window_lists_each_option() {
    let catalog = french();
    let state = on_instinct();
    let window = window(&state, &catalog);
    assert_eq!(window.title, "Instinct : répétition 1 sur 2");
    let labels: Vec<&str> = window.buttons.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert!(
        labels.iter().any(|label| label.contains("Mouvement 4")),
        "{labels:?}"
    );
    assert!(
        labels.iter().any(|label| label.contains("Influence 4")),
        "{labels:?}"
    );
    for button in &window.buttons {
        assert!(
            matches!(
                played(&state, button.command),
                Some(Action::PlayRepetition { .. })
            ),
            "{button:?}"
        );
    }
}

// Spec #6 C27 : la répétition suivante, puis plus de fenêtre après la dernière.
#[test]
fn repetition_window_follows_the_repetitions() {
    let catalog = french();
    let state = done(&on_instinct(), boosted(0, None));
    assert_eq!(
        window(&state, &catalog).title,
        "Instinct : répétition 2 sur 2"
    );
    let state = done(&state, boosted(1, None));
    assert_eq!(screen_of(&state, &catalog).repetition, None);
}

// Spec #6 C27 : sans Effet maximum en cours, pas de fenêtre.
#[test]
fn no_repetition_window_without_maximal_effect() {
    let catalog = french();
    let state = decor(vec![effect(), card(Instinct, 1)], Vec::new());
    assert_eq!(screen_of(&state, &catalog).repetition, None);
}

// Spec #6, Libellés : une répétition de Concentration renforcée reprend `concentration.button`,
// avec la carte renforcée et son effet (Marche renforcée +2 : Mouvement 6).
#[test]
fn concentration_repetition_names_the_boosted_card() {
    let catalog = french();
    let state = decor(
        vec![
            effect(),
            card(Concentration, 1),
            card(March, 1),
            card(Stamina, 1),
        ],
        Vec::new(),
    );
    let state = done(&state, maximal(card(Concentration, 1), true));
    let labels: Vec<String> = window(&state, &catalog)
        .buttons
        .into_iter()
        .map(|button| button.label)
        .collect();
    assert!(
        labels.contains(&"Renforcer avec Marche : Mouvement 6".to_string()),
        "{labels:?}"
    );
}

// Spec #6 C9 (Improvisation) : un bouton par option et par carte défaussée, qui nomme la carte.
#[test]
fn repetition_button_names_its_discarded_card() {
    let catalog = french();
    let improvisation = card(Improvisation, 1);
    let state = decor(
        vec![
            effect(),
            improvisation,
            card(March, 1),
            card(Rage, 1),
            card(Tranquility, 1),
        ],
        Vec::new(),
    );
    let state = done(&state, maximal(improvisation, false));
    let labels: Vec<String> = window(&state, &catalog)
        .buttons
        .into_iter()
        .map(|button| button.label)
        .collect();
    assert!(
        labels.contains(&"Mouvement 3 · Défausser Marche".to_string()),
        "{labels:?}"
    );
}

// --- Zone de jeu (C14, C29) ---

// Spec #6 C29 ; issue privée 235 : la ligne nomme la cible, les répétitions jouées et leurs effets.
#[test]
fn play_area_lists_each_repetition_effect() {
    let catalog = french();
    let state = done(&on_instinct(), boosted(0, None));
    let state = done(&state, boosted(1, None));
    let line = &screen_of(&state, &catalog).play_area[0].text;
    assert!(
        line.ends_with(": Instinct 2 fois (Mouvement 4, Influence 4), détruite"),
        "{line}"
    );
}

// Issue #168 : avec Concentration, la ligne nomme chaque carte renforcée et l'effet obtenu, au lieu
// du bonus de Concentration.
#[test]
fn play_area_names_cards_boosted_by_concentration() {
    let catalog = french();
    let (march, stamina) = (card(March, 1), card(Stamina, 1));
    let state = decor(
        vec![effect(), card(Concentration, 1), march, stamina],
        Vec::new(),
    );
    let state = done(&state, maximal(card(Concentration, 1), true));
    let state = done(&state, boosted(0, Some((march, 0))));
    let state = done(&state, boosted(0, Some((stamina, 0))));
    let line = &screen_of(&state, &catalog).play_area[0].text;
    assert!(
        line.ends_with(
            ": Concentration 2 fois (Marche : Mouvement 6, Endurance : Mouvement 6), détruite"
        ),
        "{line}"
    );
}

// Spec #6 C14 : une répétition perdue, nombre joué et `maximal.lost` à la suite de la ligne.
#[test]
fn play_area_says_lost_repetitions() {
    let catalog = french();
    let (concentration, tranquility) = (card(Concentration, 1), card(Tranquility, 1));
    let state = decor(
        vec![effect(), concentration, tranquility],
        vec![Event::DeckReshuffled {
            player: SOLO,
            order: vec![wound(1), wound(2)],
        }],
    );
    let state = done(&state, maximal(concentration, true));
    let state = done(&state, boosted(0, Some((tranquility, 1))));
    let line = &screen_of(&state, &catalog).play_area[0].text;
    assert!(line.contains(": Concentration 1 fois ("), "{line}");
    assert!(
        line.ends_with("détruite · 1 répétition(s) perdue(s)"),
        "{line}"
    );
}

// Spec #6 C29 : pendant les répétitions, la ligne dit la répétition en cours et les effets déjà
// obtenus, sans « 0 fois () ».
#[test]
fn play_area_line_during_repetitions() {
    let catalog = french();
    let line = &screen_of(&on_instinct(), &catalog).play_area[0].text;
    assert!(line.ends_with(": Instinct : répétition 1 sur 2"), "{line}");
    let state = done(&on_instinct(), boosted(0, None));
    let line = &screen_of(&state, &catalog).play_area[0].text;
    assert!(
        line.ends_with(": Instinct : répétition 2 sur 2 · Mouvement 4"),
        "{line}"
    );
}
