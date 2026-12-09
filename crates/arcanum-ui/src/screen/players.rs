//! Spec #192 : les joueurs d'une partie, lus dans la vue : nom affiché, héros, partie à plusieurs.

use arcanum_core::{Hero, PlayerId, PlayerView};
use arcanum_i18n::Catalog;

/// Spec #192 : la partie a plusieurs joueurs humains.
pub(crate) fn several(view: &PlayerView) -> bool {
    view.turn_order.len() > 1
}

/// Spec #192 (L4) : le nom saisi, ou « Joueur n » (sa place) s'il est vide.
pub(crate) fn display_name(view: &PlayerView, player: PlayerId, catalog: &Catalog) -> String {
    let name = player_name(view, player).trim();
    if name.is_empty() {
        catalog.format(
            "player.default_name",
            &[("n", &(usize::from(player.0) + 1).to_string())],
        )
    } else {
        name.to_string()
    }
}

/// Spec #192 : le héros d'un joueur, lu dans la vue (le joueur de la vue ou un autre).
pub(crate) fn hero_of(view: &PlayerView, player: PlayerId) -> Option<Hero> {
    if player == view.player {
        return view.hero;
    }
    view.opponents
        .iter()
        .find(|opponent| opponent.player == player)
        .and_then(|opponent| opponent.hero)
}

/// Spec #192 : le nom saisi d'un joueur, vide s'il n'en a pas.
pub(crate) fn player_name(view: &PlayerView, player: PlayerId) -> &str {
    view.player_names
        .get(usize::from(player.0))
        .map_or("", String::as_str)
}

/// Spec #192 (C15, L3) : « Léa · Arythea » à plusieurs, le héros seul en solo.
pub(crate) fn name_and_hero(
    view: &PlayerView,
    player: PlayerId,
    hero: Hero,
    catalog: &Catalog,
) -> String {
    let hero = catalog.text(hero.label_key());
    if !several(view) {
        return hero;
    }
    catalog.format(
        "player.name_hero",
        &[
            ("name", &display_name(view, player, catalog)),
            ("hero", &hero),
        ],
    )
}

/// Spec #192 (C21, C23) : « Léa (Arythea) ».
pub(crate) fn name_with_hero(view: &PlayerView, player: PlayerId, catalog: &Catalog) -> String {
    let name = display_name(view, player, catalog);
    match hero_of(view, player) {
        Some(hero) => catalog.format(
            "player.name_with_hero",
            &[("name", &name), ("hero", &catalog.text(hero.label_key()))],
        ),
        None => name,
    }
}
