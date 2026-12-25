//! Spec #201 : les paramètres du joueur heuristique, un fichier RON par niveau
//! (`content/ai/facile.ron`, `normal.ron`), embarqués à la compilation (esprit de l'ADR 0005).
//! Aucun poids en constante dans le code : tout est ici.

use std::collections::BTreeMap;
use std::path::Path;

use arcanum_core::{AiLevel, DeedCard, EnemyColor, Site, Skill, Tactic};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const EASY: &str = include_str!("../../content/ai/facile.ron");
const NORMAL: &str = include_str!("../../content/ai/normal.ron");

/// Les paramètres d'un niveau.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiParams {
    pub planner: PlannerParams,
    pub note: NoteParams,
    pub goals: GoalParams,
    pub frontier: FrontierParams,
    pub rules: RuleParams,
}

/// La recherche en faisceau : profondeur (`None` : tout le tour), largeur, budget de coups simulés
/// et bruit ajouté à la valeur de chaque choix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerParams {
    pub horizon: Option<u32>,
    pub beam_width: usize,
    /// Places du faisceau réservées aux suites en combat (avenant 1, fil 5).
    pub combat_beam_width: usize,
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
    pub opponents: f64,
    pub team: f64,
    pub duel_opportunity: f64,
    /// Spec #206 : chaque Blessure donnée, cristal perdu ou unité épuisée chez un adversaire ce tour.
    pub setbacks: f64,
    /// Spec #206 (C67) : un jeton de mana promis à chaque tour à venir de la manche.
    pub future_mana: f64,
    /// Spec #206 (C68) : une unité disponible pour un tour à venir de la manche, par niveau.
    pub ready_units: f64,
    pub turn: f64,
    /// Une Blessure attendue d'une attaque non parée, en cours de combat.
    pub expected_wound: f64,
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
    /// Essai #358 : chaque tuile révélée, dans un scénario de cités à prendre.
    #[serde(default)]
    pub tiles: f64,
    /// Essai #358 : chaque défenseur d'une cité déjà vaincu.
    #[serde(default)]
    pub defenders: f64,
}

/// Le terme « buts » (avenant 1) : le poids de chaque sorte de but, la part du deuxième but, la
/// portée de la proximité, l'urgence et les tables des estimations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GoalParams {
    pub cities: f64,
    pub exploration: f64,
    pub combat: f64,
    pub recruitment: f64,
    /// Le deuxième but compte pour cette part (D8), dans `[0, 1]`.
    pub runner_up: f64,
    /// Portée de la proximité d'un but, en points de déplacement : au-delà, 0.
    pub reach: f64,
    pub urgency: f64,
    /// Part de la pioche dans les estimations de la manche, dans `[0, 1]`.
    pub deck_share: f64,
    /// Valeur des récompenses d'un site conquis, par site (0 par défaut).
    #[serde(default)]
    pub site_rewards: BTreeMap<Site, f64>,
    /// La conquête d'une cité, partagée entre les défenseurs qui restent (avenant 3).
    #[serde(default)]
    pub city_reward: f64,
    /// L'attirance vers un équipier au pied d'une cité (avenant 3).
    pub rally: RallyParams,
    /// Essai #358 : ce que vaut d'être au pied d'une cité à prendre, en plus de l'issue de l'assaut.
    #[serde(default)]
    pub siege: f64,
    /// Essai #358 : facteur de l'exploration tant qu'une cité connue reste à prendre.
    #[serde(default = "one")]
    pub besieging: f64,
    /// Essai #358 : le but suivi, la part des autres tant qu'il tient, et l'écart qui le fait changer.
    #[serde(skip)]
    pub aim: Option<super::goals::Target>,
    #[serde(default = "one")]
    pub others: f64,
    #[serde(default = "one")]
    pub switch: f64,
    /// Essai #358 : estimer l'assaut d'un site aux défenseurs cachés.
    #[serde(default)]
    pub night_assaults: bool,
}

fn one() -> f64 {
    1.0
}

/// Le facteur de la part d'un assaut coopératif : `beside` quand un équipier est au pied de la cité,
/// moins `per_hex` par case de plus, jamais sous `far`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RallyParams {
    pub beside: f64,
    pub per_hex: f64,
    pub far: f64,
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
    /// Une frontière atteinte en plein combat, dont la note ne voit pas encore les Blessures.
    pub combat: f64,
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
    #[error("{0} must be between 0 and 1: {1}")]
    OutOfRange(String, f64),
    #[error("{0} must be a finite number")]
    NotFinite(String),
    #[error("invalid RON: {0}")]
    Ron(String),
    #[error("cannot read the file: {0}")]
    Read(String),
}

impl PlannerParams {
    /// Les règles de cohérence du planificateur (spec #201, C12).
    pub fn validate(&self) -> Result<(), AiParamsError> {
        if self.beam_width == 0 {
            return Err(AiParamsError::BeamWidth);
        }
        if self.max_nodes == 0 {
            return Err(AiParamsError::MaxNodes);
        }
        if self.horizon == Some(0) {
            return Err(AiParamsError::Horizon);
        }
        if !self.noise.is_finite() || self.noise < 0.0 {
            return Err(AiParamsError::Noise(self.noise));
        }
        Ok(())
    }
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
        let text = std::fs::read_to_string(path)
            .map_err(|error| AiParamsError::Read(error.to_string()))?;
        AiParams::from_ron(&text)
    }

    /// Les paramètres embarqués d'un niveau du joueur heuristique ; `None` pour les autres.
    pub fn embedded(level: AiLevel) -> Option<AiParams> {
        let text = match level {
            AiLevel::Easy => EASY,
            AiLevel::Normal => NORMAL,
            AiLevel::Random | AiLevel::Hard | AiLevel::Expert => return None,
        };
        // Invariant : les fichiers embarqués sont lus et validés par un test (C11).
        Some(AiParams::from_ron(text).expect("paramètres embarqués valides"))
    }

    /// Les règles de cohérence (spec #201, C12).
    pub fn validate(&self) -> Result<(), AiParamsError> {
        self.planner.validate()?;
        let goals = &self.goals;
        for (name, value) in [
            ("goals.runner_up", goals.runner_up),
            ("goals.deck_share", goals.deck_share),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(AiParamsError::OutOfRange(name.to_string(), value));
            }
        }
        match self
            .weights()
            .into_iter()
            .find(|(_, value)| !value.is_finite())
        {
            Some((field, _)) => Err(AiParamsError::NotFinite(field)),
            None => Ok(()),
        }
    }

    /// Chaque poids, nommé comme dans le fichier.
    fn weights(&self) -> Vec<(String, f64)> {
        let note = &self.note;
        let values = &note.card_values;
        let frontier = &self.frontier;
        let goals = &self.goals;
        let named = [
            ("goals.cities", goals.cities),
            ("goals.exploration", goals.exploration),
            ("goals.combat", goals.combat),
            ("goals.recruitment", goals.recruitment),
            ("goals.runner_up", goals.runner_up),
            ("goals.reach", goals.reach),
            ("goals.urgency", goals.urgency),
            ("goals.deck_share", goals.deck_share),
            ("goals.city_reward", goals.city_reward),
            ("goals.rally.beside", goals.rally.beside),
            ("goals.rally.per_hex", goals.rally.per_hex),
            ("goals.rally.far", goals.rally.far),
            ("note.score", note.score),
            ("note.level_progress", note.level_progress),
            ("note.skill", note.skill),
            ("note.cards", note.cards),
            ("note.wound_in_hand", note.wound_in_hand),
            ("note.units", note.units),
            ("note.crystals", note.crystals),
            ("note.reputation", note.reputation),
            ("note.round_reserve", note.round_reserve),
            ("note.opponents", note.opponents),
            ("note.team", note.team),
            ("note.duel_opportunity", note.duel_opportunity),
            ("note.setbacks", note.setbacks),
            ("note.future_mana", note.future_mana),
            ("note.ready_units", note.ready_units),
            ("note.turn", note.turn),
            ("note.expected_wound", note.expected_wound),
            ("note.card_values.basic_action", values.basic_action),
            ("note.card_values.advanced_action", values.advanced_action),
            ("note.card_values.spell", values.spell),
            ("note.card_values.artifact", values.artifact),
            ("note.skill_value", note.skill_value),
            ("note.wounded_unit_factor", note.wounded_unit_factor),
            ("note.duel_reference_hand", note.duel_reference_hand),
            ("frontier.tile", frontier.tile),
            ("frontier.cards", frontier.cards),
            ("frontier.random", frontier.random),
            ("frontier.other_player", frontier.other_player),
            ("frontier.combat", frontier.combat),
        ];
        let mut weights: Vec<(String, f64)> = named
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect();
        let keyed = |name: &str, key: String, value: f64| (format!("{name}.{key}"), value);
        weights.extend(
            values
                .overrides
                .iter()
                .map(|(card, &v)| keyed("note.card_values.overrides", format!("{card:?}"), v)),
        );
        weights.extend(
            note.skill_overrides
                .iter()
                .map(|(skill, &v)| keyed("note.skill_overrides", format!("{skill:?}"), v)),
        );
        weights.extend(
            goals
                .site_rewards
                .iter()
                .map(|(site, &v)| keyed("goals.site_rewards", format!("{site:?}"), v)),
        );
        weights.extend(frontier.enemies.iter().flat_map(|(color, value)| {
            [
                keyed("frontier.enemies", format!("{color:?}.base"), value.base),
                keyed(
                    "frontier.enemies",
                    format!("{color:?}.per_level"),
                    value.per_level,
                ),
            ]
        }));
        weights.extend(
            self.rules
                .tactics
                .iter()
                .map(|(tactic, &v)| keyed("rules.tactics", format!("{tactic:?}"), v)),
        );
        weights
    }
}
