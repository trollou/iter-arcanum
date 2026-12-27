//! Quelle action une commande désigne.

use arcanum_players::grouping::ActionGroup;

/// Une commande qui ne désigne pas une seule action : les textes des choix possibles, aucun si
/// rien ne correspond.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unclear {
    pub candidates: Vec<String>,
}

/// Le genre des fins de tour.
const END: &str = "end";

/// Le genre d'une action : le début de son texte (carte jouée, `move`, `end`…).
pub fn kind(text: &str) -> &str {
    text.split([' ', '(', '[']).next().unwrap_or(text)
}

/// L'indice de l'action désignée par `command` : son texte exact, sinon tous les mots de la
/// commande. `groups` réunit les actions équivalentes, qui ne font qu'un choix.
pub fn choose(command: &str, texts: &[String], groups: &[ActionGroup]) -> Result<usize, Unclear> {
    let command = command.to_lowercase();
    let texts_lower: Vec<String> = texts.iter().map(|text| text.to_lowercase()).collect();
    if let Some(exact) = texts_lower.iter().position(|text| *text == command) {
        return Ok(exact);
    }
    let words: Vec<&str> = command.split_whitespace().collect();
    let first = words.first().map_or("", |word| kind(word));
    let mut matching: Vec<usize> = (0..texts.len())
        .filter(|&i| contains_all(&texts_lower[i], &words))
        // Un tour fini ne se reprend pas : le nom d'une carte défaussée ne suffit pas à le finir.
        .filter(|&i| first == END || kind(&texts_lower[i]) != END)
        .collect();
    let named = |i: &usize| kind(&texts_lower[*i]) == first;
    if matching.iter().any(named) {
        matching.retain(named);
    }
    // Une action par choix : la première qui correspond, pas toujours le représentant du groupe.
    let mut choices: Vec<usize> = Vec::new();
    let mut seen: Vec<&ActionGroup> = Vec::new();
    for &index in &matching {
        match groups.iter().find(|group| group.members.contains(&index)) {
            Some(group) if seen.contains(&group) => {}
            Some(group) => {
                seen.push(group);
                choices.push(index);
            }
            // Hors des groupes, deux exemplaires d'une carte ont le même texte.
            None if choices.iter().any(|&i| texts[i] == texts[index]) => {}
            None => choices.push(index),
        }
    }
    match choices[..] {
        [index] => Ok(index),
        _ => Err(Unclear {
            candidates: choices.iter().map(|&i| texts[i].clone()).collect(),
        }),
    }
}

/// `text`, en minuscules, contient-il tous ces mots ?
pub fn contains_all(text: &str, words: &[&str]) -> bool {
    words.iter().all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque ligne est un choix ; les textes d'une ligne sont des actions équivalentes.
    fn chosen(command: &str, choices: &[&[&str]]) -> Result<String, Vec<String>> {
        let mut texts = Vec::new();
        let mut groups = Vec::new();
        for choice in choices {
            let members: Vec<usize> = (texts.len()..texts.len() + choice.len()).collect();
            texts.extend(choice.iter().map(|t| t.to_string()));
            groups.push(ActionGroup {
                representative: members[0],
                members,
            });
        }
        choose(command, &texts, &groups)
            .map(|index| texts[index].clone())
            .map_err(|unclear| unclear.candidates)
    }

    #[test]
    fn exact_text_wins_over_longer_ones() {
        let choices: &[&[&str]] = &[&["end[March]"], &["end[]"], &["end[] tempo"]];
        assert_eq!(chosen("END[]", choices), Ok("end[]".into()));
    }

    #[test]
    fn words_match_in_any_order() {
        let choices: &[&[&str]] = &[&["March side Move"], &["March side Attack"]];
        assert_eq!(chosen("move march", choices), Ok("March side Move".into()));
    }

    #[test]
    fn a_text_starting_with_the_first_word_is_preferred() {
        let choices: &[&[&str]] = &[&["move 1,0"], &["March side Move 1,0"]];
        assert_eq!(chosen("move 1,0", choices), Ok("move 1,0".into()));
        assert_eq!(chosen("move 1", choices), Ok("move 1,0".into()));
    }

    #[test]
    fn several_choices_are_listed_not_played() {
        let choices: &[&[&str]] = &[&["end[March]"], &["end[Rage]"], &["StartCombat"]];
        assert_eq!(
            chosen("end", choices),
            Err(vec!["end[March]".into(), "end[Rage]".into()])
        );
    }

    #[test]
    fn equivalent_actions_are_one_choice() {
        let choices: &[&[&str]] = &[&["Dice(0)", "Dice(1)"], &["Dice(2)"]];
        assert_eq!(chosen("dice(1", choices), Ok("Dice(1)".into()));
        assert_eq!(chosen("dice", &choices[..1]), Ok("Dice(0)".into()));
    }

    #[test]
    fn an_action_left_out_by_the_grouping_still_counts() {
        let texts = ["Rage weak".to_string(), "Rage strong".to_string()];
        let groups = [ActionGroup {
            representative: 1,
            members: vec![1],
        }];
        assert_eq!(choose("rage weak", &texts, &groups), Ok(0));
        assert_eq!(choose("weak", &texts, &groups), Ok(0));
    }

    #[test]
    fn two_copies_left_out_by_the_grouping_are_one_choice() {
        let texts = ["March side Move".to_string(), "March side Move".to_string()];
        assert_eq!(choose("march move", &texts, &[]), Ok(0));
    }

    #[test]
    fn a_turn_ends_only_when_asked() {
        let choices: &[&[&str]] = &[&["end[]"], &["end[Wound]"], &["StartCombat"]];
        assert_eq!(chosen("wound", choices), Err(Vec::new()));
        assert_eq!(chosen("end wound", choices), Ok("end[Wound]".into()));
    }

    #[test]
    fn the_first_word_must_be_a_whole_kind_to_be_preferred() {
        let choices: &[&[&str]] = &[&["ManaPull Basic"], &["Rage Strong(mana)"]];
        assert!(chosen("mana", choices).is_err());
    }

    #[test]
    fn a_distinct_action_left_out_by_the_grouping_makes_the_command_unclear() {
        let texts = ["Rage weak".to_string(), "Rage strong".to_string()];
        let groups = [ActionGroup {
            representative: 1,
            members: vec![1],
        }];
        assert!(choose("rage", &texts, &groups).is_err());
    }

    #[test]
    fn nothing_matches() {
        assert_eq!(chosen("fly", &[&["move 1,0"]]), Err(Vec::new()));
    }
}
