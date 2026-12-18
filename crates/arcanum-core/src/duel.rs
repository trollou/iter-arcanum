//! Combat entre joueurs (spec #194, MKUE p. 12 et 13) : l'état du combat, public, et ce qu'il
//! en reste pour la vue jusqu'à la fin du tour de l'agresseur.

use crate::{
    CardId, Element, ElementPoints, GameState, Hex, ModifierSource, PlayerId, Resistance, UnitCard,
};

/// Les deux phases du combat entre joueurs (MKUE p. 12, *Ranged and Siege Attacks* ; p. 13,
/// *Melee Attacks*).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DuelPhase {
    Ranged,
    Melee,
}

/// L'étape d'un échange (Compendium, *PvP* Q1, 3.a à 3.c).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum DuelStep {
    /// Le défenseur choisit sa défense (MKUE p. 12, 3).
    Attendance,
    Attack,
    Block,
    Damage,
}

/// La défense choisie (MKUE p. 12, 3.a et 3.b).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum Attendance {
    Full,
    Partial,
}

/// À quoi l'attaquant assigne des dégâts (MKUE p. 12, 5 ; p. 13, 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DuelTarget {
    /// Le héros du pareur : une Blessure en main.
    Hero,
    /// Une unité non blessée du pareur : une Blessure.
    Unit(UnitCard),
    /// En mêlée, voler cet artefact (défausse, zone de jeu, bannière d'une unité blessée).
    Artifact(CardId),
    /// En mêlée, repousser le pareur sur cette case voisine ; le combat finit.
    PushBack(Hex),
}

/// La parade validée d'un échange (MKUE p. 12, 4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct DuelBlock {
    /// Le total des parades : efficaces, plus la moitié des inefficaces.
    pub total: u32,
    /// La baisse de l'attaque : la moitié du total à distance, le total en mêlée.
    pub reduction: u32,
}

/// Ce qui s'est passé dans le combat, pour l'écran (C41).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub enum DuelRecord {
    Attended {
        player: PlayerId,
        full: bool,
    },
    Attack {
        attacker: PlayerId,
        phase: DuelPhase,
        points: ElementPoints,
    },
    Pass {
        player: PlayerId,
    },
    Block {
        blocker: PlayerId,
        total: u32,
        reduction: u32,
        damage: u32,
    },
    Damage {
        target: DuelTarget,
        cost: u32,
    },
    DamageLost {
        lost: u32,
    },
    /// Spec #228 : un effet sur une unité de `owner` (MKUE p. 13, *Special Combat Effects* 2).
    UnitAffected {
        owner: PlayerId,
        unit: UnitCard,
        change: DuelUnitChange,
        source: ModifierSource,
        /// L'effet renforcé de la carte source (Tornade, Frisson fatal), pour le nommer.
        strong: bool,
        /// L'armure de l'unité après ce changement (C31).
        armor: u32,
    },
    /// Spec #228 : la contribution d'une unité de `owner` retirée de l'attaque (p. 13, 4).
    ContributionCancelled {
        owner: PlayerId,
        unit: UnitCard,
        points: ElementPoints,
        source: ModifierSource,
        /// L'effet renforcé de la carte source (Frisson fatal), pour le nommer.
        strong: bool,
    },
    /// Le vainqueur et sa Gloire (MKUE p. 13, *Combat Outcome* 1), ou un nul.
    Ended {
        winner: Option<PlayerId>,
        fame: u32,
    },
}

/// Le combat entre joueurs en cours, ou fini dans ce tour (spec #194).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duel {
    pub aggressor: PlayerId,
    pub defender: PlayerId,
    /// La case du combat.
    pub hex: Hex,
    /// La case d'où l'agresseur a attaqué : la case d'avant dans son trajet (p. 13, 2.a).
    pub from: Hex,
    pub attendance: Option<Attendance>,
    pub phase: DuelPhase,
    /// Le joueur qui attaque dans l'échange en cours.
    pub attacker: PlayerId,
    pub step: DuelStep,
    /// L'attaque validée de l'échange en cours, par élément.
    pub attack: Option<ElementPoints>,
    pub block: Option<DuelBlock>,
    /// Les dégâts qui restent à assigner.
    pub damage: u32,
    /// Passes de suite dans la phase.
    pub passes: u8,
    pub history: Vec<DuelRecord>,
    /// `Some` une fois fini : le vainqueur, ou `None` pour un nul.
    pub outcome: Option<Option<PlayerId>>,
    /// Le défenseur en défense complète a fini son tour (D2).
    pub defender_done: bool,
    /// Spec #228 : ce qui change les unités visées, jusqu'à la fin du combat (MKUE p. 13, 3).
    pub unit_changes: Vec<DuelUnitChanges>,
    /// Spec #228 : la part de chaque unité dans l'attaque validée de l'échange (p. 13, 4).
    pub contributions: Vec<DuelContribution>,
    /// Spec #228 (D4) : le mana payé par l'attaquant pour l'attaque validée de l'échange.
    pub attack_mana: u32,
    /// Spec #228 : l'unité que blessera la parade en cours si elle réussit (Bouclier explosif).
    pub marked: Option<(UnitCard, ModifierSource)>,
    /// Spec #228 (D3) : les fortifications du site ignorées pour le combat (Exposition de masse).
    pub fortifications_lifted: bool,
}

/// Spec #228 : un changement d'une unité par un effet (MKUE p. 13, *Special Combat Effects* 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DuelUnitChange {
    /// L'armure baisse de tant, jamais sous 1 (2.d).
    ArmorReduced(u8),
    /// Plus aucune résistance.
    ResistancesLost,
    /// Plus cette résistance.
    ResistanceLost(Resistance),
    /// Plus fortifiée (Exposition).
    FortificationLost,
    /// Une Blessure, sans dégâts (2.c) : l'événement `UnitWounded` suit.
    Wounded,
}

/// Spec #228 : les changements cumulés d'une unité de `owner` pour le combat.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DuelUnitChanges {
    pub owner: PlayerId,
    pub unit: UnitCard,
    pub armor_reduction: u8,
    pub resistances_lost: bool,
    pub lost: Vec<Resistance>,
    pub fortification_lost: bool,
}

/// Spec #228 : ce que l'activation d'une unité a ajouté à l'attaque, bonus compris, et si cette
/// part est annulée (MKUE p. 13, 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DuelContribution {
    pub unit: UnitCard,
    pub points: ElementPoints,
    pub cancelled: bool,
}

impl Duel {
    pub(crate) fn new(aggressor: PlayerId, defender: PlayerId, hex: Hex, from: Hex) -> Self {
        Duel {
            aggressor,
            defender,
            hex,
            from,
            attendance: None,
            phase: DuelPhase::Ranged,
            attacker: defender,
            step: DuelStep::Attendance,
            attack: None,
            block: None,
            damage: 0,
            passes: 0,
            history: Vec::new(),
            outcome: None,
            defender_done: false,
            unit_changes: Vec::new(),
            contributions: Vec::new(),
            attack_mana: 0,
            marked: None,
            fortifications_lifted: false,
        }
    }

    /// L'autre participant.
    pub fn opponent(&self, player: PlayerId) -> PlayerId {
        if player == self.aggressor {
            self.defender
        } else {
            self.aggressor
        }
    }

    /// Le pareur de l'échange en cours.
    pub fn blocker(&self) -> PlayerId {
        self.opponent(self.attacker)
    }

    /// Le joueur qui doit agir dans le combat ; `None` une fois fini.
    pub fn actor(&self) -> Option<PlayerId> {
        if self.outcome.is_some() {
            return None;
        }
        Some(match self.step {
            DuelStep::Attendance => self.defender,
            DuelStep::Attack | DuelStep::Damage => self.attacker,
            DuelStep::Block => self.blocker(),
        })
    }

    /// Vrai si ce joueur prend part au combat.
    pub fn involves(&self, player: PlayerId) -> bool {
        player == self.aggressor || player == self.defender
    }
}

/// Spec #194 (MKUE p. 12, 5 ; p. 13, 2) : les cibles des dégâts de l'échange en cours et leur
/// coût, dans l'ordre : le héros du pareur, ses unités non blessées dans l'ordre de sa zone.
pub(crate) fn duel_targets(state: &GameState) -> Vec<(DuelTarget, u32)> {
    let Some(duel) = state.duel.as_ref() else {
        return Vec::new();
    };
    let blocker = duel.blocker();
    let Some(p) = state.player(blocker) else {
        return Vec::new();
    };
    let attack = duel.attack.unwrap_or_default();
    // MKUE p. 12, 5.b : l'armure du héros, une Blessure.
    let mut targets = vec![(DuelTarget::Hero, u32::from(state.armor(blocker)))];
    // MKUE p. 12, 5.a ; p. 24, *Units* : une unité non blessée, armure doublée si elle résiste à
    // un élément de l'attaque.
    if !p.units_sit_out() {
        for owned in p.units.iter().filter(|owned| owned.wounds == 0) {
            let resistances = unit_resistances(state, blocker, owned.card);
            let armor = unit_armor(state, blocker, owned.card);
            let resists = Element::ALL
                .into_iter()
                .filter(|&element| attack.get(element) > 0)
                .any(|element| resists(&resistances, element));
            targets.push((
                DuelTarget::Unit(owned.card),
                if resists { 2 * armor } else { armor },
            ));
        }
    }
    if duel.phase == DuelPhase::Melee {
        // MKUE p. 13, 2.a : un artefact de la défausse, de la zone de jeu, ou la bannière d'une
        // unité blessée, même par cette attaque.
        let is_artifact = |card: &CardId| matches!(card.card(), crate::DeedCard::Artifact(_));
        let artifacts = p
            .discard_pile
            .iter()
            .chain(p.play_area.iter().map(|played| &played.card))
            .copied()
            .filter(is_artifact)
            .chain(
                p.units
                    .iter()
                    .filter(|owned| owned.wounds > 0)
                    .filter_map(|owned| owned.banner),
            );
        targets.extend(artifacts.map(|card| (DuelTarget::Artifact(card), STEAL_COST)));
        // MKUE p. 13, 2.b : une case voisine sécurisée, libre de tout autre joueur, accessible,
        // au coût de son terrain sans modificateur, au moment de la journée.
        let conquered = state.conquered_sites();
        let rampaging = crate::engine::rampaging_enemies(state);
        for hex in duel.hex.neighbors() {
            let Some(space) = state.map.space(hex) else {
                continue;
            };
            let occupied = state.players.iter().any(|other| other.figure == Some(hex));
            if occupied
                || rampaging.contains(&hex)
                || !crate::is_safe_space(&state.map, hex, &conquered)
            {
                continue;
            }
            let cost = match crate::move_cost(space, state.time_of_day) {
                crate::MoveCost::Points(cost) | crate::MoveCost::Fortified(cost) => cost,
                crate::MoveCost::Inaccessible => continue,
            };
            targets.push((DuelTarget::PushBack(hex), u32::from(cost)));
        }
    }
    targets
}

/// Spec #228 : les changements de l'unité `unit` de `owner` dans le combat en cours.
pub(crate) fn unit_changes(
    state: &GameState,
    owner: PlayerId,
    unit: UnitCard,
) -> Option<&DuelUnitChanges> {
    state
        .duel
        .as_ref()?
        .unit_changes
        .iter()
        .find(|changes| changes.owner == owner && changes.unit == unit)
}

/// Spec #194 (MKUE p. 24, *Units*) : les résistances de l'unité, bannière comprise ; spec #228
/// (MKUE p. 13, 2) : moins celles perdues dans le combat.
pub(crate) fn unit_resistances(
    state: &GameState,
    owner: PlayerId,
    unit: UnitCard,
) -> Vec<Resistance> {
    let Some(p) = state.player(owner) else {
        return Vec::new();
    };
    let changes = unit_changes(state, owner, unit);
    if changes.is_some_and(|changes| changes.resistances_lost) {
        return Vec::new();
    }
    let mut resistances = unit.unit.definition().resistances.clone();
    resistances.extend_from_slice(crate::combat::banner_resistances(p, unit));
    resistances.sort();
    resistances.dedup();
    resistances
        .retain(|resistance| !changes.is_some_and(|changes| changes.lost.contains(resistance)));
    resistances
}

/// L'armure de l'unité, bannière comprise (spec #194), réduite dans le combat, jamais sous 1
/// (spec #228 ; MKUE p. 13, 2.d).
pub(crate) fn unit_armor(state: &GameState, owner: PlayerId, unit: UnitCard) -> u32 {
    let base = u32::from(unit.unit.definition().armor)
        + state
            .player(owner)
            .map_or(0, |p| u32::from(crate::combat::unit_armor_bonus(p, unit)));
    let reduction = unit_changes(state, owner, unit).map_or(0, |changes| changes.armor_reduction);
    base.saturating_sub(u32::from(reduction)).max(1).min(base)
}

/// MKUE p. 13, 2.a : voler un artefact coûte 5 dégâts.
pub const STEAL_COST: u32 = 5;

pub(crate) fn resists(resistances: &[Resistance], element: Element) -> bool {
    match element {
        Element::Physical => resistances.contains(&Resistance::Physical),
        Element::Fire => resistances.contains(&Resistance::Fire),
        Element::Ice => resistances.contains(&Resistance::Ice),
        Element::ColdFire => {
            resistances.contains(&Resistance::Fire) && resistances.contains(&Resistance::Ice)
        }
    }
}

/// MKUE p. 13, *Combat Outcome* 1.a à 1.c : 1 plus 2 par niveau de moins que le perdant ; à
/// niveau égal, 1 avec moins de Gloire ; sinon rien.
pub(crate) fn winner_fame(state: &GameState, winner: PlayerId, loser: PlayerId) -> u32 {
    let (level, other) = (state.level(winner), state.level(loser));
    if level < other {
        1 + 2 * u32::from(other - level)
    } else if level == other && state.fame(winner) < state.fame(loser) {
        1
    } else {
        0
    }
}
