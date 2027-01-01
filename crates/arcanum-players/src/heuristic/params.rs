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
    /// Spec #358 : chaque défenseur de cité vaincu, acquis d'un tour à l'autre.
    #[serde(default)]
    pub defenders: f64,
    /// Spec #358 : en moins, chaque tuile encore dans la pioche d'un scénario de cités à prendre.
    #[serde(default)]
    pub tiles: f64,
    /// Spec #439 : être de retour sur le portail fermé, pendant la dernière manche d'Un seul reviendra : la
    /// moitié pour la proximité, la moitié dessus, seul.
    #[serde(default)]
    pub homecoming: f64,
    /// Spec #439 : portée de cette proximité, en points de déplacement : au-delà, 0.
    #[serde(default)]
    pub homecoming_reach: f64,
    /// Spec #439 : sur le portail ouvert, qui élimine à la fin du premier Jour.
    #[serde(default)]
    pub open_portal: f64,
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
    /// Spec #358 : facteur de l'exploration tant qu'une cité connue reste à prendre.
    #[serde(default = "unchanged")]
    pub besieging: f64,
}

fn unchanged() -> f64 {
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
    #[error("unknown weight: {0}")]
    Unknown(String),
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

    /// Chaque poids simple (hors des tables), nommé comme dans le fichier.
    fn named_weights(&mut self) -> [(&'static str, &mut f64); 47] {
        let note = &mut self.note;
        let values = &mut note.card_values;
        let frontier = &mut self.frontier;
        let goals = &mut self.goals;
        [
            ("goals.cities", &mut goals.cities),
            ("goals.exploration", &mut goals.exploration),
            ("goals.combat", &mut goals.combat),
            ("goals.recruitment", &mut goals.recruitment),
            ("goals.runner_up", &mut goals.runner_up),
            ("goals.reach", &mut goals.reach),
            ("goals.urgency", &mut goals.urgency),
            ("goals.deck_share", &mut goals.deck_share),
            ("goals.city_reward", &mut goals.city_reward),
            ("goals.besieging", &mut goals.besieging),
            ("goals.rally.beside", &mut goals.rally.beside),
            ("goals.rally.per_hex", &mut goals.rally.per_hex),
            ("goals.rally.far", &mut goals.rally.far),
            ("note.score", &mut note.score),
            ("note.level_progress", &mut note.level_progress),
            ("note.skill", &mut note.skill),
            ("note.cards", &mut note.cards),
            ("note.wound_in_hand", &mut note.wound_in_hand),
            ("note.units", &mut note.units),
            ("note.crystals", &mut note.crystals),
            ("note.reputation", &mut note.reputation),
            ("note.round_reserve", &mut note.round_reserve),
            ("note.opponents", &mut note.opponents),
            ("note.team", &mut note.team),
            ("note.duel_opportunity", &mut note.duel_opportunity),
            ("note.setbacks", &mut note.setbacks),
            ("note.future_mana", &mut note.future_mana),
            ("note.ready_units", &mut note.ready_units),
            ("note.turn", &mut note.turn),
            ("note.expected_wound", &mut note.expected_wound),
            ("note.card_values.basic_action", &mut values.basic_action),
            (
                "note.card_values.advanced_action",
                &mut values.advanced_action,
            ),
            ("note.card_values.spell", &mut values.spell),
            ("note.card_values.artifact", &mut values.artifact),
            ("note.skill_value", &mut note.skill_value),
            ("note.wounded_unit_factor", &mut note.wounded_unit_factor),
            ("note.duel_reference_hand", &mut note.duel_reference_hand),
            ("note.defenders", &mut note.defenders),
            ("note.tiles", &mut note.tiles),
            ("note.homecoming", &mut note.homecoming),
            ("note.homecoming_reach", &mut note.homecoming_reach),
            ("note.open_portal", &mut note.open_portal),
            ("frontier.tile", &mut frontier.tile),
            ("frontier.cards", &mut frontier.cards),
            ("frontier.random", &mut frontier.random),
            ("frontier.other_player", &mut frontier.other_player),
            ("frontier.combat", &mut frontier.combat),
        ]
    }

    /// Spec #358 : le poids simple de ce nom ; `None` s'il n'existe pas.
    pub fn weight_mut(&mut self, name: &str) -> Option<&mut f64> {
        self.named_weights()
            .into_iter()
            .find_map(|(known, weight)| (known == name).then_some(weight))
    }

    /// Ces paramètres avec les poids `changes` remplacés, nommés comme dans le fichier, et validés.
    pub fn with_weights(&self, changes: &BTreeMap<String, f64>) -> Result<AiParams, AiParamsError> {
        let mut params = self.clone();
        for (name, &value) in changes {
            let weight = params.weight_mut(name);
            *weight.ok_or_else(|| AiParamsError::Unknown(name.clone()))? = value;
        }
        params.validate()?;
        Ok(params)
    }

    /// Chaque poids et sa valeur, tables comprises.
    fn weights(&self) -> Vec<(String, f64)> {
        let note = &self.note;
        let mut copy = self.clone();
        let mut weights: Vec<(String, f64)> = copy
            .named_weights()
            .into_iter()
            .map(|(name, value)| (name.to_string(), *value))
            .collect();
        let keyed = |name: &str, key: String, value: f64| (format!("{name}.{key}"), value);
        weights.extend(
            note.card_values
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
            self.goals
                .site_rewards
                .iter()
                .map(|(site, &v)| keyed("goals.site_rewards", format!("{site:?}"), v)),
        );
        weights.extend(self.frontier.enemies.iter().flat_map(|(color, value)| {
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
