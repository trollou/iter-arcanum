//! Détail d'une partie du tableau des scores (spec #307) : le décompte de sa fenêtre de fin, relu du
//! fichier des scores. Rien n'est recalculé ; ce qu'une partie d'avant n'a pas gardé manque (L1).

use arcanum_core::{
    Achievement, ConquestScore, FinalScoring, Hero, PlayerId, Scenario, TeamAchievement, TeamScore,
};
use arcanum_i18n::Catalog;
use arcanum_persistance::scores::{Outcome, ScoreRecord, ScoreRecordPlayer};

use super::portal::place_line;
use super::score::{conquest_lines, row_label, score_lines, signed};
use super::scores::result_text;
use crate::new_game::ai_level_key;

/// Spec #307 : le détail d'une partie, sous sa ligne.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScoreDetail {
    /// « Joueur fantôme : Goldyx ».
    pub dummy: Option<String>,
    /// Spec #438 (C20) : « Niveau des cités +2 : 7, 10 », « Cités aléatoires » ; d'abord « Version
    /// épique » (spec #439, C39).
    pub cities: Vec<String>,
    /// Spec #439 (C39) : « Léa (Arythea) : sur le portail », une ligne par joueur à la place du
    /// décompte ; vide ailleurs.
    pub places: Vec<String>,
    /// Une colonne par joueur dans l'ordre des places, puis l'équipe en coopération.
    pub columns: Vec<DetailColumn>,
    /// La Gloire, les six Hauts Faits, puis les cités d'une conquête compétitive.
    pub rows: Vec<DetailRow>,
    /// « Score final ».
    pub total_label: String,
    /// Le total de chaque colonne ; vide pour les joueurs d'une coopération qui a son équipe.
    pub totals: Vec<String>,
    /// Le bloc « Conquête » du solo et de la coopération.
    pub conquest: Option<DetailConquest>,
}

/// L'en-tête d'une colonne du détail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailColumn {
    /// `None` pour l'équipe.
    pub hero: Option<Hero>,
    pub name: String,
    /// « Arythea », « Tovak · niveau Facile » ; vide si le nom est déjà celui du héros.
    pub subtitle: String,
    /// La place, dans une partie compétitive.
    pub rank: Option<u32>,
    pub winner: bool,
}

/// Une ligne du décompte : une case par colonne.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailRow {
    pub label: String,
    pub cells: Vec<DetailCell>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DetailCell {
    pub points: String,
    /// « titre +3 ».
    pub title: Option<String>,
    /// « 0 artefact(s), 4 cristaux », « Seigneur 1 · contributeur 0 », ou le joueur retenu par
    /// l'équipe.
    pub note: Option<String>,
}

/// Le bloc « Conquête » : son titre, puis chaque ligne et ses points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailConquest {
    pub title: String,
    pub lines: Vec<(String, String)>,
}

/// Une coopération : elle a son score d'équipe, ou, inscrite avant la spec #307, le décompte de son
/// scénario le dit.
fn is_cooperative(game: &ScoreRecord) -> bool {
    game.team.is_some() || Scenario::of(game.scenario).scoring() == FinalScoring::Cooperative
}

/// Spec #439 (C39) : Un seul reviendra n'a pas de décompte.
pub(super) fn has_points(game: &ScoreRecord) -> bool {
    Scenario::of(game.scenario).scoring() != FinalScoring::OnPortal
}

/// Spec #439 (C39) : les lignes de la fenêtre de fin, relues du fichier.
fn places(game: &ScoreRecord, catalog: &Catalog) -> Vec<String> {
    let mut players: Vec<_> = game
        .players
        .iter()
        .filter_map(|player| Some((player.portal?, player)))
        .collect();
    players.sort_by_key(|(place, _)| *place);
    players
        .into_iter()
        .map(|(place, player)| {
            let hero = catalog.text(player.hero.label_key());
            let name = match shown_name(game, player, catalog) {
                Some(name) => {
                    catalog.format("player.name_with_hero", &[("name", &name), ("hero", &hero)])
                }
                None => hero,
            };
            place_line(&name, place, catalog)
        })
        .collect()
}

fn is_solo(game: &ScoreRecord) -> bool {
    game.players.len() == 1 && !is_cooperative(game)
}

fn is_competitive(game: &ScoreRecord) -> bool {
    game.players.len() > 1 && !is_cooperative(game)
}

/// L'équipe a gagné (MKUE p. 20).
pub(super) fn team_won(game: &ScoreRecord) -> bool {
    is_cooperative(game) && game.outcome == Some(Outcome::Accomplished)
}

/// Les vainqueurs d'une partie compétitive (MKUE p. 18 et p. 19) ; personne en solo ni en
/// coopération.
pub(super) fn winners(game: &ScoreRecord) -> impl Iterator<Item = &ScoreRecordPlayer> {
    game.players
        .iter()
        .filter(|player| is_competitive(game) && player.rank == 1)
}

/// Les joueurs dans l'ordre des places ; à égalité, celui du fichier.
pub(super) fn by_rank(game: &ScoreRecord) -> Vec<&ScoreRecordPlayer> {
    let mut players: Vec<_> = game.players.iter().collect();
    players.sort_by_key(|player| player.rank);
    players
}

/// Le nom affiché d'un joueur d'une partie à plusieurs : le nom saisi, « Joueur n » ou
/// « Ordinateur n ». `None` : le héros seul (solo, ou partie d'avant sans nom ni numéro).
pub(super) fn shown_name(
    game: &ScoreRecord,
    player: &ScoreRecordPlayer,
    catalog: &Catalog,
) -> Option<String> {
    if is_solo(game) {
        return None;
    }
    let name = player.name.trim();
    if !name.is_empty() {
        return Some(name.to_owned());
    }
    let key = if player.ai.is_some() {
        "player.default_ai_name"
    } else {
        "player.default_name"
    };
    player
        .player
        .map(|id| catalog.format(key, &[("n", &(usize::from(id.0) + 1).to_string())]))
}

/// Le détail d'une partie, avec les valeurs de sa fenêtre de fin (C10 à C12).
pub(super) fn detail(game: &ScoreRecord, catalog: &Catalog) -> ScoreDetail {
    let players = by_rank(game);
    if !has_points(game) {
        return ScoreDetail {
            cities: city_options(game, catalog),
            places: places(game, catalog),
            ..ScoreDetail::default()
        };
    }
    let team = game.team.as_ref();
    let conquest = match (team, players.as_slice()) {
        (Some(team), _) => Some(team.conquest),
        (None, [player]) => player.score.conquest,
        _ => None,
    };
    ScoreDetail {
        dummy: game.dummy_hero.map(|hero| {
            let hero = catalog.text(hero.label_key());
            catalog.format("scores.dummy", &[("hero", &hero)])
        }),
        cities: city_options(game, catalog),
        places: Vec::new(),
        columns: columns(game, &players, catalog),
        rows: rows(game, &players, catalog),
        total_label: catalog.text("scores.total"),
        totals: match team {
            Some(team) => players
                .iter()
                .map(|_| String::new())
                .chain([team.total.to_string()])
                .collect(),
            None => players
                .iter()
                .map(|player| player.total.to_string())
                .collect(),
        },
        conquest: conquest.map(|conquest| conquest_block(&conquest, catalog)),
    }
}

/// Spec #438 (C20, D3) ; spec #502 (C35) ; spec #439 (C39) pour la version épique : ce que les options des cités ont changé au livret.
fn city_options(game: &ScoreRecord, catalog: &Catalog) -> Vec<String> {
    let level = game.city_level.as_ref().map(|level| {
        catalog.format(
            "scores.city_level",
            &[
                ("change", &super::signed(level.change.into())),
                ("levels", &super::city_levels_text(&level.levels)),
            ],
        )
    });
    let random = game
        .random_cities
        .then(|| catalog.text("scores.random_cities"));
    let megapolis = game
        .megapolis
        .map(|level| catalog.format("scores.megapolis", &[("level", &level.to_string())]));
    let epic = game.epic_version.then(|| catalog.text("scores.epic"));
    epic.into_iter()
        .chain(level)
        .chain(random)
        .chain(megapolis)
        .collect()
}

fn columns(
    game: &ScoreRecord,
    players: &[&ScoreRecordPlayer],
    catalog: &Catalog,
) -> Vec<DetailColumn> {
    let competitive = is_competitive(game);
    let mut columns: Vec<DetailColumn> = players
        .iter()
        .map(|player| {
            let hero = catalog.text(player.hero.label_key());
            let name = shown_name(game, player, catalog);
            let subtitle = match (player.ai, &name) {
                (Some(level), _) => catalog.format(
                    "scores.hero_level",
                    &[
                        ("hero", &hero),
                        ("level", &catalog.text(ai_level_key(level))),
                    ],
                ),
                (None, Some(_)) => hero.clone(),
                (None, None) => String::new(),
            };
            DetailColumn {
                hero: Some(player.hero),
                name: name.unwrap_or(hero),
                subtitle,
                rank: competitive.then_some(player.rank),
                winner: competitive && player.rank == 1,
            }
        })
        .collect();
    if game.team.is_some() {
        columns.push(DetailColumn {
            hero: None,
            name: catalog.text("score.team"),
            subtitle: result_text(game.outcome, catalog),
            rank: None,
            winner: team_won(game),
        });
    }
    columns
}

/// La Gloire, les six Hauts Faits, puis les points de cités d'une conquête compétitive.
fn rows(game: &ScoreRecord, players: &[&ScoreRecordPlayer], catalog: &Catalog) -> Vec<DetailRow> {
    let Some(first) = players.first() else {
        return Vec::new();
    };
    // À plusieurs, seuls les libellés servent : ceux de n'importe quel joueur conviennent.
    let lines = score_lines(&first.score, catalog);
    let mut lines = lines.iter();
    let team = game.team.as_ref();
    let fame = lines.next().map(|line| DetailRow {
        label: row_label(line),
        cells: players
            .iter()
            .map(|player| points_cell(player.score.fame.into()))
            .chain(
                team.map(|team| team_cell(game, team.base_fame.into(), team.base_player, catalog)),
            )
            .collect(),
    });
    let achievements = Achievement::ALL
        .into_iter()
        .zip(lines)
        .map(|(achievement, line)| DetailRow {
            label: row_label(line),
            cells: players
                .iter()
                .map(|player| DetailCell {
                    title: player
                        .titles
                        .iter()
                        .find(|(title, _)| *title == achievement)
                        .map(|(_, bonus)| title_text(*bonus, catalog)),
                    note: is_solo(game).then(|| count_note(line)).flatten(),
                    ..points_cell(player.score.points(achievement))
                })
                .chain(team.map(|team| match retained(team, achievement) {
                    Some(best) => team_cell(game, best.points, best.player, catalog),
                    None => DetailCell::default(),
                }))
                .collect(),
        });
    fame.into_iter()
        .chain(achievements)
        .chain(cities_row(players, catalog))
        .collect()
}

fn points_cell(points: i64) -> DetailCell {
    DetailCell {
        points: points.to_string(),
        ..DetailCell::default()
    }
}

/// La valeur retenue par l'équipe et le nom de son joueur.
fn team_cell(game: &ScoreRecord, points: i64, id: PlayerId, catalog: &Catalog) -> DetailCell {
    DetailCell {
        note: game
            .players
            .iter()
            .find(|player| player.player == Some(id))
            .and_then(|player| shown_name(game, player, catalog)),
        ..points_cell(points)
    }
}

fn retained(team: &TeamScore, achievement: Achievement) -> Option<&TeamAchievement> {
    team.achievements
        .iter()
        .find(|retained| retained.achievement == achievement)
}

/// « titre +3 ».
fn title_text(bonus: i64, catalog: &Catalog) -> String {
    catalog.format("scores.title_bonus", &[("bonus", &signed(bonus))])
}

/// Le compte entre parenthèses d'une ligne du décompte : « 0 artefact(s), 4 cristaux ».
fn count_note(line: &str) -> Option<String> {
    let (_, rest) = line.split_once('(')?;
    let (count, _) = rest.rsplit_once(')')?;
    Some(count.to_owned())
}

/// Spec #193 (MKUE p. 19, *Scoring*) : les points de cités, seulement si la partie en a.
fn cities_row(players: &[&ScoreRecordPlayer], catalog: &Catalog) -> Option<DetailRow> {
    players
        .iter()
        .any(|player| player.score.cities.is_some())
        .then(|| DetailRow {
            label: catalog.text("scores.cities"),
            cells: players
                .iter()
                .map(|player| {
                    let cities = player.score.cities.unwrap_or_default();
                    DetailCell {
                        title: player.city_title.map(|bonus| title_text(bonus, catalog)),
                        note: Some(catalog.format(
                            "scores.cities_note",
                            &[
                                ("leader", &cities.leader.to_string()),
                                ("contributor", &cities.contributor.to_string()),
                            ],
                        )),
                        ..points_cell(cities.points())
                    }
                })
                .collect(),
        })
}

/// Les lignes de conquête de la fenêtre de fin, leurs points séparés de leur libellé.
fn conquest_block(conquest: &ConquestScore, catalog: &Catalog) -> DetailConquest {
    DetailConquest {
        title: catalog.text("scores.conquest"),
        lines: conquest_lines(conquest, catalog)
            .iter()
            .filter_map(|line| line.rsplit_once(':'))
            .map(|(label, points)| (label.trim().to_owned(), points.trim().to_owned()))
            .collect(),
    }
}
