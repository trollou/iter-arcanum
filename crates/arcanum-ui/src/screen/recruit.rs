//! Unités recrutables d'un lieu, sans y être (spec #355) : pastilles du plateau et liste.

use std::collections::BTreeMap;

use arcanum_core::{Action, Hex, PlayerView, UnitCard};
use arcanum_i18n::Catalog;

use super::{
    Button, Command, RecruitLine, RecruitPlace, ScreenMode, Shortcut, offers::unit_card,
    shortcut_label, sites::feature_name, skills::choosing_skill_space, spells::choosing_cast_space,
};
use crate::{Icon, IconValue};

/// Les lieux qui ont une pastille, et leurs unités. Rien pendant un combat ni pendant le choix d'une
/// arrivée, où elle prendrait le clic d'une case (C12) ; ni sur le lieu de l'interaction en cours,
/// dont le menu dit déjà tout (C13).
pub(crate) fn marked_places(
    view: &PlayerView,
    legal_actions: &[Action],
    mode: &ScreenMode,
) -> BTreeMap<Hex, Vec<UnitCard>> {
    if view.combat.is_some()
        || view.duel.is_some()
        || choosing_cast_space(legal_actions, mode)
        || choosing_skill_space(legal_actions, mode)
    {
        return BTreeMap::new();
    }
    let mut places = arcanum_core::recruit_places(view);
    if view.interaction.is_some()
        && let Some(here) = view.figure
    {
        places.remove(&here);
        // Spec #502 : les deux cases d'une Mégapole.
        if let Some((home, city)) = view.city_of(here) {
            places.retain(|&hex, _| !city.hexes(home).any(|half| half == hex));
        }
    }
    places
}

/// Les pastilles et leur liste, telles que l'écran les montre.
pub(super) fn recruit_places(
    view: &PlayerView,
    legal_actions: &[Action],
    mode: &ScreenMode,
    catalog: &Catalog,
) -> Vec<RecruitPlace> {
    marked_places(view, legal_actions, mode)
        .into_iter()
        .filter_map(|(hex, units)| {
            let feature = view.map.space(hex)?.feature?;
            Some(recruit_place(
                hex,
                &feature_name(view, hex, feature, catalog),
                units,
                catalog,
            ))
        })
        .collect()
}

fn recruit_place(hex: Hex, site: &str, units: Vec<UnitCard>, catalog: &Catalog) -> RecruitPlace {
    let tooltip = if units.is_empty() {
        vec![catalog.text("board.recruit.none")]
    } else {
        vec![
            catalog.format(
                "board.recruit.count",
                &[("count", &units.len().to_string())],
            ),
            catalog.text("board.recruit.click"),
        ]
    };
    RecruitPlace {
        hex,
        title: catalog.format("board.recruit.title", &[("site", site)]),
        tooltip,
        units: units
            .into_iter()
            .map(|unit| recruit_line(unit, catalog))
            .collect(),
        close: Button {
            label: catalog.text("offers.close"),
            command: Command::CloseRecruitPlace,
            shortcut: shortcut_label(Shortcut::Cancel, catalog),
        },
    }
}

/// D3 : le coût imprimé, sans Réputation ni réduction.
fn recruit_line(unit: UnitCard, catalog: &Catalog) -> RecruitLine {
    RecruitLine {
        name: catalog.text(unit.unit.label_key()),
        cost: IconValue {
            icon: Icon::Influence,
            value: unit.unit.definition().influence.to_string(),
            tooltip: catalog.text("icon.influence"),
            rule: None,
        },
        card: unit_card(unit, catalog),
    }
}
