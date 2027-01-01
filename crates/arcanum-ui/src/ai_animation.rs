//! Spec #200 (C14 à C19) : les animations d'un coup de l'ordinateur, tirées de deux vues
//! successives de son côté public (`OpponentView`, vue de l'humain) : fonctions pures, la session
//! en tire la cadence et l'écran les dessine.

use std::time::Duration;

use arcanum_core::{BasicColor, CardId, OpponentView, Skill, SkillState, TurnFact};
use arcanum_persistance::preferences::AiSpeed;

use crate::board::WALK_STEP;

/// Vol d'une carte à vitesse Normale (spec #98).
pub const AI_CARD_FLIGHT: Duration = Duration::from_millis(350);
/// Marche de la figurine, par case : celle du joueur (spec #523, C8).
pub const AI_WALK_STEP: Duration = WALK_STEP;
/// Pulsation d'une unité ou d'une compétence (C16).
pub const AI_PULSE: Duration = Duration::from_millis(400);
/// Écart entre deux Blessures qui volent vers la main (spec #277, C31).
pub const AI_WOUND_STAGGER: Duration = Duration::from_millis(120);
/// Départ des ennemis vaincus (spec #5).
pub const AI_DEPARTURE: Duration = Duration::from_millis(800);

/// Comment jouent les animations de l'ordinateur : la préférence « Animations » (spec #5) et sa
/// vitesse (C19) ; spec #313, la pause après chacun de ses tours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiPace {
    pub animations: bool,
    pub speed: AiSpeed,
    pub pause: bool,
}

impl Default for AiPace {
    fn default() -> Self {
        Self {
            animations: true,
            speed: AiSpeed::Normal,
            pause: true,
        }
    }
}

impl AiPace {
    /// Le facteur des durées : Lente × 2, Normale × 1, Rapide × 0,5 (D5).
    pub fn factor(self) -> f64 {
        match self.speed {
            AiSpeed::Slow => 2.0,
            AiSpeed::Normal => 1.0,
            AiSpeed::Fast => 0.5,
        }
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
    if !pace.animations {
        return Vec::new();
    }
    let mut steps: Vec<(AiAnimationKind, Duration)> = Vec::new();
    // C15 : les cartes d'abord (une ligne de plus dans sa zone de jeu par carte jouée).
    if after.play_area.len() > before.play_area.len() {
        steps.extend(
            after.play_area[before.play_area.len()..]
                .iter()
                .map(|played| {
                    (
                        AiAnimationKind::CardPlayed { card: played.card },
                        AI_CARD_FLIGHT,
                    )
                }),
        );
    }
    if walk_steps > 0 {
        steps.push((
            AiAnimationKind::Walk { steps: walk_steps },
            AI_WALK_STEP * walk_steps as u32,
        ));
    }
    // C16 : les unités, à la même place avant et après (une unité perdue décale les places).
    if after.units.len() >= before.units.len() {
        steps.extend(
            before
                .units
                .iter()
                .zip(&after.units)
                .enumerate()
                .filter_map(|(index, (was, now))| {
                    let wounded = now.wounds > was.wounds;
                    (wounded || (was.ready && !now.ready))
                        .then_some((AiAnimationKind::UnitPulse { index, wounded }, AI_PULSE))
                }),
        );
    }
    steps.extend(after.skills.iter().filter_map(|now| {
        let was = before.skills.iter().find(|was| was.skill == now.skill)?;
        (was.state == SkillState::Ready && now.state != SkillState::Ready)
            .then_some((AiAnimationKind::SkillPulse { skill: now.skill }, AI_PULSE))
    }));
    let facts = new_facts(before, after);
    let wounds: usize = facts
        .iter()
        .map(|fact| match fact {
            TurnFact::WoundsTaken { count } => *count,
            _ => 0,
        })
        .sum();
    if wounds > 0 {
        steps.push((
            AiAnimationKind::WoundsToHand { count: wounds },
            AI_CARD_FLIGHT + AI_WOUND_STAGGER * (wounds as u32 - 1),
        ));
    }
    // C18 : les gains, chacun vers sa place.
    let gain = |target| (AiAnimationKind::Gain { target }, AI_CARD_FLIGHT);
    steps.extend((before.units.len()..after.units.len()).map(|_| gain(GainTarget::Unit)));
    steps.extend(
        after
            .skills
            .iter()
            .filter(|now| !before.skills.iter().any(|was| was.skill == now.skill))
            .map(|_| gain(GainTarget::Skill)),
    );
    steps.extend(facts.iter().filter_map(|fact| match fact {
        TurnFact::CardGained { .. } => Some(gain(GainTarget::Deck)),
        TurnFact::CrystalGained { color } => Some(gain(GainTarget::Crystal(*color))),
        _ => None,
    }));
    // C17 : enfin, les ennemis vaincus partent du plateau.
    if departures > 0 {
        steps.push((AiAnimationKind::EnemiesDepart, AI_DEPARTURE));
    }
    let factor = pace.factor();
    let mut delay = Duration::ZERO;
    steps
        .into_iter()
        .map(|(kind, duration)| {
            let animation = AiAnimation {
                kind,
                delay: delay.mul_f64(factor),
                duration: duration.mul_f64(factor),
            };
            delay += duration;
            animation
        })
        .collect()
}

/// Les faits du tour apparus entre `before` et `after` (la liste ne fait que s'allonger pendant
/// un tour ; un tour neuf la vide).
fn new_facts<'a>(before: &OpponentView, after: &'a OpponentView) -> &'a [TurnFact] {
    if after.turn_facts.starts_with(&before.turn_facts) {
        &after.turn_facts[before.turn_facts.len()..]
    } else {
        &after.turn_facts
    }
}

/// La fin de la dernière animation : le temps que le coup suivant attend (C14).
pub fn ai_animations_end(animations: &[AiAnimation]) -> Duration {
    animations
        .iter()
        .map(|animation| animation.delay + animation.duration)
        .max()
        .unwrap_or_default()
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
