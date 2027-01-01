//! Spec #101 : l'appel des boutons de site, qui pulsent brièvement quand ils apparaissent sur la
//! case du héros. L'écran reste une fonction pure du temps ; l'application ne retient d'une image à
//! l'autre que l'ensemble des boutons vus et le début de l'appel.

use std::collections::BTreeSet;

use arcanum_core::Hex;

use super::animation::walking_point;
use super::screen::BoardInput;
use crate::{BoardActionButton, BoardActionKind, Command};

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
    /// Un appel passé à `started`, pour les tests qui veulent une horloge à effacer.
    #[cfg(test)]
    pub(crate) fn called_at(started: f64) -> Self {
        Self {
            started: Some(started),
            ..Self::default()
        }
    }

    /// Le début de l'appel à passer au plateau pour cette image (`BoardInput::site_call`).
    pub fn update(&mut self, input: &BoardInput<'_>) -> Option<f64> {
        // C7 : rien ne change tant que la figurine glisse vers sa case.
        if walking_point(input).is_some() {
            return self.started;
        }
        let buttons: BTreeSet<_> = input
            .actions
            .iter()
            .filter(|button| is_site_button(button))
            .map(|button| (button.hex, button.kind))
            .collect();
        // Q3 : seul un ensemble qui gagne un bouton appelle (C6, L3).
        if !buttons.is_subset(&self.buttons) {
            self.started = Some(input.time);
        }
        self.buttons = buttons;
        self.started
    }
}

/// Un bouton de site : interagir, piller, incendier, entrer, offrande, mais ni le bouton bulle du
/// menu (C8), ni « Défier », ni « Engager le combat » (C3).
pub(super) fn is_site_button(button: &BoardActionButton) -> bool {
    matches!(
        button.kind,
        BoardActionKind::Interact
            | BoardActionKind::Plunder
            | BoardActionKind::Burn
            | BoardActionKind::Enter
            | BoardActionKind::Tribute
    ) && button.command != Some(Command::ToggleSiteMenu)
}

/// Où en est l'appel, de 0 à 1 exclu ; `None` sans appel en cours ou sans animations (C4).
pub(super) fn call_progress(input: &BoardInput<'_>) -> Option<f64> {
    let started = input.site_call.filter(|_| input.animations)?;
    let progress = (input.time - started) / SITE_CALL_SECONDS;
    (0.0..1.0).contains(&progress).then_some(progress)
}

/// Facteur du rayon d'un bouton appelé : trois pulsations jusqu'à +25 % (Q1).
pub(super) fn call_scale(progress: f64) -> f32 {
    1.0 + 0.25 * (3.0 * std::f64::consts::PI * progress).sin().abs() as f32
}
