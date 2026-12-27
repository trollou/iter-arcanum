//! Le texte court des valeurs du jeu : leur JSON sans ce qui n'apprend rien (absences, `false`,
//! listes vides), et le texte d'une action, que le joueur tape pour la jouer.

use arcanum_core::Action;
use serde::Serialize;
use serde_json::Value;

/// Le texte court d'une valeur du jeu.
pub fn compact<T: Serialize>(_value: &T) -> String {
    todo!()
}

/// Le texte d'une action. Deux actions que le regroupement distingue ont deux textes différents.
pub fn action_text(_action: &Action) -> String {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{BasicAction, CardId, DeedCard, Enemy, EnemyToken, Hex, Unit, UnitCard};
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
        assert_eq!(
            compact(&json!({"Outer": {"inner": "X"}})),
            "Outer(inner(X))"
        );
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
