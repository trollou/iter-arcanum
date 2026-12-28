//! Le texte court des valeurs du jeu : leur JSON sans ce qui n'apprend rien (absences, `false`,
//! listes vides), et le texte d'une action, que le joueur tape pour la jouer.

use arcanum_core::{Action, CardId, CardPlay};
use serde::Serialize;
use serde_json::{Map, Value};

/// Le texte court d'une valeur du jeu.
pub fn compact<T: Serialize>(value: &T) -> String {
    // Une valeur que JSON refuse (clé qui n'est pas un texte) se lit dans l'affichage au lieu
    // d'arrêter la partie.
    serde_json::to_value(value).map_or_else(|error| format!("<{error}>"), |json| short(&json))
}

fn short(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "yes".into(),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(short).filter(|t| !t.is_empty()).collect();
            if items.is_empty() {
                String::new()
            } else {
                format!("[{}]", items.join(","))
            }
        }
        Value::Object(fields) => object(fields),
    }
}

/// Les familles de cartes : le nom de la carte suffit.
const CARD_FAMILIES: [&str; 4] = ["Basic", "Advanced", "Spell", "Artifact"];

fn object(fields: &Map<String, Value>) -> String {
    let field = |name: &str| fields.get(name);
    if let (2, Some(copy)) = (fields.len(), field("copy")) {
        // Deux exemplaires d'une carte se valent ; deux ennemis ou deux unités, non.
        if let Some(card) = field("card") {
            return short(card);
        }
        if let Some(piece) = field("enemy").or(field("unit")) {
            return format!("{}#{copy}", short(piece));
        }
    }
    if let (2, Some(q), Some(r)) = (fields.len(), field("q"), field("r")) {
        return format!("{q},{r}");
    }
    let mut only = fields.iter();
    if let (Some((name, value)), None) = (only.next(), only.next()) {
        return match value {
            Value::String(card) if CARD_FAMILIES.contains(&name.as_str()) => card.clone(),
            // Seule réponse d'une action : « non » n'est pas une absence.
            Value::Bool(false) => "no".into(),
            Value::Bool(true) => "yes".into(),
            // Une carte d'offre, ou une unité visée : elle se reconnaît seule.
            Value::Object(_) if ["Deed", "Unit"].contains(&name.as_str()) => short(value),
            // Un champ seul (`to`, `tactic`) n'apprend rien de plus que sa valeur ; une variante, si.
            _ if name.starts_with(char::is_lowercase) => short(value),
            _ => match short(value) {
                text if text.is_empty() => name.clone(),
                text => format!("{name}({text})"),
            },
        };
    }
    fields
        .iter()
        .map(|(name, value)| (name, short(value)))
        .filter(|(_, text)| !text.is_empty())
        .map(|(name, text)| format!("{name}={text}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Des cartes par ordre alphabétique : leur ordre ne compte pas.
pub fn card_names(cards: &[CardId]) -> Vec<String> {
    let mut names: Vec<String> = cards.iter().map(compact).collect();
    names.sort();
    names
}

/// Le texte d'une action. Deux actions que le regroupement distingue ont deux textes différents.
pub fn action_text(action: &Action) -> String {
    match action {
        Action::PlayCard {
            card,
            play: CardPlay::Sideways(effect),
        } => format!("{} side {}", compact(card), compact(effect)),
        Action::PlayCard { card, play } => format!("{} {}", compact(card), compact(play)),
        Action::MoveHero { to } => format!("move {}", compact(to)),
        Action::FollowRoute { to } => format!("route {}", compact(to)),
        Action::EndTurn {
            discard,
            reclaim,
            glade,
            steady_tempo,
        } => {
            let mut text = format!("end[{}]", card_names(discard).join(","));
            if let Some(card) = reclaim {
                text += &format!(" reclaim={}", compact(card));
            }
            if let Some(pile) = glade {
                text += &format!(" glade={}", compact(pile));
            }
            if *steady_tempo {
                text += " tempo";
            }
            text
        }
        action => compact(action),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{BasicAction, DeedCard, Enemy, EnemyToken, Hex, Unit, UnitCard};
    use serde_json::json;

    fn card(card: BasicAction, copy: u16) -> CardId {
        CardId::new(DeedCard::Basic(card), copy)
    }

    #[test]
    fn compact_drops_what_says_nothing() {
        assert_eq!(
            compact(&json!({"a": null, "b": false, "c": [], "d": 3, "e": ["x", "y"], "f": true})),
            "d=3 e=[x,y] f=yes"
        );
        assert_eq!(compact(&json!({"Outer": {"inner": "X"}})), "Outer(X)");
        assert_eq!(compact(&Hex::new(2, -1)), "2,-1");
    }

    #[test]
    fn copies_show_only_when_they_matter() {
        assert_eq!(compact(&card(BasicAction::March, 2)), "March");
        assert_eq!(
            compact(&EnemyToken::new(Enemy::ALL[0], 2)),
            format!("{:?}#2", Enemy::ALL[0])
        );
        let unit = UnitCard {
            unit: Unit::ALL[0],
            copy: 1,
        };
        assert_eq!(compact(&unit), format!("{:?}#1", Unit::ALL[0]));
    }

    #[test]
    fn action_texts_are_short() {
        assert_eq!(
            action_text(&Action::MoveHero { to: Hex::new(1, 0) }),
            "move 1,0"
        );
        assert_eq!(action_text(&Action::StartCombat), "StartCombat");
        assert_eq!(
            action_text(&Action::EndTurn {
                discard: vec![card(BasicAction::Rage, 0), card(BasicAction::March, 1)],
                reclaim: Some(card(BasicAction::Swiftness, 0)),
                glade: None,
                steady_tempo: true,
            }),
            "end[March,Rage] reclaim=Swiftness tempo"
        );
    }

    #[test]
    fn a_refusal_is_not_an_acceptance() {
        assert_eq!(
            action_text(&Action::SparingPower { take: false }),
            "SparingPower(no)"
        );
        assert_eq!(
            action_text(&Action::SparingPower { take: true }),
            "SparingPower(yes)"
        );
    }
}
