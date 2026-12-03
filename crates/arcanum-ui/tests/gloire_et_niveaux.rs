//! Scénarios de la spec 035 côté affichage (Gloire et niveaux).

use arcanum_core::UndoStatus;
use arcanum_core::{
    Action, BasicAction, CardId, Enemy, EnemyToken, GameState, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    CombatChoice, EndTurnChoice, GameScreen, ScreenMode, ScreenPhase, combat_screen, game_screen,
    repository_assets_dir,
};

// L'arène des tests de combat d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

use BasicAction::*;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn screen_of(state: &GameState, mode: &ScreenMode, catalog: &Catalog) -> GameScreen {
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

fn ending(discard: &[CardId]) -> ScreenMode {
    ScreenMode::EndingTurn(EndTurnChoice {
        discard: discard.to_vec(),
        reclaim: None,
        glade: None,
        steady_tempo: None,
    })
}

fn end_turn(discard: &[CardId]) -> Action {
    Action::EndTurn {
        discard: discard.to_vec(),
        reclaim: None,
        glade: None,
        steady_tempo: false,
    }
}

// Spec 035 C15
#[test]
fn panel_shows_fame_level_and_stats() {
    let catalog = french();
    let state = arena_at(VILLAGE, &[card(March, 1)], &[], 9, 3);
    let screen = screen_of(&state, &ScreenMode::Normal, &catalog);
    // Spec 073, C23 : le niveau, puis la Gloire et le seuil du suivant (issue privée 259 : ce qui est
    // dessiné). Spec 071, C5 : icône Armure, lue ici par son texte de repli.
    assert_eq!(screen.player_level, "Niveau 3");
    assert_eq!(screen.player_fame.value, "9 / 15");
    assert_eq!(
        screen.level_stats.fallback_text(),
        "Armure 3 · Limite de main 5 · Jetons de commandement 2"
    );
    assert_eq!(screen.fame_pending, None);

    let state = arena_at(VILLAGE, &[card(March, 1)], &[], 104, 10);
    let screen = screen_of(&state, &ScreenMode::Normal, &catalog);
    assert_eq!(screen.player_level, "Niveau 10");
    assert_eq!(screen.player_fame.value, "104");
    assert_eq!(
        screen.level_stats.fallback_text(),
        "Armure 4 · Limite de main 7 · Jetons de commandement 5"
    );
}

// Spec 035 C16
#[test]
fn pending_level_shown_and_used_for_draw_count() {
    let catalog = french();
    let rage = card(Rage, 1);
    let state = arena_at(VILLAGE, &[rage, card(March, 1), card(March, 2)], &[], 26, 4);
    let state = done(&state, sideways(rage));
    let screen = screen_of(&state, &ScreenMode::Normal, &catalog);
    assert_eq!(
        screen.fame_pending.as_deref(),
        Some("Niveau 5 à la fin du tour")
    );
    // Deux cartes gardées, limite 6 au niveau 5 : quatre cartes piochées.
    let prompt = screen_of(&state, &ending(&[]), &catalog)
        .end_turn_prompt
        .expect("bandeau de fin du tour");
    assert_eq!(prompt.draw, "Vous piocherez 4 carte(s).");
}

// Spec 035 C17
#[test]
fn level_up_banner_at_next_turn() {
    let catalog = french();
    let (rage, march) = (card(Rage, 1), card(March, 1));
    let state = arena_at(VILLAGE, &[rage, march, card(March, 2)], &[], 8, 2);
    let state = done(&state, sideways(rage));
    let screen = screen_of(&state, &ScreenMode::Normal, &catalog);
    assert!(screen.level_gained.is_empty());
    let state = done(&state, end_turn(&[]));
    let screen = screen_of(&state, &ScreenMode::Normal, &catalog);
    assert_eq!(
        screen.level_gained,
        ["Niveau 3 : armure 3, limite de main 5, un jeton de commandement de plus"]
    );
    // Il disparaît à la première décision du tour.
    let state = done(&state, sideways(march));
    let screen = screen_of(&state, &ScreenMode::Normal, &catalog);
    assert!(screen.level_gained.is_empty());

    // Deux niveaux au même tour, dont un pair : un bandeau par niveau.
    let state = arena_at(VILLAGE, &[rage, march, card(March, 2)], &[], 16, 2);
    let state = done(&state, sideways(rage));
    let state = done(&state, end_turn(&[]));
    let screen = screen_of(&state, &ScreenMode::Normal, &catalog);
    assert_eq!(
        screen.level_gained,
        [
            "Niveau 3 : armure 3, limite de main 5, un jeton de commandement de plus",
            "Niveau 4 : une compétence et une action avancée gagnées",
        ]
    );
}

// Spec 035, Ce que le niveau change ailleurs : les enjeux de la parade suivent l'armure, et
// l'assommé la limite de main du niveau.
#[test]
fn combat_uses_level_armor_and_hand_limit() {
    let catalog = french();
    let hand = [card(March, 1), card(March, 2), card(Stamina, 1)];
    let state = arena_at(
        PLAIN_W,
        &hand,
        &[(EnemyToken::new(Enemy::Minotaur, 1), ORCS_2)],
        8,
        3,
    );
    let state = done(&state, challenge(ORCS_2));
    let state = done(&state, Action::StartCombat);
    let state = done(&state, Action::NextCombatPhase);
    let legal = legal_actions(&state, SOLO);
    let screen = combat_screen(
        &view(&state, SOLO),
        &legal,
        &CombatChoice::default(),
        UndoStatus::Possible,
        &catalog,
    )
    .expect("écran de combat");
    let stakes = screen.enemies[0].stakes.join(" / ");
    assert!(stakes.ends_with("4 blessure(s)"), "{stakes}");

    // Niveau 5 (limite 6) : Minotaure (4) et Épéistes (2) assomment, « 6 Blessures ».
    let placed = [
        (EnemyToken::new(Enemy::Minotaur, 1), ORCS_2),
        (EnemyToken::new(Enemy::Swordsmen, 1), HILL),
    ];
    let state = arena_at(PLAIN_W, &hand, &placed, 24, 5);
    let state = done(&state, challenge(ORCS_2));
    let state = done(&state, challenge(HILL));
    let state = done(&state, Action::StartCombat);
    let state = done(&state, Action::NextCombatPhase);
    let state = done(&state, Action::NextCombatPhase);
    let legal = legal_actions(&state, SOLO);
    let screen = combat_screen(
        &view(&state, SOLO),
        &legal,
        &CombatChoice::default(),
        UndoStatus::Possible,
        &catalog,
    )
    .expect("écran de combat");
    assert_eq!(
        screen.knocked_out.as_deref(),
        Some("Assommé : 6 Blessures reçues dans ce combat.")
    );
}

// Spec #102 : barre de progression du héros.

fn bar_at(fame: u32, level: u8) -> GameScreen {
    let state = arena_at(VILLAGE, &[card(March, 1)], &[], fame, level);
    screen_of(&state, &ScreenMode::Normal, &french())
}

// Spec #102 C1 — MKUE p. 3, piste de gloire : la barre va du seuil du niveau au seuil du suivant.
#[test]
fn fame_bar_fills_toward_next_level() {
    let screen = bar_at(6, 2);
    assert_eq!((screen.fame_bar.gained, screen.fame_bar.span), (3, 5));
    assert!((screen.fame_bar.fraction() - 0.6).abs() < 1e-6);
    assert!(!screen.fame_bar.pending);
    assert_eq!(screen.player_fame.value, "6 / 8");
}

// Spec #102 C2 — Compendium, Miscellaneous S8 (9) : au niveau 10, barre pleine, pas de suivant.
#[test]
fn fame_bar_full_at_top_level() {
    let screen = bar_at(104, 10);
    assert_eq!(screen.fame_bar.fraction(), 1.0);
    assert_eq!(screen.fame_bar.next_level, None);
    assert_eq!(screen.player_fame.value, "104");
}

// Spec #102 C3 — MKUE p. 9, 5.b ; p. 11, 6 : une ligne franchie pendant le tour, la barre suit le
// niveau de la fin du tour (Q1).
#[test]
fn fame_bar_follows_pending_level() {
    let catalog = french();
    let rage = card(Rage, 1);
    let state = arena_at(VILLAGE, &[rage, card(March, 1), card(March, 2)], &[], 26, 4);
    let state = done(&state, sideways(rage));
    let screen = screen_of(&state, &ScreenMode::Normal, &catalog);
    assert!(screen.fame_bar.pending);
    assert_eq!((screen.fame_bar.gained, screen.fame_bar.span), (2, 11));
    assert_eq!(screen.player_fame.value, "26 / 35");
    assert_eq!(
        screen.fame_bar.next_level.as_deref(),
        Some("Niveau 6 : une compétence et une action avancée")
    );
    assert_eq!(
        screen.fame_pending.as_deref(),
        Some("Niveau 5 à la fin du tour")
    );
}

// Spec #102 C4 — MKUE p. 11, 6.a et 6.b : ce que donne le niveau suivant.
#[test]
fn next_level_line_says_what_it_brings() {
    let cases = [
        (0, 1, "Niveau 2 : une compétence et une action avancée"),
        (
            6,
            2,
            "Niveau 3 : armure 3, un jeton de commandement de plus",
        ),
        (
            16,
            4,
            "Niveau 5 : limite de main 6, un jeton de commandement de plus",
        ),
    ];
    for (fame, level, expected) in cases {
        let screen = bar_at(fame, level);
        assert_eq!(screen.fame_bar.next_level.as_deref(), Some(expected));
    }
}

// Spec #102 C5 — MKUE p. 3 ; p. 11, 6 : les dix niveaux, le niveau actuel marqué.
#[test]
fn level_table_lists_ten_levels_and_marks_current() {
    let bar = bar_at(9, 3).fame_bar;
    assert_eq!(bar.title, "Progression du héros");
    assert_eq!(bar.current_note, "(niveau actuel)");
    assert_eq!(bar.table.len(), 10);
    let text = |level: usize| bar.table[level - 1].text.as_str();
    assert_eq!(
        text(1),
        "Niveau 1 (0 Gloire) : armure 2, limite de main 5, un jeton de commandement"
    );
    assert_eq!(
        text(3),
        "Niveau 3 (8 Gloire) : armure 3, un jeton de commandement de plus"
    );
    assert_eq!(
        text(9),
        "Niveau 9 (80 Gloire) : limite de main 7, un jeton de commandement de plus"
    );
    assert_eq!(
        text(10),
        "Niveau 10 (99 Gloire) : une compétence et une action avancée"
    );
    let marked: Vec<usize> = (1..=10).filter(|&l| bar.table[l - 1].current).collect();
    assert_eq!(marked, [3]);
}

// Spec #102 C6
#[test]
fn next_level_line_in_english() {
    let english = Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("en".into()),
    )
    .expect("en.json du dépôt");
    let state = arena_at(VILLAGE, &[card(March, 1)], &[], 6, 2);
    let screen = screen_of(&state, &ScreenMode::Normal, &english);
    assert_eq!(
        screen.fame_bar.next_level.as_deref(),
        Some("Level 3: armor 3, one more Command token")
    );
}
