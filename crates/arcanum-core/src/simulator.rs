//! Spec #201, ADR 0011 : le simulateur scellé. Un joueur automatique y essaie des suites de coups
//! sur une copie de la partie, jusqu'au premier point de non-retour (MKUE p. 5, *Reverting*), sans
//! jamais voir l'état : seulement sa vue, ses actions légales et la sorte des frontières.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::engine::{decide_unchecked, decision_and_legal};
use crate::runner::with_forced_engagement;
use crate::view::view_with;
use crate::{
    Action, ActionError, EnemyColor, Event, GameRngs, GameState, ManaColor, PendingDecision,
    PlayedCard, PlayerId, PlayerView, apply, decide,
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
    /// La décision en attente et ses actions légales, calculées une fois (un calcul complet des
    /// actions) : servent à la vue, aux actions légales et au coup suivant.
    known: Option<(PendingDecision, Vec<Action>)>,
}

/// Spec #303 (C8) : le signal qu'une demande n'a plus cours, levé par qui l'a faite et lu par le joueur
/// qui réfléchit. Ses copies partagent le même signal ; levé, il le reste.
#[derive(Clone, Debug, Default)]
pub struct Interrupt(Arc<AtomicBool>);

impl Interrupt {
    pub fn raise(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn raised(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// La racine d'une simulation : la décision en cours d'un joueur, sur une copie de l'état.
#[derive(Clone, Debug)]
pub struct Simulator {
    root: SimNode,
    interrupt: Interrupt,
}

impl Simulator {
    /// La simulation de la décision en attente dans `state` ; `None` sans décision.
    pub fn new(state: &GameState) -> Option<Self> {
        let known = decision_and_legal(state)?;
        Some(Self {
            root: SimNode {
                state: Box::new(state.clone()),
                player: known.0.player,
                known: Some(known),
            },
            interrupt: Interrupt::default(),
        })
    }

    /// Spec #303 : la même simulation, que `interrupt` peut arrêter.
    pub fn with_interrupt(self, interrupt: Interrupt) -> Self {
        Self { interrupt, ..self }
    }

    /// Le signal d'arrêt de cette demande ; jamais levé par défaut.
    pub fn interrupt(&self) -> &Interrupt {
        &self.interrupt
    }

    /// Le nœud de départ : la décision demandée.
    pub fn root(&self) -> &SimNode {
        &self.root
    }
}

impl SimNode {
    pub(crate) fn state(&self) -> &GameState {
        &self.state
    }

    /// Le joueur pour qui la simulation tourne.
    pub fn player(&self) -> PlayerId {
        self.player
    }

    /// Sa vue de l'état simulé.
    pub fn view(&self) -> PlayerView {
        view_with(&self.state, self.player, self.known.clone())
    }

    /// Vrai si la décision en attente est la sienne.
    pub fn deciding(&self) -> bool {
        self.known
            .as_ref()
            .is_some_and(|(decision, _)| decision.player == self.player)
    }

    /// Ses actions légales ; vides si la décision n'est pas à lui.
    pub fn legal_actions(&self) -> Vec<Action> {
        self.own_legal().to_vec()
    }

    fn own_legal(&self) -> &[Action] {
        match &self.known {
            Some((decision, legal)) if decision.player == self.player => legal,
            _ => &[],
        }
    }

    /// Spec #201, avenant 1 : l'empreinte de l'état, égale pour deux états égaux à l'ordre près de
    /// la zone de jeu et des jetons de mana ; deux empreintes égales ne prouvent rien
    /// (`same_state` tranche). Elle ne lit que ce qu'un coup sans frontière change le plus souvent.
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.player.0.hash(&mut hasher);
        self.deciding().hash(&mut hasher);
        if let Some(player) = self.state.players.get(usize::from(self.player.0)) {
            player.hand.hash(&mut hasher);
            // Transe remet sous le deck deux cartes choisies de la défausse.
            player.deck.hash(&mut hasher);
            player.discard_pile.hash(&mut hasher);
            sorted_play_area(&player.play_area).hash(&mut hasher);
            sorted_tokens(&player.mana_tokens).hash(&mut hasher);
            player.figure.hash(&mut hasher);
            player.move_points.hash(&mut hasher);
            player.influence_points.hash(&mut hasher);
            player.healing.hash(&mut hasher);
            player.fame.hash(&mut hasher);
            player.units.hash(&mut hasher);
            player.inventory.hash(&mut hasher);
            player.dice_taken.hash(&mut hasher);
            player.modifiers.hash(&mut hasher);
            // Les cases et les faits du tour, les cibles d'une attaque et le déroulé du combat : sans
            // eux, toutes les promenades vers une case, tous les groupes de cibles et toutes les
            // parades se comparaient un à un (avenant 3).
            player.turn_path.hash(&mut hasher);
            player.turn_facts.hash(&mut hasher);
            if let Some(combat) = &player.combat {
                combat.phase.hash(&mut hasher);
                combat.played.hash(&mut hasher);
                combat.enemies.hash(&mut hasher);
                combat.history.hash(&mut hasher);
                combat.in_progress.hash(&mut hasher);
            }
        }
        hasher.finish()
    }

    /// Spec #201, avenant 1 : vrai si les deux nœuds sont le même état pour le même joueur, à
    /// l'ordre près de la zone de jeu et des jetons de mana (voir `normalized`) ; l'état reste
    /// scellé.
    pub fn same_state(&self, other: &SimNode) -> bool {
        if self.player != other.player || self.deciding() != other.deciding() {
            return false;
        }
        if self.state == other.state {
            return true;
        }
        normalized(&self.state) == normalized(&other.state)
    }

    /// Joue `action` comme le runner, avec un générateur jetable (jamais celui de la partie).
    pub fn play(&self, action: &Action) -> Result<SimStep, ActionError> {
        if !self.deciding() {
            return Err(ActionError::NotLegal);
        }
        // Le générateur jetable : seul un événement bloquant tire au hasard (essai de la spec),
        // et la simulation s'arrête avant lui ; rien ne dépend donc de sa graine.
        let mut rngs = GameRngs::new(0);
        // Une action des actions légales déjà calculées n'a pas à être validée de nouveau.
        let events = if self.own_legal().contains(action) {
            decide_unchecked(&self.state, self.player, action, &mut rngs)?
        } else {
            decide(&self.state, self.player, action, &mut rngs)?
        };
        let reasons = frontier_reasons(&events);
        if !reasons.is_empty() {
            return Ok(SimStep::Frontier(reasons));
        }
        let events = with_forced_engagement(&self.state, self.player, events, &mut rngs);
        let state = events.iter().fold((*self.state).clone(), apply);
        let known = decision_and_legal(&state);
        Ok(SimStep::Continue(SimNode {
            state: Box::new(state),
            player: self.player,
            known,
        }))
    }
}

/// Une copie de la zone de jeu triée : une carte n'y est qu'une fois.
fn sorted_play_area(cards: &[PlayedCard]) -> Vec<PlayedCard> {
    let mut cards = cards.to_vec();
    cards.sort_by_key(|played| played.card);
    cards
}

/// Le rang d'une couleur de mana, pour trier les jetons.
fn color_rank(color: ManaColor) -> usize {
    ManaColor::ALL
        .iter()
        .position(|known| *known == color)
        .unwrap_or(usize::MAX)
}

/// Une copie triée des jetons de mana.
fn sorted_tokens(tokens: &[ManaColor]) -> Vec<ManaColor> {
    let mut tokens = tokens.to_vec();
    tokens.sort_by_key(|color| color_rank(*color));
    tokens
}

/// L'état, zones de jeu et jetons de mana triés : leur ordre ne change aucune règle (avenant 1 ;
/// un jeton se dépense par sa couleur, une carte se retrouve par son identifiant). Les cartes
/// jouées du tour (`turn_cards`, spec #313) et les jetons dépensés (spec 073) suivent les deux
/// premières listes ; les règles n'en lisent que la présence, jamais l'ordre. Les places connues
/// (spec #302) ne servent qu'au tirage.
fn normalized(state: &GameState) -> GameState {
    let mut state = state.clone();
    state.known_common.clear();
    for player in &mut state.players {
        player.known_cards.clear();
        player.play_area.sort_by_key(|played| played.card);
        player.turn_cards.sort_by_key(|played| played.card);
        player.mana_tokens.sort_by_key(|color| color_rank(*color));
        player
            .spent_mana_tokens
            .sort_by_key(|color| color_rank(*color));
    }
    state
}

/// Une raison par sorte d'événement bloquant, dans l'ordre de leur première apparition : les
/// couleurs des ennemis et le nombre de cartes réunis. Une tuile révélée est la seule raison dite :
/// ses ennemis, son monastère ou sa cité diraient au joueur ce qu'elle cache (spec #201, avenant 3).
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
    if reasons.contains(&FrontierReason::Tile) {
        return vec![FrontierReason::Tile];
    }
    reasons
}
