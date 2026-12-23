//! Issue #333 : ce que l'arène lit dans le journal et les décisions d'une partie, pour comprendre le
//! jeu d'un siège : combats, sites d'aventure délaissés, cités, décisions lentes.

use arcanum_core::{DecisionRecord, Event, PlayerId};
use serde::Serialize;

/// Au-delà, une décision est signalée comme lente (spec #201, A6).
pub const SLOW_DECISION_US: u64 = 1_000_000;

/// Une décision de plus d'une seconde ; `player` et `decision` sont ceux de la trace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SlowDecision {
    pub player: usize,
    pub decision: usize,
    pub round: u32,
    pub turn: u32,
    pub thinking_us: u64,
}

/// Les combats contre des ennemis engagés par `player`, et ceux où il les a tous vaincus.
pub(super) fn fights<'a>(events: impl Iterator<Item = &'a Event>, player: PlayerId) -> (u32, u32) {
    let _ = (events.count(), player);
    (0, 0)
}

/// Les tours de `player` finis sur un site d'aventure où il pouvait entrer, sans y être entré.
pub(super) fn idle_adventure_turns(records: &[DecisionRecord], player: PlayerId) -> u32 {
    let _ = (records, player);
    0
}

/// Les cités entrées en jeu.
pub(super) fn cities_revealed<'a>(events: impl Iterator<Item = &'a Event>) -> u32 {
    let _ = events.count();
    0
}

/// Les cités dont `player` est devenu le Seigneur.
pub(super) fn cities_conquered<'a>(
    events: impl Iterator<Item = &'a Event>,
    player: PlayerId,
) -> u32 {
    let _ = (events.count(), player);
    0
}

/// Les décisions de plus d'une seconde, d'après le temps de chacune.
pub(super) fn slow_decisions(records: &[DecisionRecord], thinking_us: &[u64]) -> Vec<SlowDecision> {
    let _ = (records, thinking_us);
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{BasicColor, Enemy, EnemyToken, Hex};

    const ME: PlayerId = PlayerId(0);
    const OTHER: PlayerId = PlayerId(1);
    const AT: Hex = Hex { q: 1, r: 0 };

    fn token(copy: u8) -> EnemyToken {
        EnemyToken::new(Enemy::Prowlers, copy)
    }

    fn started(player: PlayerId, copies: &[u8]) -> Event {
        Event::CombatStarted {
            player,
            enemies: copies.iter().map(|&copy| (AT, token(copy))).collect(),
        }
    }

    fn defeated(player: PlayerId, copy: u8) -> Event {
        Event::EnemiesDefeated {
            player,
            enemies: vec![token(copy)],
            fame: 2,
        }
    }

    // Issue #333 : un combat est gagné quand tous ses ennemis sont vaincus, en une ou plusieurs
    // attaques ou par un sort ; les combats des autres joueurs ne comptent pas.
    #[test]
    fn fight_is_won_when_every_enemy_is_defeated() {
        let ended = |player| Event::CombatEnded { player };
        let destroyed = Event::EnemyDestroyed {
            player: ME,
            enemy: token(4),
        };
        let events = [
            // Gagné en deux attaques.
            started(ME, &[0, 1]),
            defeated(ME, 0),
            defeated(ME, 1),
            ended(ME),
            // Un ennemi sur deux.
            started(ME, &[2, 3]),
            defeated(ME, 2),
            ended(ME),
            // Gagné par un sort.
            started(ME, &[4]),
            destroyed,
            ended(ME),
            started(OTHER, &[5]),
            defeated(OTHER, 5),
            ended(OTHER),
        ];
        assert_eq!(fights(events.iter(), ME), (3, 2));
        assert_eq!(fights(events.iter(), OTHER), (1, 1));
    }

    // Issue #333 : une fin de combat sans combat contre des ennemis (combat entre joueurs) ne compte pas.
    #[test]
    fn combat_end_alone_is_no_fight() {
        assert_eq!(
            fights([Event::CombatEnded { player: ME }].iter(), ME),
            (0, 0)
        );
    }

    // Issue #333 : cités révélées dans la partie, et prises par chaque Seigneur.
    #[test]
    fn cities_are_counted_from_the_log() {
        let placed = |q| Event::CityPlaced {
            hex: Hex { q, r: 0 },
            color: BasicColor::Blue,
            level: 5,
        };
        let events = [
            placed(1),
            placed(4),
            Event::CityConquered {
                hex: AT,
                leader: OTHER,
            },
        ];
        assert_eq!(cities_revealed(events.iter()), 2);
        assert_eq!(cities_conquered(events.iter(), ME), 0);
        assert_eq!(cities_conquered(events.iter(), OTHER), 1);
    }
}
