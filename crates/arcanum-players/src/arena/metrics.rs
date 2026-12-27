//! Issue #333 : ce que l'arène lit dans le journal et les décisions d'une partie, pour comprendre le
//! jeu d'un siège : combats, sites d'aventure délaissés, cités, décisions lentes.

use std::collections::BTreeMap;

use arcanum_core::{Action, DecisionRecord, EnemyToken, Event, Hex, PlayerId};
use serde::{Deserialize, Serialize};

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
    let (mut started, mut won) = (0, 0);
    // Les ennemis encore debout du combat en cours ; une créature invoquée n'en fait pas partie.
    let mut standing: Option<Vec<EnemyToken>> = None;
    for event in events {
        match event {
            Event::CombatStarted { player: p, enemies } if *p == player && !enemies.is_empty() => {
                started += 1;
                standing = Some(enemies.iter().map(|&(_, token)| token).collect());
            }
            Event::EnemiesDefeated {
                player: p, enemies, ..
            } if *p == player => {
                if let Some(standing) = &mut standing {
                    standing.retain(|token| !enemies.contains(token));
                }
            }
            Event::EnemyDestroyed { player: p, enemy } if *p == player => {
                if let Some(standing) = &mut standing {
                    standing.retain(|token| token != enemy);
                }
            }
            Event::CombatEnded { player: p } if *p == player => {
                won += u32::from(standing.take().is_some_and(|standing| standing.is_empty()));
            }
            _ => {}
        }
    }
    (started, won)
}

/// Spec #402 : les combats d'un siège contre des défenseurs d'une cité, dans un assaut coopératif.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamCityFights {
    pub started: u32,
    /// Ceux où il n'a vaincu aucun défenseur.
    pub fruitless: u32,
    /// Les Blessures prises pendant ces combats, celles de ses unités comprises.
    pub wounds: u32,
}

/// Les combats de cité de `player` dans des assauts coopératifs, renoncer n'en étant pas un.
pub(super) fn team_city_fights<'a>(
    events: impl Iterator<Item = &'a Event>,
    player: PlayerId,
) -> TeamCityFights {
    let mut fights = TeamCityFights::default();
    // La cité de la dernière proposition, et l'assaut qui en est né tant qu'il dure.
    let mut proposed = None;
    let mut assailed = None;
    // Les défenseurs du combat en cours, et s'il en a vaincu un.
    let mut current: Option<(Vec<EnemyToken>, bool)> = None;
    for event in events {
        match event {
            Event::CooperativeAssaultProposed { city, .. } => proposed = Some(*city),
            Event::CooperativeAssaultStarted { .. } => assailed = proposed,
            Event::CooperativeAssaultCombatsEnded => assailed = None,
            Event::CombatStarted { player: p, enemies } if *p == player => {
                let defenders: Vec<EnemyToken> = enemies
                    .iter()
                    .filter(|(hex, _)| Some(*hex) == assailed)
                    .map(|&(_, token)| token)
                    .collect();
                if !defenders.is_empty() {
                    fights.started += 1;
                    current = Some((defenders, false));
                }
            }
            Event::CombatEnded { player: p } if *p == player => {
                fights.fruitless += u32::from(current.take().is_some_and(|(_, won)| !won));
            }
            _ => {
                if let Some((defenders, won)) = &mut current {
                    *won |= defeated_by(event, player)
                        .iter()
                        .any(|token| defenders.contains(token));
                    fights.wounds += wounds_of(event, player);
                }
            }
        }
    }
    fights
}

/// Les ennemis que `player` vainc par cet événement.
fn defeated_by(event: &Event, player: PlayerId) -> &[EnemyToken] {
    match event {
        Event::EnemiesDefeated {
            player: p, enemies, ..
        } if *p == player => enemies,
        Event::EnemyDestroyed { player: p, enemy } if *p == player => std::slice::from_ref(enemy),
        _ => &[],
    }
}

/// Les Blessures que `player` et ses unités prennent par cet événement.
fn wounds_of(event: &Event, player: PlayerId) -> u32 {
    let (p, wounds) = match event {
        Event::WoundsTaken { player, wounds, .. }
        | Event::PoisonWoundsDiscarded { player, wounds, .. } => (player, count(wounds.iter())),
        Event::WoundFromCard { player, .. } => (player, 1),
        Event::DamageAssignedToUnit { player, wounds, .. }
        | Event::UnitWounded { player, wounds, .. } => (player, u32::from(*wounds)),
        _ => return 0,
    };
    if *p == player { wounds } else { 0 }
}

/// Un tour en cours de lecture.
#[derive(Default)]
struct AdventureTurn {
    /// La dernière case où il pouvait entrer dans un site d'aventure.
    offered: Option<Hex>,
    entered: bool,
    figure: Option<Hex>,
}

impl AdventureTurn {
    /// Le tour finit sur le site, sans y être entré.
    fn is_idle(&self) -> bool {
        !self.entered && self.offered.is_some() && self.offered == self.figure
    }
}

/// Les tours de `player` finis sur un site d'aventure où il pouvait entrer, sans y être entré.
pub(super) fn idle_adventure_turns(records: &[DecisionRecord], player: PlayerId) -> u32 {
    let mut turns: BTreeMap<(u32, u32), AdventureTurn> = BTreeMap::new();
    // Ses décisions pendant le tour d'un autre (défense d'un duel) ne sont pas de son tour.
    let own = records
        .iter()
        .filter(|record| record.player == player && record.view.current_player == Some(player));
    for record in own {
        let view = &record.view;
        let turn = turns.entry((view.round, view.turn)).or_default();
        turn.figure = view.figure;
        if record.legal_actions.contains(&Action::EnterAdventureSite) {
            turn.offered = view.figure;
        }
        turn.entered |=
            record.legal_actions.get(record.chosen) == Some(&Action::EnterAdventureSite);
    }
    count(turns.values().filter(|turn| turn.is_idle()))
}

/// Issue #371 : l'attente de chaque tour de `player`, somme de la réflexion de ses décisions pendant
/// ce tour. Ce qu'il décide pendant le tour d'un autre n'est pas de son tour.
pub(super) fn turn_waits(
    records: &[DecisionRecord],
    thinking_us: &[u64],
    player: PlayerId,
) -> Vec<u64> {
    let mut turns: BTreeMap<(u32, u32), u64> = BTreeMap::new();
    for (record, &thinking_us) in records.iter().zip(thinking_us) {
        let view = &record.view;
        if record.player == player && view.current_player == Some(player) {
            *turns.entry((view.round, view.turn)).or_default() += thinking_us;
        }
    }
    turns.into_values().collect()
}

/// Les cités entrées en jeu.
pub(super) fn cities_revealed<'a>(events: impl Iterator<Item = &'a Event>) -> u32 {
    count(events.filter(|event| matches!(event, Event::CityPlaced { .. })))
}

/// Les cités dont `player` est devenu le Seigneur.
pub(super) fn cities_conquered<'a>(
    events: impl Iterator<Item = &'a Event>,
    player: PlayerId,
) -> u32 {
    count(
        events.filter(
            |event| matches!(event, Event::CityConquered { leader, .. } if *leader == player),
        ),
    )
}

/// Les décisions de plus d'une seconde, d'après le temps de chacune.
pub(super) fn slow_decisions(records: &[DecisionRecord], thinking_us: &[u64]) -> Vec<SlowDecision> {
    records
        .iter()
        .zip(thinking_us)
        .enumerate()
        .filter(|&(_, (_, &thinking_us))| thinking_us > SLOW_DECISION_US)
        .map(|(decision, (record, &thinking_us))| SlowDecision {
            player: usize::from(record.player.0),
            decision,
            round: record.view.round,
            turn: record.view.turn,
            thinking_us,
        })
        .collect()
}

fn count<T>(items: impl Iterator<Item = T>) -> u32 {
    u32::try_from(items.count()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{BasicColor, CardId, DeedCard, Enemy, Unit, UnitCard};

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

    // Issue #371 : ce qu'un siège décide pendant le tour d'un autre n'est pas l'attente de son tour.
    #[test]
    fn turn_waits_ignore_decisions_during_another_turn() {
        let config = crate::arena::ArenaConfig::new(
            arcanum_core::ScenarioId::FirstReconnaissance,
            vec![crate::arena::SeatSpec::Level(arcanum_core::AiLevel::Random)],
        );
        let game = crate::arena::game_config(&config, 0);
        let arcanum_core::Seat::Ai(ai) = game.seats[0] else {
            panic!("siège automatique");
        };
        let mut runner = arcanum_core::GameRunner::new(game, vec![crate::ai_player(&ai, 0)]);
        while runner.decision_log().len() < 10 {
            runner.step().expect("partie jouable");
        }
        let mut record = runner.decision_log().entries()[9].clone();
        record.player = ME;
        record.view.current_player = Some(ME);
        let mut elsewhere = record.clone();
        elsewhere.view.current_player = Some(OTHER);
        assert_eq!(turn_waits(&[record, elsewhere], &[7, 100], ME), vec![7]);
    }

    // Spec #402, C14 : les combats de cité d'un assaut coopératif, ceux sans défenseur vaincu et leurs
    // Blessures ; ni les assauts seul, ni l'ennemi errant, ni les combats des autres.
    #[test]
    fn city_fights_are_counted() {
        const CITY: Hex = Hex { q: 4, r: 0 };
        let start = |player, foes: &[(Hex, u8)]| Event::CombatStarted {
            player,
            enemies: foes.iter().map(|&(hex, copy)| (hex, token(copy))).collect(),
        };
        let ended = |player| Event::CombatEnded { player };
        let wounded = |player, count: u16| Event::WoundsTaken {
            player,
            enemy: token(0),
            wounds: (0..count)
                .map(|copy| CardId::new(DeedCard::Wound, copy))
                .collect(),
        };
        let proposed = Event::CooperativeAssaultProposed {
            initiator: ME,
            city: CITY,
            shares: vec![(ME, 1), (OTHER, 1)],
        };
        let agreed = Event::CooperativeAssaultStarted { shares: Vec::new() };
        let unit = UnitCard::new(Unit::Peasants, 1);
        let events = [
            // Seul, après un refus.
            proposed.clone(),
            start(ME, &[(CITY, 0)]),
            wounded(ME, 1),
            ended(ME),
            // À deux : l'ennemi errant défié d'abord, puis la cité, pour rien, trois sortes de Blessures.
            proposed.clone(),
            agreed.clone(),
            start(ME, &[(AT, 1)]),
            wounded(ME, 1),
            ended(ME),
            start(ME, &[(CITY, 2), (AT, 3)]),
            // Ce qui arrive à un autre ne compte pas.
            wounded(OTHER, 1),
            defeated(OTHER, 2),
            ended(OTHER),
            defeated(ME, 3),
            wounded(ME, 2),
            Event::PoisonWoundsDiscarded {
                player: ME,
                enemy: token(2),
                wounds: vec![CardId::new(DeedCard::Wound, 9)],
            },
            Event::WoundFromCard {
                player: ME,
                card: CardId::new(DeedCard::Wound, 10),
                wound: CardId::new(DeedCard::Wound, 11),
            },
            Event::DamageAssignedToUnit {
                player: ME,
                enemy: token(2),
                unit,
                wounds: 1,
            },
            Event::UnitWounded {
                player: ME,
                unit,
                wounds: 1,
            },
            ended(ME),
            wounded(ME, 1),
            // L'autre vainc un défenseur par une attaque.
            start(OTHER, &[(CITY, 4)]),
            wounded(OTHER, 1),
            defeated(OTHER, 4),
            ended(OTHER),
            Event::CooperativeAssaultCombatsEnded,
            // Un deuxième assaut : un défenseur détruit par un sort.
            proposed,
            agreed,
            start(ME, &[(CITY, 5), (CITY, 6)]),
            Event::EnemyDestroyed {
                player: ME,
                enemy: token(6),
            },
            ended(ME),
            Event::CooperativeAssaultCombatsEnded,
            // Seul ensuite.
            start(ME, &[(CITY, 5)]),
            ended(ME),
        ];
        let counted = |started, fruitless, wounds| TeamCityFights {
            started,
            fruitless,
            wounds,
        };
        assert_eq!(team_city_fights(events.iter(), ME), counted(2, 1, 6));
        assert_eq!(team_city_fights(events.iter(), OTHER), counted(1, 0, 1));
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
