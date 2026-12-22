//! Spec #201, avenant 2 : l'issue d'un combat estimée sur un tour, sans le jouer. Une fonction
//! pure, partagée par les buts de combat et l'entrée d'un site d'aventure.
//!
//! Approximations voulues : couleurs du mana ignorées, aucun effet autre que l'Attaque et la
//! Parade, dégâts au héros seul, une seule attaque pour tous les ennemis.

use std::collections::BTreeMap;

use arcanum_core::{
    AttackKind, CardId, DeedCard, Effect, Efficiency, Element, Enemy, EnemyAbility, EnemyAttack,
    EnemyColor, PlayerView, Resistance, Site, SkillState, TimeOfDay, attack_efficiency,
    block_efficiency,
};

/// Tolérance des comparaisons : une main type additionne des moyennes.
const EPSILON: f64 = 1e-9;

/// Au-delà, on ne compare que « tout parer » et « ne rien parer ».
const MAX_BLOCK_SETS: usize = 3;

/// Des points par élément, dans l'ordre de `Element::ALL`.
type ByElement = [f64; 4];

/// Ce qu'une source (carte, unité, compétence) peut donner, une option à la fois.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Powers {
    /// Toute attaque, en phase d'attaque.
    attack: ByElement,
    /// Attaques à distance et de siège.
    ranged: ByElement,
    siege: ByElement,
    block: ByElement,
}

/// Les règles du lieu du combat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FightRules {
    /// Site fortifié : ses défenseurs le sont (MKUE p. 9, 3.a).
    pub fortified: bool,
    /// Les unités combattent.
    pub units: bool,
    /// Le moment de la journée des compétences.
    pub time: TimeOfDay,
}

impl FightRules {
    /// Les règles d'un combat sur cette case : un site, ou aucun (ennemi errant). Donjon et
    /// tombeau : Règles de Nuit, sans unités (cartes de site).
    pub fn at(site: Option<Site>, time: TimeOfDay) -> FightRules {
        let underground = matches!(site, Some(Site::Dungeon | Site::Tomb));
        FightRules {
            fortified: site.is_some_and(Site::is_fortified),
            units: !underground,
            time: if underground { TimeOfDay::Night } else { time },
        }
    }
}

/// Un ennemi à combattre.
#[derive(Clone, Debug, PartialEq)]
pub struct Foe {
    pub armor: f64,
    pub attack: f64,
    pub element: Element,
    pub abilities: Vec<EnemyAbility>,
    pub resistances: Vec<Resistance>,
    pub fame: f64,
}

/// Ce que rapporte et coûte le combat, en unités de note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stakes {
    /// La récompense du site, en plus de la Gloire des ennemis.
    pub reward: f64,
    /// Le coût d'une Blessure (positif).
    pub wound: f64,
    /// L'armure du héros.
    pub armor: f64,
}

/// L'issue estimée : la probabilité de victoire, les Blessures attendues du héros et la valeur
/// `victoire × (Gloire + récompense) − Blessures × coût`, moyenne des tirages.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outlook {
    pub victory: f64,
    pub wounds: f64,
    pub value: f64,
}

/// Les sources d'un tour de combat, chacune jouée une fois, en attaque ou en parade.
#[derive(Clone, Debug, PartialEq)]
pub struct Resources {
    /// Chaque carte, sans mana et avec.
    cards: Vec<(Powers, Powers)>,
    /// Main type : le nombre de sources, chacune la moyenne de `cards`.
    typical: Option<usize>,
    /// Le mana du tour : autant d'effets qui en demandent.
    mana: u32,
    units: Vec<Powers>,
    /// Les options des compétences prêtes, de jour puis de nuit.
    skills: Vec<(Powers, Powers)>,
}

impl Resources {
    /// La main réelle, pour un combat de ce tour.
    pub fn real(_view: &PlayerView) -> Resources {
        Resources::none()
    }

    /// La main type d'un tour à venir.
    pub fn typical(_view: &PlayerView) -> Resources {
        Resources::none()
    }

    fn none() -> Resources {
        Resources {
            cards: Vec::new(),
            typical: None,
            mana: 0,
            units: Vec::new(),
            skills: Vec::new(),
        }
    }
}

/// L'issue du combat contre les tirages possibles, chacun avec son poids : la moyenne des issues,
/// pas l'issue d'un ennemi moyen.
pub fn outlook(
    _resources: &Resources,
    _draws: &[(f64, Vec<Foe>)],
    _rules: FightRules,
    _stakes: &Stakes,
) -> Outlook {
    Outlook::default()
}
