//! Une invocation de `play` : lire la partie, jouer les commandes, l'écrire.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use arcanum_core::{
    Action, Event, GameConfig, GameRunner, Player, PlayerId, PlayerView, Scenario, Seat,
    legal_actions, view,
};
use arcanum_persistance::{GameId, LoadError, SaveError, SaveGame, load, save_at};
use arcanum_players::grouping::{GroupingRules, group_actions, group_actions_with};
use thiserror::Error;

use crate::args::{self, Command, Invocation, NewGame, USAGE};
use crate::choice::choose;
use crate::screen;
use crate::text::action_text;

const ME: PlayerId = PlayerId::SOLO;
/// Choix cités quand une commande en désigne plusieurs.
const CANDIDATES: usize = 12;

/// L'heure de l'invocation, donnée par l'appelant.
#[derive(Clone, Debug)]
pub struct Clock {
    /// Date et heure locales, RFC 3339.
    pub saved_at: String,
    /// Pour l'identifiant d'une partie neuve.
    pub nanos: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Une commande n'a pas été jouée, ni celles d'après.
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PlayError {
    #[error("{0}\n\n{usage}", usage = crate::args::USAGE)]
    Arguments(String),
    #[error("{0} already exists")]
    AlreadyExists(String),
    #[error("cannot read the game: {0}")]
    Load(#[from] LoadError),
    #[error("cannot write the game: {0}")]
    Save(#[from] SaveError),
    #[error("only a game with a single human player can be played here")]
    NotSolo,
}

/// Joue `args` et ajoute à `out` les lignes à afficher.
pub fn run(args: &[String], clock: &Clock, out: &mut Vec<String>) -> Result<Outcome, PlayError> {
    let (file, new, commands) = match args::parse(args).map_err(PlayError::Arguments)? {
        Invocation::Help => {
            out.push(USAGE.into());
            return Ok(Outcome::Done);
        }
        Invocation::Play {
            file,
            new,
            commands,
        } => (file, new, commands),
    };
    let mut table = match new {
        Some(new) => Table::start(&file, new, clock)?,
        None => Table::load(&file)?,
    };
    let mut show_map = new.is_some();
    let mut list_actions = true;
    let mut outcome = Outcome::Done;
    for command in &commands {
        let done = match command {
            Command::Map => {
                show_map = true;
                Ok(())
            }
            Command::Quiet => {
                list_actions = false;
                Ok(())
            }
            Command::List(words) => {
                list_actions = false;
                out.extend(table.every_action(words));
                Ok(())
            }
            Command::Undo => table.undo(out),
            Command::Act(text) => table.act(text, out),
        };
        if let Err(refusal) = done {
            out.push(format!("REFUSED {refusal}"));
            outcome = Outcome::Refused;
            break;
        }
    }
    if new.is_some() || table.changed {
        table.save(&file, clock)?;
    }
    let view = table.view();
    out.extend(screen::situation(&view));
    if show_map {
        out.extend(screen::map(&view));
    }
    if list_actions && view.has_pending_decision {
        out.extend(table.main_actions());
    }
    Ok(outcome)
}

/// Le siège du joueur : la commande en cours y pose l'indice de son action.
struct TextPlayer(Rc<Cell<Option<usize>>>);

impl Player for TextPlayer {
    fn request(&mut self, _view: &PlayerView, _legal: &[Action]) {}

    fn poll(&mut self) -> Option<usize> {
        self.0.take()
    }
}

/// Une partie en cours, et ce que son fichier dit d'elle hors du journal.
struct Table {
    runner: GameRunner,
    choice: Rc<Cell<Option<usize>>>,
    game_id: GameId,
    played_seconds: u64,
    explained: Option<Vec<String>>,
    changed: bool,
}

impl Table {
    fn start(file: &Path, new: NewGame, clock: &Clock) -> Result<Table, PlayError> {
        if file.exists() {
            return Err(PlayError::AlreadyExists(file.display().to_string()));
        }
        let config = GameConfig::solo(new.seed, Scenario::solo_conquest(), new.hero);
        let choice = Rc::new(Cell::new(None));
        Ok(Table {
            runner: GameRunner::new(config, vec![Box::new(TextPlayer(choice.clone()))]),
            choice,
            game_id: GameId::fresh(clock.nanos, new.seed, 0),
            played_seconds: 0,
            explained: None,
            changed: false,
        })
    }

    fn load(file: &Path) -> Result<Table, PlayError> {
        let game = load(file)?;
        if !is_solo(&game) {
            return Err(PlayError::NotSolo);
        }
        let choice = Rc::new(Cell::new(None));
        Ok(Table {
            choice: choice.clone(),
            // L'identifiant d'une vieille sauvegarde se déduit de son journal, qui va changer.
            game_id: game.game_id(),
            played_seconds: game.played_seconds,
            explained: game.explained.clone(),
            changed: false,
            runner: game.resume(vec![Box::new(TextPlayer(choice))])?,
        })
    }

    /// L'étape du tutoriel n'est pas gardée : ses bulles ne suivent pas ce qui se joue ici.
    fn save(&self, file: &Path, clock: &Clock) -> Result<(), SaveError> {
        let game = SaveGame::from_runner(&self.runner, &clock.saved_at)?
            .with_game(self.game_id.clone(), self.played_seconds)
            .with_explained(self.explained.clone());
        save_at(file, &game)
    }

    fn view(&self) -> PlayerView {
        view(self.runner.state(), ME)
    }

    /// Les choix regroupés comme pour les ordinateurs (spec #300) : une liste courte, sans les
    /// actions que d'autres dominent.
    fn main_actions(&self) -> Vec<String> {
        let legal = legal_actions(self.runner.state(), ME);
        let texts: Vec<String> = group_actions(&self.view(), &legal)
            .iter()
            .map(|group| action_text(&legal[group.representative]))
            .collect();
        screen::actions(&texts, "", screen::SHOWN)
    }

    fn every_action(&self, words: &str) -> Vec<String> {
        let legal = legal_actions(self.runner.state(), ME);
        let texts: Vec<String> = legal.iter().map(action_text).collect();
        screen::actions(&texts, words, screen::SHOWN_WHEN_ASKED)
    }

    fn undo(&mut self, out: &mut Vec<String>) -> Result<(), String> {
        self.runner
            .undo()
            .map_err(|error| format!("undo: {error}"))?;
        self.changed = true;
        out.push("> undo".into());
        Ok(())
    }

    fn act(&mut self, command: &str, out: &mut Vec<String>) -> Result<(), String> {
        let legal = legal_actions(self.runner.state(), ME);
        let texts: Vec<String> = legal.iter().map(action_text).collect();
        // Les seules équivalences exactes : les règles des ordinateurs (défausse, dés posés)
        // choisiraient à la place du joueur.
        let groups = group_actions_with(&self.view(), &legal, &GroupingRules::EXACT);
        let index = choose(command, &texts, &groups)
            .map_err(|unclear| refusal(command, &unclear.candidates))?;
        out.push(format!("> {}", texts[index]));
        let before = self.runner.log().len();
        self.choice.set(Some(index));
        self.runner.step().map_err(|error| error.to_string())?;
        self.changed = true;
        let events = self.runner.log().filtered_for(ME);
        let news = events.iter().skip(before).filter_map(screen::event);
        out.extend(news.map(|event| format!("  . {event}")));
        Ok(())
    }
}

fn refusal(command: &str, candidates: &[String]) -> String {
    if candidates.is_empty() {
        return format!("\"{command}\": no action has these words");
    }
    let shown = &candidates[..candidates.len().min(CANDIDATES)];
    format!(
        "\"{command}\" fits {} actions: {}{}",
        candidates.len(),
        shown.join(" | "),
        if candidates.len() > CANDIDATES {
            " | …"
        } else {
            ""
        }
    )
}

/// Un seul héros, tenu par un humain.
fn is_solo(game: &SaveGame) -> bool {
    match game.events.first().map(|saved| &saved.event) {
        Some(Event::GameStarted { config }) => {
            config.heroes.len() == 1 && config.seat(ME) == Seat::Human
        }
        // Journal invalide : la reprise dira pourquoi.
        _ => true,
    }
}
