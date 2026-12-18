//! Spec #200 (C12) : le côté de l'ordinateur pendant son tour. Les panneaux du bas et de droite
//! montrent sa partie publique, lue dans la vue de l'humain (`OpponentView`) : main masquée,
//! unités, compétences, en-tête, points, jetons, zone de jeu et faits du tour ; aucun bouton.

use arcanum_core::{OpponentView, PlayerId, SkillEffect, SkillView};

use super::*;

/// La vue de l'humain où le joueur de la vue devient l'autre joueur, avec ce que la table montre
/// de lui ; ce qui n'est qu'au joueur de la vue (main, défausse, choix en cours, récompenses,
/// effets) est vidé. Rien de caché n'y entre : tout vient d'`OpponentView`.
fn side_view(view: &PlayerView, other: &OpponentView) -> PlayerView {
    let token = level_token(other.level);
    let mut side = view.clone();
    side.player = other.player;
    side.hero = other.hero;
    side.figure = other.figure;
    side.hand = Vec::new();
    side.deck_size = other.deck_size;
    side.discard = Vec::new();
    side.play_area = other.play_area.clone();
    side.turn_facts = other.turn_facts.clone();
    side.move_points = other.move_points;
    side.influence_points = other.influence_points;
    side.mana_tokens = other.mana_tokens.clone();
    side.spent_mana_tokens = Vec::new();
    side.inventory = other.inventory;
    side.fame = other.fame;
    side.level = other.level;
    side.reputation = other.reputation;
    side.reputation_bonus = arcanum_core::reputation_bonus(other.reputation);
    side.units = other.units.clone();
    side.skills = other
        .skills
        .iter()
        .map(|owned| SkillView {
            skill: owned.skill,
            state: owned.state,
            usable: Vec::new(),
            unsupported: owned.skill.definition().effect == SkillEffect::Unsupported,
            motivation_blocked: false,
            cards: Vec::new(),
            units: Vec::new(),
            targets: Vec::new(),
        })
        .collect();
    side.armor = token.armor;
    side.hand_limit = usize::from(token.hand_limit);
    side.command_tokens = token.command_tokens;
    side.tactic = None;
    side.healing_points = 0;
    side.interaction = None;
    side.interaction_influence = 0;
    side.modifiers = Vec::new();
    side.set_aside = Vec::new();
    side.pending_level = None;
    side.levels_gained = Vec::new();
    side.artifact_rewards = 0;
    side.spell_rewards = 0;
    side.crystal_rewards = 0;
    side.crystal_set_rewards = 0;
    side.advanced_action_rewards = 0;
    side.unit_rewards = 0;
    side.reward_die = None;
    side.keep_hand_bonus = 0;
    side.city_hand_bonus = 0;
    side.combat = None;
    side.assault = None;
    side.adventure = None;
    side.mana_choice = None;
    side.forced_withdrawal = None;
    side.after_withdrawal = None;
    side
}

/// Pose sur `screen` le côté du joueur `player` (un autre que celui de la vue) : ses panneaux,
/// sans bouton de jeu. Sans ce joueur dans la vue, l'écran reste tel quel.
pub(crate) fn show_side(
    screen: &mut GameScreen,
    view: &PlayerView,
    player: PlayerId,
    catalog: &Catalog,
) {
    let Some(other) = view
        .opponents
        .iter()
        .find(|opponent| opponent.player == player)
    else {
        return;
    };
    let side = side_view(view, other);
    let shown = game_screen(
        &side,
        ScreenPhase::Playing { legal_actions: &[] },
        &ScreenMode::Normal,
        catalog,
    );
    let name = display_name(view, player, catalog);
    screen.shown_player = player;
    screen.hidden_hand = Some(other.hand_size);
    screen.hand = Vec::new();
    screen.hand_empty = None;
    screen.hand_title = catalog.format(
        "hand.title_of",
        &[("name", &name), ("count", &other.hand_size.to_string())],
    );
    screen.portrait = shown.portrait;
    screen.player_level = shown.player_level;
    screen.player_fame = shown.player_fame;
    screen.fame_bar = shown.fame_bar;
    screen.points = shown.points;
    screen.level_stats = shown.level_stats;
    screen.reputation = shown.reputation;
    screen.inventory = shown.inventory;
    screen.tokens = shown.tokens;
    screen.units = shown.units;
    screen.skills = shown.skills;
    screen.deck = shown.deck;
    screen.play_area_title = catalog.format("play_area.title_of", &[("name", &name)]);
    screen.play_area = shown.play_area;
    screen.play_area_empty = shown.play_area_empty;
    screen.modifiers = None;
    screen.turn_facts = shown.turn_facts;
    screen.nothing_this_turn = shown.nothing_this_turn;
    screen.tactic = None;
    screen.set_aside = None;
    // Sa défausse : le nombre de cartes seulement, grisé (son contenu n'est pas dans la vue).
    screen.discard_button = PurchaseButton {
        label: catalog.format(
            "discard.count",
            &[("count", &other.discard.len().to_string())],
        ),
        command: None,
        ..shown.discard_button
    };
    // Aucun bouton de jeu : ceux de l'humain n'ont rien à faire pendant le tour de l'ordinateur.
    screen.interact = None;
    screen.interaction_warning = None;
    screen.interaction_influence = None;
    screen.city_shields = None;
    screen.plunder = None;
    screen.purchases = Vec::new();
    screen.recruit = Vec::new();
    screen.burn = None;
    screen.burn_warning = None;
    screen.adventure = None;
    screen.adventure_warning = None;
    screen.altar = None;
    screen.altar_warning = None;
    screen.board_actions = Vec::new();
    screen.site_menu = None;
}
