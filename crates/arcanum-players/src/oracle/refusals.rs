//! Issue #333 : les combats que le joueur pouvait engager et a refusés tout le tour. Les ennemis
//! cachés d'un site sont tirés une fois, d'une graine fixe : l'oracle triche.

use std::collections::BTreeSet;

use arcanum_core::{
    Action, DecisionRecord, GameRngs, GameState, Hex, PlayerView, SimNode, Simulator, apply, decide,
};

use super::{FightEnd, Finding, OracleConfig, Question, Refusal, SOLO, Watcher, fight_out, wounds};
use crate::heuristic::AiParams;

/// Les occasions du tour, telles qu'à la première.
struct Offered {
    state: GameState,
    view: PlayerView,
    actions: Vec<Action>,
    chosen: String,
}

pub(super) struct Refusals<'a> {
    strong: &'a AiParams,
    /// Les sites d'aventure plutôt que les ennemis errants.
    sites: bool,
    seed: u64,
    turn: (u32, u32),
    /// Le combat a été engagé ce tour : plus rien n'y est refusé.
    accepted: bool,
    offered: Option<Offered>,
    /// Les sites déjà jugés : sans entrée, le tirage resterait le même d'un tour à l'autre.
    tried: BTreeSet<Hex>,
}

impl<'a> Refusals<'a> {
    pub(super) fn new(config: &'a OracleConfig, seed: u64) -> Self {
        Refusals {
            strong: &config.strong,
            sites: config.question == Question::Sites,
            seed,
            turn: (0, 0),
            accepted: false,
            offered: None,
            tried: BTreeSet::new(),
        }
    }

    fn is_opportunity(&self, action: &Action) -> bool {
        match action {
            Action::Challenge { .. } => !self.sites,
            Action::EnterAdventureSite => self.sites,
            _ => false,
        }
    }

    /// Force chaque combat refusé du tour qui finit.
    fn judge(&mut self) -> Vec<Finding> {
        let Some(offered) = self.offered.take() else {
            return Vec::new();
        };
        if let Some(site) = offered.view.figure.filter(|_| self.sites)
            && !self.tried.insert(site)
        {
            return Vec::new();
        }
        offered
            .actions
            .iter()
            .map(|action| Finding::Refusal(self.force(&offered, action)))
            .collect()
    }

    fn force(&self, offered: &Offered, action: &Action) -> Refusal {
        let start = &offered.view;
        let node = self.engage(&offered.state, action, start.turn);
        let enemies = node
            .as_ref()
            .map_or_else(Vec::new, |node| foes(&node.view()));
        let (fame, taken, end) = match node {
            Some(node) => {
                let (view, end) = fight_out(node, self.strong);
                let fame = i64::from(view.fame) - i64::from(start.fame);
                (fame, wounds(&view) - wounds(start), end)
            }
            None => (0, 0, FightEnd::Aborted),
        };
        Refusal {
            seed: self.seed,
            round: start.round,
            turn: start.turn,
            level: start.level,
            units: start.units.len(),
            hand: start.hand.len(),
            enemies,
            fame,
            wounds: taken,
            end,
            chosen: offered.chosen.clone(),
        }
    }

    /// La partie juste après `action`, tirages résolus.
    fn engage(&self, state: &GameState, action: &Action, turn: u32) -> Option<SimNode> {
        let seed = self.seed.wrapping_mul(1_000).wrapping_add(u64::from(turn));
        let events = decide(state, SOLO, action, &mut GameRngs::new(seed)).ok()?;
        let after = events.iter().fold(state.clone(), apply);
        Some(Simulator::new(&after)?.root().clone())
    }
}

impl Watcher for Refusals<'_> {
    fn observe(&mut self, before: &GameState, record: &DecisionRecord) -> Vec<Finding> {
        let turn = (record.view.round, record.view.turn);
        let mut findings = Vec::new();
        if turn != self.turn {
            findings = self.judge();
            self.turn = turn;
            self.accepted = false;
        }
        let chosen = record.legal_actions.get(record.chosen);
        if chosen.is_some_and(|action| self.is_opportunity(action)) {
            self.accepted = true;
            self.offered = None;
        }
        if self.accepted || self.offered.is_some() {
            return findings;
        }
        let actions: Vec<Action> = record
            .legal_actions
            .iter()
            .filter(|action| self.is_opportunity(action))
            .cloned()
            .collect();
        if !actions.is_empty() {
            self.offered = Some(Offered {
                state: before.clone(),
                view: record.view.clone(),
                actions,
                chosen: chosen.map_or_else(String::new, name),
            });
        }
        findings
    }

    fn finish(&mut self) -> Vec<Finding> {
        self.judge()
    }
}

/// Les ennemis à combattre, avant ou après l'engagement.
fn foes(view: &PlayerView) -> Vec<String> {
    let name = |enemy: arcanum_core::Enemy| format!("{enemy:?}");
    match &view.combat {
        Some(combat) => combat
            .enemies
            .iter()
            .map(|enemy| name(enemy.token.enemy()))
            .collect(),
        None => view
            .enemies_to_fight
            .iter()
            .filter_map(|hex| view.enemy_tokens.get(hex))
            .flatten()
            .map(|token| name(token.enemy()))
            .collect(),
    }
}

/// Le nom d'une action, sans ses paramètres.
fn name(action: &Action) -> String {
    let text = format!("{action:?}");
    let end = text.find([' ', '{', '(']).unwrap_or(text.len());
    text[..end].to_string()
}
