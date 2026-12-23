//! Spec #194 et #252 : la partie posée à l'écran partagé, Léa (A) sur la case de Sam (B), pour
//! les tests de session du combat entre joueurs. Partagé par `combat_entre_joueurs` et
//! `ergonomie_combat_entre_joueurs`, qui déclarent tous deux `mod duel` à la racine.

// Chaque crate de test n'en utilise qu'une partie.
#![allow(dead_code)]

use crate::duel::*;
use arcanum_core::{
    Action, Event, EventLog, GameRngs, GameRunner, GameState, RngPositions, Scenario, apply,
    decide, legal_actions, new_game, pending_decision,
};
use arcanum_ui::{Command, GameSession, human_player};

/// Un journal posé : la partie de `duel::start`, événement par événement.
pub struct Script {
    events: Vec<arcanum_core::Event>,
    state: GameState,
}

impl Script {
    pub fn new() -> Self {
        let config = config(Scenario::blitz_conquest());
        let events = new_game(&config, &mut config.rngs());
        let state = events.iter().fold(GameState::default(), apply);
        Script { events, state }
    }

    pub fn pose(&mut self, event: Event) {
        self.state = apply(self.state.clone(), &event);
        self.events.push(event);
    }

    pub fn act(&mut self, action: Action) {
        let player = pending_decision(&self.state).expect("une décision").player;
        let events = decide(&self.state, player, &action, &mut GameRngs::new(0))
            .unwrap_or_else(|error| panic!("{action:?} : {error:?}"));
        for event in events {
            self.pose(event);
        }
    }
}

/// Léa a rejoint Sam sur la plaine : la partie posée.
fn script_on_b() -> Script {
    let mut script = Script::new();
    let target = choose_tactics(&script.state);
    while script.state.tactic(A).is_none() || script.state.tactic(B).is_none() {
        let player = pending_decision(&script.state).expect("tactique").player;
        let tactic = target.tactic(player).expect("tactique posée").tactic;
        script.act(Action::ChooseTactic { tactic });
    }
    let from = script.state.figure(B).expect("figurine");
    script.pose(Event::HeroMoved {
        player: B,
        from,
        to: PLAIN,
        cost: 0,
    });
    let plays: Vec<Action> = legal_actions(&script.state, A)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: arcanum_core::CardPlay::Sideways(arcanum_core::SidewaysEffect::Move),
                    ..
                }
            )
        })
        .collect();
    for action in plays.into_iter().take(2) {
        script.act(action);
    }
    script.act(Action::MoveHero { to: PLAIN });
    script
}

fn log_of(script: Script) -> EventLog {
    let mut log = EventLog::default();
    for event in script.events {
        log.push(0, event);
    }
    log
}

/// Léa a rejoint Sam sur la plaine : le journal posé.
pub fn log_on_b() -> EventLog {
    log_of(script_on_b())
}

/// Léa vient d'attaquer Sam, qui choisit sa défense : le journal posé.
pub fn log_attacking_b() -> EventLog {
    let mut script = script_on_b();
    script.act(attack_b());
    log_of(script)
}

/// Léa a rejoint Sam sur la plaine : la session à l'écran partagé.
pub fn session_on_b() -> GameSession {
    let log = log_on_b();
    let (seats, humans): (Vec<_>, Vec<_>) = (0..2)
        .map(|_| {
            let (player, human) = human_player();
            (Box::new(player) as Box<dyn arcanum_core::Player>, human)
        })
        .unzip();
    let runner = GameRunner::resume(log, RngPositions::new(), seats).expect("journal valide");
    let mut session = GameSession::with_runner_players(runner, humans);
    session.run_frame();
    session
}

pub fn reveal(session: &mut GameSession) {
    session.command(Command::RevealHand);
    session.run_frame();
}
