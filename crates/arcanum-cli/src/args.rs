//! Les arguments de `play`.

use std::path::PathBuf;

use arcanum_core::Hero;

use crate::text::compact;

pub const USAGE: &str = "\
Usage:
  play FILE new HERO SEED [COMMAND...]   start a Solo Conquest game, saved in FILE
  play FILE [COMMAND...]                 continue the game saved in FILE

Each COMMAND is one argument, run in order; the first refused one stops the run:
  WORDS    play the action whose text contains all these words, e.g. \"march move\";
           a text whose kind (up to the first space or bracket) is the first
           word is preferred, and a turn ends only with \"end...\"
  undo     take back the last decision
  ?WORDS   list the actions containing these words, up to 60 of a kind;
           replaces the list shown at the end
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

pub fn parse(args: &[String]) -> Result<Invocation, String> {
    let (file, rest) = args.split_first().ok_or("FILE is missing")?;
    if ["--help", "-h"].contains(&file.as_str()) {
        return Ok(Invocation::Help);
    }
    let (new, commands) = match rest {
        [word, hero, seed, commands @ ..] if word == "new" => {
            (Some(new_game(hero, seed)?), commands)
        }
        [word, ..] if word == "new" => return Err("new needs HERO and SEED".into()),
        commands => (None, commands),
    };
    Ok(Invocation::Play {
        file: file.into(),
        new,
        commands: commands
            .iter()
            .map(|c| command(c))
            .collect::<Result<_, _>>()?,
    })
}

fn new_game(hero: &str, seed: &str) -> Result<NewGame, String> {
    let named = Hero::ALL
        .into_iter()
        .find(|known| compact(known).eq_ignore_ascii_case(hero));
    Ok(NewGame {
        hero: named.ok_or_else(|| {
            let known = Hero::ALL.map(|hero| compact(&hero));
            format!("unknown hero {hero}: one of {}", known.join(", "))
        })?,
        seed: seed
            .parse()
            .map_err(|_| format!("SEED must be a whole number, not {seed}"))?,
    })
}

fn command(text: &str) -> Result<Command, String> {
    Ok(match text.trim() {
        "" => return Err("a command is empty".into()),
        "undo" => Command::Undo,
        "map" => Command::Map,
        "quiet" => Command::Quiet,
        text => match text.strip_prefix('?') {
            Some(words) => Command::List(words.into()),
            None => Command::Act(text.into()),
        },
    })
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
