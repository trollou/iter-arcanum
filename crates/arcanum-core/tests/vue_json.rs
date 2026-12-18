//! Spec #299 (C15) : la vue d'un joueur et ses actions légales s'écrivent en JSON, pour les traces
//! de l'arène, y compris les tables indexées par case.

use arcanum_core::{
    GameConfig, GameState, Hero, PlayerId, Scenario, ScenarioId, apply, legal_actions, new_game,
    view,
};

// Spec #299, C15 : les ennemis du plateau (tables indexées par case) passent en liste de paires.
#[test]
fn view_serializes_with_hex_keys() {
    let config = GameConfig {
        heroes: vec![Hero::Tovak, Hero::Goldyx],
        ..GameConfig::solo(1, Scenario::of(ScenarioId::BlitzConquest), Hero::Tovak)
    };
    let state = new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    let view = view(&state, PlayerId(0));
    assert!(!view.enemy_tokens.is_empty(), "des ennemis sur le plateau");
    let json = serde_json::to_value(&view).expect("vue en JSON");
    let tokens = &json["enemy_tokens"];
    assert!(tokens.is_array(), "liste de paires : {tokens}");
    let player = arcanum_core::pending_decision(&state)
        .expect("décision")
        .player;
    serde_json::to_string(&legal_actions(&state, player)).expect("actions en JSON");
}
