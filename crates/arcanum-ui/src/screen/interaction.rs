//! Réputation et interaction du panneau latéral (spec 040).

use arcanum_core::{Feature, Interaction, Scenario};

use super::*;

/// Un nombre signé : « +1 », « −2 » (signe moins typographique), « 0 ».
pub(crate) fn signed(value: i32) -> String {
    match value {
        v if v > 0 => format!("+{v}"),
        v if v < 0 => minus(v),
        _ => "0".to_string(),
    }
}

/// Spec #438 : les niveaux des cités, « 7, 10 ».
pub(super) fn city_levels_text(levels: &[u8]) -> String {
    let levels: Vec<String> = levels.iter().map(u8::to_string).collect();
    levels.join(", ")
}

/// Spec #438 : les niveaux des cités du scénario, dans l'ordre de révélation ; la Mégapole, la
/// dernière, est nommée : « 5, Mégapole 8 » (spec #502, C25, C34).
pub(crate) fn scenario_levels_text(scenario: &Scenario, catalog: &Catalog) -> String {
    let levels = city_levels_text(&scenario.city_levels());
    let megapolis = scenario
        .megapolis()
        .map(|level| megapolis_level_text(level, catalog));
    let parts = (!levels.is_empty()).then_some(levels).into_iter();
    parts.chain(megapolis).collect::<Vec<_>>().join(", ")
}

/// Spec #438 (C19) : un niveau par cité, dans l'ordre où elles se révèlent, puis le tirage de leur couleur.
pub(crate) fn scenario_cities_text(scenario: &Scenario, catalog: &Catalog) -> String {
    let levels = catalog.format(
        "scenario.city_levels",
        &[("levels", &scenario_levels_text(scenario, catalog))],
    );
    if scenario.random_cities() {
        format!("{levels}\n{}", catalog.text("scenario.random_cities"))
    } else {
        levels
    }
}

/// « Mégapole 9 » (spec #502).
pub(crate) fn megapolis_level_text(level: u8, catalog: &Catalog) -> String {
    catalog.format("scenario.megapolis_level", &[("level", &level.to_string())])
}

/// Un nombre avec son signe s'il est négatif seulement : « 3 », « −2 ».
pub(super) fn with_minus(value: i32) -> String {
    if value < 0 {
        minus(value)
    } else {
        value.to_string()
    }
}

fn minus(value: i32) -> String {
    format!("\u{2212}{}", value.unsigned_abs())
}

/// « +1 (réputation +2) » : le bonus d'interaction et la réputation, ou « (réputation X) » quand
/// l'interaction est impossible (issue #421).
pub(super) fn reputation_note(view: &PlayerView, catalog: &Catalog) -> ReputationNote {
    match view.reputation_bonus {
        Some(bonus) => ReputationNote {
            text: catalog.format(
                "reputation.note",
                &[
                    // Le bonus suit la valeur de l'Influence : son signe même à zéro.
                    (
                        "bonus",
                        &if bonus == 0 {
                            "+0".to_string()
                        } else {
                            signed(i32::from(bonus))
                        },
                    ),
                    ("reputation", &signed(i32::from(view.reputation.value()))),
                ],
            ),
            tooltip: None,
        },
        None => ReputationNote {
            text: catalog.text("reputation.note_x"),
            tooltip: Some(catalog.text("reputation.blocked")),
        },
    }
}

/// Le bouton « Interagir avec les habitants », quand l'interaction est légale, et la ligne qui
/// nomme le mouvement qu'elle ferait perdre (MKUE p. 6, 6.e).
pub(super) fn interact_button(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> (Option<Button>, Option<String>) {
    let Some(index) = legal_actions
        .iter()
        .position(|action| *action == Action::Interact)
    else {
        return (None, None);
    };
    let button = Button {
        label: catalog.text("interaction.button"),
        command: Command::Play(index),
        shortcut: shortcut_label(Shortcut::Interact, catalog),
    };
    // Issue #95 : l'influence jouée avant reste (variante maison), seul le mouvement se perd.
    let warning = (view.move_points > 0).then(|| {
        catalog.format(
            "interaction.lost_points",
            &[("move", &view.move_points.to_string())],
        )
    });
    (Some(button), warning)
}

/// « Interaction : Village » pendant l'interaction.
pub(super) fn interaction_header(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    let Interaction { site, .. } = view.interaction?;
    let name = feature_name(view, view.figure?, Feature::Site(site), catalog);
    Some(catalog.format("interaction.header", &[("site", &name)]))
}
