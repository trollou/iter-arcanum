//! Issue #333 : lecture des arguments de `oracle`, à la main comme ceux de `arena`, en anglais.

use super::OracleConfig;

/// Ce que demande la ligne de commande.
#[derive(Debug)]
pub enum Command {
    Help,
    Run(Box<OracleConfig>),
}

/// L'usage de `oracle`.
pub const USAGE: &str = "";

/// Lit les arguments (sans le nom de l'exécutable) ; un refus est un message en anglais.
pub fn parse(args: &[String]) -> Result<Command, String> {
    todo!("{args:?}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heuristic::AiParams;
    use crate::oracle::Question;
    use arcanum_core::AiLevel;

    fn parsed(line: &str) -> Result<Command, String> {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        parse(&args)
    }

    fn config(line: &str) -> OracleConfig {
        match parsed(line) {
            Ok(Command::Run(config)) => *config,
            other => panic!("{line} : {other:?}"),
        }
    }

    // Issue #333 : la question, puis les options, avec leurs défauts.
    #[test]
    fn oracle_arguments_are_read() {
        let normal = AiParams::embedded(AiLevel::Normal).expect("Normal");
        let fights = config("fights");
        assert_eq!(fights.question, Question::Fights);
        assert_eq!((fights.games, fights.seed), (50, 1));
        assert!(fights.threads >= 1);
        assert_eq!(fights.params, normal);
        assert!(fights.strong.planner.max_nodes > normal.planner.max_nodes);

        let sites = config("sites --games 5 --seed 7 --threads 2 --level easy --same-budget");
        assert_eq!(sites.question, Question::Sites);
        assert_eq!((sites.games, sites.seed, sites.threads), (5, 7, 2));
        assert_eq!(
            Some(&sites.params),
            AiParams::embedded(AiLevel::Easy).as_ref()
        );
        assert_eq!(sites.strong, sites.params);

        let cities = |levels: &[u8], defenders| Question::Cities {
            levels: levels.to_vec(),
            defenders,
            from_round: 4,
        };
        assert_eq!(config("cities").question, cities(&[5], None));
        assert_eq!(
            config("cities --city-levels 5,8 --defenders 1").question,
            cities(&[5, 8], Some(1))
        );
        assert!(matches!(parsed("--help"), Ok(Command::Help)));
    }

    // Issue #333 : `--params` remplace les paramètres du joueur observé.
    #[test]
    fn oracle_reads_a_parameter_file() {
        let mut params = AiParams::embedded(AiLevel::Normal).expect("Normal");
        params.planner.horizon = Some(1);
        let file = std::env::temp_dir().join(format!("oracle-params-{}.ron", std::process::id()));
        std::fs::write(&file, ron::to_string(&params).expect("RON")).expect("fichier");
        assert_eq!(
            config(&format!("fights --params {}", file.display())).params,
            params
        );
        let _ = std::fs::remove_file(&file);
    }

    // Issue #333 : un refus nomme l'argument fautif.
    #[test]
    fn bad_oracle_arguments_are_refused() {
        for (line, expected) in [
            ("", "fights, sites or cities"),
            ("duels", "duels"),
            ("fights --games 0", "--games"),
            ("fights --games", "--games"),
            ("fights --seed x", "--seed"),
            ("fights --level random", "random"),
            ("fights --params missing.ron", "missing.ron"),
            ("fights --city-levels 5", "--city-levels"),
            ("sites --defenders 1", "--defenders"),
            ("cities --city-levels 12", "--city-levels"),
            ("cities --defenders 0", "--defenders"),
            ("fights --colour red", "--colour"),
        ] {
            match parsed(line) {
                Err(message) => assert!(message.contains(expected), "{line} : {message}"),
                Ok(command) => panic!("{line} accepté : {command:?}"),
            }
        }
    }
}
