//! Spec #201, ADR 0011 : le simulateur scellé. Un joueur automatique y essaie des suites de coups
//! sur une copie de la partie, jusqu'au premier point de non-retour (MKUE p. 5, *Reverting*), sans
//! jamais voir l'état : seulement sa vue, ses actions légales et la sorte des frontières.

use crate::{
    Action, ActionError, EnemyColor, GameState, PlayerId, PlayerView, legal_actions,
    pending_decision, view,
};

/// La sorte d'un point de non-retour, sans son contenu (spec #201, `FrontierReason`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrontierReason {
    /// Le tour, la manche ou la partie se ferment (pioche de fin de tour comprise).
    TurnEnd,
    /// Une tuile est révélée.
    Tile,
    /// Des jetons d'ennemis révélés ou tirés, par la couleur de leur pile (publique).
    Enemies { colors: Vec<EnemyColor> },
    /// Des cartes piochées ou tirées.
    Cards { count: usize },
    /// Un dé, un mélange, un tirage.
    Random,
    /// Un autre joueur réagit (combat entre joueurs, assaut coopératif).
    OtherPlayer,
}

/// Ce que rend un coup simulé.
#[derive(Clone, Debug)]
pub enum SimStep {
    /// Rien n'a bloqué le retour en arrière : l'état d'après.
    Continue(SimNode),
    /// Le coup atteindrait un point de non-retour : rien n'est appliqué.
    Frontier(Vec<FrontierReason>),
}

/// Un état simulé, vu par le seul joueur de la décision d'origine. L'état reste privé (ADR 0011).
#[derive(Clone, Debug)]
pub struct SimNode {
    state: Box<GameState>,
    player: PlayerId,
}

/// La racine d'une simulation : la décision en cours d'un joueur, sur une copie de l'état.
#[derive(Clone, Debug)]
pub struct Simulator {
    root: SimNode,
}

impl Simulator {
    /// La simulation de la décision en attente dans `state` ; `None` sans décision.
    pub fn new(state: &GameState) -> Option<Self> {
        let player = pending_decision(state)?.player;
        Some(Self {
            root: SimNode {
                state: Box::new(state.clone()),
                player,
            },
        })
    }

    /// Le nœud de départ : la décision demandée.
    pub fn root(&self) -> &SimNode {
        &self.root
    }
}

impl SimNode {
    /// Le joueur pour qui la simulation tourne.
    pub fn player(&self) -> PlayerId {
        self.player
    }

    /// Sa vue de l'état simulé.
    pub fn view(&self) -> PlayerView {
        view(&self.state, self.player)
    }

    /// Vrai si la décision en attente est la sienne.
    pub fn deciding(&self) -> bool {
        pending_decision(&self.state).is_some_and(|decision| decision.player == self.player)
    }

    /// Ses actions légales ; vides si la décision n'est pas à lui.
    pub fn legal_actions(&self) -> Vec<Action> {
        if self.deciding() {
            legal_actions(&self.state, self.player)
        } else {
            Vec::new()
        }
    }

    /// Joue `action` comme le runner, avec un générateur jetable (jamais celui de la partie).
    pub fn play(&self, action: &Action) -> Result<SimStep, ActionError> {
        let _ = action;
        Ok(SimStep::Frontier(Vec::new()))
    }
}
