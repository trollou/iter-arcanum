//! Spec #200 (C14 à C19) : les animations d'un coup de l'ordinateur, tirées de deux vues
//! successives de son côté public (`OpponentView`, vue de l'humain) : fonctions pures, la session
//! en tire la cadence et l'écran les dessine.

use std::time::Duration;

use arcanum_core::{BasicColor, CardId, OpponentView, Skill};
use arcanum_persistance::preferences::AiSpeed;

/// Vol d'une carte à vitesse Normale (spec #98).
pub const AI_CARD_FLIGHT: Duration = Duration::from_millis(350);
/// Pas de la figurine (spec 075).
pub const AI_WALK_STEP: Duration = Duration::from_millis(150);
/// Pulsation d'une unité ou d'une compétence (C16).
pub const AI_PULSE: Duration = Duration::from_millis(400);
/// Écart entre deux Blessures qui volent vers la main (spec #277, C31).
pub const AI_WOUND_STAGGER: Duration = Duration::from_millis(120);
/// Départ des ennemis vaincus (spec #5).
pub const AI_DEPARTURE: Duration = Duration::from_millis(800);

/// Comment jouent les animations de l'ordinateur : la préférence « Animations » (spec #5) et sa
/// vitesse (C19).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiPace {
    pub animations: bool,
    pub speed: AiSpeed,
}

impl Default for AiPace {
    fn default() -> Self {
        Self {
            animations: true,
            speed: AiSpeed::Normal,
        }
    }
}

impl AiPace {
    /// Le facteur des durées : Lente × 2, Normale × 1, Rapide × 0,5 (D5).
    pub fn factor(self) -> f64 {
        1.0
    }
}

/// Où va ce que l'ordinateur gagne (C18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GainTarget {
    /// La rangée de ses unités.
    Unit,
    /// Ses compétences.
    Skill,
    /// Le compte du deck de son en-tête (action avancée, sort, artefact).
    Deck,
    /// Son inventaire.
    Crystal(BasicColor),
}

/// Ce qui s'anime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiAnimationKind {
    /// C15 : une carte jouée vole de sa main masquée vers sa zone de jeu.
    CardPlayed { card: CardId },
    /// C15 : la figurine suit son trajet, après les cartes.
    Walk { steps: usize },
    /// C16 : une unité activée (liseré qui pulse), ou blessée (en rouge).
    UnitPulse { index: usize, wounded: bool },
    /// C16 : une compétence utilisée.
    SkillPulse { skill: Skill },
    /// C16 : les Blessures reçues en main volent vers sa main masquée.
    WoundsToHand { count: usize },
    /// C18 : un gain vole de la case de sa figurine vers sa place.
    Gain { target: GainTarget },
    /// C17 : les ennemis vaincus partent du plateau.
    EnemiesDepart,
}

/// Une animation d'un coup : ce qui s'anime, quand elle commence après le coup et sa durée, à la
/// vitesse choisie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiAnimation {
    pub kind: AiAnimationKind,
    pub delay: Duration,
    pub duration: Duration,
}

/// Les animations du coup qui a fait passer le côté de l'ordinateur de `before` à `after`, l'une
/// après l'autre : cartes jouées, trajet de `walk_steps` pas, pulsations, Blessures, gains, puis
/// départ des ennemis (`departures` vaincus). Rien sans animations (C19).
pub fn ai_move_animations(
    before: &OpponentView,
    after: &OpponentView,
    walk_steps: usize,
    departures: usize,
    pace: AiPace,
) -> Vec<AiAnimation> {
    let _ = (before, after, walk_steps, departures, pace);
    Vec::new()
}

/// La fin de la dernière animation : le temps que le coup suivant attend (C14).
pub fn ai_animations_end(animations: &[AiAnimation]) -> Duration {
    let _ = animations;
    Duration::ZERO
}

/// Le dernier coup animé de l'ordinateur, tel que la session le garde pour l'écran.
#[derive(Clone, Debug, PartialEq)]
pub struct AiMoveRecord {
    /// Change à chaque coup animé.
    pub id: u64,
    pub player: arcanum_core::PlayerId,
    pub animations: Vec<AiAnimation>,
    /// Le numéro du trajet (`GameSession::last_walk`) qu'il a joué, s'il en a joué un.
    pub walk: Option<u64>,
    /// Le numéro du départ des ennemis (`GameSession::last_departure`), s'il en a vaincu.
    pub departure: Option<u64>,
    /// Le facteur de vitesse de ses animations (C19).
    pub factor: f64,
}
