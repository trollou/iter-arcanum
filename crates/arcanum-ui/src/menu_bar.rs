//! Barre de menu (spec 074) : le Menu des commandes de la partie, puis le scénario, la manche,
//! les pioches de tuiles et le message de la dernière sauvegarde. Calculée sans egui.

use arcanum_core::{Attendance, PlayerView, TimeOfDay};
use arcanum_i18n::Catalog;

use crate::screen::scenario_levels_text;
use crate::{Clock, Command, ControlButton, Controls, Icon, IconValue, Shortcut, shortcut_label};

/// Ce que la session sait en plus de la partie : fenêtre de nouvelle partie ouverte (L1) et
/// plein écran (C11).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    pub new_game_open: bool,
    pub fullscreen: bool,
}

/// Une ligne du Menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Entry(MenuEntry),
    Separator,
}

/// Un élément du Menu, sa touche écrite en face du libellé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    /// Sa description seule, en infobulle (raison du grisé comprise).
    pub hint: Option<String>,
    /// « Ctrl+Z », « Début », « F11 ».
    pub shortcut: Option<String>,
    pub enabled: bool,
    /// Plein écran : coché ou non ; `None` pour un élément sans case.
    pub checked: Option<bool>,
    pub command: Command,
}

/// La barre, de gauche à droite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBar {
    /// « Menu ».
    pub title: String,
    pub items: Vec<MenuItem>,
    /// Le nom du scénario seul (C4).
    pub scenario: Option<String>,
    /// « Cités conquises : 1/2 », pour un scénario de conquête (spec 064, C28 ; issue #464).
    pub cities_progress: Option<String>,
    /// Son infobulle : les niveaux des cités, et leur couleur tirée au hasard (spec #438, C19).
    pub cities_tooltip: Option<String>,
    /// Spec #439 (C30) : « Portail : Léa », à la place des cités conquises.
    pub portal: Option<String>,
    /// Son infobulle (C31) : ce qui va se passer, puis les niveaux des cités.
    pub portal_tooltip: Option<String>,
    /// Soleil ou lune (C5).
    pub clock: Clock,
    /// « Manche 1/4 (tour 3) ».
    pub round: String,
    /// La pioche de campagne puis la pioche royaume, ou leurs tuiles écartées (C6, C7).
    pub tile_decks: Vec<IconValue>,
    /// Le message de la dernière sauvegarde ou du dernier chargement (C9).
    pub notice: Option<String>,
    /// Spec #159 : « Mouvement › Action », absent hors d'un tour (tactiques, fin de partie).
    pub turn_progress: Option<TurnProgress>,
}

/// L'état d'une étape du tour (spec #159).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnStepState {
    /// À venir.
    Todo,
    Current,
    Done,
    /// Action impossible ce tour (main de Blessures, annonce de fin de manche).
    Unavailable,
}

/// Une étape du fil : son libellé et son état.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnStep {
    pub label: String,
    pub state: TurnStepState,
}

/// L'avancement du tour (spec #159), lu dans la vue seule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnProgress {
    pub movement: TurnStep,
    pub action: TurnStep,
    /// Spec #252 (C8) : le défenseur d'un combat entre joueurs voit la seule étape « Défense »
    /// au lieu de « Mouvement › Action ».
    pub defense: Option<TurnStep>,
    /// Les deux états, une ligne vide, puis la règle (C12).
    pub tooltip: String,
}

pub fn menu_bar(
    view: &PlayerView,
    controls: &Controls,
    state: MenuState,
    catalog: &Catalog,
) -> MenuBar {
    // Les commandes de la partie, telles que les boutons de `Controls` (C2) ; grisées derrière la
    // fenêtre de nouvelle partie (L1).
    let game_entry = |button: &ControlButton| {
        MenuItem::Entry(MenuEntry {
            label: button.label.clone(),
            hint: Some(button.hint.clone()),
            shortcut: button.shortcut.clone(),
            enabled: button.enabled && !state.new_game_open,
            checked: None,
            command: button.command,
        })
    };
    // Recentrer, Plein écran, Préférences, À propos, Tableau des scores et Quitter : toujours actifs, sans description (C3).
    let window_entry = |key: &str, shortcut: Option<String>, checked, command| {
        MenuItem::Entry(MenuEntry {
            label: catalog.text(key),
            hint: None,
            shortcut,
            enabled: true,
            checked,
            command,
        })
    };
    let items = vec![
        game_entry(&controls.undo),
        MenuItem::Separator,
        game_entry(&controls.save),
        game_entry(&controls.load),
        game_entry(&controls.new_game),
        MenuItem::Separator,
        // La touche Début est lue par la caméra, hors de `KEY_BINDINGS`.
        window_entry(
            "board.recenter",
            Some(catalog.text("shortcut.key.home")),
            None,
            Command::Recenter,
        ),
        window_entry(
            "menu.fullscreen",
            shortcut_label(Shortcut::Fullscreen, catalog),
            Some(state.fullscreen),
            Command::ToggleFullscreen,
        ),
        MenuItem::Separator,
        // Spec 080 : toujours actif, comme Plein écran (C14).
        window_entry(
            "preferences.button",
            shortcut_label(Shortcut::Preferences, catalog),
            None,
            Command::OpenPreferences,
        ),
        // Spec #33 C3 : sans touche, toujours actif comme « Préférences… ».
        window_entry("about.button", None, None, Command::OpenAbout),
        // Spec #74 C18 : sans touche (Q4), toujours actif.
        window_entry("scores.button", None, None, Command::OpenScores),
        MenuItem::Separator,
        window_entry(
            "menu.quit",
            shortcut_label(Shortcut::Quit, catalog),
            None,
            Command::Quit,
        ),
    ];
    // Spec 023 : sans scénario (partie pas commencée), la manche en cours tient lieu de limite.
    let round_limit = view
        .scenario
        .map_or(view.round, |scenario| u32::from(scenario.rounds()));
    MenuBar {
        title: catalog.text("menu.title"),
        items,
        scenario: view
            .scenario
            .map(|scenario| catalog.text(scenario.id().label_key())),
        cities_progress: cities_progress(view, catalog),
        cities_tooltip: cities_tooltip(view, catalog),
        portal: None,
        portal_tooltip: None,
        clock: Clock {
            time_of_day: view.time_of_day,
            tooltip: catalog.text(match view.time_of_day {
                TimeOfDay::Day => "time_of_day.icon.day",
                TimeOfDay::Night => "time_of_day.icon.night",
            }),
        },
        round: {
            // Spec #369, C3 : « (dernier tour) » au lieu du numéro.
            let key = if crate::screen::round_last_turn(view, catalog).is_some() {
                "menu.round_last"
            } else {
                "menu.round"
            };
            let round = catalog.format(
                key,
                &[
                    ("round", &view.round.to_string()),
                    ("limit", &round_limit.to_string()),
                    // Spec 060 : pendant le choix de la tactique, le tour 1 de la manche qui
                    // commence, pas le dernier de la manche finie.
                    (
                        "number",
                        &if view.tactic_choice.is_empty() {
                            view.turn
                        } else {
                            1
                        }
                        .to_string(),
                    ),
                ],
            );
            // Spec 057 : le tour supplémentaire de Distorsion temporelle.
            if view.extra_turn {
                format!("{round} · {}", catalog.text("turn.extra"))
            } else {
                round
            }
        },
        tile_decks: tile_decks(view, catalog),
        notice: controls.notice.clone(),
        turn_progress: turn_progress(view, catalog),
    }
}

/// « Cités conquises : 1/2 », pour un scénario de conquête (spec 064, C28).
fn cities_progress(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    view.conquest.map(|progress| {
        catalog.format(
            "scenario.cities_progress",
            &[
                ("conquered", &progress.conquered.to_string()),
                ("total", &progress.cities.to_string()),
            ],
        )
    })
}

/// Spec #438 (C19) : un niveau par cité, dans l'ordre où elles se révèlent, puis le tirage de leur
/// couleur.
fn cities_tooltip(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    let scenario = view.conquest.and(view.scenario)?;
    let levels = catalog.format(
        "scenario.city_levels",
        &[("levels", &scenario_levels_text(&scenario, catalog))],
    );
    Some(if scenario.random_cities() {
        format!("{levels}\n{}", catalog.text("scenario.random_cities"))
    } else {
        levels
    })
}

/// Vrai si un combat ou une offrande a pris l'action du tour : elle est faite, une fois le combat
/// fini. Lu aussi par « Finir le tour… », mis en avant à ce moment et absent pendant un combat
/// (issue #507).
pub(crate) fn action_used(view: &PlayerView) -> bool {
    view.combat.is_some() || view.adventure.is_some()
}

/// Spec #159 : l'avancement du tour, lu dans la vue seule ; rien hors d'un tour (C11).
fn turn_progress(view: &PlayerView, catalog: &Catalog) -> Option<TurnProgress> {
    if view.game_end.is_some() || !view.tactic_choice.is_empty() {
        return None;
    }
    // Interaction ouverte jusqu'à la fin du tour (Q4), combat pas fini, ou ennemis qui l'attendent
    // (défi, provocation).
    let ongoing = view.interaction.is_some()
        || view.combat.as_ref().is_some_and(|combat| !combat.ended)
        || (view.combat.is_none() && !view.enemies_to_fight.is_empty());
    let finished = action_used(view);
    let (action, action_key) = if ongoing {
        (TurnStepState::Current, "turn_progress.action_current")
    } else if finished {
        (TurnStepState::Done, "turn_progress.action_done")
    } else if view.turn_action_taken {
        (
            TurnStepState::Unavailable,
            "turn_progress.action_unavailable",
        )
    } else {
        (TurnStepState::Todo, "turn_progress.action_todo")
    };
    // Une carte ou une unité peut encore donner du mouvement : en cours même à zéro point.
    let (movement, movement_key) = if view.movement_ended || ongoing || finished {
        (TurnStepState::Done, "turn_progress.movement_done")
    } else {
        (TurnStepState::Current, "turn_progress.movement_current")
    };
    if let Some((defense, tooltip)) = defense_step(view, catalog) {
        return Some(TurnProgress {
            movement: TurnStep {
                label: catalog.text("turn_progress.movement"),
                state: TurnStepState::Done,
            },
            action: TurnStep {
                label: catalog.text("turn_progress.action"),
                state: TurnStepState::Current,
            },
            defense: Some(defense),
            tooltip,
        });
    }
    Some(TurnProgress {
        movement: TurnStep {
            label: catalog.text("turn_progress.movement"),
            state: movement,
        },
        action: TurnStep {
            label: catalog.text("turn_progress.action"),
            state: action,
        },
        defense: None,
        tooltip: format!(
            "{}\n{}\n\n{}",
            catalog.text(movement_key),
            catalog.text(action_key),
            catalog.text("turn_progress.rule")
        ),
    })
}

/// Spec #252 (C8) : l'étape « Défense » du défenseur d'un combat entre joueurs, la défense
/// choisie, pendant le combat et, en défense complète, jusqu'à sa fin de tour (MKUE p. 12, 3.a).
fn defense_step(view: &PlayerView, catalog: &Catalog) -> Option<(TurnStep, String)> {
    let duel = view.duel.as_ref()?;
    let attendance = duel.attendance?;
    let full = attendance == Attendance::Full;
    if duel.defender != view.player || (duel.outcome.is_some() && !full) {
        return None;
    }
    let tooltip = catalog.format(
        if full {
            "turn_progress.defense_full_tip"
        } else {
            "turn_progress.defense_partial_tip"
        },
        &[(
            "name",
            &crate::screen::display_name(view, duel.aggressor, catalog),
        )],
    );
    let step = TurnStep {
        label: catalog.text("turn_progress.defense"),
        state: TurnStepState::Current,
    };
    Some((step, tooltip))
}

/// Les deux pioches ; vides toutes deux, les tuiles écartées encore révélables (spec 015, C7).
fn tile_decks(view: &PlayerView, catalog: &Catalog) -> Vec<IconValue> {
    let empty = view.tile_deck.countryside + view.tile_deck.core == 0;
    let (counts, keys) = if empty {
        (
            view.removed_tiles,
            ["menu.tiles.countryside_removed", "menu.tiles.core_removed"],
        )
    } else {
        (
            view.tile_deck,
            ["menu.tiles.countryside", "menu.tiles.core"],
        )
    };
    [
        (Icon::TileCountryside, counts.countryside, keys[0]),
        (Icon::TileCore, counts.core, keys[1]),
    ]
    .into_iter()
    .map(|(icon, count, key)| {
        let count = count.to_string();
        IconValue {
            icon,
            tooltip: catalog.format(key, &[("count", &count)]),
            value: count,
            rule: None,
        }
    })
    .collect()
}
