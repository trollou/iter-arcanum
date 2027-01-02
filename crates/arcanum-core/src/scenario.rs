//! Scénario : une valeur que la mise en place consulte, jamais du code de mise en place (spec 012).

use std::ops::RangeInclusive;

use rand::seq::SliceRandom;
use thiserror::Error;

use crate::board::{TileId, TileKind, TilePosition, base_game_tiles};
use crate::{AdvancedActionSet, DummyRule, GameRng, TacticOrder, TacticRemoval, TacticRule};

/// Identifiant d'un scénario : sert à son nom (clé de libellé).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ScenarioId {
    /// Notre scénario d'entraînement, absent du livret.
    Sandbox,
    /// « Première reconnaissance » en solo (MKUE p. 18 ; spec 063).
    FirstReconnaissance,
    /// « Conquête en solitaire » (MKUE p. 19 ; spec 064).
    SoloConquest,
    /// « Conquête éclair », de 2 à 4 joueurs (MKUE p. 19, *Blitz Conquest* ; spec #193).
    BlitzConquest,
    /// « Conquête totale », de 2 à 4 joueurs (MKUE p. 19, *Full Conquest* ; spec #193, D1).
    FullConquest,
    /// « Coopération totale », à 2 ou 3 joueurs (MKUE p. 20, *Full Cooperation* ; spec #198, D7).
    FullCooperation,
    /// « Coopération éclair », à 2 ou 3 joueurs (MKUE p. 20, *Blitz Cooperation* ; spec #198, D7).
    BlitzCooperation,
    /// « Un seul reviendra », de 2 à 4 joueurs (MKUE p. 22, *One to Return* ; spec #439).
    OneToReturn,
}

impl ScenarioId {
    /// Scénarios jouables, dans l'ordre de l'écran de nouvelle partie (spec 065).
    /// Spec 064, Q4 : l'ordre de la liste de l'écran de nouvelle partie.
    /// Spec #193, C26 : les deux conquêtes à plusieurs avant le bac à sable.
    /// Spec #198, D7 : les deux coopérations après elles.
    pub const ALL: [ScenarioId; 8] = [
        ScenarioId::FirstReconnaissance,
        ScenarioId::SoloConquest,
        ScenarioId::BlitzConquest,
        ScenarioId::FullConquest,
        ScenarioId::BlitzCooperation,
        ScenarioId::FullCooperation,
        ScenarioId::OneToReturn,
        ScenarioId::Sandbox,
    ];

    /// Clé de libellé du nom : arcanum-core ne manipule que des clés (ADR 0003).
    pub fn label_key(self) -> &'static str {
        match self {
            ScenarioId::Sandbox => "scenario.sandbox.name",
            ScenarioId::FirstReconnaissance => "scenario.first_reconnaissance.name",
            ScenarioId::SoloConquest => "scenario.solo_conquest.name",
            ScenarioId::BlitzConquest => "scenario.blitz_conquest.name",
            ScenarioId::FullConquest => "scenario.full_conquest.name",
            ScenarioId::FullCooperation => "scenario.full_cooperation.name",
            ScenarioId::BlitzCooperation => "scenario.blitz_cooperation.name",
            ScenarioId::OneToReturn => "scenario.one_to_return.name",
        }
    }
}

/// Nombre de colonnes d'une forme ouverte (MKUE p. 14).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Columns {
    Three,
    Four,
    Five,
}

/// Forme du plateau de jeu (MKUE p. 14) : où une tuile peut être posée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MapShape {
    /// En pyramide : tuile de départ A, ouverture de 60° entre `A` et `B`.
    Wedge,
    /// En pyramide standard (MKUE p. 14, *Wedge Map* ; spec 064) : comme `Wedge`, plus le refus des
    /// tuiles royaume sur la côte, les emplacements `i = 0` ou `j = 0`.
    StandardWedge,
    /// Ouverte : tuile de départ B, ouverture de 120°, colonnes limitées.
    Open(Columns),
}

impl MapShape {
    /// Vrai si une tuile peut être posée à cet emplacement (pas derrière la côte, MKUE p. 7, 5.a).
    pub fn allows(self, position: TilePosition) -> bool {
        let (i, j) = position.lattice();
        match self {
            MapShape::Wedge | MapShape::StandardWedge => i >= 0 && j >= 0,
            MapShape::Open(columns) => {
                // Avec 4 colonnes, la colonne en plus est du côté de `A − B` (MKUE p. 14).
                let (lowest, highest) = match columns {
                    Columns::Three => (-1, 1),
                    Columns::Four => (-2, 1),
                    Columns::Five => (-2, 2),
                };
                i >= 0 && i + j >= 0 && (lowest..=highest).contains(&j)
            }
        }
    }

    /// Face de la tuile de départ : elle découle de la forme (MKUE p. 14).
    pub fn starting_tile(self) -> TileId {
        match self {
            MapShape::Wedge | MapShape::StandardWedge => TileId::StartingA,
            MapShape::Open(_) => TileId::StartingB,
        }
    }

    /// Emplacements des tuiles révélées à la mise en place, dans l'ordre de révélation
    /// (MKUE p. 3, illustration p. 14).
    pub fn first_positions(self) -> Vec<TilePosition> {
        let b = TilePosition::from_lattice(0, 1);
        let a = TilePosition::from_lattice(1, 0);
        match self {
            MapShape::Wedge | MapShape::StandardWedge => vec![b, a],
            MapShape::Open(_) => vec![b, a, TilePosition::from_lattice(1, -1)],
        }
    }
}

/// Ordre des tuiles de campagne dans la pioche.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum CountrysideOrder {
    /// Tirées au hasard (MKUE p. 3).
    Random,
    /// Les tuiles 1 à n, la 1 sur le dessus (« Première reconnaissance », MKUE p. 18).
    ByNumber,
}

/// Composition de la pioche de tuiles (MKUE p. 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct TileDeckRecipe {
    pub countryside: u8,
    pub countryside_order: CountrysideOrder,
    pub core_city: u8,
    pub core_non_city: u8,
}

/// Fin du scénario (MKUE p. 18, *Scenario End* ; spec 063), point d'extension.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum ScenarioEnd {
    /// La limite de manches seule (MKUE p. 4, 5.a) : le bac à sable.
    #[default]
    RoundLimit,
    /// En plus, un dernier tour après la révélation d'une cité (MKUE p. 18, *First Reconnaissance*).
    CityRevealed,
    /// En plus, un dernier tour après la conquête de toutes les cités du scénario (MKUE p. 19,
    /// *Solo Conquest* ; spec 064).
    AllCitiesConquered,
}

/// Décompte final du scénario (spec 063), point d'extension.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum FinalScoring {
    /// La partie s'arrête sans score : le bac à sable.
    #[default]
    None,
    /// La gloire et les Hauts Faits, sans bonus de titre (MKUE p. 18, *Solo Variant* ; p. 15).
    AchievementsWithoutTitles,
    /// Les mêmes, plus les points des cités et du temps (MKUE p. 19, *Scoring* ; spec 064).
    SoloConquest,
    /// La gloire et les Hauts Faits avec titres, à plusieurs (MKUE p. 18, *Scoring* ; p. 15 ;
    /// spec #191).
    AchievementsWithTitles,
    /// Les mêmes, plus les points de cités et le Conquérant de cités (MKUE p. 19, *Scoring* ;
    /// spec #193).
    CompetitiveConquest,
    /// Un score d'équipe : la plus faible Gloire, le meilleur de chaque Haut Fait, les cités et le
    /// temps (MKUE p. 20, *Scoring* ; spec #198).
    Cooperative,
    /// Sans points : gagne qui est sur le portail, sinon personne (MKUE p. 22, *The Winner* ;
    /// spec #439).
    OnPortal,
}

/// Spec #193 : le nombre de joueurs qu'un scénario accepte (remplace `multiplayer()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayerCount {
    /// Un seul joueur : Conquête en solitaire, bac à sable (spec #191, D4).
    Solo,
    /// De 2 à 4 : les conquêtes compétitives (MKUE p. 19).
    Several,
    /// De 1 à 4 : Première reconnaissance.
    SoloOrSeveral,
    /// 2 ou 3 : les coopérations (MKUE p. 20 ; spec #198, D1).
    Cooperative,
}

impl PlayerCount {
    /// Vrai si le scénario se joue à `players` joueurs (de 1 à 4 de toute façon) ; les
    /// coopérations à 2 ou 3 seulement (spec #198, D1).
    pub fn allows(self, players: usize) -> bool {
        match players {
            1 => self.allows_solo(),
            4 => self.allows_several() && self != PlayerCount::Cooperative,
            _ => self.allows_several(),
        }
    }

    /// Vrai si le scénario se joue seul.
    pub fn allows_solo(self) -> bool {
        !matches!(self, PlayerCount::Several | PlayerCount::Cooperative)
    }

    /// Vrai si le scénario se joue à plusieurs.
    pub fn allows_several(self) -> bool {
        self != PlayerCount::Solo
    }
}

/// Spec #193 : le coup de pouce de Conquête éclair (MKUE p. 19, *Special Rules*), absent des
/// autres scénarios ; absent d'une sauvegarde d'avant, aucun.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum BlitzRule {
    #[default]
    None,
    /// 1 Gloire et Réputation +2 au départ, un dé et une unité de plus, Gloire de ligne.
    Blitz,
}

impl BlitzRule {
    /// La Gloire de chaque joueur à la mise en place.
    pub fn starting_fame(self) -> u32 {
        match self {
            BlitzRule::None => 0,
            BlitzRule::Blitz => 1,
        }
    }

    /// La Réputation de chaque joueur à la mise en place.
    pub fn starting_reputation(self) -> i8 {
        match self {
            BlitzRule::None => 0,
            BlitzRule::Blitz => 2,
        }
    }

    /// Dés de plus dans la Source et unités de plus dans l'offre (FAQ p1 ; Compendium, *Setup* S1).
    pub fn extra(self) -> usize {
        match self {
            BlitzRule::None => 0,
            BlitzRule::Blitz => 1,
        }
    }

    /// Chaque ligne franchie sur la piste de gloire donne 1 Gloire de plus.
    pub fn line_fame(self) -> bool {
        self == BlitzRule::Blitz
    }
}

/// Les sorts d'un scénario (spec 064).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum SpellSet {
    /// Les 20 ; aussi la valeur d'une sauvegarde d'avant la spec 064.
    #[default]
    All,
    /// Sans les quatre sorts compétitifs, ceux qui visent les autres joueurs (MKUE p. 19,
    /// *Cards and Skills*).
    WithoutCompetitive,
}

/// Refus de créer un scénario incohérent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum ScenarioError {
    #[error("{requested} tuiles de campagne demandées, {available} disponibles")]
    TooManyCountryside { requested: u8, available: usize },
    #[error("{requested} tuiles royaume de cité demandées, {available} disponibles")]
    TooManyCoreCity { requested: u8, available: usize },
    #[error("{requested} tuiles royaume sans cité demandées, {available} disponibles")]
    TooManyCoreNonCity { requested: u8, available: usize },
    #[error(
        "la forme révèle {needed} tuiles à la mise en place, la pioche n'a que {countryside} tuiles de campagne"
    )]
    NotEnoughForSetup { needed: usize, countryside: u8 },
    #[error("un scénario dure au moins une manche")]
    NoRound,
    #[error("un joueur fantôme suppose des tactiques")]
    DummyWithoutTactics,
    #[error("niveaux de cité invalides : une liste de 1 à {max} niveaux, chacun de 1 à 11")]
    InvalidCityLevels { max: usize },
    /// Spec #502 (L1).
    #[error("une Mégapole a un niveau de {min} à {max}")]
    InvalidMegapolisLevel { min: u8, max: u8 },
    #[error("une Mégapole suppose des cités ouvertes, trois au plus")]
    MegapolisNotAllowed,
    #[error("une fin par conquête suppose des cités ouvertes et des tuiles royaume de cité")]
    ConquestWithoutCities,
}

/// Le plus de cités qu'un scénario puisse révéler : autant que de tuiles royaume de cité.
pub const MAX_CITIES: usize = 4;

/// Les niveaux que montre la figurine d'une cité (MKUE p. 18, *City Levels*).
const MIN_CITY_LEVEL: u8 = 1;
const MAX_CITY_LEVEL: u8 = 11;

/// Les niveaux d'une Mégapole : ceux de ses deux moitiés ajoutés (MKUE p. 18, *Megapolis* ; spec #502,
/// D3).
pub const MIN_MEGAPOLIS_LEVEL: u8 = 2 * MIN_CITY_LEVEL;
pub const MAX_MEGAPOLIS_LEVEL: u8 = 2 * MAX_CITY_LEVEL;

/// Le plus de cités d'un scénario qui permet une Mégapole (MKUE p. 18, *Megapolis*).
const MAX_CITIES_WITH_MEGAPOLIS: u8 = 3;

/// Les niveaux des cités d'un scénario, dans l'ordre de révélation (MKUE p. 18, *City Levels* ;
/// spec 062). Un tableau borné plutôt qu'un `Vec`, pour que `Scenario` reste `Copy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct CityLevels {
    levels: [u8; MAX_CITIES],
    count: u8,
}

impl CityLevels {
    /// Refusé si la liste est vide, trop longue, ou si un niveau sort de 1 à 11.
    pub fn new(levels: &[u8]) -> Result<CityLevels, ScenarioError> {
        let invalid = ScenarioError::InvalidCityLevels { max: MAX_CITIES };
        if levels.is_empty()
            || levels.len() > MAX_CITIES
            || levels
                .iter()
                .any(|level| !(MIN_CITY_LEVEL..=MAX_CITY_LEVEL).contains(level))
        {
            return Err(invalid);
        }
        let mut array = [0; MAX_CITIES];
        for (slot, &level) in array.iter_mut().zip(levels) {
            *slot = level;
        }
        Ok(CityLevels {
            levels: array,
            count: u8::try_from(levels.len()).map_err(|_| invalid)?,
        })
    }

    /// Le niveau de la `index`-ième cité révélée (0 pour la première) ; au-delà de la liste, le
    /// dernier (spec 062).
    pub fn level(&self, index: usize) -> u8 {
        let levels = self.as_slice();
        levels
            .get(index)
            .or(levels.last())
            .copied()
            .unwrap_or_default()
    }

    /// Spec #438 (MKUE p. 18, *City Levels*) : `change` ajouté à chaque niveau, ramené entre 1 et 11.
    fn adjusted(mut self, change: i8) -> CityLevels {
        for level in &mut self.levels[..usize::from(self.count)] {
            *level = level
                .saturating_add_signed(change)
                .clamp(MIN_CITY_LEVEL, MAX_CITY_LEVEL);
        }
        self
    }

    /// Les niveaux, dans l'ordre.
    pub fn as_slice(&self) -> &[u8] {
        &self.levels[..usize::from(self.count)]
    }
}

/// La règle des cités d'un scénario (spec 062) : fermées (ni niveau, ni défenseurs, ni entrée ;
/// Première reconnaissance, MKUE p. 18), ou ouvertes avec leurs niveaux.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum CityRule {
    /// Aussi la valeur d'une sauvegarde d'avant la spec 062.
    #[default]
    Closed,
    Levels(CityLevels),
}

/// Un scénario cohérent : il n'existe que par [`Scenario::new`], qui le valide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Scenario {
    id: ScenarioId,
    shape: MapShape,
    tile_deck: TileDeckRecipe,
    /// Nombre de manches : la dernière finie, la partie est terminée (MKUE p. 4, 5.a ; spec 023).
    rounds: u8,
    /// Gloire rapportée par chaque tuile révélée par le joueur (spec 063). Les champs de la spec
    /// 063 manquent dans une sauvegarde d'avant : ils prennent les valeurs du bac à sable (L6).
    #[serde(default)]
    fame_per_tile: u8,
    #[serde(default)]
    end: ScenarioEnd,
    #[serde(default)]
    scoring: FinalScoring,
    /// Spec 050 : unités d'élite dans la pioche et l'offre, actions avancées toutes ou 1 à 16, au
    /// moins une unité de village dans l'offre de la mise en place. Absents d'une sauvegarde
    /// d'avant : les valeurs du bac à sable.
    #[serde(default = "yes")]
    elite_units: bool,
    #[serde(default)]
    advanced_actions: AdvancedActionSet,
    #[serde(default)]
    village_unit_at_setup: bool,
    /// Spec 060 : la règle des tactiques ; absente d'une sauvegarde d'avant, pas de tactique (C40).
    #[serde(default)]
    tactics: TacticRule,
    /// Spec 061 : le joueur fantôme ; absent d'une sauvegarde d'avant, pas de fantôme (C35).
    #[serde(default)]
    dummy: DummyRule,
    /// Spec 062 : les cités ; absentes d'une sauvegarde d'avant, fermées (C36).
    #[serde(default)]
    cities: CityRule,
    /// Spec 064 : les sorts ; absents d'une sauvegarde d'avant, tous (C25).
    #[serde(default)]
    spells: SpellSet,
    /// Spec #193 : le coup de pouce de Conquête éclair ; absent d'une sauvegarde d'avant, aucun.
    #[serde(default)]
    blitz: BlitzRule,
    /// Spec #194 : combat entre joueurs permis ; absent d'une sauvegarde d'avant, non.
    #[serde(default)]
    player_combat: bool,
    /// Spec #198 : les joueurs forment une seule équipe (MKUE p. 15, *Team Rules*) ; absent d'une
    /// sauvegarde d'avant, non.
    #[serde(default)]
    team: bool,
    /// Spec #274 : assaut coopératif de cité permis dans une Conquête (option de la nouvelle partie) ;
    /// absent d'une sauvegarde d'avant, non.
    #[serde(default)]
    cooperative_assault: bool,
    /// Spec #206 : compétences et sorts contre les autres joueurs (option de la nouvelle partie) ;
    /// absent d'une sauvegarde d'avant, non.
    #[serde(default)]
    interactions: bool,
    /// Spec #438 : ajouté au niveau de toutes les cités (option de la nouvelle partie) ; absent d'une
    /// sauvegarde d'avant, 0.
    #[serde(default)]
    city_level_change: i8,
    /// Spec #438 : la couleur d'une cité est tirée à sa révélation (option de la nouvelle partie) ;
    /// absent d'une sauvegarde d'avant, non.
    #[serde(default)]
    random_cities: bool,
    /// Spec #502 : la dernière cité révélée est une Mégapole de ce niveau (option de la nouvelle
    /// partie) ; absent d'une sauvegarde d'avant, aucune.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    megapolis: Option<u8>,
    /// Spec #439 : la version épique de *One to Return* (option de la nouvelle partie) ; absente d'une
    /// sauvegarde d'avant, non.
    #[serde(default)]
    epic: bool,
}

fn yes() -> bool {
    true
}

impl Scenario {
    pub fn new(
        id: ScenarioId,
        shape: MapShape,
        tile_deck: TileDeckRecipe,
        rounds: u8,
        fame_per_tile: u8,
        end: ScenarioEnd,
        scoring: FinalScoring,
    ) -> Result<Scenario, ScenarioError> {
        if rounds == 0 {
            return Err(ScenarioError::NoRound);
        }
        let check = |requested: u8, available: usize, error: fn(u8, usize) -> ScenarioError| {
            if usize::from(requested) > available {
                Err(error(requested, available))
            } else {
                Ok(())
            }
        };
        check(
            tile_deck.countryside,
            countryside_tiles().len(),
            |requested, available| ScenarioError::TooManyCountryside {
                requested,
                available,
            },
        )?;
        check(
            tile_deck.core_city,
            core_tiles(true).len(),
            |requested, available| ScenarioError::TooManyCoreCity {
                requested,
                available,
            },
        )?;
        check(
            tile_deck.core_non_city,
            core_tiles(false).len(),
            |requested, available| ScenarioError::TooManyCoreNonCity {
                requested,
                available,
            },
        )?;
        // Les premières tuiles révélées sont des tuiles de campagne, au-dessus de la pioche.
        let needed = shape.first_positions().len();
        if usize::from(tile_deck.countryside) < needed {
            return Err(ScenarioError::NotEnoughForSetup {
                needed,
                countryside: tile_deck.countryside,
            });
        }
        let scenario = Scenario {
            id,
            shape,
            tile_deck,
            rounds,
            fame_per_tile,
            end,
            scoring,
            elite_units: true,
            advanced_actions: AdvancedActionSet::All,
            village_unit_at_setup: false,
            tactics: TacticRule::None,
            dummy: DummyRule::None,
            cities: CityRule::Closed,
            spells: SpellSet::All,
            blitz: BlitzRule::None,
            player_combat: false,
            team: false,
            cooperative_assault: false,
            interactions: false,
            city_level_change: 0,
            random_cities: false,
            megapolis: None,
            epic: false,
        };
        scenario.check_conquest()?;
        Ok(scenario)
    }

    /// Bac à sable : le plateau de jeu de « Première reconnaissance » en solo (MKUE p. 18).
    pub fn sandbox() -> Scenario {
        Scenario {
            id: ScenarioId::Sandbox,
            shape: MapShape::Wedge,
            tile_deck: TileDeckRecipe {
                countryside: 8,
                countryside_order: CountrysideOrder::ByNumber,
                core_city: 1,
                core_non_city: 2,
            },
            // « Première reconnaissance » en solo : 2 jours et 2 nuits (MKUE p. 18).
            rounds: 4,
            fame_per_tile: 0,
            end: ScenarioEnd::RoundLimit,
            scoring: FinalScoring::None,
            // Spec 050, Q8 : les élites et les 28 actions avancées, pour les tests.
            elite_units: true,
            advanced_actions: AdvancedActionSet::All,
            village_unit_at_setup: false,
            // Spec 060 (Q2) : pas de tactique, pour garder ses tests et ses parties préparées.
            tactics: TacticRule::None,
            dummy: DummyRule::None,
            // Spec 062 (Q1) : une cité de niveau 5.
            cities: CityRule::Levels(CityLevels {
                levels: [5, 0, 0, 0],
                count: 1,
            }),
            spells: SpellSet::All,
            blitz: BlitzRule::None,
            player_combat: false,
            team: false,
            cooperative_assault: false,
            interactions: false,
            city_level_change: 0,
            random_cities: false,
            megapolis: None,
            epic: false,
        }
    }

    /// « Première reconnaissance » en solo (MKUE p. 18) : le plateau de jeu du bac à sable, 1 gloire
    /// par tuile révélée, un dernier tour après la cité, le décompte des Hauts Faits sans titres
    /// (spec 063), et le joueur fantôme (spec 061), que `without_dummy` retire.
    pub fn first_reconnaissance() -> Scenario {
        Scenario {
            id: ScenarioId::FirstReconnaissance,
            fame_per_tile: 1,
            end: ScenarioEnd::CityRevealed,
            scoring: FinalScoring::AchievementsWithoutTitles,
            // MKUE p. 18, *Special Rules* ; Compendium, *Miscellaneous* S8 (spec 050, Q3).
            elite_units: false,
            advanced_actions: AdvancedActionSet::FirstSixteen,
            village_unit_at_setup: true,
            // MKUE p. 18, *Solo Variant* ; p. 19, *Special Rules* (spec 060).
            tactics: TacticRule::Chosen {
                order: TacticOrder::PlayerFirst,
                removal: TacticRemoval::AllTaken,
            },
            // MKUE p. 18, *Solo Variant* : *Use a Dummy player* (spec 061, Q1).
            dummy: DummyRule::Standard,
            // MKUE p. 18 : *Cities cannot be conquered nor entered* (spec 062, Q2).
            cities: CityRule::Closed,
            ..Scenario::sandbox()
        }
    }

    /// « Conquête en solitaire » (MKUE p. 19 ; spec 064).
    pub fn solo_conquest() -> Scenario {
        Scenario {
            id: ScenarioId::SoloConquest,
            // MKUE p. 19, *Map* ; p. 14, *Wedge Map* : pas de tuile royaume sur la côte.
            shape: MapShape::StandardWedge,
            // 7 tuiles de campagne mélangées, 2 royaume de cité, 2 sans cité (MKUE p. 19 ; p. 3).
            tile_deck: TileDeckRecipe {
                countryside: 7,
                countryside_order: CountrysideOrder::Random,
                core_city: 2,
                core_non_city: 2,
            },
            // Jour, Nuit, Jour, Nuit, Jour, Nuit.
            rounds: 6,
            fame_per_tile: 0,
            end: ScenarioEnd::AllCitiesConquered,
            scoring: FinalScoring::SoloConquest,
            elite_units: true,
            advanced_actions: AdvancedActionSet::All,
            village_unit_at_setup: false,
            // MKUE p. 19, *Special Rules* (spec 060).
            tactics: TacticRule::Chosen {
                order: TacticOrder::PlayerFirst,
                removal: TacticRemoval::AllTaken,
            },
            // MKUE p. 19, *Dummy Player* : *one standard Dummy player* (Q3 : obligatoire).
            dummy: DummyRule::Standard,
            // MKUE p. 19, *Cities* : la première révélée de niveau 5, la seconde de niveau 8.
            cities: CityRule::Levels(CityLevels {
                levels: [5, 8, 0, 0],
                count: 2,
            }),
            // MKUE p. 19, *Cards and Skills*.
            spells: SpellSet::WithoutCompetitive,
            blitz: BlitzRule::None,
            player_combat: false,
            team: false,
            cooperative_assault: false,
            interactions: false,
            city_level_change: 0,
            random_cities: false,
            megapolis: None,
            epic: false,
        }
    }

    /// « Conquête éclair » (MKUE p. 19 ; spec #193), telle qu'à 2 joueurs ; `for_players` la met
    /// à la taille de la partie.
    pub fn blitz_conquest() -> Scenario {
        Scenario {
            id: ScenarioId::BlitzConquest,
            // MKUE p. 19, *Map* : 6 tuiles de campagne à 2 joueurs, une royaume de cité par
            // joueur, une sans cité de moins.
            tile_deck: TileDeckRecipe {
                countryside: 6,
                countryside_order: CountrysideOrder::Random,
                core_city: 2,
                core_non_city: 1,
            },
            rounds: 4,
            // MKUE p. 19, *Cities* : toutes de niveau 3.
            cities: CityRule::Levels(CityLevels {
                levels: [3, 0, 0, 0],
                count: 1,
            }),
            blitz: BlitzRule::Blitz,
            ..Scenario::full_conquest()
        }
    }

    /// « Conquête totale » (MKUE p. 19 ; spec #193, D1), telle qu'à 2 joueurs.
    pub fn full_conquest() -> Scenario {
        Scenario {
            id: ScenarioId::FullConquest,
            tile_deck: TileDeckRecipe {
                countryside: 8,
                countryside_order: CountrysideOrder::Random,
                core_city: 2,
                core_non_city: 1,
            },
            // MKUE p. 19, *Cities* : toutes de niveau 4.
            cities: CityRule::Levels(CityLevels {
                levels: [4, 0, 0, 0],
                count: 1,
            }),
            // Spec #191 : tactiques par Gloire croissante, toutes reprises (MKUE p. 4, 3).
            tactics: TacticRule::Chosen {
                order: TacticOrder::LowestFame,
                removal: TacticRemoval::NoneRemoved,
            },
            dummy: DummyRule::None,
            scoring: FinalScoring::CompetitiveConquest,
            // Spec #194 : MKUE p. 19, rien ne l'interdit.
            player_combat: true,
            ..Scenario::solo_conquest()
        }
    }

    /// Le scénario d'un identifiant (spec 065).
    pub fn of(id: ScenarioId) -> Scenario {
        match id {
            ScenarioId::Sandbox => Scenario::sandbox(),
            ScenarioId::FirstReconnaissance => Scenario::first_reconnaissance(),
            ScenarioId::SoloConquest => Scenario::solo_conquest(),
            ScenarioId::BlitzConquest => Scenario::blitz_conquest(),
            ScenarioId::FullConquest => Scenario::full_conquest(),
            ScenarioId::FullCooperation => Scenario::full_cooperation(),
            ScenarioId::BlitzCooperation => Scenario::blitz_cooperation(),
            ScenarioId::OneToReturn => Scenario::one_to_return(),
        }
    }

    /// « Un seul reviendra » (MKUE p. 22, *One to Return* ; spec #439), tel qu'à 2 joueurs ;
    /// `for_players` le met à la taille de la partie.
    pub fn one_to_return() -> Scenario {
        Scenario {
            id: ScenarioId::OneToReturn,
            // MKUE p. 22, *Map* : une tuile royaume de chaque sorte par joueur, moins une.
            tile_deck: TileDeckRecipe {
                countryside: 7,
                countryside_order: CountrysideOrder::Random,
                core_city: 1,
                core_non_city: 1,
            },
            rounds: 4,
            cities: CityRule::Levels(CityLevels {
                levels: [3, 0, 0, 0],
                count: 1,
            }),
            // MKUE p. 22, *Scenario End* : les cités conquises ne la finissent pas.
            end: ScenarioEnd::RoundLimit,
            scoring: FinalScoring::OnPortal,
            ..Scenario::full_conquest()
        }
    }

    /// Spec #439 (MKUE p. 22, *Variants*) : le même scénario en version épique ; sans effet sur un
    /// autre que *One to Return*.
    pub fn with_epic_version(self) -> Scenario {
        if self.id != ScenarioId::OneToReturn || self.epic {
            return self;
        }

        Scenario {
            tile_deck: TileDeckRecipe {
                countryside: self.tile_deck.countryside + 1,
                core_city: self.tile_deck.core_city + 1,
                core_non_city: self.tile_deck.core_non_city + 1,
                ..self.tile_deck
            },
            rounds: 6,
            cities: CityRule::Levels(CityLevels {
                levels: [4, 0, 0, 0],
                count: 1,
            }),
            epic: true,
            ..self
        }
    }

    /// Spec #439 : la version épique.
    pub fn epic_version(&self) -> bool {
        self.epic
    }

    /// Spec #439 (MKUE p. 22, *Special Rules*) : le portail se ferme à la fin du premier Jour.
    pub fn portal_closes(&self) -> bool {
        self.scoring == FinalScoring::OnPortal
    }

    /// « Coopération totale » (MKUE p. 20 ; spec #198), telle qu'à 2 joueurs ; `for_players` la
    /// met à la taille de la partie.
    pub fn full_cooperation() -> Scenario {
        Scenario {
            id: ScenarioId::FullCooperation,
            // MKUE p. 20, *Map* ; p. 14, *Fully Open Map*.
            shape: MapShape::Open(Columns::Five),
            tile_deck: TileDeckRecipe {
                countryside: 8,
                countryside_order: CountrysideOrder::Random,
                core_city: 3,
                core_non_city: 2,
            },
            // Niveaux dans l'ordre de révélation : la dernière révélée est la plus forte.
            cities: CityRule::Levels(CityLevels {
                levels: [5, 5, 8, 0],
                count: 3,
            }),
            // MKUE p. 20, *Special Rules* : le fantôme tire d'abord, l'équipe retire une tactique.
            tactics: TacticRule::Chosen {
                order: TacticOrder::DummyFirst,
                removal: TacticRemoval::OneByTeam,
            },
            dummy: DummyRule::Standard,
            scoring: FinalScoring::Cooperative,
            // MKUE p. 15, *Team Rules* : une seule équipe, pas de combat entre joueurs.
            player_combat: false,
            team: true,
            cooperative_assault: false,
            interactions: false,
            ..Scenario::solo_conquest()
        }
    }

    /// « Coopération éclair » (MKUE p. 20 ; spec #198), telle qu'à 2 joueurs.
    pub fn blitz_cooperation() -> Scenario {
        Scenario {
            id: ScenarioId::BlitzCooperation,
            tile_deck: TileDeckRecipe {
                countryside: 7,
                countryside_order: CountrysideOrder::Random,
                core_city: 2,
                core_non_city: 1,
            },
            rounds: 4,
            cities: CityRule::Levels(CityLevels {
                levels: [5, 8, 0, 0],
                count: 2,
            }),
            // MKUE p. 20, *Additional Special Rules* : celles de Conquête éclair.
            blitz: BlitzRule::Blitz,
            ..Scenario::full_cooperation()
        }
    }

    /// Spec #198 : les joueurs forment une équipe (MKUE p. 15, *Team Rules*).
    pub fn team(&self) -> bool {
        self.team
    }

    /// Spec #274 (MKUE p. 13, 1) : l'assaut coopératif de cité est permis : en équipe, ou si les
    /// joueurs d'une Conquête l'ont choisi à la nouvelle partie.
    pub fn cooperative_assault_allowed(&self) -> bool {
        self.team || self.cooperative_assault
    }

    /// Spec #274 : le même scénario avec l'assaut coopératif de cité permis (option de la nouvelle
    /// partie, comme `without_dummy`).
    pub fn with_cooperative_assault(self) -> Scenario {
        Scenario {
            cooperative_assault: true,
            ..self
        }
    }

    /// Spec #206 : le même scénario avec les compétences et les sorts contre les autres joueurs
    /// (MKUE p. 16, sans les variantes *No Interactive Skills* et *No Interactive Spells*). Sans
    /// effet en équipe ; `for_players` le retire en solo.
    pub fn with_interactions(self) -> Scenario {
        Scenario {
            interactions: !self.team,
            ..self
        }
    }

    /// Spec #206 : les compétences et les sorts contre les autres joueurs sont permis.
    pub fn interactions(&self) -> bool {
        self.interactions
    }

    /// Spec 064 (Q3) : le joueur fantôme peut être retiré à la nouvelle partie.
    pub fn dummy_optional(&self) -> bool {
        // MKUE p. 18 : *you may also ignore the Dummy player in your first game*.
        self.id == ScenarioId::FirstReconnaissance
    }

    /// Spec 064 (L7) : le même scénario avec cette fin ; une fin par conquête est refusée sans
    /// cités ouvertes ni tuile royaume de cité.
    pub fn with_end(self, end: ScenarioEnd) -> Result<Scenario, ScenarioError> {
        let scenario = Scenario { end, ..self };
        scenario.check_conquest()?;
        Ok(scenario)
    }

    /// Une fin par conquête suppose des cités ouvertes et des tuiles royaume de cité (L7).
    fn check_conquest(&self) -> Result<(), ScenarioError> {
        let open = matches!(self.cities, CityRule::Levels(_));
        if self.end == ScenarioEnd::AllCitiesConquered && (!open || self.tile_deck.core_city == 0) {
            return Err(ScenarioError::ConquestWithoutCities);
        }
        Ok(())
    }

    /// Spec 064 : les sorts du scénario.
    pub fn spells(&self) -> SpellSet {
        self.spells
    }

    pub fn id(&self) -> ScenarioId {
        self.id
    }

    pub fn rounds(&self) -> u8 {
        self.rounds
    }

    pub fn shape(&self) -> MapShape {
        self.shape
    }

    pub fn tile_deck(&self) -> TileDeckRecipe {
        self.tile_deck
    }

    pub fn fame_per_tile(&self) -> u8 {
        self.fame_per_tile
    }

    pub fn end(&self) -> ScenarioEnd {
        self.end
    }

    pub fn scoring(&self) -> FinalScoring {
        self.scoring
    }

    /// Le scénario utilise les unités d'élite (spec 050).
    pub fn elite_units(&self) -> bool {
        self.elite_units
    }

    /// La règle des tactiques (spec 060).
    pub fn tactics(&self) -> TacticRule {
        self.tactics
    }

    /// Spec 061 : le joueur fantôme du scénario.
    pub fn dummy(&self) -> DummyRule {
        self.dummy
    }

    /// Spec #193 : le nombre de joueurs du scénario. Spec #191 : Conquête en solitaire et le bac
    /// à sable (D4) restent à un joueur.
    pub fn players(&self) -> PlayerCount {
        match self.id {
            ScenarioId::FirstReconnaissance => PlayerCount::SoloOrSeveral,
            ScenarioId::BlitzConquest | ScenarioId::FullConquest | ScenarioId::OneToReturn => {
                PlayerCount::Several
            }
            ScenarioId::SoloConquest | ScenarioId::Sandbox => PlayerCount::Solo,
            ScenarioId::FullCooperation | ScenarioId::BlitzCooperation => PlayerCount::Cooperative,
        }
    }

    /// Spec #193 : le coup de pouce de Conquête éclair.
    pub fn blitz(&self) -> BlitzRule {
        self.blitz
    }

    /// Spec #194 : le combat entre joueurs est-il permis (MKUE p. 18 et 19) ?
    pub fn player_combat(&self) -> bool {
        self.player_combat
    }

    /// Spec #191 : le scénario tel qu'il se joue à `players` joueurs. Première reconnaissance
    /// (MKUE p. 18) : 8, 9 ou 11 tuiles de campagne à 2, 3 ou 4 joueurs, 3 manches, sans joueur
    /// fantôme ; tactiques choisies par Gloire croissante et toutes reprises à chaque manche
    /// (MKUE p. 4, 2.f et 3) ; Hauts Faits avec titres. À un joueur, inchangé.
    ///
    /// Spec #193 (MKUE p. 19, *Map*) : les conquêtes à plusieurs, une tuile royaume de cité par
    /// joueur, une sans cité de moins ; en pyramide standard à 2 et 3, ouvert à 4.
    ///
    /// Spec #206 : les interactions, et les sorts qui vont avec, seulement en compétition ; le solo
    /// et les coopérations gardent leurs sorts.
    pub fn for_players(self, players: usize) -> Scenario {
        if players <= 1 || !self.players().allows_several() {
            return Scenario {
                interactions: false,
                ..self
            };
        }
        let sized = self.sized_for(players);
        if sized.team {
            return sized;
        }
        Scenario {
            spells: if sized.interactions {
                SpellSet::All
            } else {
                SpellSet::WithoutCompetitive
            },
            ..sized
        }
    }

    /// `for_players`, la taille de la partie seule : plateau de jeu, manches, fantôme.
    fn sized_for(self, players: usize) -> Scenario {
        let countryside = |two: u8, three: u8, four: u8| match players {
            2 => two,
            3 => three,
            _ => four,
        };
        let conquest = |countryside: u8, columns: Columns| {
            let open = players >= 4;
            Scenario {
                shape: if open {
                    MapShape::Open(columns)
                } else {
                    MapShape::StandardWedge
                },
                tile_deck: TileDeckRecipe {
                    countryside,
                    // Invariant : de 2 à 4 joueurs.
                    core_city: u8::try_from(players).unwrap_or(4),
                    core_non_city: u8::try_from(players - 1).unwrap_or(3),
                    ..self.tile_deck
                },
                ..self
            }
        };
        // Spec #198 (MKUE p. 20, *Map*) : à 3 joueurs, la table des coopérations.
        let cooperation =
            |countryside: u8, core_city: u8, core_non_city: u8, levels: &[u8]| Scenario {
                tile_deck: TileDeckRecipe {
                    countryside,
                    core_city,
                    core_non_city,
                    ..self.tile_deck
                },
                cities: CityLevels::new(levels).map_or(self.cities, CityRule::Levels),
                ..self
            };
        match self.id {
            ScenarioId::FullCooperation if players == 3 => cooperation(10, 4, 3, &[5, 5, 5, 11]),
            ScenarioId::BlitzCooperation if players == 3 => cooperation(8, 3, 2, &[5, 8, 11]),
            ScenarioId::FullCooperation | ScenarioId::BlitzCooperation => self,
            // Spec #439 (MKUE p. 22, *Map*) : en pyramide à toute taille ; en version épique, une tuile de
            // plus de chaque sorte.
            ScenarioId::OneToReturn => {
                let more = u8::from(self.epic);
                // Invariant : de 2 à 4 joueurs.
                let core = u8::try_from(players - 1).unwrap_or(3) + more;
                Scenario {
                    tile_deck: TileDeckRecipe {
                        countryside: countryside(7, 8, 10) + more,
                        core_city: core,
                        core_non_city: core,
                        ..self.tile_deck
                    },
                    ..self
                }
            }
            ScenarioId::BlitzConquest => conquest(countryside(6, 7, 9), Columns::Four),
            ScenarioId::FullConquest => conquest(countryside(8, 9, 11), Columns::Five),
            _ => Scenario {
                tile_deck: TileDeckRecipe {
                    countryside: countryside(8, 9, 11),
                    ..self.tile_deck
                },
                rounds: 3,
                dummy: DummyRule::None,
                tactics: TacticRule::Chosen {
                    order: TacticOrder::LowestFame,
                    removal: TacticRemoval::NoneRemoved,
                },
                scoring: FinalScoring::AchievementsWithTitles,
                ..self
            },
        }
    }

    /// Spec 061 (Q1) : le même scénario sans joueur fantôme, l'option de la nouvelle partie.
    pub fn without_dummy(self) -> Scenario {
        Scenario {
            dummy: DummyRule::None,
            ..self
        }
    }

    /// Spec 061 (L9) : le même scénario avec ce joueur fantôme ; refusé sans tactiques.
    pub fn with_dummy(self, dummy: DummyRule) -> Result<Scenario, ScenarioError> {
        if dummy != DummyRule::None && self.tactics == TacticRule::None {
            return Err(ScenarioError::DummyWithoutTactics);
        }
        Ok(Scenario { dummy, ..self })
    }

    /// Spec 062 : la règle des cités ; spec #438 : à leurs niveaux réglés.
    pub fn cities(&self) -> CityRule {
        match self.cities {
            CityRule::Closed => CityRule::Closed,
            CityRule::Levels(levels) => CityRule::Levels(levels.adjusted(self.city_level_change)),
        }
    }

    /// Spec #438 (MKUE p. 18, *City Levels* ; p. 19 et 20, *Variants*) : le même scénario, `change`
    /// ajouté au niveau de toutes ses cités, chacun ramené entre 1 et 11.
    pub fn with_city_level_change(self, change: i8) -> Scenario {
        Scenario {
            city_level_change: change,
            ..self
        }
    }

    /// Spec #438 : ce qui s'ajoute au niveau de toutes les cités.
    pub fn city_level_change(&self) -> i8 {
        self.city_level_change
    }

    /// Spec #438 : les réglages utiles, du niveau 1 pour toutes les cités au niveau 11 pour toutes ;
    /// 0 seul quand elles sont fermées.
    pub fn city_level_changes(&self) -> RangeInclusive<i8> {
        let CityRule::Levels(levels) = self.cities else {
            return 0..=0;
        };
        let levels = levels.as_slice().iter();
        // Des niveaux de 1 à 11 : leurs écarts tiennent dans un `i8`.
        let to = |bound: u8, level: Option<&u8>| {
            level.map_or(0, |&level| bound.cast_signed() - level.cast_signed())
        };
        to(MIN_CITY_LEVEL, levels.clone().max())..=to(MAX_CITY_LEVEL, levels.min())
    }

    /// Spec #438 : le niveau de chaque cité de la partie, dans l'ordre de révélation ; aucun quand
    /// elles sont fermées. Le scénario est à la taille de la partie (`for_players`). Spec #502 : sans
    /// la Mégapole, la dernière, dont `megapolis` donne le niveau.
    pub fn city_levels(&self) -> Vec<u8> {
        match self.cities() {
            CityRule::Closed => Vec::new(),
            CityRule::Levels(levels) => (0..usize::from(self.tile_deck.core_city))
                .filter(|&index| !self.is_megapolis(index))
                .map(|index| levels.level(index))
                .collect(),
        }
    }

    /// Spec #502 : la `index`-ième cité révélée (0 pour la première) est la Mégapole, toujours la
    /// dernière (MKUE p. 18).
    pub(crate) fn is_megapolis(&self, index: usize) -> bool {
        self.megapolis.is_some() && index + 1 == usize::from(self.tile_deck.core_city)
    }

    /// Spec #438 (MKUE p. 16, *Random Cities*) : le même scénario, la couleur de chaque cité tirée à
    /// sa révélation.
    pub fn with_random_cities(self) -> Scenario {
        Scenario {
            random_cities: true,
            ..self
        }
    }

    /// Spec #438 : la couleur d'une cité est tirée à sa révélation.
    pub fn random_cities(&self) -> bool {
        self.random_cities
    }

    /// Spec #502 (MKUE p. 18, *Megapolis*) : le même scénario, sa dernière cité révélée devenue une
    /// Mégapole de ce niveau.
    pub fn with_megapolis(self, level: u8) -> Result<Scenario, ScenarioError> {
        let scenario = Scenario {
            megapolis: Some(level),
            ..self
        };
        scenario.check_megapolis()?;
        Ok(scenario)
    }

    /// Spec #502 (MKUE p. 18, *Megapolis*) : ce scénario, à la taille de la partie, permet une
    /// Mégapole : cités ouvertes, trois au plus.
    pub fn allows_megapolis(&self) -> bool {
        self.cities != CityRule::Closed
            && (1..=MAX_CITIES_WITH_MEGAPOLIS).contains(&self.tile_deck.core_city)
    }

    /// Spec #502 (L1) : la Mégapole, s'il y en a une, est permise et d'un niveau possible.
    pub(crate) fn check_megapolis(&self) -> Result<(), ScenarioError> {
        let Some(level) = self.megapolis else {
            return Ok(());
        };
        let (min, max) = (MIN_MEGAPOLIS_LEVEL, MAX_MEGAPOLIS_LEVEL);
        if !(min..=max).contains(&level) {
            return Err(ScenarioError::InvalidMegapolisLevel { min, max });
        }
        if !self.allows_megapolis() {
            return Err(ScenarioError::MegapolisNotAllowed);
        }
        Ok(())
    }

    /// Spec #502 : le niveau de la Mégapole, s'il y en a une.
    pub fn megapolis(&self) -> Option<u8> {
        self.megapolis
    }

    /// Spec 062 : le même scénario avec cette règle des cités (scénarios de test).
    pub fn with_cities(self, cities: CityRule) -> Scenario {
        Scenario { cities, ..self }
    }

    pub fn advanced_actions(&self) -> AdvancedActionSet {
        self.advanced_actions
    }

    /// Au moins une unité de village dans l'offre de la mise en place (spec 050).
    pub fn village_unit_at_setup(&self) -> bool {
        self.village_unit_at_setup
    }

    /// Ordre de la pioche de tuiles : tuiles royaume mélangées sous les tuiles de campagne
    /// (MKUE p. 3). L'ordre d'usage du générateur fait partie du contrat de la spec 012.
    pub(crate) fn form_tile_deck(&self, rng: &mut GameRng) -> Vec<TileId> {
        let recipe = self.tile_deck;
        let mut countryside = countryside_tiles();
        if recipe.countryside_order == CountrysideOrder::Random {
            countryside.shuffle(rng);
        }
        countryside.truncate(usize::from(recipe.countryside));

        let mut city = core_tiles(true);
        city.shuffle(rng);
        city.truncate(usize::from(recipe.core_city));
        let mut non_city = core_tiles(false);
        non_city.shuffle(rng);
        non_city.truncate(usize::from(recipe.core_non_city));

        let mut core = city;
        core.extend(non_city);
        core.shuffle(rng);
        if recipe.countryside_order == CountrysideOrder::Random {
            countryside.shuffle(rng);
        }
        countryside.extend(core);
        countryside
    }
}

/// Tuiles de campagne du jeu de base, par numéro croissant.
fn countryside_tiles() -> Vec<TileId> {
    let mut tiles: Vec<TileId> = base_game_tiles()
        .iter()
        .map(|definition| definition.id)
        .filter(|id| id.kind() == TileKind::Countryside)
        .collect();
    tiles.sort();
    tiles
}

/// Tuiles royaume de cité (`true`) ou sans cité (`false`), par numéro croissant.
fn core_tiles(city: bool) -> Vec<TileId> {
    let mut tiles: Vec<TileId> = base_game_tiles()
        .iter()
        .map(|definition| definition.id)
        .filter(|id| id.kind() == TileKind::Core && id.is_city() == city)
        .collect();
    tiles.sort();
    tiles
}
