//! Issue #333 : le résumé lisible d'une série de l'oracle.

use std::collections::{BTreeMap, BTreeSet};

use super::{Assault, FightEnd, Finding, OracleConfig, OracleReport, Question, Refusal};

/// Le résumé de la série : la Gloire du joueur observé, à comparer à celle de l'arène aux mêmes
/// graines, puis ce que valaient les occasions.
pub fn summary(config: &OracleConfig, report: &OracleReport) -> String {
    let games = report.fames.len();
    let mut lines = vec![format!(
        "{games} games, fame {:.1} (as in the arena with the same seeds)",
        mean(report.fames.iter().map(|&fame| f64::from(fame)))
    )];
    if let Question::Cities { .. } = config.question {
        let assaults: Vec<&Assault> = report
            .findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::Assault(assault) => Some(assault),
                Finding::Refusal(_) => None,
            })
            .collect();
        lines.extend(assault_lines(&assaults));
    } else {
        let refusals: Vec<&Refusal> = report
            .findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::Refusal(refusal) => Some(refusal),
                Finding::Assault(_) => None,
            })
            .collect();
        lines.extend(refusal_lines(&refusals, games));
    }
    lines.join("\n")
}

fn refusal_lines(refusals: &[&Refusal], games: usize) -> Vec<String> {
    let won: Vec<&Refusal> = refusals.iter().copied().filter(|r| r.fame > 0).collect();
    let within = |wounds| won.iter().filter(|r| r.wounds <= wounds).count();
    let ended = |end| refusals.iter().filter(|r| r.end == end).count();
    // Un ennemi refusé plusieurs tours de suite n'est qu'une cible.
    let targets: BTreeSet<_> = refusals.iter().map(|r| (r.seed, &r.enemies)).collect();
    let mut takeable: BTreeMap<_, i64> = BTreeMap::new();
    for refusal in won.iter().filter(|r| r.wounds <= 1) {
        takeable
            .entry((refusal.seed, &refusal.enemies))
            .or_insert(refusal.fame);
    }
    let fame: i64 = takeable.values().sum();
    vec![
        format!(
            "{} refused opportunities, {} won by the oracle ({} stopped at a draw, {} aborted)",
            refusals.len(),
            won.len(),
            ended(FightEnd::Frontier),
            ended(FightEnd::Aborted)
        ),
        format!(
            "  won with at most 0 wounds: {}, at most 1: {}, at most 2: {}",
            within(0),
            within(1),
            within(2)
        ),
        format!(
            "  distinct targets won with at most 1 wound: {} of {}, {fame} fame ({:.1} per game)",
            takeable.len(),
            targets.len(),
            fame as f64 / games.max(1) as f64
        ),
        format!(
            "  enemies of these targets: {}",
            ranking(takeable.keys().flat_map(|(_, enemies)| enemies.iter()))
        ),
        format!(
            "  played instead: {}",
            ranking(refusals.iter().map(|r| &r.chosen))
        ),
    ]
}

fn assault_lines(assaults: &[&Assault]) -> Vec<String> {
    let entered = assaults.iter().filter(|a| a.entered).count();
    let mut lines = vec![format!(
        "{} assaults tried, {entered} entered",
        assaults.len()
    )];
    let kinds: BTreeSet<(u8, u32)> = assaults.iter().map(|a| (a.city_level, a.round)).collect();
    let levels: BTreeSet<u8> = kinds.iter().map(|&(level, _)| level).collect();
    for level in levels {
        let of_level = |a: &&Assault| a.entered && a.city_level == level;
        let all: Vec<&Assault> = assaults.iter().copied().filter(of_level).collect();
        lines.push(assault_line(&format!("city level {level}"), &all));
        for &(_, round) in kinds.iter().filter(|kind| kind.0 == level) {
            let of_round: Vec<&Assault> =
                all.iter().copied().filter(|a| a.round == round).collect();
            lines.push(assault_line(&format!("  round {round}"), &of_round));
        }
    }
    lines
}

fn assault_line(title: &str, entered: &[&Assault]) -> String {
    let won = |a: &&&Assault| a.defeated == a.garrison;
    let expected = |a: &&&Assault| a.estimate.is_some_and(|estimate| estimate > 0.0);
    let count = |keep: &dyn Fn(&&&Assault) -> bool| entered.iter().filter(|a| keep(a)).count();
    format!(
        "  {title}: {} entered (hero level {:.1}, {:.1} units), {} fully won ({:.1} wounds), {} with \
         a defender defeated; {} estimated positive, {} of them fully won",
        entered.len(),
        mean(entered.iter().map(|a| f64::from(a.level))),
        mean(entered.iter().map(|a| a.units as f64)),
        count(&won),
        mean(entered.iter().filter(won).map(|a| a.wounds as f64)),
        count(&|a| a.defeated > 0),
        count(&expected),
        count(&|a| expected(a) && won(a)),
    )
}

/// Moyenne ; 0 sans valeur.
fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0u32), |(sum, n), value| (sum + value, n + 1));
    sum / f64::from(n.max(1))
}

/// Les noms les plus fréquents, avec leur nombre.
fn ranking<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for name in names {
        *counts.entry(name).or_default() += 1;
    }
    let mut counts: Vec<(&str, usize)> = counts.into_iter().collect();
    counts.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    let shown: Vec<String> = counts
        .iter()
        .take(10)
        .map(|(name, n)| format!("{name} {n}"))
        .collect();
    if shown.is_empty() {
        "—".to_string()
    } else {
        shown.join(", ")
    }
}
