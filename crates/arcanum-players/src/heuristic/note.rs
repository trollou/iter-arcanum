//! Spec #201 : la note de situation (signatures seules, tests rouges).

use arcanum_core::{DeedCard, Hex, OpponentView, PlayerView};

use super::params::NoteParams;

pub fn note(_view: &PlayerView, _params: &NoteParams) -> f64 {
    0.0
}

pub fn turn_end_note(_view: &PlayerView, _params: &NoteParams) -> f64 {
    0.0
}

pub fn card_value(_card: DeedCard, _params: &NoteParams) -> f64 {
    0.0
}

pub fn outcome_fame(_view: &PlayerView, _opponent: &OpponentView) -> f64 {
    0.0
}

pub fn distance(_a: Hex, _b: Hex) -> i32 {
    0
}
