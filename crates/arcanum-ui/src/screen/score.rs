//! Fin de partie de « Première reconnaissance » (spec 063) : lignes du dernier tour et fenêtre de
//! fin avec le décompte final.

use arcanum_core::{
    Achievement, ConquestLine, ConquestScore, FinalScore, GameEndReason, PlayerStanding,
    PlayerView, ScenarioEnd, Standings, TeamScore,
};
use arcanum_i18n::Catalog;

use super::{Button, Command, portal::place_lines};

/// Fenêtre de fin : la raison, les sept lignes du décompte, le total, déjà traduits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreWindow {
    pub title: String,
    pub reason: String,
    /// « Mission accomplie ! » ou « Mission échouée… », en gras sous la raison (spec 064).
    pub outcome: Option<String>,
    /// Gloire, puis les six Hauts Faits dans l'ordre de la carte de score, même à 0 (Q3) ; où chaque
    /// joueur a fini Un seul reviendra (spec #439, C37), sans total ni phrase sur les titres.
    pub lines: Vec<String>,
    pub total: String,
    pub no_titles: String,
    /// Spec #192 (C23) : « Victoire de Léa (Arythea) » ou « Victoire partagée : … », à plusieurs ;
    /// « Personne sur le portail… » (spec #439, C38).
    pub winner: Option<String>,
    /// Spec #192 (C23) : le tableau du décompte, une colonne par joueur, à plusieurs.
    pub table: Option<ScoreTable>,
    /// « Voir le plateau » : ferme la fenêtre.
    pub close: Button,
    /// « Nouvelle partie… » : ouvre la fenêtre de nouvelle partie (spec 065).
    pub new_game: Button,
    /// « Tableau des scores… », à côté de « Nouvelle partie… » (spec #74, C18).
    pub scores: Button,
}

/// Spec #192 (C23) : le décompte de chaque joueur, dans l'ordre des places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreTable {
    /// « Léa (Arythea) », une par colonne.
    pub columns: Vec<String>,
    /// Gloire, les six Hauts Faits, puis le total.
    pub rows: Vec<ScoreTableRow>,
}

/// Une ligne du tableau : son titre et une case par joueur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreTableRow {
    pub label: String,
    /// « 3 », ou « 3 (titre +3) ».
    pub cells: Vec<String>,
}

/// Bandeau du tour de la révélation : « Cité révélée : après ce tour, encore un dernier tour. »
/// Après la conquête de la dernière cité (spec 064) : « Toutes les cités sont conquises… ».
pub(super) fn last_turn_next(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    let conquest = view
        .scenario
        .is_some_and(|scenario| scenario.end() == ScenarioEnd::AllCitiesConquered);
    (view.last_turn_to_come && view.game_end.is_none()).then(|| {
        catalog.text(if conquest {
            "scenario.last_turn_next_conquest"
        } else {
            "scenario.last_turn_next"
        })
    })
}

/// « Dernier tour de la partie » : à plusieurs, celui qui n'a pas annoncé n'a pas vu l'annonce,
/// faite pendant le tour d'un autre (issue #470). En solo, l'annonce du tour d'avant suffit.
pub(super) fn game_last_turn(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    // `on_last_turn` est toujours faux en solo.
    (view.on_last_turn && view.game_end.is_none()).then(|| catalog.text("scenario.last_turn"))
}

/// Les cinq lignes de conquête du décompte (spec 064), dans l'ordre de `ConquestLine::ALL`.
pub(super) fn conquest_lines(conquest: &ConquestScore, catalog: &Catalog) -> Vec<String> {
    conquest
        .lines()
        .into_iter()
        .map(|line| {
            let points = conquest.points(line).to_string();
            let (key, count) = match line {
                ConquestLine::Cities => ("score.cities", Some(("count", conquest.conquered))),
                ConquestLine::AllCities => ("score.all_cities", None),
                ConquestLine::EveryoneLeader => ("score.everyone_leader", None),
                ConquestLine::UnplayedRounds => (
                    "score.unplayed_rounds",
                    Some(("rounds", conquest.unplayed_rounds)),
                ),
                ConquestLine::DummyDeck => {
                    ("score.dummy_deck", Some(("cards", conquest.dummy_deck)))
                }
                ConquestLine::RoundNotAnnounced => ("score.round_not_announced", None),
            };
            let count = count.map(|(name, value)| (name, value.to_string()));
            let mut params = vec![("points", points.as_str())];
            params.extend(count.as_ref().map(|(name, value)| (*name, value.as_str())));
            catalog.format(key, &params)
        })
        .collect()
}

/// Message de fin du panneau latéral, d'après la raison de la fin de partie.
pub(super) fn end_message(reason: GameEndReason, catalog: &Catalog) -> String {
    match reason {
        GameEndReason::LastRound => catalog.text("game.last_round"),
        GameEndReason::EveryoneEliminated => catalog.text("game.everyone_eliminated"),
        GameEndReason::CityRevealed | GameEndReason::AllCitiesConquered => {
            catalog.text("game.finished")
        }
    }
}

/// Les lignes du décompte : gloire, les six Hauts Faits, puis les lignes de conquête s'il y en a.
/// Reprises par le détail du tableau des scores (spec #307, C10 à C12).
pub(super) fn score_lines(score: &FinalScore, catalog: &Catalog) -> Vec<String> {
    let points = |achievement| score.points(achievement).to_string();
    std::iter::once(catalog.format("score.fame", &[("fame", &score.fame.to_string())]))
        .chain(Achievement::ALL.into_iter().map(|achievement| {
            let key = match achievement {
                Achievement::Knowledge => "score.knowledge",
                Achievement::Loot => "score.loot",
                Achievement::Leader => "score.leader",
                Achievement::Conqueror => "score.conqueror",
                Achievement::Adventurer => "score.adventurer",
                Achievement::Beating => "score.beating",
            };
            catalog.format(
                key,
                &[
                    ("points", &points(achievement)),
                    ("crystals", &score.crystals.to_string()),
                    ("wounds", &score.wounds.to_string()),
                    ("artifacts", &score.artifacts.to_string()),
                    ("shields", &score.shields.to_string()),
                ],
            )
        }))
        .chain(
            score
                .conquest
                .iter()
                .flat_map(|conquest| conquest_lines(conquest, catalog)),
        )
        .collect()
}

/// La fenêtre de fin, quand la partie est terminée et que le scénario a un décompte.
pub(super) fn score_window(view: &PlayerView, catalog: &Catalog) -> Option<ScoreWindow> {
    // Spec #198 (C38) : en coopération, le score d'équipe.
    if let (Some(standings), Some(reason)) = (&view.final_scores, view.game_end)
        && let (Some(team), Some(first)) = (&standings.team, standings.players.first())
    {
        return Some(team_window(
            view,
            standings,
            team,
            first.score,
            reason,
            catalog,
        ));
    }
    // Spec #439 (C37) : pas de points, où chacun a fini.
    if view.portal().is_some()
        && let (Some(standings), Some(reason)) = (&view.final_scores, view.game_end)
        && let Some(first) = standings.players.first()
    {
        return Some(ScoreWindow {
            winner: Some(if standings.winners.is_empty() {
                catalog.text("score.no_portal_winner")
            } else {
                winner_line(view, standings, catalog)
            }),
            lines: place_lines(view, standings, catalog),
            total: String::new(),
            no_titles: String::new(),
            ..solo_window(first.score, reason, catalog)
        });
    }
    // Spec #192 (C23) : à plusieurs, le vainqueur et le tableau de chacun.
    if super::several(view)
        && let (Some(standings), Some(reason)) = (&view.final_scores, view.game_end)
        && let Some(first) = standings.players.first()
    {
        return Some(ScoreWindow {
            winner: Some(winner_line(view, standings, catalog)),
            table: Some(score_table(view, standings, catalog)),
            lines: Vec::new(),
            total: String::new(),
            // Spec #193 (C28) : l'issue de la mission, au-dessus du tableau.
            outcome: standings
                .all_cities_conquered
                .map(|all| outcome_text(all, catalog)),
            ..solo_window(first.score, reason, catalog)
        });
    }
    let score = view.final_score?;
    let reason = view.game_end?;
    Some(solo_window(score, reason, catalog))
}

/// Spec #198 (C38 ; MKUE p. 20, *Scoring*) : une colonne par joueur et la colonne Équipe (la
/// valeur retenue et son joueur) pour la Gloire et les Hauts Faits ; dessous, la Gloire de base,
/// les lignes de conquête et le total d'équipe ; l'issue de la mission, sans vainqueur.
fn team_window(
    view: &PlayerView,
    standings: &Standings,
    team: &TeamScore,
    first: FinalScore,
    reason: GameEndReason,
    catalog: &Catalog,
) -> ScoreWindow {
    let name = |player| super::display_name(view, player, catalog);
    let best = |points: i64, player| {
        catalog.format(
            "score.team_best",
            &[("points", &points.to_string()), ("player", &name(player))],
        )
    };
    let labels = score_lines(&first, catalog);
    let mut rows = vec![ScoreTableRow {
        label: labels
            .first()
            .map(|line| row_label(line))
            .unwrap_or_default(),
        cells: standings
            .players
            .iter()
            .map(|standing| standing.score.fame.to_string())
            .chain([best(i64::from(team.base_fame), team.base_player)])
            .collect(),
    }];
    rows.extend(
        team.achievements
            .iter()
            .zip(labels.iter().skip(1))
            .map(|(retained, label)| ScoreTableRow {
                label: row_label(label),
                cells: standings
                    .players
                    .iter()
                    .map(|standing| standing.score.points(retained.achievement).to_string())
                    .chain([best(retained.points, retained.player)])
                    .collect(),
            }),
    );
    let mut columns: Vec<String> = standings
        .players
        .iter()
        .map(|standing| super::name_with_hero(view, standing.player, catalog))
        .collect();
    columns.push(catalog.text("score.team"));
    let lines = std::iter::once(catalog.format(
        "score.team_fame",
        &[
            ("player", &name(team.base_player)),
            ("points", &team.base_fame.to_string()),
        ],
    ))
    .chain(conquest_lines(&team.conquest, catalog))
    .collect();
    ScoreWindow {
        outcome: Some(catalog.text(if team.success {
            "score.outcome.team_success"
        } else {
            "score.outcome.failure"
        })),
        lines,
        total: catalog.format("score.total", &[("score", &team.total.to_string())]),
        no_titles: catalog.text("score.no_titles_team"),
        winner: None,
        table: Some(ScoreTable { columns, rows }),
        ..solo_window(first, reason, catalog)
    }
}

/// Spec #192 (C23) : « Victoire de Léa (Arythea) », ou « Victoire partagée : … » à égalité.
fn winner_line(view: &PlayerView, standings: &Standings, catalog: &Catalog) -> String {
    let names: Vec<String> = standings
        .winners
        .iter()
        .map(|&player| super::name_with_hero(view, player, catalog))
        .collect();
    match names.as_slice() {
        [one] => catalog.format("score.winner", &[("player", one)]),
        _ => catalog.format("score.shared_victory", &[("players", &names.join(", "))]),
    }
}

/// Le titre d'une ligne du décompte : son libellé sans ses parenthèses de compte ni ses points
/// (« Le Collectionneur (…) : {points} » donne « Le Collectionneur »).
pub(super) fn row_label(line: &str) -> String {
    line.split(['(', ':'])
        .next()
        .unwrap_or(line)
        .trim()
        .to_string()
}

/// Spec #192 (C23) : une colonne par joueur dans l'ordre des places (à égalité, l'ordre du tour) ;
/// Gloire, les six Hauts Faits avec leur titre (MKUE p. 15), puis le total (MKUE p. 18).
fn score_table(view: &PlayerView, standings: &Standings, catalog: &Catalog) -> ScoreTable {
    let mut players: Vec<&PlayerStanding> = standings.players.iter().collect();
    players.sort_by_key(|standing| std::cmp::Reverse(standing.total));
    // Les libellés seuls servent : les points de n'importe quel joueur conviennent.
    let labels = players
        .first()
        .map(|standing| score_lines(&standing.score, catalog))
        .unwrap_or_default();
    let mut rows = vec![ScoreTableRow {
        label: labels
            .first()
            .map(|line| row_label(line))
            .unwrap_or_default(),
        cells: players
            .iter()
            .map(|standing| standing.score.fame.to_string())
            .collect(),
    }];
    rows.extend(Achievement::ALL.into_iter().zip(labels.iter().skip(1)).map(
        |(achievement, label)| {
            ScoreTableRow {
                label: row_label(label),
                cells: players
                    .iter()
                    .map(|standing| achievement_cell(standing, achievement, catalog))
                    .collect(),
            }
        },
    ));
    // Spec #193 (C28) : les points de cités sous les Hauts Faits, dans une conquête à plusieurs.
    if players
        .iter()
        .any(|standing| standing.score.cities.is_some())
    {
        rows.push(ScoreTableRow {
            label: row_label(&catalog.text("score.city_points")),
            cells: players
                .iter()
                .map(|standing| city_cell(standing, catalog))
                .collect(),
        });
    }
    rows.push(ScoreTableRow {
        label: row_label(&catalog.text("score.total")),
        cells: players
            .iter()
            .map(|standing| standing.total.to_string())
            .collect(),
    });
    ScoreTable {
        columns: players
            .iter()
            .map(|standing| super::name_with_hero(view, standing.player, catalog))
            .collect(),
        rows,
    }
}

/// « +3 » ou « −3 », le bonus d'un titre.
pub(super) fn signed(bonus: i64) -> String {
    if bonus > 0 {
        format!("+{bonus}")
    } else {
        format!("\u{2212}{}", bonus.unsigned_abs())
    }
}

/// « 14 », ou « 14 (titre +5) » avec un titre.
fn with_title(points: &str, bonus: Option<i64>, catalog: &Catalog) -> String {
    match bonus {
        Some(bonus) => catalog.format(
            "score.title_bonus",
            &[("points", points), ("bonus", &signed(bonus))],
        ),
        None => points.to_string(),
    }
}

/// Spec #193 (C28) : « Seigneur de 2, contributeur de 0 : 14 (titre +5) », le libellé de la ligne
/// sans son titre « Cités » ni les parenthèses de son détail.
fn city_cell(standing: &PlayerStanding, catalog: &Catalog) -> String {
    let cities = standing.score.cities.unwrap_or_default();
    let points = with_title(&cities.points().to_string(), standing.city_title, catalog);
    let line = catalog.format(
        "score.city_points",
        &[
            ("leader", &cities.leader.to_string()),
            ("contributor", &cities.contributor.to_string()),
            ("points", &points),
        ],
    );
    let detail = line.split_once('(').map_or(line.as_str(), |(_, rest)| rest);
    detail.replacen(')', "", 1)
}

/// « 3 », ou « 3 (titre +3) » quand le joueur a le titre de ce Haut Fait.
fn achievement_cell(
    standing: &PlayerStanding,
    achievement: Achievement,
    catalog: &Catalog,
) -> String {
    let bonus = standing
        .titles
        .iter()
        .find(|(title, _)| *title == achievement)
        .map(|(_, bonus)| *bonus);
    with_title(
        &standing.score.points(achievement).to_string(),
        bonus,
        catalog,
    )
}

/// « Mission accomplie ! » ou « Mission échouée… » (spec 064).
fn outcome_text(all_conquered: bool, catalog: &Catalog) -> String {
    catalog.text(if all_conquered {
        "score.outcome.success"
    } else {
        "score.outcome.failure"
    })
}

/// La fenêtre de fin du solo (spec 063).
fn solo_window(score: FinalScore, reason: GameEndReason, catalog: &Catalog) -> ScoreWindow {
    let lines = score_lines(&score, catalog);
    ScoreWindow {
        title: catalog.text("score.title"),
        reason: catalog.text(match reason {
            GameEndReason::CityRevealed => "score.reason.city_revealed",
            GameEndReason::LastRound => "score.reason.last_round",
            GameEndReason::EveryoneEliminated => "score.reason.everyone_eliminated",
            GameEndReason::AllCitiesConquered => "score.reason.all_cities_conquered",
        }),
        outcome: score
            .conquest
            .map(|conquest| outcome_text(conquest.all_conquered, catalog)),
        lines,
        total: catalog.format("score.total", &[("score", &score.total().to_string())]),
        // « Variante solo » ne convient pas à Conquête en solitaire, qui n'en est pas une.
        no_titles: catalog.text(if score.conquest.is_some() {
            "score.no_titles_solo"
        } else {
            "score.no_titles"
        }),
        winner: None,
        table: None,
        close: Button {
            label: catalog.text("score.show_board"),
            command: Command::CloseScore,
            // Spec 071, C23 : Échap ferme la fenêtre de fin.
            shortcut: crate::shortcut_label(crate::Shortcut::Cancel, catalog),
        },
        new_game: Button {
            label: catalog.text("new_game.button"),
            command: Command::OpenNewGame,
            shortcut: None,
        },
        scores: super::scores_button(catalog),
    }
}

/// Bouton « Score final » du panneau, quand la fenêtre de fin est fermée.
pub(crate) fn reopen_score_button(catalog: &Catalog) -> Button {
    Button {
        label: catalog.text("score.reopen"),
        command: Command::ReopenScore,
        shortcut: None,
    }
}
