//! Tableau des scores (spec #74) : la fenêtre calculée depuis le fichier des scores, son tri et
//! ses filtres. Rien ici n'écrit le fichier : la session l'inscrit à la fin de la partie.

use std::path::Path;

use arcanum_core::{Hero, ScenarioId};
use arcanum_i18n::Catalog;
use arcanum_persistance::scores::{Outcome, ScoreRecord, ScoreRecordPlayer, ScoreTable, load};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use super::score_detail::{
    ScoreDetail, by_rank, detail, has_points, shown_name, team_won, winners,
};
use super::{Button, Command};
use crate::display_date;
use crate::new_game::ai_level_key;

/// Les colonnes du tableau, dans l'ordre affiché (C19).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScoreColumn {
    Date,
    Scenario,
    Players,
    Result,
    Winner,
    Score,
    Duration,
}

impl ScoreColumn {
    pub const ALL: [ScoreColumn; 7] = [
        ScoreColumn::Date,
        ScoreColumn::Scenario,
        ScoreColumn::Players,
        ScoreColumn::Result,
        ScoreColumn::Winner,
        ScoreColumn::Score,
        ScoreColumn::Duration,
    ];

    fn index(self) -> usize {
        self as usize
    }
}

/// La fenêtre du tableau des scores, déjà traduite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoresWindow {
    /// « Tableau des scores ».
    pub title: String,
    /// Une colonne par `ScoreColumn::ALL`, dans cet ordre.
    pub columns: Vec<ScoreHeader>,
    /// Les lignes qui passent les filtres, triées.
    pub rows: Vec<ScoreRow>,
    /// À la place du tableau : aucune partie, aucune ligne filtrée, ou fichier illisible (C24, L2).
    pub message: Option<String>,
    /// « Fermer » (Échap, C25).
    pub close: Button,
}

/// L'en-tête d'une colonne : son libellé, « ⏶ » ou « ⏷ » si elle est triée (C22 ; « ▲ » et « ▼ »
/// manquent aux polices d'egui), et son filtre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreHeader {
    pub column: ScoreColumn,
    pub label: String,
    /// Le clic sur l'en-tête.
    pub sort: Command,
    /// Les choix de la liste déroulante : « Tous » (ou « Toutes ») d'abord (C23).
    pub filter_options: Vec<String>,
    /// La place du choix en cours dans `filter_options`.
    pub filter_selected: usize,
}

impl ScoreHeader {
    /// La commande du choix n° `option` de la liste déroulante.
    pub fn filter_command(&self, option: usize) -> Command {
        Command::FilterScores(self.column, option.checked_sub(1))
    }
}

/// Une ligne : une partie (spec #307).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreRow {
    /// Le texte des cellules, dans l'ordre des colonnes (C20).
    pub cells: Vec<String>,
    /// Le clic sur la ligne : la déplier ou la replier.
    pub toggle: Command,
    /// Le détail, si la ligne est dépliée (spec #307).
    pub detail: Option<ScoreDetail>,
}

/// Qui a gagné une partie (spec #307, C15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WinnerKind {
    Human,
    Computer,
    Team,
    Nobody,
}

/// Une valeur de filtre : un identifiant, jamais un texte traduit (L3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FilterKey {
    Scenario(ScenarioId),
    OnePlayer,
    SeveralPlayers,
    WithAi,
    /// Joué par un humain.
    Hero(Hero),
    Winner(WinnerKind),
    Result(Option<Outcome>),
    /// Date : depuis tant de jours ; `None` = cette année.
    Since(Option<i64>),
    /// Score ou durée (en heures) au moins égal.
    AtLeast(u64),
}

/// Le tableau tel que la session le tient : le fichier lu, l'ouverture, le tri et les filtres, qui
/// repartent des valeurs par défaut à chaque lancement.
#[derive(Clone, Debug)]
pub(crate) struct ScoresBrowser {
    open: bool,
    /// Le fichier lu à l'ouverture ; `Err` s'il est illisible (L2).
    table: Result<ScoreTable, ()>,
    sort: ScoreColumn,
    ascending: bool,
    filters: [Option<FilterKey>; 7],
    /// La partie dépliée : son numéro dans le fichier lu (spec #307, D3).
    unfolded: Option<usize>,
}

impl Default for ScoresBrowser {
    fn default() -> Self {
        Self {
            open: false,
            table: Ok(ScoreTable::default()),
            // C19 : par date décroissante.
            sort: ScoreColumn::Date,
            ascending: false,
            filters: [None; 7],
            unfolded: None,
        }
    }
}

impl ScoresBrowser {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Ouvre la fenêtre (la ferme si elle l'est), en lisant le fichier.
    pub(crate) fn toggle(&mut self, path: Option<&Path>) {
        self.open = !self.open;
        if self.open {
            self.unfolded = None;
            self.reload(path);
        }
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    /// Relit le fichier : sans dossier des scores, le tableau est vide ; illisible, la fenêtre le
    /// dit (L2) et le fichier reste tel quel.
    pub(crate) fn reload(&mut self, path: Option<&Path>) {
        self.table = match path.map(load) {
            None => Ok(ScoreTable::default()),
            Some(Ok(table)) => Ok(table),
            Some(Err(error)) => {
                log::error!("tableau des scores illisible : {error}");
                Err(())
            }
        };
    }

    /// Spec #307 (C9) : déplie la partie n° `game` du fichier lu, ou la replie.
    pub(crate) fn toggle_detail(&mut self, game: usize) {
        if game < self.games().len() {
            self.unfolded = (self.unfolded != Some(game)).then_some(game);
        }
    }

    /// C22 : croissant au premier clic, puis inversé sur la colonne déjà triée.
    pub(crate) fn sort_by(&mut self, column: ScoreColumn) {
        if self.sort == column {
            self.ascending = !self.ascending;
        } else {
            self.sort = column;
            self.ascending = true;
        }
    }

    /// C23 : la valeur n° `choice` de la liste de la colonne, `None` pour toutes.
    pub(crate) fn filter(&mut self, column: ScoreColumn, choice: Option<usize>) {
        let keys = self.filter_keys(column);
        self.filters[column.index()] = choice.and_then(|i| keys.get(i).copied());
    }

    fn games(&self) -> &[ScoreRecord] {
        self.table.as_ref().map_or(&[], |table| &table.games)
    }

    /// Les parties qui ont une ligne, avec leur numéro dans le fichier : au moins un joueur (spec
    /// #307, L3).
    fn shown_games(&self) -> impl Iterator<Item = (usize, &ScoreRecord)> {
        self.games()
            .iter()
            .enumerate()
            .filter(|(_, game)| !game.players.is_empty())
    }

    /// Les valeurs de la liste d'une colonne, sans « Tous » : présentes dans le tableau, dans
    /// l'ordre des identifiants (le même dans toutes les langues), ou périodes et seuils fixes.
    fn filter_keys(&self, column: ScoreColumn) -> Vec<FilterKey> {
        let present = |all: Vec<FilterKey>| -> Vec<FilterKey> {
            all.into_iter()
                .filter(|key| {
                    self.shown_games()
                        .any(|(_, game)| key.matches(column, game, None))
                })
                .collect()
        };
        match column {
            ScoreColumn::Date => vec![
                FilterKey::Since(Some(7)),
                FilterKey::Since(Some(30)),
                FilterKey::Since(None),
            ],
            ScoreColumn::Scenario => present(ScenarioId::ALL.map(FilterKey::Scenario).to_vec()),
            ScoreColumn::Players => present(
                [
                    FilterKey::OnePlayer,
                    FilterKey::SeveralPlayers,
                    FilterKey::WithAi,
                ]
                .into_iter()
                .chain(Hero::ALL.map(FilterKey::Hero))
                .collect(),
            ),
            ScoreColumn::Winner => present(
                [
                    WinnerKind::Human,
                    WinnerKind::Computer,
                    WinnerKind::Team,
                    WinnerKind::Nobody,
                ]
                .map(FilterKey::Winner)
                .to_vec(),
            ),
            ScoreColumn::Result => present(vec![
                FilterKey::Result(Some(Outcome::Accomplished)),
                FilterKey::Result(Some(Outcome::Failed)),
                FilterKey::Result(None),
            ]),
            ScoreColumn::Score => SCORE_THRESHOLDS.map(FilterKey::AtLeast).to_vec(),
            ScoreColumn::Duration => HOUR_THRESHOLDS.map(FilterKey::AtLeast).to_vec(),
        }
    }

    /// La fenêtre, si elle est ouverte ; `now` situe les filtres de date.
    pub(crate) fn window(&self, catalog: &Catalog, now: &ZonedDateTime) -> Option<ScoresWindow> {
        if !self.open {
            return None;
        }
        let mut lines: Vec<(usize, &ScoreRecord, Vec<String>)> = self
            .shown_games()
            .filter(|(_, game)| {
                ScoreColumn::ALL.iter().all(|&column| {
                    self.filters[column.index()]
                        .is_none_or(|key| key.matches(column, game, Some(now)))
                })
            })
            .map(|(index, game)| (index, game, cells(game, catalog)))
            .collect();
        // C19 : par date décroissante d'abord ; le tri demandé départage ensuite.
        lines.sort_by_key(|(_, game, _)| std::cmp::Reverse(ended_at(game)));
        let column = self.sort.index();
        lines.sort_by(|(_, a, ca), (_, b, cb)| {
            // Spec #439 (C39) : sans score, après les autres dans les deux sens.
            if self.sort == ScoreColumn::Score && has_points(a) != has_points(b) {
                return has_points(b).cmp(&has_points(a));
            }
            let order = match self.sort {
                ScoreColumn::Date => ended_at(a).cmp(&ended_at(b)),
                ScoreColumn::Score => shown_score(a).cmp(&shown_score(b)),
                ScoreColumn::Duration => a.played_seconds.cmp(&b.played_seconds),
                _ => ca[column].cmp(&cb[column]),
            };
            if self.ascending {
                order
            } else {
                order.reverse()
            }
        });
        let message = match &self.table {
            Err(()) => Some("scores.unreadable"),
            Ok(table) if table.games.is_empty() => Some("scores.empty"),
            Ok(_) if lines.is_empty() => Some("scores.no_match"),
            Ok(_) => None,
        };
        Some(ScoresWindow {
            title: catalog.text("scores.title"),
            columns: ScoreColumn::ALL
                .iter()
                .map(|&column| self.header(column, catalog))
                .collect(),
            rows: lines
                .into_iter()
                .map(|(index, game, cells)| ScoreRow {
                    cells,
                    toggle: Command::ToggleScoreDetail(index),
                    detail: (self.unfolded == Some(index)).then(|| detail(game, catalog)),
                })
                .collect(),
            message: message.map(|key| catalog.text(key)),
            close: Button {
                label: catalog.text("scores.close"),
                command: Command::CloseScores,
                shortcut: crate::shortcut_label(crate::Shortcut::Cancel, catalog),
            },
        })
    }

    fn header(&self, column: ScoreColumn, catalog: &Catalog) -> ScoreHeader {
        let name = catalog.text(match column {
            ScoreColumn::Date => "scores.column.date",
            ScoreColumn::Scenario => "scores.column.scenario",
            ScoreColumn::Players => "scores.column.players",
            ScoreColumn::Winner => "scores.column.winner",
            ScoreColumn::Result => "scores.column.result",
            ScoreColumn::Score => "scores.column.score",
            ScoreColumn::Duration => "scores.column.duration",
        });
        let label = match (self.sort == column, self.ascending) {
            (false, _) => name,
            (true, true) => format!("{name} ⏶"),
            (true, false) => format!("{name} ⏷"),
        };
        let keys = self.filter_keys(column);
        let all = catalog.text(if column == ScoreColumn::Date {
            "scores.filter.all_dates"
        } else {
            "scores.filter.all"
        });
        let filter_options = std::iter::once(all)
            .chain(keys.iter().map(|key| key.label(column, catalog)))
            .collect();
        let filter_selected = self.filters[column.index()]
            .and_then(|selected| keys.iter().position(|key| *key == selected))
            .map_or(0, |index| index + 1);
        ScoreHeader {
            column,
            label,
            sort: Command::SortScores(column),
            filter_options,
            filter_selected,
        }
    }
}

/// Seuils des filtres du Score et de la Durée (en heures) (C23, Q3).
const SCORE_THRESHOLDS: [u64; 3] = [100, 150, 200];
const HOUR_THRESHOLDS: [u64; 3] = [1, 2, 3];

impl FilterKey {
    /// La ligne passe ce filtre de la colonne ; `now` situe les périodes (sans lui, une période
    /// laisse tout passer : la liste des dates est fixe).
    fn matches(self, column: ScoreColumn, game: &ScoreRecord, now: Option<&ZonedDateTime>) -> bool {
        match (column, self) {
            (ScoreColumn::Scenario, FilterKey::Scenario(id)) => game.scenario == id,
            (ScoreColumn::Players, FilterKey::OnePlayer) => game.players.len() == 1,
            (ScoreColumn::Players, FilterKey::SeveralPlayers) => game.players.len() > 1,
            (ScoreColumn::Players, FilterKey::WithAi) => {
                game.players.iter().any(|player| player.ai.is_some())
            }
            (ScoreColumn::Players, FilterKey::Hero(hero)) => game
                .players
                .iter()
                .any(|player| player.ai.is_none() && player.hero == hero),
            (ScoreColumn::Winner, FilterKey::Winner(kind)) => match kind {
                WinnerKind::Human => winners(game).any(|player| player.ai.is_none()),
                WinnerKind::Computer => winners(game).any(|player| player.ai.is_some()),
                WinnerKind::Team => team_won(game),
                WinnerKind::Nobody => !team_won(game) && winners(game).next().is_none(),
            },
            (ScoreColumn::Result, FilterKey::Result(outcome)) => game.outcome == outcome,
            (ScoreColumn::Date, FilterKey::Since(days)) => now.is_none_or(|now| {
                ended_at(game).is_some_and(|ended| match days {
                    Some(days) => ended >= now.timestamp() - SignedDuration::from_hours(24 * days),
                    None => ended.to_zoned_datetime(now.time_zone().clone()).year() == now.year(),
                })
            }),
            (ScoreColumn::Score, FilterKey::AtLeast(score)) => {
                has_points(game) && shown_score(game) >= i64::try_from(score).unwrap_or(i64::MAX)
            }
            (ScoreColumn::Duration, FilterKey::AtLeast(hours)) => {
                game.played_seconds >= hours * 3600
            }
            _ => false,
        }
    }

    fn label(self, column: ScoreColumn, catalog: &Catalog) -> String {
        match self {
            FilterKey::Scenario(id) => catalog.text(id.label_key()),
            FilterKey::OnePlayer => catalog.text("scores.filter.one_player"),
            FilterKey::SeveralPlayers => catalog.text("scores.filter.several_players"),
            FilterKey::WithAi => catalog.text("scores.filter.with_ai"),
            FilterKey::Hero(hero) => catalog.text(hero.label_key()),
            FilterKey::Winner(kind) => catalog.text(match kind {
                WinnerKind::Human => "scores.filter.human",
                WinnerKind::Computer => "scores.filter.computer",
                WinnerKind::Team => "score.team",
                WinnerKind::Nobody => "scores.no_winner",
            }),
            FilterKey::Result(outcome) => result_text(outcome, catalog),
            FilterKey::Since(Some(7)) => catalog.text("scores.filter.last_7_days"),
            FilterKey::Since(Some(_)) => catalog.text("scores.filter.last_30_days"),
            FilterKey::Since(None) => catalog.text("scores.filter.this_year"),
            FilterKey::AtLeast(value) if column == ScoreColumn::Duration => catalog.format(
                "scores.filter.hours_at_least",
                &[("hours", &value.to_string())],
            ),
            FilterKey::AtLeast(value) => catalog.format(
                "scores.filter.score_at_least",
                &[("score", &value.to_string())],
            ),
        }
    }
}

/// La date de fin, lue du RFC 3339 écrit ; `None` si elle ne se lit pas.
fn ended_at(game: &ScoreRecord) -> Option<Timestamp> {
    game.ended_at.parse().ok()
}

/// Le score de la ligne (spec #307, C8) : le meilleur total d'un humain, ou, sans humain (L4), le
/// meilleur total ; en coopération, chacun porte le score d'équipe.
fn shown_score(game: &ScoreRecord) -> i64 {
    game.players
        .iter()
        .max_by_key(|player| (player.ai.is_none(), player.total))
        .map_or(0, |player| player.total)
}

/// Le texte des cellules d'une ligne, dans l'ordre de `ScoreColumn::ALL` (spec #307, C5 à C8).
fn cells(game: &ScoreRecord, catalog: &Catalog) -> Vec<String> {
    let players: Vec<String> = by_rank(game)
        .into_iter()
        .map(|player| player_text(game, player, catalog))
        .collect();
    vec![
        display_date(&game.ended_at),
        catalog.text(game.scenario.label_key()),
        players.join(", "),
        result_text(game.outcome, catalog),
        winner_text(game, catalog),
        if has_points(game) {
            shown_score(game).to_string()
        } else {
            catalog.text("scores.no_winner")
        },
        duration_text(game.played_seconds, catalog),
    ]
}

/// « Léa (Arythea) », « Ordinateur 2 (Tovak, niveau Facile) », ou le héros seul en solo et sans nom.
fn player_text(game: &ScoreRecord, player: &ScoreRecordPlayer, catalog: &Catalog) -> String {
    let hero = catalog.text(player.hero.label_key());
    let Some(name) = shown_name(game, player, catalog) else {
        return hero;
    };
    match player.ai {
        Some(level) => catalog.format(
            "scores.ai_player",
            &[
                ("name", &name),
                ("hero", &hero),
                ("level", &catalog.text(ai_level_key(level))),
            ],
        ),
        None => catalog.format("player.name_with_hero", &[("name", &name), ("hero", &hero)]),
    }
}

/// Les noms des vainqueurs, « Équipe » ou « — » (spec #307, C7).
fn winner_text(game: &ScoreRecord, catalog: &Catalog) -> String {
    if team_won(game) {
        return catalog.text("score.team");
    }
    let names: Vec<String> = winners(game)
        .map(|player| {
            shown_name(game, player, catalog)
                .unwrap_or_else(|| catalog.text(player.hero.label_key()))
        })
        .collect();
    if names.is_empty() {
        catalog.text("scores.no_winner")
    } else {
        names.join(", ")
    }
}

pub(super) fn result_text(outcome: Option<Outcome>, catalog: &Catalog) -> String {
    catalog.text(match outcome {
        Some(Outcome::Accomplished) => "scores.result.accomplished",
        Some(Outcome::Failed) => "scores.result.failed",
        None => "scores.result.finished",
    })
}

/// « 2 h 07 », ou « 12 min » sous une heure.
fn duration_text(seconds: u64, catalog: &Catalog) -> String {
    let minutes = seconds / 60;
    if minutes < 60 {
        catalog.format(
            "scores.duration.minutes",
            &[("minutes", &minutes.to_string())],
        )
    } else {
        catalog.format(
            "scores.duration.hours",
            &[
                ("hours", &(minutes / 60).to_string()),
                ("minutes", &format!("{:02}", minutes % 60)),
            ],
        )
    }
}

/// Le bouton « Tableau des scores… » du lancement et de la fenêtre de fin (C18).
pub(crate) fn scores_button(catalog: &Catalog) -> Button {
    Button {
        label: catalog.text("scores.button"),
        command: Command::OpenScores,
        shortcut: None,
    }
}
