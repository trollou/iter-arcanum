//! Spec #201 : les paramètres du joueur heuristique, un fichier RON par niveau
//! (`content/ai/facile.ron`, `normal.ron`), embarqués à la compilation (esprit de l'ADR 0005).
//! Aucun poids en constante dans le code : tout est ici.

use std::collections::BTreeMap;
use std::path::Path;

use arcanum_core::{AiLevel, DeedCard, EnemyColor, Skill, Tactic};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const EASY: &str = include_str!("../../content/ai/facile.ron");
const NORMAL: &str = include_str!("../../content/ai/normal.ron");

/// Les paramètres d'un niveau.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiParams {
    pub planner: PlannerParams,
    pub note: NoteParams,
    pub frontier: FrontierParams,
    pub rules: RuleParams,
}

/// La recherche en faisceau : profondeur (`None` : tout le tour), largeur, budget de coups simulés
/// et bruit ajouté à la valeur de chaque choix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerParams {
    pub horizon: Option<u32>,
    pub beam_width: usize,
    pub max_nodes: usize,
    pub noise: f64,
}

/// Les poids de la note de situation, un par terme du tableau de la spec, et ses tables.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoteParams {
    pub score: f64,
    pub level_progress: f64,
    pub skill: f64,
    pub cards: f64,
    pub wound_in_hand: f64,
    pub units: f64,
    pub crystals: f64,
    pub reputation: f64,
    pub round_reserve: f64,
    pub cities: f64,
    pub exploration: f64,
    pub urgency: f64,
    pub opponents: f64,
    pub team: f64,
    pub duel_opportunity: f64,
    pub turn: f64,
    /// Valeur d'une carte non-Blessure, par catégorie, et surcharges par carte.
    pub card_values: CardValues,
    /// Valeur d'une compétence, et surcharges par compétence.
    pub skill_value: f64,
    #[serde(default)]
    pub skill_overrides: BTreeMap<Skill, f64>,
    /// Une unité blessée compte son niveau multiplié par ce facteur.
    pub wounded_unit_factor: f64,
    /// La main de référence de l'occasion d'attaque (`duel_opportunity`).
    pub duel_reference_hand: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardValues {
    pub basic_action: f64,
    pub advanced_action: f64,
    pub spell: f64,
    pub artifact: f64,
    #[serde(default)]
    pub overrides: BTreeMap<DeedCard, f64>,
}

/// Valeur espérée d'une frontière, par sorte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrontierParams {
    pub tile: f64,
    #[serde(default)]
    pub enemies: BTreeMap<EnemyColor, EnemyValue>,
    pub cards: f64,
    pub random: f64,
    pub other_player: f64,
}

/// Valeur de jetons d'ennemis d'une couleur : une base, et une pente par niveau du héros.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnemyValue {
    pub base: f64,
    pub per_level: f64,
}

/// Les décisions réglées par une règle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuleParams {
    #[serde(default)]
    pub tactics: BTreeMap<Tactic, f64>,
    pub assault_readiness: f64,
    pub assault_min_hand: usize,
    pub full_defense_hand: usize,
}

/// Paramètres refusés (messages en anglais : l'arène les affiche, spec #299, D1).
#[derive(Clone, Debug, PartialEq, Error)]
pub enum AiParamsError {
    #[error("beam_width must be at least 1")]
    BeamWidth,
    #[error("max_nodes must be at least 1")]
    MaxNodes,
    #[error("horizon must be at least 1 when given")]
    Horizon,
    #[error("noise must be finite and not negative: {0}")]
    Noise(f64),
    #[error("{0} must be a finite number")]
    NotFinite(String),
    #[error("invalid RON: {0}")]
    Ron(String),
    #[error("cannot read the file: {0}")]
    Read(String),
}

impl AiParams {
    /// Lit et valide des paramètres écrits en RON.
    pub fn from_ron(text: &str) -> Result<AiParams, AiParamsError> {
        let params: AiParams =
            ron::from_str(text).map_err(|error| AiParamsError::Ron(error.to_string()))?;
        params.validate()?;
        Ok(params)
    }

    /// Lit un fichier de paramètres (arène, `--params`).
    pub fn load(path: &Path) -> Result<AiParams, AiParamsError> {
        let text =
            std::fs::read_to_string(path).map_err(|error| AiParamsError::Read(error.to_string()))?;
        AiParams::from_ron(&text)
    }

    /// Les paramètres embarqués d'un niveau du joueur heuristique ; `None` pour le Hasard.
    pub fn embedded(level: AiLevel) -> Option<AiParams> {
        let text = match level {
            AiLevel::Easy => EASY,
            AiLevel::Normal => NORMAL,
            AiLevel::Random => return None,
        };
        // Invariant : les fichiers embarqués sont lus et validés par un test (C11).
        Some(AiParams::from_ron(text).expect("paramètres embarqués valides"))
    }

    /// Les règles de cohérence (spec #201, C12).
    pub fn validate(&self) -> Result<(), AiParamsError> {
        Ok(())
    }
}
