//! Spec #201 : le planificateur (signatures seules, tests rouges).

use arcanum_core::{Action, FrontierReason, PlayerView, SimNode};
use rand_chacha::ChaCha8Rng;

use super::params::AiParams;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub choice: usize,
    pub nodes: usize,
}

pub fn plan(
    _root: &SimNode,
    _params: &AiParams,
    _rng: &mut ChaCha8Rng,
    _forbidden: &[usize],
) -> Plan {
    Plan {
        choice: 0,
        nodes: 0,
    }
}

pub fn frontier_value(
    _view: &PlayerView,
    _reasons: &[FrontierReason],
    _action: &Action,
    _params: &AiParams,
) -> f64 {
    0.0
}
