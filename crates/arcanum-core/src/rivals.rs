//! Effets contre les autres joueurs (spec #206) : ce qui attend une réponse après un sort, et ce
//! qu'un joueur a subi.

use crate::{BasicColor, CardId, PlayerId, Skill, UnitCard};

/// La compétence ou le sort d'où vient un effet subi.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RivalSource {
    Skill(Skill),
    Card(CardId),
}

/// La suite en attente d'un sort contre les autres joueurs : une seule à la fois.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RivalEffect {
    pub caster: PlayerId,
    pub spell: CardId,
    pub stage: RivalStage,
}

/// Qui répond, et à quoi.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RivalStage {
    /// Lecture d'esprit : la première de `victims` défausse une carte de `color` ; `steal` : le
    /// lanceur pourra prendre une action de `discarded` (Vol d'esprit).
    Discards {
        color: BasicColor,
        victims: Vec<PlayerId>,
        discarded: Vec<(PlayerId, CardId)>,
        steal: bool,
    },
    /// Vol d'esprit : le lanceur prend une de ces actions défaussées, ou aucune.
    Steal { cards: Vec<(PlayerId, CardId)> },
    /// Fuite de mana : le lanceur prend un cristal d'une de ces couleurs perdues, ou aucun.
    LostCrystals { colors: Vec<BasicColor> },
    /// Flux d'énergie : le lanceur épuise une unité du premier de `opponents`, ou aucune.
    Units {
        max_level: u8,
        opponents: Vec<PlayerId>,
    },
}

impl RivalEffect {
    /// Le joueur qui répond maintenant.
    pub fn decider(&self) -> PlayerId {
        match &self.stage {
            RivalStage::Discards { victims, .. } => victims.first().copied().unwrap_or(self.caster),
            _ => self.caster,
        }
    }
}

/// Ce qu'un autre joueur a fait à celui-ci depuis la fin de son dernier tour ; public.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Suffered {
    pub by: PlayerId,
    pub source: RivalSource,
    pub kind: SufferedKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum SufferedKind {
    Wound,
    CrystalLost(BasicColor),
    CardDiscarded(CardId),
    CardStolen(CardId),
    UnitSpent(UnitCard),
}

/// Une main montrée à tous par Lecture d'esprit, jusqu'à la fin du tour du lanceur `by`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ShownHand {
    pub player: PlayerId,
    pub by: PlayerId,
    pub cards: Vec<CardId>,
}

/// Une Malédiction de mana en cours contre le joueur de la vue ; public.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ManaCurseView {
    pub owner: PlayerId,
    pub color: BasicColor,
}
