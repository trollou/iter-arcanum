//! Spec #101 : l'appel des boutons de site, qui pulsent brièvement quand ils apparaissent sur la
//! case du héros. L'écran reste une fonction pure du temps ; l'application ne retient d'une image à
//! l'autre que l'ensemble des boutons vus et le début de l'appel.

use std::collections::BTreeSet;

use arcanum_core::Hex;

use super::screen::BoardInput;
use crate::BoardActionKind;

/// Durée de l'appel des boutons de site (spec #101, Q1).
pub const SITE_CALL_SECONDS: f64 = 2.0;

/// Ce que l'application retient de l'appel d'une image à l'autre : les boutons de site de l'image
/// d'avant, et le début du dernier appel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SiteCall {
    buttons: BTreeSet<(Hex, BoardActionKind)>,
    started: Option<f64>,
}

impl SiteCall {
    /// Le début de l'appel à passer au plateau pour cette image (`BoardInput::site_call`).
    pub fn update(&mut self, input: &BoardInput<'_>) -> Option<f64> {
        let _ = (input, &self.buttons, self.started);
        todo!()
    }
}
