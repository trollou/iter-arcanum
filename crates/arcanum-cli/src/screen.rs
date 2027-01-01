//! Ce que `play` affiche : des lignes de texte, faites de la vue du joueur seulement.

use std::fmt::Debug;

use arcanum_core::{
    BasicColor, CityState, Combat, EnemyToken, Feature, Hex, OwnedUnit, PlayerEvent, PlayerView,
    Site, SpaceContent, Terrain,
};
use serde_json::Value;

use crate::choice::{contains_all, kind};
use crate::text::{card_names, compact};

/// Actions montrées par genre à la fin d'une commande, et après `?`.
pub const SHOWN: usize = 14;
pub const SHOWN_WHEN_ASKED: usize = 60;

/// La situation : une ligne par sujet, sans la carte ni les offres.
pub fn situation(view: &PlayerView) -> Vec<String> {
    let mut lines = vec![
        summary(view),
        format!(
            "HAND {} | move {} influence {} healing {} mana {}",
            card_names(&view.hand).join(", "),
            view.move_points,
            view.influence_points,
            view.healing_points,
            compact(&view.mana_tokens),
        ),
        format!(
            "PLAYED {} | DISCARD {} | DECK ({}) {}",
            card_names(&view.play_area.iter().map(|c| c.card).collect::<Vec<_>>()).join(", "),
            card_names(&view.discard).join(", "),
            view.deck_size,
            card_names(&view.deck_cards).join(", "),
        ),
    ];
    if let Some(tactic) = &view.tactic {
        lines.push(format!("TACTIC {}", compact(tactic)));
    }
    if !view.units.is_empty() {
        lines.push(format!(
            "UNITS {}",
            view.units.iter().map(unit).collect::<Vec<_>>().join(", ")
        ));
    }
    if !view.skills.is_empty() {
        lines.push(format!("SKILLS {}", joined(&view.skills, " ; ")));
    }
    if let Some(combat) = &view.combat {
        lines.extend(fight(combat));
    }
    if let Some(score) = &view.final_score {
        lines.push(format!(
            "GAME OVER score {} {}",
            score.total(),
            compact(score)
        ));
    }
    lines
}

fn summary(view: &PlayerView) -> String {
    let source: Vec<String> = view
        .source
        .iter()
        .enumerate()
        .map(|(die, color)| format!("{die}:{}", compact(color)))
        .collect();
    let crystals: Vec<String> = BasicColor::ALL
        .iter()
        .map(|&color| format!("{}:{}", compact(&color), view.inventory.crystals(color)))
        .collect();
    let mut line = format!(
        "R{} T{} {} | score {} fame {} level {} (next at {}) armor {} hand limit {} command {} \
         reputation {} (bonus {}) | crystals {} | source {} (taken {} of {}) | tiles {}+{}",
        view.round,
        view.turn,
        compact(&view.time_of_day),
        view.provisional_score.total(),
        view.fame,
        view.level,
        or_dash(view.next_level_fame),
        view.armor,
        view.hand_limit,
        view.command_tokens,
        view.reputation.value(),
        or_dash(view.reputation_bonus),
        crystals.join(" "),
        source.join(" "),
        view.dice_taken.len(),
        view.dice_limit,
        view.tile_deck.countryside,
        view.tile_deck.core,
    );
    if let Some(dummy) = &view.dummy {
        line += &format!(" | dummy deck {}", dummy.deck_size);
        if dummy.announced {
            line += " END OF ROUND ANNOUNCED";
        }
    }
    line
}

fn or_dash<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "-".into(), |value| value.to_string())
}

fn joined<T: serde::Serialize>(items: &[T], separator: &str) -> String {
    let items: Vec<String> = items.iter().map(compact).collect();
    items.join(separator)
}

fn unit(unit: &OwnedUnit) -> String {
    let mut text = compact(&unit.card);
    if !unit.ready {
        text += " spent";
    }
    if unit.wounds > 0 {
        text += &format!(" wounds {}", unit.wounds);
    }
    if let Some(banner) = &unit.banner {
        text += &format!(" with {}", compact(banner));
    }
    text
}

/// Un ennemi, nommé comme dans les actions, et ses valeurs imprimées.
fn enemy(token: &EnemyToken) -> String {
    let definition = token.enemy().definition();
    let mut line = format!(
        "{}[armor {} attack {}",
        compact(token),
        definition.armor,
        debug(&definition.attack)
    );
    for ability in &definition.abilities {
        line += &format!(" {}", debug(ability));
    }
    for resistance in &definition.resistances {
        line += &format!(" resists {}", debug(resistance));
    }
    line + &format!(" fame {}]", definition.fame)
}

/// Pour les types du contenu, qui ne se sérialisent pas.
fn debug<T: Debug>(value: &T) -> String {
    format!("{value:?}")
}

fn fight(combat: &Combat) -> Vec<String> {
    let mut lines = vec![format!(
        "COMBAT {}{}",
        compact(&combat.phase),
        combat
            .in_progress
            .as_ref()
            .map_or(String::new(), |points| format!(" {}", compact(points)))
    )];
    for foe in &combat.enemies {
        let mut line = format!("  {}", enemy(&foe.token));
        for (is_so, word) in [
            (foe.defeated, "DEFEATED"),
            (foe.blocked, "blocked"),
            (foe.site_fortified, "fortified by the site"),
        ] {
            if is_so {
                line += &format!(" {word}");
            }
        }
        for color in foe.city.iter().flat_map(|city| city.iter()) {
            line += &format!(" bonus of the {} city", compact(&color));
        }
        if !foe.modifiers.is_empty() {
            line += &format!(" changed by {}", joined(&foe.modifiers, ", "));
        }
        if let Some(summoned) = &foe.summoned {
            line += &format!(" summoned {}", enemy(summoned));
        }
        lines.push(line);
    }
    if let Some((token, damage)) = &combat.assigning {
        lines.push(format!(
            "  {damage} damage to assign from {}",
            compact(token)
        ));
    }
    lines
}

/// Les offres et la carte.
pub fn map(view: &PlayerView) -> Vec<String> {
    let mut lines: Vec<String> = view
        .offers
        .iter()
        .map(|(offer, cards)| format!("OFFER {}: {}", compact(offer), joined(cards, ", ")))
        .collect();
    if !view.common_skills.is_empty() {
        lines.push(format!(
            "OFFER Skills: {}",
            joined(&view.common_skills, ", ")
        ));
    }
    lines.push("MAP q,r terrain site (* conquered, ! enemy, @ you)".into());
    lines.extend(board(view));
    for (hex, tokens) in &view.enemy_tokens {
        let tokens: Vec<String> = tokens.iter().map(enemy).collect();
        lines.push(format!("  {} {}", compact(hex), tokens.join(" + ")));
    }
    for (hex, colors) in &view.face_down_defenders {
        lines.push(format!("  {} face down {}", compact(hex), compact(colors)));
    }
    for (hex, ruin) in &view.ruins {
        let ruin = ruin.as_ref().map_or("face down".into(), compact);
        lines.push(format!("  {} ruins {ruin}", compact(hex)));
    }
    for (hex, city) in &view.cities {
        lines.push(city_line(*hex, city));
    }
    lines
}

/// La cité rangée à `home` ; une Mégapole sur une ligne, ses deux cases, ses deux couleurs et son niveau
/// entier (spec #502).
fn city_line(home: Hex, city: &CityState) -> String {
    let Some(second) = city.second else {
        return format!("  {} city {}", compact(&home), compact(city));
    };
    let mut line = format!(
        "  {} + {} Megapolis {} + {} level={} shields={}",
        compact(&home),
        compact(&second.hex),
        compact(&city.color),
        compact(&second.color),
        city.total_level(),
        compact(&city.shields)
    );
    if let Some(leader) = city.leader {
        line += &format!(" leader={}", compact(&leader));
    }
    line
}

/// Largeur d'une demi-case : deux cases voisines d'une même ligne sont à deux colonnes.
const HALF_CELL: usize = 8;

/// Une ligne par rangée `r`, décalée d'une demi-case d'une rangée à l'autre.
fn board(view: &PlayerView) -> Vec<String> {
    let mut spaces: Vec<(Hex, SpaceContent)> = view
        .map
        .tiles()
        .flat_map(|(position, _)| position.hexes())
        .filter_map(|hex| view.map.space(hex).map(|space| (hex, space)))
        .collect();
    spaces.sort_by_key(|(hex, _)| (hex.r, hex.q));
    let column = |hex: &Hex| 2 * hex.q + hex.r;
    let first = spaces.iter().map(|(hex, _)| column(hex)).min().unwrap_or(0);
    let mut lines = Vec::new();
    for row in spaces.chunk_by(|(a, _), (b, _)| a.r == b.r) {
        let mut line = String::new();
        for (hex, space) in row {
            let start = HALF_CELL * usize::try_from(column(hex) - first).unwrap_or(0);
            // Une case plus large que sa place pousse la suivante, sans s'y coller.
            let width = start.max(line.len() + usize::from(!line.is_empty()));
            line = format!("{line:width$}{}", cell(view, *hex, space));
        }
        lines.push(line);
    }
    lines
}

fn cell(view: &PlayerView, hex: Hex, space: &SpaceContent) -> String {
    let terrain = match space.terrain {
        Terrain::Plains => "pl",
        Terrain::Hills => "hi",
        Terrain::Forest => "fo",
        Terrain::Wasteland => "wa",
        Terrain::Desert => "de",
        Terrain::Swamp => "sw",
        Terrain::Lake => "~~",
        Terrain::Mountain => "^^",
        Terrain::Sea => "==",
    };
    let mut text = format!("{}{terrain}", compact(&hex));
    if view.figure == Some(hex) {
        text += "@";
    }
    if let Some(Feature::Site(site)) = &space.feature {
        text += &match site {
            Site::MagicalGlade => "Glade".into(),
            Site::MageTower => "Tower".into(),
            Site::MonsterDen => "Den".into(),
            Site::SpawningGrounds => "Spawning".into(),
            Site::Mine(color) => format!("Mine{}", compact(color)),
            Site::City(color) => format!("City{}", compact(color)),
            site => debug(site),
        };
    }
    if view.shields.contains_key(&hex) {
        text += "*";
    }
    if view.enemy_tokens.contains_key(&hex) || view.face_down_defenders.contains_key(&hex) {
        text += "!";
    }
    text
}

/// Les actions, une ligne par genre (carte jouée, déplacement…), au plus `limit` par ligne.
/// `words` ne garde que celles qui contiennent tous ces mots.
pub fn actions(texts: &[String], words: &str, limit: usize) -> Vec<String> {
    let words = words.to_lowercase();
    let words: Vec<&str> = words.split_whitespace().collect();
    let mut kinds: Vec<(&str, Vec<&str>)> = Vec::new();
    for text in texts {
        if !contains_all(&text.to_lowercase(), &words) {
            continue;
        }
        let (kind, rest) = text.split_at(kind(text).len());
        let rest = rest.trim_start();
        match kinds.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, rests)) if rests.contains(&rest) => {}
            Some((_, rests)) => rests.push(rest),
            None => kinds.push((kind, vec![rest])),
        }
    }
    let mut lines = vec!["ACTIONS".to_string()];
    if kinds.is_empty() {
        lines.push("  none".into());
    }
    for (kind, rests) in kinds {
        let shown = &rests[..rests.len().min(limit)];
        let mut line = format!("  {kind} {}", shown.join(" | "));
        if rests.len() > limit {
            let hidden = rests.len() - limit;
            line += &format!(" … {hidden} more, add words to ?{}", kind.to_lowercase());
        }
        lines.push(line.trim_end().to_string());
    }
    lines
}

/// Ce que la situation montre déjà après la commande.
const SILENT_EVENTS: [&str; 3] = ["CardPlayed", "HeroMoved", "DieTaken"];
const EVENT_WIDTH: usize = 240;

/// Ce qu'un événement apprend au joueur, ou rien si la situation le dit déjà.
pub fn event(event: &PlayerEvent) -> Option<String> {
    let mut json = serde_json::to_value(event).ok()?;
    if let Value::Object(event) = &mut json {
        for (name, fields) in event {
            if SILENT_EVENTS.contains(&name.as_str()) {
                return None;
            }
            // Un seul joueur à cette table.
            if let Value::Object(fields) = fields {
                fields.remove("player");
            }
        }
    }
    let text = compact(&json);
    Some(match text.char_indices().nth(EVENT_WIDTH) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn actions_are_grouped_by_kind_and_cut() {
        let all = texts(&[
            "move 1,0", "Skill(a)", "move 0,1", "Skill(b)", "Skill(c)", "Rest",
        ]);
        assert_eq!(
            actions(&all, "", 2),
            vec![
                "ACTIONS",
                "  move 1,0 | 0,1",
                "  Skill (a) | (b) … 1 more, add words to ?skill",
                "  Rest",
            ]
        );
    }

    #[test]
    fn a_filter_keeps_all_words() {
        let all = texts(&["March side Move", "March side Attack", "Rage side Move"]);
        assert_eq!(
            actions(&all, "move MARCH", 9),
            vec!["ACTIONS", "  March side Move"]
        );
        let twice = texts(&["March side Move", "March side Move"]);
        assert_eq!(actions(&twice, "", 9), vec!["ACTIONS", "  March side Move"]);
        assert_eq!(actions(&all, "fly", 9), vec!["ACTIONS", "  none"]);
    }
}
