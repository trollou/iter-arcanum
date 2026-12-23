//! Issue #333 : que vaudrait l'assaut d'une cité avec la vraie main ? Au début d'une manche, une cité
//! aux défenseurs révélés est posée au bord d'une copie du plateau, le héros à côté ; l'oracle paie
//! son entrée avec ses cartes et joue le combat.

use std::cmp::Reverse;

use arcanum_core::{
    Action, BasicColor, DecisionRecord, Event, GameContent, GameState, Hex, MoveRules, SimNode,
    SimStep, Simulator, TileId, TimeOfDay, apply,
};

use super::{Assault, Finding, SOLO, Watcher, count, fight_out, wounds};
use crate::grouping::group_actions;
use crate::heuristic::{AiParams, threshold_outcome};

/// Cartes de déplacement jouées au plus avant d'entrer.
const MAX_MOVE_CARDS: usize = 2;
/// Suites gardées après chaque carte de déplacement.
const ENTRY_BEAM: usize = 12;
/// Entrées essayées, celles qui laissent le plus de cartes en main.
const ENTRIES_TRIED: usize = 2;
/// Ce que coûte une Blessure quand l'oracle compare deux combats, en Gloire.
const WOUND_COST: i64 = 3;

pub(super) struct Cities<'a> {
    strong: &'a AiParams,
    seed: u64,
    levels: &'a [u8],
    defenders: Option<usize>,
    from_round: u32,
    /// La dernière manche jugée.
    done: u32,
}

impl<'a> Cities<'a> {
    pub(super) fn new(
        strong: &'a AiParams,
        seed: u64,
        levels: &'a [u8],
        defenders: Option<usize>,
        from_round: u32,
    ) -> Self {
        Cities {
            strong,
            seed,
            levels,
            defenders,
            from_round,
            done: 0,
        }
    }

    fn assault(&self, state: &GameState, color: BasicColor, level: u8) -> Option<Assault> {
        let (state, city) = beside_city(state, color, level, self.defenders)?;
        let sim = Simulator::new(&state)?;
        let start = sim.root().view();
        let garrison = start.enemy_tokens.get(&city).map_or(0, Vec::len);
        let mut entries = entries(sim.root(), city);
        entries.sort_by_key(|node| Reverse(node.view().hand.len()));
        entries.truncate(ENTRIES_TRIED);
        let estimate = entries
            .iter()
            .filter_map(|node| threshold_outcome(&node.view(), self.strong))
            .reduce(f64::max);
        let best = entries
            .into_iter()
            .map(|node| {
                let (end, _) = fight_out(node, self.strong);
                let defeated = end.combat.as_ref().map_or(0, |combat| {
                    let at_city = combat.enemies.iter().filter(|enemy| enemy.hex == city);
                    at_city.filter(|enemy| enemy.defeated).count()
                });
                let fame = i64::from(end.fame) - i64::from(start.fame);
                (fame, wounds(&end) - wounds(&start), defeated)
            })
            .max_by_key(|&(fame, taken, _)| fame - WOUND_COST * taken);
        let (fame, taken, defeated) = best.unwrap_or_default();
        Some(Assault {
            seed: self.seed,
            round: start.round,
            turn: start.turn,
            city: format!("{color:?}"),
            city_level: level,
            garrison,
            level: start.level,
            units: start
                .units
                .iter()
                .filter(|unit| unit.ready && unit.wounds == 0)
                .count(),
            hand: usize::try_from(count(
                start.hand.iter().filter(|card| !card.card().is_wound()),
            ))
            .unwrap_or(usize::MAX),
            entered: best.is_some(),
            defeated,
            fame,
            wounds: taken,
            estimate,
        })
    }
}

impl Watcher for Cities<'_> {
    fn observe(&mut self, before: &GameState, record: &DecisionRecord) -> Vec<Finding> {
        let round = before.round();
        // Le premier tour de la manche : tactique prise, main pleine, rien de joué.
        let ready = round > self.done
            && round >= self.from_round
            && before.tactic(SOLO).is_some()
            && before.play_area(SOLO).is_empty()
            && before.figure(SOLO).is_some()
            && record
                .legal_actions
                .iter()
                .any(|action| matches!(action, Action::PlayCard { .. }));
        if !ready {
            return Vec::new();
        }
        self.done = round;
        // Une couleur par partie et par manche, pour les voir toutes.
        let turn_of = self.seed.wrapping_add(u64::from(round)) % 4;
        let color = BasicColor::ALL[usize::try_from(turn_of).unwrap_or(0)];
        self.levels
            .iter()
            .filter_map(|&level| self.assault(before, color, level))
            .map(Finding::Assault)
            .collect()
    }

    fn finish(&mut self) -> Vec<Finding> {
        Vec::new()
    }
}

/// La tuile de cette cité.
fn city_tile(color: BasicColor) -> TileId {
    TileId::Core(match color {
        BasicColor::Green => 5,
        BasicColor::Blue => 6,
        BasicColor::White => 7,
        BasicColor::Red => 8,
    })
}

/// La partie avec cette cité posée au bord du plateau et le héros à côté ; `None` si la cité y est
/// déjà. `defenders` ne garde qu'une part de la garnison, qui tourne d'une manche à l'autre.
fn beside_city(
    state: &GameState,
    color: BasicColor,
    level: u8,
    defenders: Option<usize>,
) -> Option<(GameState, Hex)> {
    let tile = city_tile(color);
    if state.map().tiles().any(|(_, id)| id == tile) {
        return None;
    }
    let position = state.map().free_neighbor_positions().into_iter().next()?;
    let city = position.center();
    let revealed = [
        Event::TileRevealed { tile, position },
        Event::CityPlaced {
            hex: city,
            color,
            level,
        },
    ];
    let mut next = revealed.iter().fold(state.clone(), apply);
    let garrison = GameContent::embedded().city_garrison(color, level);
    let share = defenders.map_or(garrison.len(), |share| share.min(garrison.len()));
    let first = (state.turn() + state.round()) as usize % garrison.len().max(1);
    for &pile in garrison.iter().cycle().skip(first).take(share) {
        let token = *next.enemy_pile(pile).first()?;
        next = apply(next, &Event::DefenderPlaced { token, hex: city });
    }
    // Retournés une fois tous posés : un défenseur ne rejoint qu'une garnison face cachée.
    for token in next.enemy_tokens_at(city).to_vec() {
        next = apply(next, &Event::EnemyTokenRevealed { hex: city, token });
    }
    let side = city.neighbors().into_iter().find(|&hex| {
        next.enemy_tokens_at(hex).is_empty()
            && next.map().space(hex).is_some_and(|space| {
                MoveRules::from(TimeOfDay::Day)
                    .terrain_cost(space.terrain)
                    .is_some()
            })
    })?;
    let placed = Event::HeroFigurePlaced {
        player: SOLO,
        hex: side,
    };
    Some((apply(next, &placed), city))
}

/// Les entrées dans la cité après le moins de cartes de déplacement possible.
fn entries(root: &SimNode, city: Hex) -> Vec<SimNode> {
    let mut level = vec![root.clone()];
    for _ in 0..=MAX_MOVE_CARDS {
        let found: Vec<SimNode> = level
            .iter()
            .filter_map(|node| continued(node, &Action::MoveHero { to: city }))
            .collect();
        if !found.is_empty() {
            return found;
        }
        level = level.iter().flat_map(move_cards).take(ENTRY_BEAM).collect();
    }
    Vec::new()
}

/// Les suites où une carte jouée donne des points de déplacement.
fn move_cards(node: &SimNode) -> Vec<SimNode> {
    let view = node.view();
    let legal = node.legal_actions();
    group_actions(&view, &legal)
        .iter()
        .map(|group| &legal[group.representative])
        .filter(|action| matches!(action, Action::PlayCard { .. }))
        .filter_map(|action| continued(node, action))
        .filter(|after| after.view().move_points > view.move_points)
        .collect()
}

/// La partie après cette action, si elle est légale et sans hasard.
fn continued(node: &SimNode, action: &Action) -> Option<SimNode> {
    match node.play(action) {
        Ok(SimStep::Continue(next)) => Some(next),
        Ok(SimStep::Frontier(_)) | Err(_) => None,
    }
}
