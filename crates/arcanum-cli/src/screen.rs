//! Ce que `play` affiche : des lignes de texte, faites de la vue du joueur seulement.

use arcanum_core::{PlayerEvent, PlayerView};

/// Actions montrées par genre à la fin d'une commande, et après `?`.
pub const SHOWN: usize = 14;
pub const SHOWN_WHEN_ASKED: usize = 60;

/// La situation : une ligne par sujet, sans la carte ni les offres.
pub fn situation(_view: &PlayerView) -> Vec<String> {
    todo!()
}

/// Les offres et la carte.
pub fn map(_view: &PlayerView) -> Vec<String> {
    todo!()
}

/// Les actions, une ligne par genre (carte jouée, déplacement…), au plus `limit` par ligne.
/// `words` ne garde que celles qui contiennent tous ces mots.
pub fn actions(_texts: &[String], _words: &str, _limit: usize) -> Vec<String> {
    todo!()
}

/// Ce qu'un événement apprend au joueur, ou rien si la situation le dit déjà.
pub fn event(_event: &PlayerEvent) -> Option<String> {
    todo!()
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
                "  Skill (a) | (b) … 1 more, see ?skill",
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
        assert_eq!(actions(&all, "fly", 9), vec!["ACTIONS", "  none"]);
    }
}
