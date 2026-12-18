//! Spec #300 : regroupement des actions légales équivalentes pour les joueurs automatiques.

use arcanum_core::{Action, PlayerView};

/// Un choix regroupé : des actions légales équivalentes, jouées par leur représentant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionGroup {
    /// L'indice, dans les actions légales, de l'action jouée pour ce choix.
    pub representative: usize,
    /// Les indices de toutes les actions réunies, représentant compris, en ordre croissant.
    pub members: Vec<usize>,
}

/// Les règles qui fixent un choix au lieu de le laisser chercher (D9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupingRules {
    pub end_turn_discard: bool,
    pub set_dice: bool,
}

impl GroupingRules {
    pub const ALL: GroupingRules = GroupingRules {
        end_turn_discard: true,
        set_dice: true,
    };
    pub const EXACT: GroupingRules = GroupingRules {
        end_turn_discard: false,
        set_dice: false,
    };
}

impl Default for GroupingRules {
    fn default() -> Self {
        Self::ALL
    }
}

/// Les choix regroupés d'une décision, toutes règles appliquées.
pub fn group_actions(view: &PlayerView, legal: &[Action]) -> Vec<ActionGroup> {
    group_actions_with(view, legal, &GroupingRules::ALL)
}

/// Les choix regroupés d'une décision, avec ces règles.
pub fn group_actions_with(
    _view: &PlayerView,
    _legal: &[Action],
    _rules: &GroupingRules,
) -> Vec<ActionGroup> {
    todo!()
}

/// La forme canonique d'une action (D1).
pub fn canonical_action(_view: &PlayerView, _action: &Action) -> Action {
    todo!()
}
