//! Spec #192 : les joueurs d'une partie, lus dans la vue : nom affiché, héros, partie à plusieurs.

use arcanum_core::{AiLevel, Hero, PlayerId, PlayerView, SeatKind};
use arcanum_i18n::Catalog;

/// Spec #192 : la partie a plusieurs joueurs, éliminés compris (spec #439).
pub(crate) fn several(view: &PlayerView) -> bool {
    !view.opponents.is_empty()
}

/// Spec #439 : les joueurs éliminés, dans l'ordre des sièges : le même sur l'écran de chacun.
pub(crate) fn eliminated_players(view: &PlayerView) -> impl Iterator<Item = PlayerId> {
    (0u8..)
        .map(PlayerId)
        .take(view.opponents.len() + 1)
        .filter(|&player| is_eliminated(view, player))
}

/// Spec #439 : ce joueur a été éliminé à la fermeture du portail.
pub(crate) fn is_eliminated(view: &PlayerView, player: PlayerId) -> bool {
    if player == view.player {
        view.eliminated
    } else {
        view.opponents
            .iter()
            .any(|other| other.player == player && other.eliminated)
    }
}

/// Spec #200 : le niveau du joueur, s'il est un ordinateur.
pub(crate) fn ai_level(view: &PlayerView, player: PlayerId) -> Option<AiLevel> {
    match view.seats.get(usize::from(player.0)) {
        Some(SeatKind::Ai(level)) => Some(*level),
        _ => None,
    }
}

/// Spec #192 (L4) : le nom saisi, ou « Joueur n » (sa place) s'il est vide ; spec #200 (C25) :
/// « Ordinateur n » pour un ordinateur.
pub(crate) fn display_name(view: &PlayerView, player: PlayerId, catalog: &Catalog) -> String {
    let name = player_name(view, player).trim();
    if name.is_empty() {
        let key = if ai_level(view, player).is_some() {
            "player.default_ai_name"
        } else {
            "player.default_name"
        };
        catalog.format(key, &[("n", &(usize::from(player.0) + 1).to_string())])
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
