//! Spec #439 (MKUE p. 22, *One to Return*) : ce que l'écran dit du portail qui se ferme : la barre de
//! menu, le bandeau, la fin de chaque joueur.

use arcanum_core::{Hex, PlayerId, PlayerView, PortalState, Standings};
use arcanum_i18n::Catalog;
use arcanum_persistance::scores::PortalPlace;

use super::{
    display_name, eliminated_players, is_eliminated, name_with_hero, scenario_cities_text,
};

/// Le portail s'est fermé à la fin du premier Jour.
pub(crate) fn portal_closed(view: &PlayerView) -> bool {
    matches!(
        view.portal(),
        Some(PortalState::Free | PortalState::Held(_))
    )
}

/// C30 et C31 : « Portail : Léa », et son infobulle : ce qui va se passer, puis les niveaux des cités.
pub(crate) fn portal_indicator(view: &PlayerView, catalog: &Catalog) -> Option<(String, String)> {
    let portal = view.portal()?;
    let scenario = view.scenario?;
    let (text, help) = match portal {
        PortalState::Open => (
            catalog.text("scenario.portal_open"),
            "scenario.portal_open_help",
        ),
        PortalState::Free => (
            catalog.text("scenario.portal_free"),
            "scenario.portal_closed_help",
        ),
        PortalState::Held(player) => (
            catalog.format(
                "scenario.portal_held",
                &[("player", &display_name(view, player, catalog))],
            ),
            "scenario.portal_closed_help",
        ),
    };
    let tooltip = format!(
        "{}\n{}",
        catalog.text(help),
        scenario_cities_text(&scenario, catalog)
    );
    Some((text, tooltip))
}

/// C32, C33 et C35 : la première manche, quitter le portail ; la deuxième, qui n'en est pas sorti ; la
/// dernière, y être. Un joueur éliminé n'a plus rien à y faire.
pub(super) fn portal_note(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    let portal = view.portal().filter(|_| view.game_end.is_none())?;
    let scenario = view.scenario?;
    if portal == PortalState::Open {
        return (view.figure == Some(Hex::ORIGIN)).then(|| catalog.text("scenario.portal_warning"));
    }
    if view.round == 2 {
        let out: Vec<String> = eliminated_players(view)
            .map(|player| display_name(view, player, catalog))
            .collect();
        return (!out.is_empty())
            .then(|| catalog.format("scenario.portal_out", &[("players", &out.join(", "))]));
    }
    (view.round == u32::from(scenario.rounds()) && !view.eliminated).then(|| {
        catalog.text(if portal == PortalState::Held(view.player) {
            "scenario.portal_keep"
        } else {
            "scenario.portal_goal"
        })
    })
}

/// C37 et C39 : où ce joueur a fini la partie.
pub(crate) fn portal_place(
    view: &PlayerView,
    standings: &Standings,
    player: PlayerId,
) -> PortalPlace {
    if is_eliminated(view, player) {
        PortalPlace::Eliminated
    } else if standings.winners.contains(&player) {
        PortalPlace::OnPortal
    } else {
        PortalPlace::Away
    }
}

/// C37 : « Léa (Arythea) : sur le portail ».
pub(super) fn place_line(name: &str, place: PortalPlace, catalog: &Catalog) -> String {
    catalog.format(
        match place {
            PortalPlace::OnPortal => "score.on_portal",
            PortalPlace::Away => "score.off_portal",
            PortalPlace::Eliminated => "score.eliminated",
        },
        &[("player", name)],
    )
}

/// C37 : une ligne par joueur, le vainqueur d'abord, les éliminés à la fin.
pub(super) fn place_lines(
    view: &PlayerView,
    standings: &Standings,
    catalog: &Catalog,
) -> Vec<String> {
    let mut places: Vec<_> = standings
        .players
        .iter()
        .map(|standing| {
            (
                portal_place(view, standings, standing.player),
                standing.player,
            )
        })
        .collect();
    places.sort();
    places
        .into_iter()
        .map(|(place, player)| place_line(&name_with_hero(view, player, catalog), place, catalog))
        .collect()
}
