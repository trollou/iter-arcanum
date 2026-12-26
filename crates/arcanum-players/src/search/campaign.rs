//! Spec #358 : les poids de campagne (`content/ai/campagne.ron`), des écarts à ceux de Normal pour les
//! niveaux qui cherchent, dans les scénarios où des cités sont à prendre sans adversaire.

use std::collections::BTreeMap;

use arcanum_core::{AiLevel, CityRule, PlayerView};
use serde::Deserialize;

use crate::heuristic::{AiParams, AiParamsError};

const CAMPAIGN: &str = include_str!("../../content/ai/campagne.ron");

/// Le siège dure les dernières manches d'un scénario en équipe (MKUE p. 20).
const SIEGE_ROUNDS: u32 = 3;

/// Les poids qu'appelle une manche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Ceux de Normal : des adversaires, ou aucune cité à prendre.
    Normal,
    Growth,
    /// La croissance, complétée pour prendre les cités : en équipe seulement. En solitaire, elle
    /// coûte du score sans gain net de cités (D4).
    Siege,
}

impl Phase {
    /// Lue dans la seule vue : une partie rechargée retrouve la sienne (L2).
    pub fn of(view: &PlayerView) -> Phase {
        let Some(scenario) = view.scenario else {
            return Phase::Normal;
        };
        let alone = view.opponents.is_empty() || scenario.team();
        if !alone || scenario.cities() == CityRule::Closed {
            Phase::Normal
        } else if scenario.team()
            && view.round
                + (if crate::heuristic::trial("siege2") {
                    2
                } else {
                    SIEGE_ROUNDS
                })
                > u32::from(scenario.rounds())
        {
            Phase::Siege
        } else {
            Phase::Growth
        }
    }
}

/// Des poids et leur nouvelle valeur, nommés comme dans `normal.ron` (`note.units`).
type Changes = BTreeMap<String, f64>;

/// Les écarts aux poids de Normal, par phase.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    growth: Changes,
    siege: Changes,
}

impl Campaign {
    /// Lit des poids écrits en RON et les valide, appliqués à ceux de Normal.
    pub fn from_ron(text: &str) -> Result<Campaign, AiParamsError> {
        let campaign: Campaign =
            ron::from_str(text).map_err(|error| AiParamsError::Ron(error.to_string()))?;
        // Invariant : les paramètres de Normal sont embarqués et validés par un test.
        let mut params = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
        for changes in [&campaign.growth, &campaign.siege] {
            for (name, &value) in changes {
                let weight = params.weight_mut(name);
                *weight.ok_or_else(|| AiParamsError::Unknown(name.clone()))? = value;
            }
            params.validate()?;
        }
        Ok(campaign)
    }

    pub fn embedded() -> Campaign {
        // Invariant : le fichier embarqué est lu et validé par un test (C1).
        Campaign::from_ron(CAMPAIGN).expect("poids de campagne embarqués valides")
    }

    /// Les poids de `phase`, à partir de ceux de `normal`.
    pub fn weights(&self, normal: &AiParams, phase: Phase) -> AiParams {
        let changes: &[&Changes] = match phase {
            Phase::Normal => &[],
            Phase::Growth => &[&self.growth],
            Phase::Siege => &[&self.growth, &self.siege],
        };
        let mut params = normal.clone();
        for (name, &value) in changes.iter().copied().flatten() {
            if let Some(weight) = params.weight_mut(name) {
                *weight = value;
            }
        }
        // Essai #402 : ce qu'un défenseur vaincu garde dans la note.
        if phase == Phase::Siege {
            for value in [15, 20, 30] {
                if crate::heuristic::trial(&format!("acquis{value}")) {
                    params.note.defenders = f64::from(value);
                }
            }
        }
        params
    }
}
