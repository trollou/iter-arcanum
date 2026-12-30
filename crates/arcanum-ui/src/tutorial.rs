//! Tutoriel guidé (spec #156) : la partie imposée et le script des étapes, côté client. Le
//! moteur n'en sait rien : la session filtre les actions légales et lit la vue.

use arcanum_core::{
    Action, BasicAction, BasicColor, CardPlay, CombatPhase, DeedCard, GameConfig, Hero, Hex,
    InProgress, ManaColor, ManaPayment, PlayerView, Scenario, SidewaysEffect, Tactic, TilePosition,
    Unit,
};

/// Q2 : graine choisie par l'essai de faisabilité (Paysans dans l'offre, Chevaucheurs de loups à
/// côté du village).
pub const TUTORIAL_SEED: u64 = 4;
pub const TUTORIAL_HERO: Hero = Hero::Tovak;

/// La partie du tutoriel : Première reconnaissance, Tovak, graine 4, sans joueur fantôme.
pub fn tutorial_config() -> GameConfig {
    GameConfig {
        seed: TUTORIAL_SEED,
        scenario: Scenario::first_reconnaissance().without_dummy(),
        heroes: vec![TUTORIAL_HERO],
        dummy_hero: Default::default(),
        player_names: Vec::new(),
        seats: Vec::new(),
    }
}

/// Ce que demande une étape (spec #156, Le script).
#[derive(Clone, Copy, Debug)]
pub enum StepKind {
    /// Bulle d'explication : « Suivant », aucune action de jeu permise.
    Next,
    /// Action attendue : seules les actions légales qu'accepte `accepts` sont permises. L'étape
    /// finit quand `done` est vrai, ou, sans `done`, après une action acceptée.
    Action {
        accepts: fn(&PlayerView, &Action) -> bool,
        done: Option<fn(&PlayerView) -> bool>,
    },
    /// Dernière bulle (E1) : « Terminer le tutoriel ».
    Finish,
}

/// Une étape du script : son identifiant (`tutorial.step.<id>`) et ce qu'elle demande.
#[derive(Clone, Copy, Debug)]
pub struct TutorialStep {
    pub id: &'static str,
    pub kind: StepKind,
    /// Les bulles des fenêtres de choix que l'action ouvre, dans l'ordre (`s2_15_ok`).
    pub windows: &'static [&'static str],
}

const fn next(id: &'static str) -> TutorialStep {
    TutorialStep {
        id,
        kind: StepKind::Next,
        windows: &[],
    }
}

const fn act(
    id: &'static str,
    accepts: fn(&PlayerView, &Action) -> bool,
    done: Option<fn(&PlayerView) -> bool>,
) -> TutorialStep {
    TutorialStep {
        id,
        kind: StepKind::Action { accepts, done },
        windows: &[],
    }
}

// Coordonnées : docs/reference/bac-a-sable.md ; actions relevées sur la graine 4 (spec #156,
// Départ et préconditions).
const PORTAL: Hex = Hex::new(0, 0);
const VILLAGE: Hex = Hex::new(2, -3);
const WOLF_RIDERS: Hex = Hex::new(3, -3);
const MINE: Hex = Hex::new(4, -4);
const NEW_TILE: Hex = Hex::new(4, -5);
const PROWLERS: Hex = Hex::new(1, -4);
const KEEP: Hex = Hex::new(5, -6);

/// Le jeu de la carte `card` de la main, si l'action en est un.
fn play_of(action: &Action, card: BasicAction) -> Option<&CardPlay> {
    match action {
        Action::PlayCard { card: id, play } if id.card() == DeedCard::Basic(card) => Some(play),
        _ => None,
    }
}

fn in_hand(view: &PlayerView, card: BasicAction) -> bool {
    view.hand
        .iter()
        .any(|id| id.card() == DeedCard::Basic(card))
}

fn basic(action: &Action, card: BasicAction, wanted: u8) -> bool {
    matches!(play_of(action, card), Some(CardPlay::Basic { option, mana: None, .. }) if *option == wanted)
}

/// L'effet renforcé de `card`, option 0, payé par le dé de la Source de couleur `color`.
fn strong_with_die(
    view: &PlayerView,
    action: &Action,
    card: BasicAction,
    color: BasicColor,
) -> bool {
    let die = view
        .source
        .iter()
        .position(|mana| *mana == ManaColor::Basic(color));
    matches!(
        play_of(action, card),
        Some(CardPlay::Strong { option: 0, mana: ManaPayment::Die(paid), .. })
            if die == Some(usize::from(*paid))
    )
}

fn sideways_influence(action: &Action, card: BasicAction) -> bool {
    matches!(
        play_of(action, card),
        Some(CardPlay::Sideways(SidewaysEffect::Influence))
    )
}

/// Le trajet case par case `steps` depuis `from`, ou en un clic jusqu'à la dernière case.
fn walk(view: &PlayerView, action: &Action, from: Hex, steps: &[Hex]) -> bool {
    let Some(&target) = steps.last() else {
        return false;
    };
    let at = view.figure;
    if at == Some(from) && *action == (Action::FollowRoute { to: target }) {
        return true;
    }
    let path = std::iter::once(from).chain(steps.iter().copied());
    let next = path
        .clone()
        .zip(steps.iter())
        .find(|(hex, _)| Some(*hex) == at)
        .map(|(_, next)| *next);
    next.is_some_and(|to| *action == Action::MoveHero { to })
}

fn end_turn_keeping_cards(_: &PlayerView, action: &Action) -> bool {
    matches!(action, Action::EndTurn { discard, .. } if discard.is_empty())
}

fn block_points(view: &PlayerView) -> u32 {
    match view
        .combat
        .as_ref()
        .and_then(|combat| combat.in_progress.as_ref())
    {
        Some(InProgress::Block { points, .. }) => {
            points.physical + points.fire + points.ice + points.cold_fire
        }
        _ => 0,
    }
}

fn attack_points(view: &PlayerView) -> u32 {
    match view
        .combat
        .as_ref()
        .and_then(|combat| combat.in_progress.as_ref())
    {
        Some(InProgress::Attack { points, .. }) => {
            points.physical + points.fire + points.ice + points.cold_fire
        }
        _ => 0,
    }
}

fn in_block(view: &PlayerView) -> bool {
    matches!(
        view.combat
            .as_ref()
            .and_then(|combat| combat.in_progress.as_ref()),
        Some(InProgress::Block { .. })
    )
}

fn combat_phase(view: &PlayerView) -> Option<CombatPhase> {
    view.combat.as_ref().map(|combat| combat.phase)
}

fn t1(_: &PlayerView, action: &Action) -> bool {
    *action
        == (Action::ChooseTactic {
            tactic: Tactic::EarlyBird,
        })
}

/// 1.3 : la première Endurance de la main, renforcée par le dé bleu.
fn s1_3(view: &PlayerView, action: &Action) -> bool {
    let first = view
        .hand
        .iter()
        .find(|id| id.card() == DeedCard::Basic(BasicAction::Stamina));
    matches!(action, Action::PlayCard { card, .. } if Some(card) == first)
        && strong_with_die(view, action, BasicAction::Stamina, BasicColor::Blue)
}

/// 1.5 : l'autre Endurance, puis le trajet par (0, −1) et (1, −2), qui évite les Chevaucheurs.
fn s1_5(view: &PlayerView, action: &Action) -> bool {
    if in_hand(view, BasicAction::Stamina) {
        return basic(action, BasicAction::Stamina, 0);
    }
    walk(
        view,
        action,
        PORTAL,
        &[Hex::new(0, -1), Hex::new(1, -2), VILLAGE],
    )
}

fn s1_6(_: &PlayerView, action: &Action) -> bool {
    *action == Action::Interact
}

fn s1_7(_: &PlayerView, action: &Action) -> bool {
    basic(action, BasicAction::Threaten, 0)
}

/// 1.8 : Tranquillité, puis Source de mana, de côté pour l'Influence.
fn s1_8(view: &PlayerView, action: &Action) -> bool {
    if in_hand(view, BasicAction::Tranquility) {
        sideways_influence(action, BasicAction::Tranquility)
    } else {
        sideways_influence(action, BasicAction::ManaDraw)
    }
}

fn s1_9(_: &PlayerView, action: &Action) -> bool {
    matches!(action, Action::RecruitUnit { unit, .. } if unit.unit == Unit::Peasants)
}

fn s2_2(_: &PlayerView, action: &Action) -> bool {
    *action == (Action::Challenge { enemy: WOLF_RIDERS })
}

fn next_phase(_: &PlayerView, action: &Action) -> bool {
    *action == Action::NextCombatPhase
}

/// 2.6 : Endurance givrée de base, option parade de glace 3, qui ouvre la parade contre les
/// Chevaucheurs de loups (spec #277, C24 : la bulle 2.5 y est fondue).
fn s2_6(_: &PlayerView, action: &Action) -> bool {
    basic(action, BasicAction::ColdToughness, 1)
}

/// 2.7 : une Rage de base, option parade 2.
fn s2_7(_: &PlayerView, action: &Action) -> bool {
    basic(action, BasicAction::Rage, 1)
}

/// 2.8 : les Paysans, capacité « Attaque ou Parade 2 », option parade.
fn s2_8(_: &PlayerView, action: &Action) -> bool {
    matches!(
        action,
        Action::ActivateUnit { unit, ability: 0, option: 1, .. } if unit.unit == Unit::Peasants
    )
}

fn s2_9(_: &PlayerView, action: &Action) -> bool {
    *action == Action::ResolveBlock
}

/// 2.12 : la Rage renforcée par le dé rouge, qui ouvre l'attaque (spec #277, C24 : la bulle 2.11
/// y est fondue).
fn s2_12(view: &PlayerView, action: &Action) -> bool {
    strong_with_die(view, action, BasicAction::Rage, BasicColor::Red)
}

fn s2_13(_: &PlayerView, action: &Action) -> bool {
    *action == Action::ResolveAttack
}

fn s2_14(_: &PlayerView, action: &Action) -> bool {
    *action == Action::EndCombat
}

// 2.16 : compétence puis action avancée, que « Valider » envoie d'un seul clic (issue #248).
fn s2_16(_: &PlayerView, action: &Action) -> bool {
    matches!(
        action,
        Action::ChooseSkill { .. } | Action::GainAdvancedAction { .. }
    )
}

fn s3_1(_: &PlayerView, action: &Action) -> bool {
    basic(action, BasicAction::March, 0)
}

fn s3_2(_: &PlayerView, action: &Action) -> bool {
    matches!(action, Action::Explore { position } if TilePosition::from_center(NEW_TILE) == Some(*position))
}

/// 3.4 : Marche, Célérité et Instinct pour le Mouvement, dans n'importe quel ordre ; puis la
/// mine par le village (3, −4).
fn s3_4(view: &PlayerView, action: &Action) -> bool {
    let cards = [
        BasicAction::March,
        BasicAction::Swiftness,
        BasicAction::Instinct,
    ];
    if cards.iter().any(|card| in_hand(view, *card)) {
        return cards.iter().any(|card| basic(action, *card, 0));
    }
    walk(view, action, VILLAGE, &[Hex::new(3, -4), MINE])
}

/// Le script du tutoriel, dans l'ordre (spec #156, tableau « Le script »).
pub const TUTORIAL_SCRIPT: [TutorialStep; 32] = [
    next("b1"),
    act("t1", t1, Some(|view| view.tactic_choice.is_empty())),
    next("s1_1"),
    next("s1_2"),
    act("s1_3", s1_3, Some(|view| view.move_points == 4)),
    next("s1_4"),
    act("s1_5", s1_5, Some(|view| view.figure == Some(VILLAGE))),
    act("s1_6", s1_6, Some(|view| view.interaction.is_some())),
    act("s1_7", s1_7, Some(|view| view.influence_points == 2)),
    act("s1_8", s1_8, Some(|view| view.influence_points == 4)),
    act(
        "s1_9",
        s1_9,
        Some(|view| {
            view.units
                .iter()
                .any(|unit| unit.card.unit == Unit::Peasants)
        }),
    ),
    act("s1_10", end_turn_keeping_cards, Some(|view| view.turn >= 2)),
    next("s2_1"),
    act("s2_2", s2_2, Some(|view| view.combat.is_some())),
    next("s2_3"),
    act(
        "s2_4",
        next_phase,
        Some(|view| combat_phase(view) == Some(CombatPhase::Block)),
    ),
    act("s2_6", s2_6, Some(in_block)),
    act("s2_7", s2_7, None),
    act("s2_8", s2_8, Some(|view| block_points(view) == 7)),
    act("s2_9", s2_9, Some(|view| !in_block(view))),
    act(
        "s2_10",
        next_phase,
        Some(|view| combat_phase(view) == Some(CombatPhase::Attack)),
    ),
    act("s2_12", s2_12, Some(|view| attack_points(view) == 4)),
    act(
        "s2_13",
        s2_13,
        Some(|view| {
            view.combat
                .as_ref()
                .is_some_and(|combat| combat.enemies.iter().all(|enemy| enemy.defeated))
        }),
    ),
    act(
        "s2_14",
        s2_14,
        Some(|view| view.combat.as_ref().is_none_or(|combat| combat.ended)),
    ),
    act(
        "s2_15",
        end_turn_keeping_cards,
        Some(|view| !view.skill_choice.is_empty()),
    ),
    act("s2_16", s2_16, Some(|view| view.turn >= 3)),
    act("s3_1", s3_1, Some(|view| view.move_points == 2)),
    act(
        "s3_2",
        s3_2,
        Some(|view| view.map.space(NEW_TILE).is_some()),
    ),
    next("s3_3"),
    act("s3_4", s3_4, Some(|view| view.figure == Some(MINE))),
    act("s3_5", end_turn_keeping_cards, Some(|view| view.turn >= 4)),
    TutorialStep {
        id: "e1",
        kind: StepKind::Finish,
        windows: &[],
    },
];

/// L'élément de l'écran que surligne une étape (spec #156, Interface) ; l'écran relève, en le
/// dessinant, le rectangle de chaque élément qui correspond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TutorialTarget {
    /// Toute la main.
    Hand,
    /// Une carte de la main.
    Card(arcanum_core::CardId),
    /// L'avancement du tour (spec #159).
    TurnProgress,
    /// Une case du plateau (ennemi, site, emplacement à explorer).
    Hex(Hex),
    /// Une unité de la zone des unités.
    Unit(Unit),
    /// La barre des phases du combat.
    CombatPhases,
    /// Une phase du combat dans cette barre, de 0 à 3 (spec #472).
    Phase(usize),
    /// Les encadrés des ennemis du combat.
    Enemies,
    /// Le bouton « Menu ».
    Menu,
    /// Le nom du scénario, dans la barre de menu.
    Scenario,
    /// La manche et le tour, dans la barre de menu.
    Round,
    /// Les tuiles restantes, dans la barre de menu.
    Tiles,
    /// L'encart du héros.
    HeroCard,
    /// Le niveau et la barre de gloire du héros.
    FameBar,
    /// Les points de mouvement du héros.
    Move,
    /// Les points d'influence du héros.
    Influence,
    Reputation,
    /// Le deck du héros.
    Deck,
    /// Les cristaux et les jetons de mana du héros.
    Crystals,
    /// L'encart du joueur fantôme.
    DummyCard,
    DummyTactic,
    /// Le deck et la défausse du joueur fantôme.
    DummyPiles,
    /// Les compétences de la fenêtre du niveau pair.
    LevelSkills,
    /// L'offre d'actions avancées de la même fenêtre.
    LevelOffer,
    /// La Source, dans la barre de menu (spec #157).
    Source,
    /// Un bouton, par sa commande (`Play(0)` : la seule action acceptée).
    Button(crate::Command),
}

/// La bulle de l'étape en cours, déjà traduite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TutorialBubble {
    /// « Tutoriel : 7/32 ».
    pub progress: String,
    pub text: String,
    /// « Suivant » ou « Terminer le tutoriel » (touche Entrée) ; aucun pendant une action.
    pub next: Option<crate::Button>,
    /// « Quitter le tutoriel », toujours là.
    pub quit: crate::Button,
    /// Les éléments surlignés ; vide : bulle au centre.
    pub targets: Vec<TutorialTarget>,
}

/// La première carte `card` de la main.
fn card_target(view: &PlayerView, card: BasicAction) -> Option<TutorialTarget> {
    view.hand
        .iter()
        .find(|id| id.card() == DeedCard::Basic(card))
        .map(|id| TutorialTarget::Card(*id))
}

/// Les cibles de l'étape `id` hors des fenêtres de choix (spec #156, tableau « Le script ») ;
/// la session y substitue le bouton de la fenêtre ouverte.
pub(crate) fn targets(id: &str, view: &PlayerView) -> Vec<TutorialTarget> {
    use TutorialTarget::{Button, CombatPhases, Hand, Hex as At, LevelSkills};
    let accepted = Button(crate::Command::Play(0));
    let cards = |cards: &[BasicAction]| -> Vec<TutorialTarget> {
        cards
            .iter()
            .filter_map(|card| card_target(view, *card))
            .collect()
    };
    let card_or =
        |card: BasicAction, then: TutorialTarget| vec![card_target(view, card).unwrap_or(then)];
    match id {
        "s1_1" => vec![Hand],
        "s1_2" => vec![TutorialTarget::TurnProgress],
        "s1_3" => cards(&[BasicAction::Stamina]),
        "s1_4" => vec![At(WOLF_RIDERS), At(PROWLERS)],
        "s1_5" => card_or(BasicAction::Stamina, At(VILLAGE)),
        "s1_7" => cards(&[BasicAction::Threaten]),
        "s1_8" => card_or(
            BasicAction::Tranquility,
            card_target(view, BasicAction::ManaDraw).unwrap_or(accepted),
        ),
        "s1_10" | "s2_15" | "s3_5" => vec![Button(crate::Command::OpenEndTurn)],
        "s2_1" | "s2_8" => vec![TutorialTarget::Unit(Unit::Peasants)],
        "s2_2" => vec![At(WOLF_RIDERS), accepted],
        "s2_3" => vec![CombatPhases],
        "s2_6" => cards(&[BasicAction::ColdToughness]),
        "s2_7" | "s2_12" => cards(&[BasicAction::Rage]),
        "s2_16" => vec![LevelSkills],
        "s3_1" => [cards(&[BasicAction::March]), vec![At(NEW_TILE)]].concat(),
        "s3_2" => vec![At(NEW_TILE)],
        "s3_3" => vec![At(KEEP), At(MINE)],
        "s3_4" => {
            let left = cards(&[
                BasicAction::March,
                BasicAction::Swiftness,
                BasicAction::Instinct,
            ]);
            if left.is_empty() {
                vec![At(MINE)]
            } else {
                left
            }
        }
        // T1 : un clic encadre Lève-tôt, puis « Valider » (la fenêtre de choix de la session).
        "t1" => vec![Button(crate::Command::SelectTactic(Tactic::EarlyBird))],
        "b1" | "e1" => Vec::new(),
        // 1.6, 1.9 et les boutons du combat : la seule action acceptée.
        _ => vec![accepted],
    }
}

/// Un mot d'une bulle : ce qui ne se coupe pas en fin de ligne, chaque morceau avec son gras.
pub type BubbleWord = Vec<(crate::ValuePiece, bool)>;

/// Les mots d'une ligne de bulle.
pub fn bubble_words(_line: &str, _catalog: &arcanum_i18n::Catalog) -> Vec<BubbleWord> {
    Vec::new()
}
