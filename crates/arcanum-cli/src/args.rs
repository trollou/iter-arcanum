//! Les arguments de `play`.

use std::path::PathBuf;

use arcanum_core::Hero;

pub const USAGE: &str = "\
Usage:
  play FILE new HERO SEED [COMMAND...]   start a Solo Conquest game, saved in FILE
  play FILE [COMMAND...]                 continue the game saved in FILE

Each COMMAND is one argument, run in order; the first refused one stops the run:
  WORDS    play the action whose text contains all these words, e.g. \"march move\"
  undo     take back the last decision
  ?WORDS   list the actions containing these words (? alone: all of them)
  map      also show the map and the offers
  quiet    do not list the actions at the end

Exit code: 0, 1 if a command was refused, 2 for a bad argument or file.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invocation {
    Help,
    Play {
        file: PathBuf,
        /// La partie à commencer, ou `None` pour reprendre celle du fichier.
        new: Option<NewGame>,
        commands: Vec<Command>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewGame {
    pub hero: Hero,
    pub seed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Act(String),
    Undo,
    List(String),
    Map,
    Quiet,
}

pub fn parse(_args: &[String]) -> Result<Invocation, String> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &[&str]) -> Result<Invocation, String> {
        parse(&line.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn new_reads_hero_and_seed_then_commands() {
        assert_eq!(
            parsed(&[
                "g.json",
                "new",
                "tovak",
                "42",
                "march move",
                "undo",
                "?end",
                "map",
                "quiet"
            ]),
            Ok(Invocation::Play {
                file: "g.json".into(),
                new: Some(NewGame {
                    hero: Hero::Tovak,
                    seed: 42
                }),
                commands: vec![
                    Command::Act("march move".into()),
                    Command::Undo,
                    Command::List("end".into()),
                    Command::Map,
                    Command::Quiet,
                ],
            })
        );
    }

    #[test]
    fn without_new_the_saved_game_continues() {
        assert_eq!(
            parsed(&["g.json", "march"]),
            Ok(Invocation::Play {
                file: "g.json".into(),
                new: None,
                commands: vec![Command::Act("march".into())],
            })
        );
    }

    #[test]
    fn bad_arguments_are_named() {
        assert!(parsed(&[]).unwrap_err().contains("FILE"));
        assert!(parsed(&["g.json", "new"]).unwrap_err().contains("HERO"));
        let hero = parsed(&["g.json", "new", "gandalf", "1"]).unwrap_err();
        assert!(hero.contains("gandalf") && hero.contains("Tovak"), "{hero}");
        let seed = parsed(&["g.json", "new", "Tovak", "abc"]).unwrap_err();
        assert!(seed.contains("abc"), "{seed}");
        // Un argument vide contiendrait tous ses mots dans n'importe quelle action.
        assert!(parsed(&["g.json", " "]).unwrap_err().contains("empty"));
    }

    #[test]
    fn help_is_an_invocation() {
        assert_eq!(parsed(&["--help"]), Ok(Invocation::Help));
    }
}
