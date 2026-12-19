//! Spec #201 : les décisions réglées par une règle (signatures seules, tests rouges).

use arcanum_core::{Action, PlayerView};

use super::params::AiParams;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ruling {
    Play(usize),
    Plan { forbidden: Vec<usize> },
}

pub fn rule(_view: &PlayerView, _legal: &[Action], _params: &AiParams) -> Ruling {
    Ruling::Plan {
        forbidden: Vec::new(),
    }
}
