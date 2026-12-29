//! Assaut coopératif de cité (spec #197, MKUE p. 13, *Cooperative City Assault*) : la proposition,
//! les réponses, puis les assauts l'un après l'autre et les fins de tour. Tout est public.

use crate::{BasicColor, EnemyToken, Hex, PlayerId};

/// L'étape de l'assaut coopératif.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum CooperativeStage {
    /// La proposition attend les réponses des invités (MKUE p. 13, 3).
    Proposal,
    /// Les assauts, l'un après l'autre (p. 13, 6).
    Assaults,
    /// Les fins de tour des participants, dans l'ordre des assauts (p. 13, 8).
    TurnEnds,
}

/// La part d'un participant : le nombre d'ennemis convenu, puis ses jetons tirés.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CooperativeShare {
    pub player: PlayerId,
    pub count: u8,
    /// Vide avant le tirage (p. 13, 5).
    pub enemies: Vec<EnemyToken>,
}

/// L'assaut coopératif en cours (spec #197), de la proposition à la dernière fin de tour.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CooperativeAssault {
    pub city: Hex,
    pub initiator: PlayerId,
    /// Les participants dans l'ordre des assauts : l'initiateur, puis les invités dans l'ordre du
    /// tour à partir de lui.
    pub shares: Vec<CooperativeShare>,
    /// Les invités qui ont accepté, dans l'ordre de leurs réponses.
    pub accepted: Vec<PlayerId>,
    pub stage: CooperativeStage,
    /// L'indice dans `shares` du participant en cours (assauts).
    pub current: usize,
    /// Les cases des ennemis errants déjà provoqués ou défiés par un participant (*Cities* S12).
    pub engaged: Vec<Hex>,
    /// Les participants qui ont renoncé avant d'entrer (D2).
    pub given_up: Vec<PlayerId>,
    /// Les participants dont la fin de tour reste à faire, dans l'ordre des assauts.
    pub turn_ends: Vec<PlayerId>,
}

impl CooperativeAssault {
    /// Une proposition de `initiator` : `shares` déjà dans l'ordre des assauts.
    pub fn proposed(initiator: PlayerId, city: Hex, shares: &[(PlayerId, u8)]) -> Self {
        CooperativeAssault {
            city,
            initiator,
            shares: shares
                .iter()
                .map(|&(player, count)| CooperativeShare {
                    player,
                    count,
                    enemies: Vec::new(),
                })
                .collect(),
            accepted: Vec::new(),
            stage: CooperativeStage::Proposal,
            current: 0,
            engaged: Vec::new(),
            given_up: Vec::new(),
            turn_ends: Vec::new(),
        }
    }

    /// Les participants dans l'ordre des assauts.
    pub fn participants(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.shares.iter().map(|share| share.player)
    }

    /// Vrai si `player` participe (invité compris, avant sa réponse).
    pub fn involves(&self, player: PlayerId) -> bool {
        self.participants().any(|id| id == player)
    }

    /// L'invité qui doit répondre : le premier qui n'a pas encore accepté.
    pub fn invitee_to_answer(&self) -> Option<PlayerId> {
        (self.stage == CooperativeStage::Proposal)
            .then(|| {
                self.participants()
                    .skip(1)
                    .find(|id| !self.accepted.contains(id))
            })
            .flatten()
    }

    /// Le participant en cours, pendant les assauts.
    pub fn current_participant(&self) -> Option<PlayerId> {
        (self.stage == CooperativeStage::Assaults)
            .then(|| self.shares.get(self.current).map(|share| share.player))
            .flatten()
    }

    /// La part tirée de `player` (vide avant le tirage).
    pub fn enemies_of(&self, player: PlayerId) -> &[EnemyToken] {
        self.shares
            .iter()
            .find(|share| share.player == player)
            .map_or(&[], |share| share.enemies.as_slice())
    }
}

/// Spec #197 (C35) : pourquoi le jeton d'ordre du tour d'un joueur est retourné.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum RoundOrderFlip {
    /// Défense complète d'un combat entre joueurs (spec #194).
    FullDefense,
    /// Invité d'un assaut coopératif.
    CooperativeAssault,
}

/// Spec #197 (C2, C31, C32) : ce que le joueur peut proposer, pour sa vue.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CooperativeAssaultOffer {
    pub city: Hex,
    pub color: BasicColor,
    pub level: u8,
    /// Les défenseurs restants, à répartir.
    pub defenders: u8,
    /// Les héros invitables, dans l'ordre du tour à partir du joueur.
    pub partners: Vec<PlayerId>,
    /// Spec #273 (C1) : la cité est hors de portée d'un pas, le joueur y entrera avec Attaque
    /// souterraine.
    pub by_spell: bool,
}
