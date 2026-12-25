//! Spec #358 : les poids de campagne.

use arcanum_core::PlayerView;

use crate::heuristic::{AiParams, AiParamsError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Normal,
    Growth,
    Siege,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Campaign;

impl Phase {
    pub fn of(_view: &PlayerView) -> Phase {
        Phase::Normal
    }
}

impl Campaign {
    pub fn from_ron(_text: &str) -> Result<Campaign, AiParamsError> {
        Ok(Campaign)
    }

    pub fn embedded() -> Campaign {
        Campaign
    }

    pub fn weights(&self, normal: &AiParams, _phase: Phase) -> AiParams {
        normal.clone()
    }
}
