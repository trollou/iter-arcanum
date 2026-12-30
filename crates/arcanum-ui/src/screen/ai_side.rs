//! Spec #200 (C12) : le côté de l'ordinateur pendant son tour. Les panneaux du bas et de droite
//! montrent sa partie publique, lue dans la vue de l'humain (`OpponentView`) : main masquée,
//! unités, compétences, en-tête, points, jetons, zone de jeu et faits du tour ; aucun bouton.
//! Spec #313 : pendant sa pause de fin de tour, sa zone de jeu et ses faits sont ceux de son tour
//! précédent, que montre aussi la fenêtre « Tour précédent de … » de chaque autre joueur.

use arcanum_core::{OpponentView, PlayerId, SkillEffect, SkillView, Tactic};

use super::level::HandLimit;

use super::*;

/// Quelle zone de jeu et quels faits montrer : ceux du tour en cours, ou ceux du tour précédent.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SideTurn {
    Current,
    Previous,
}

/// Spec #313 (C18) : le joueur a fini au moins un tour, même sans carte ni fait (issue #321).
pub(crate) fn has_previous_turn(other: &OpponentView) -> bool {
    other.previous_turn.is_some()
}

/// La vue de l'humain où le joueur de la vue devient l'autre joueur, avec ce que la table montre
/// de lui ; ce qui n'est qu'au joueur de la vue (main, défausse, choix en cours, récompenses,
/// effets) est vidé. Rien de caché n'y entre : tout vient d'`OpponentView`.
fn side_view(view: &PlayerView, other: &OpponentView, turn: SideTurn) -> PlayerView {
    let token = level_token(other.level);
    let mut side = view.clone();
    side.player = other.player;
    side.hero = other.hero;
    side.figure = other.figure;
    side.hand = Vec::new();
    side.deck_size = other.deck_size;
    side.discard = Vec::new();
    (side.play_area, side.turn_facts) = match turn {
        SideTurn::Current => (other.play_area.clone(), other.turn_facts.clone()),
        SideTurn::Previous => other
            .previous_turn
            .clone()
            .map(|record| (record.cards, record.facts))
            .unwrap_or_default(),
    };
    // Les dés de ce tour ont été relancés à sa fin (MKUE p. 11, 3) : sans Source, la pastille d'un
    // dé payé prend la couleur du mana payé (un dé doré de jour s'y montre de cette couleur).
    if turn == SideTurn::Previous {
        side.source = Vec::new();
    }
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
    side.keep_hand_bonus = other.keep_hand_bonus;
    side.city_hand_bonus = other.city_hand_bonus;
    side.draw_bonus = other.draw_bonus;
    side.bonds_unit = other.bonds_unit;
    side.combat = None;
    side.assault = None;
    side.adventure = None;
    side.mana_choice = None;
    side.forced_withdrawal = None;
    side.after_withdrawal = None;
    side
}

fn other_of(view: &PlayerView, player: PlayerId) -> Option<&OpponentView> {
    view.opponents
        .iter()
        .find(|opponent| opponent.player == player)
}

/// L'écran tel que le joueur `other` le verrait, sans bouton de jeu.
fn side_screen(
    view: &PlayerView,
    other: &OpponentView,
    turn: SideTurn,
    catalog: &Catalog,
) -> GameScreen {
    game_screen(
        &side_view(view, other, turn),
        ScreenPhase::Playing { legal_actions: &[] },
        &ScreenMode::Normal,
        catalog,
    )
}

/// Spec #313 (C21) : « Tour précédent de Ordinateur 2 » : ses cartes jouées puis ses faits, tels
/// que sa zone de jeu les montre pendant sa pause (C7) ; aucune fenêtre avant son premier tour
/// fini.
pub fn previous_turn_window(
    view: &PlayerView,
    player: PlayerId,
    catalog: &Catalog,
) -> Option<PreviousTurnWindow> {
    let other = other_of(view, player).filter(|other| has_previous_turn(other))?;
    let shown = side_screen(view, other, SideTurn::Previous, catalog);
    Some(PreviousTurnWindow {
        title: catalog.format(
            "turn_order.previous_turn_title",
            &[("name", &display_name(view, player, catalog))],
        ),
        play_area: shown.play_area,
        play_area_empty: shown.play_area_empty,
        turn_facts: shown.turn_facts,
        nothing_this_turn: shown.nothing_this_turn,
        close: Button {
            label: catalog.text("offers.close"),
            command: Command::ClosePreviousTurn,
            shortcut: shortcut_label(Shortcut::Cancel, catalog),
        },
    })
}

/// Pose sur `screen` le côté du joueur `player` (un autre que celui de la vue) : ses panneaux,
/// sans bouton de jeu ; `turn` dit quelle zone de jeu montrer (spec #313 : celle du tour
/// précédent pendant la pause). Sans ce joueur dans la vue, l'écran reste tel quel.
pub(crate) fn show_side(
    screen: &mut GameScreen,
    view: &PlayerView,
    player: PlayerId,
    turn: SideTurn,
    catalog: &Catalog,
) {
    let Some(other) = other_of(view, player) else {
        return;
    };
    let shown = side_screen(view, other, turn, catalog);
    let name = display_name(view, player, catalog);
    // Issue #468 : l'encart du joueur de l'écran reste à sa place, sans bouton de jeu.
    let mut own = HeroSide::of(screen);
    if let Some(tactic) = &mut own.tactic {
        tactic.buttons.clear();
    }
    screen.own_side = Some(own);
    if let Some(section) = &mut screen.turn_order {
        for card in &mut section.cards {
            card.current = card.player == Some(player);
        }
    }
    screen.shown_player = player;
    screen.hidden_hand = Some(other.hand_size);
    screen.hand = Vec::new();
    screen.hand_empty = None;
    // Sa tactique est publique, mais la vue de côté n'en a pas en cours.
    let limit = HandLimit {
        planning: other.tactic == Some(Tactic::Planning),
        ..HandLimit::of(&side_view(view, other, turn))
    };
    screen.hand_title = catalog.format(
        "hand.title_of",
        &[
            ("name", &name),
            ("count", &other.hand_size.to_string()),
            ("limit", &limit.total().to_string()),
        ],
    );
    screen.hand_tooltip = limit.tooltip(catalog);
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
    // Spec #206 : « Effets contre vous » ne parle que du joueur de l'écran.
    screen.skills = shown.skills.and_then(|section| {
        let section = SkillsSection {
            rivals: None,
            ..section
        };
        (!section.skills.is_empty() || section.offered.is_some()).then_some(section)
    });
    screen.deck = shown.deck;
    screen.play_area_title = catalog.format("play_area.title_of", &[("name", &name)]);
    screen.play_area = shown.play_area;
    screen.play_area_empty = shown.play_area_empty;
    screen.modifiers = None;
    screen.turn_facts = shown.turn_facts;
    screen.nothing_this_turn = shown.nothing_this_turn;
    screen.tactic = None;
    screen.set_aside = None;
    // Spec #313 (C20) : sa défausse, publique, s'ouvre comme celle de l'encart.
    screen.discard_button = PurchaseButton {
        label: discard_label(other.discard.len(), catalog),
        command: (!other.discard.is_empty()).then_some(Command::OpenPlayerDiscard(player)),
        // Sa touche ouvre la défausse du joueur de l'écran, dont l'encart reste (issue #468).
        shortcut: None,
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

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{GameConfig, GameState, Hero, Scenario, Tactic, UnitCard};

    fn french() -> Catalog {
        Catalog::load(
            &crate::repository_assets_dir().join("i18n"),
            &arcanum_i18n::Language("fr".into()),
        )
        .expect("fr.json du dépôt")
    }

    // Issue #421 : « Main de … » et « Unités » de l'autre joueur, bonus et Loyauté compris.
    #[test]
    fn other_player_hand_limit_and_bonds_slot() {
        let config = GameConfig {
            heroes: vec![Hero::Arythea, Hero::Norowas],
            ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
        };
        let state = arcanum_core::new_game(&config, &mut config.rngs())
            .iter()
            .fold(GameState::default(), arcanum_core::apply);
        let view = arcanum_core::view(&state, PlayerId(0));
        let mut other = view.opponents[0].clone();
        let unit = UnitCard {
            unit: arcanum_core::Unit::Peasants,
            copy: 0,
        };
        other.units = vec![arcanum_core::OwnedUnit {
            card: unit,
            ready: true,
            wounds: 0,
            damaged: false,
            banner: None,
            banner_flipped: false,
        }];
        other.bonds_unit = Some(unit);
        other.skills = vec![arcanum_core::OwnedSkill {
            skill: arcanum_core::Skill::BondsOfLoyalty,
            state: arcanum_core::SkillState::Ready,
        }];
        other.hand_size = 3;
        other.city_hand_bonus = 2;
        other.draw_bonus = 2;
        other.tactic = Some(Tactic::Planning);
        let mut view = view;
        view.opponents = vec![other];
        let catalog = french();
        let mut screen = game_screen(
            &view,
            ScreenPhase::Playing { legal_actions: &[] },
            &ScreenMode::Normal,
            &catalog,
        );
        // Issue #468 : l'encart du joueur de l'écran reste, sans ses boutons de tactique.
        screen.tactic = Some(TacticLine {
            name: "Au bon moment".into(),
            text: String::new(),
            flipped: None,
            stored: None,
            notes: Vec::new(),
            buttons: vec![Button {
                label: "Annoncer".into(),
                command: Command::EndAiPause,
                shortcut: None,
            }],
        });
        show_side(
            &mut screen,
            &view,
            view.opponents[0].player,
            SideTurn::Current,
            &catalog,
        );
        let own = screen.own_side.as_ref().expect("son encart");
        let tactic = own.tactic.as_ref().expect("sa tactique");
        assert_eq!(tactic.name, "Au bon moment");
        assert!(tactic.buttons.is_empty());
        assert!(
            screen.hand_title.ends_with(": 3/7"),
            "{}",
            screen.hand_title
        );
        assert_eq!(
            screen.hand_tooltip,
            "Limite de main : 7\nNiveau 1 : 5\nCité : +2\nProchaine pioche : +2 \
             (Méditation)\nProchaine pioche : +1 si au moins 2 cartes gardées (Planification)"
        );
        assert_eq!(screen.units.header, "Unités : 0/1 +1");
        assert!(
            screen.units.header_tooltip.contains("occupé"),
            "{}",
            screen.units.header_tooltip
        );
        // La forteresse, quand elle donne le plus grand bonus.
        view.opponents[0].keep_hand_bonus = 3;
        show_side(
            &mut screen,
            &view,
            view.opponents[0].player,
            SideTurn::Current,
            &catalog,
        );
        assert!(
            screen.hand_title.ends_with(": 3/8"),
            "{}",
            screen.hand_title
        );
    }
}
