//! Les points de soin dépensés sur les cartes, et l'avertissement avant de les perdre (spec #23).
//! L'écran ne décide rien : les actions légales `SpendHealing` (spec 042) disent ce qui est
//! possible.

use arcanum_core::{HealingTarget, OwnedUnit};

use super::*;

/// Vrai si une dépense de points de soin est encore légale (spec #23, Q2).
pub(super) fn spendable(legal_actions: &[Action]) -> bool {
    legal_actions
        .iter()
        .any(|action| matches!(action, Action::SpendHealing { .. }))
}

fn spend(legal_actions: &[Action], on: HealingTarget) -> Option<Command> {
    legal_actions
        .iter()
        .position(|action| *action == Action::SpendHealing { on })
        .map(Command::Play)
}

/// « Jeter (1) » sur une Blessure de la main, quand jeter une Blessure est légal (C1, C2, L1).
pub(super) fn throw_away_button(
    card: CardId,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<HealingButton> {
    if !card.card().is_wound() {
        return None;
    }
    spend(legal_actions, HealingTarget::Wound).map(|command| HealingButton {
        label: catalog.text("healing.throw_away"),
        command: Some(command),
        tooltip: catalog.text("healing.wound"),
    })
}

/// « Soigner (n) » sur une unité blessée : actif quand le soin est légal, grisé quand il reste des
/// points hors combat mais pas assez (C3 à C6, Q4).
pub(super) fn unit_heal_button(
    owned: &OwnedUnit,
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<HealingButton> {
    if !owned.is_wounded() {
        return None;
    }
    let cost = owned.card.unit.definition().level.to_string();
    let label = catalog.format("healing.heal_unit", &[("cost", &cost)]);
    if let Some(command) = spend(legal_actions, HealingTarget::Unit(owned.card)) {
        return Some(HealingButton {
            label,
            command: Some(command),
            tooltip: catalog.format(
                "healing.unit",
                &[
                    ("name", &catalog.text(owned.card.unit.label_key())),
                    ("cost", &cost),
                ],
            ),
        });
    }
    let fighting = view.combat.as_ref().is_some_and(|combat| !combat.ended);
    (view.healing_points > 0 && !fighting).then(|| HealingButton {
        label,
        command: None,
        tooltip: catalog.format("healing.short", &[("cost", &cost)]),
    })
}

/// « Il vous reste 1 point(s) de soin : … », dans le bandeau de fin du tour (C9, C10).
pub(super) fn lost_at_end_turn(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<String> {
    spendable(legal_actions).then(|| {
        catalog.format(
            "healing.lost_at_end_turn",
            &[("points", &view.healing_points.to_string())],
        )
    })
}

/// « Vos 1 point(s) de soin seront perdus en entrant en combat. », dans l'infobulle des boutons
/// qui mènent au combat, quand une dépense est encore possible (C12, C13).
pub(super) fn lost_in_combat(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<String> {
    spendable(legal_actions)
        .then(|| points_lost_in_combat(view, catalog))
        .flatten()
}

/// La même ligne sur « Engager le combat », dès qu'il reste des points : après Défier, plus aucun
/// soin n'est légal (Compendium, *Combat* Q1), la ligne rappelle la perte (C12, Q5).
pub(super) fn points_lost_in_combat(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    (view.healing_points > 0).then(|| {
        catalog.format(
            "healing.lost_in_combat",
            &[("points", &view.healing_points.to_string())],
        )
    })
}
