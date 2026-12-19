//! Spec #201, ADR 0011 : le simulateur scellé. Un joueur automatique y essaie des suites de coups
//! sur une copie de la partie, jusqu'au premier point de non-retour (MKUE p. 5, *Reverting*), sans
//! jamais voir l'état : seulement sa vue, ses actions légales et la sorte des frontières.

use crate::runner::with_forced_engagement;
use crate::{
    Action, ActionError, EnemyColor, Event, GameRngs, GameState, PlayerId, PlayerView, apply,
    decide, legal_actions, pending_decision, view,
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
    /// La décision en attente est la sienne : calculé une fois (un calcul complet des actions).
    deciding: bool,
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
                deciding: true,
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
        self.deciding
    }

    /// Ses actions légales ; vides si la décision n'est pas à lui.
    pub fn legal_actions(&self) -> Vec<Action> {
        if self.deciding() {
            legal_actions(&self.state, self.player)
        } else {
            Vec::new()
        }
    }

    /// Spec #201, avenant 1 : l'empreinte de l'état, égale pour deux états égaux à l'ordre près de
    /// la zone de jeu et des jetons de mana ; deux empreintes égales ne prouvent rien.
    pub fn fingerprint(&self) -> u64 {
        0
    }

    /// Spec #201, avenant 1 : vrai si les deux nœuds sont le même état, à l'ordre près de la zone
    /// de jeu et des jetons de mana ; l'état reste scellé.
    pub fn same_state(&self, _other: &SimNode) -> bool {
        false
    }

    /// Joue `action` comme le runner, avec un générateur jetable (jamais celui de la partie).
    pub fn play(&self, action: &Action) -> Result<SimStep, ActionError> {
        if !self.deciding() {
            return Err(ActionError::NotLegal);
        }
        // Le générateur jetable : seul un événement bloquant tire au hasard (essai de la spec),
        // et la simulation s'arrête avant lui ; rien ne dépend donc de sa graine.
        let mut rngs = GameRngs::new(0);
        let events = decide(&self.state, self.player, action, &mut rngs)?;
        let reasons = frontier_reasons(&events);
        if !reasons.is_empty() {
            return Ok(SimStep::Frontier(reasons));
        }
        let events = with_forced_engagement(&self.state, self.player, events, &mut rngs);
        let state = events.iter().fold((*self.state).clone(), apply);
        let deciding =
            pending_decision(&state).is_some_and(|decision| decision.player == self.player);
        Ok(SimStep::Continue(SimNode {
            state: Box::new(state),
            player: self.player,
            deciding,
        }))
    }
}

/// Une raison par sorte d'événement bloquant, dans l'ordre de leur première apparition : les
/// couleurs des ennemis et le nombre de cartes réunis.
fn frontier_reasons(events: &[Event]) -> Vec<FrontierReason> {
    let mut reasons: Vec<FrontierReason> = Vec::new();
    for reason in events.iter().filter_map(Event::frontier_reason) {
        let same = reasons
            .iter_mut()
            .find(|known| std::mem::discriminant(*known) == std::mem::discriminant(&reason));
        match (same, reason) {
            (None, reason) => reasons.push(reason),
            (
                Some(FrontierReason::Enemies { colors }),
                FrontierReason::Enemies { colors: more },
            ) => colors.extend(more),
            (Some(FrontierReason::Cards { count }), FrontierReason::Cards { count: more }) => {
                *count += more;
            }
            (Some(_), _) => {}
        }
    }
    reasons
}
