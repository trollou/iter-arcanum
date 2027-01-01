//! Animations du plateau, calculées sans egui : trajet et mouvement des héros, effacement des
//! ennemis vaincus, respiration (specs 075, #5, #523).

use arcanum_core::{EnemyToken, Hero, Hex, PlayerId};
use eframe::egui::Pos2;

use super::geometry::hex_center;
use super::hero_pose::HeroMotion;
use super::screen::BoardInput;
use super::site_call::call_progress;

/// Le trajet que vient de jouer la figurine, de sa case de départ à sa case d'arrivée, et
/// l'instant où il a commencé (spec 075, C35).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroWalk<'a> {
    pub path: &'a [Hex],
    pub started: f64,
    /// Spec #200 (C15) : le joueur dont la figurine glisse (l'ordinateur pendant son tour).
    pub walker: PlayerId,
    /// La durée d'une case : `WALK_STEP_SECONDS`, fois la vitesse de l'ordinateur (C19).
    pub step_seconds: f64,
}

impl HeroWalk<'_> {
    /// L'instant où la figurine arrive au bout du trajet.
    pub(super) fn end(&self) -> f64 {
        self.started + self.path.len().saturating_sub(1) as f64 * self.step_seconds
    }
}

/// Un ennemi vaincu par le dernier combat, que le plateau efface à son retour (spec #5) : sa case,
/// son jeton, et sa place parmi les `of` jetons que la case montrait avant le combat (paire réduite
/// d'un site d'aventure).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepartingEnemy {
    pub hex: Hex,
    pub token: EnemyToken,
    pub place: usize,
    pub of: usize,
}

/// Les ennemis vaincus que le plateau efface, et l'instant où l'effacement a commencé (spec #5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoardDeparture<'a> {
    pub enemies: &'a [DepartingEnemy],
    pub started: f64,
    /// La durée de l'effacement : `DEPARTURE_SECONDS`, fois la vitesse de l'ordinateur pour son
    /// combat (spec #200, C19).
    pub seconds: f64,
}

/// Durée de l'effacement d'un ennemi vaincu (spec #5, Q1).
pub const DEPARTURE_SECONDS: f64 = 0.8;

/// Respiration de la figurine du héros : ± 2 % de sa hauteur, période 3 s (spec 075, C34).
pub const BREATHING_AMPLITUDE: f32 = 0.02;
pub const BREATHING_PERIOD: f64 = 3.0;

/// Marche de la figurine, par case (spec 075, C35 ; 550 ms depuis la spec #523, D3).
pub(crate) const WALK_STEP: std::time::Duration = std::time::Duration::from_millis(550);
pub const WALK_STEP_SECONDS: f64 = WALK_STEP.as_secs_f64();

/// Pas de la figurine par case (spec #523).
const STEPS_PER_HEX: f64 = 2.0;

/// Délai avant la prochaine image de l'essai d'animation : au plus 30 par seconde, et seulement
/// quand le plateau est affiché avec le héros et que la fenêtre a le focus (spec 075, L7).
pub fn animation_repaint(animated: bool, focused: bool) -> Option<std::time::Duration> {
    (animated && focused).then(|| std::time::Duration::from_millis(34))
}

/// Variable d'environnement qui ralentit les animations du plateau (issue #50) : un facteur, 1 par
/// défaut ; 6 les rend six fois plus lentes, pour les capturer sous Xvfb.
pub const ANIMATION_SCALE_ENV_VAR: &str = "ARCANUM_ANIMATION_SCALE";

/// Facteur de ralenti lu dans `ARCANUM_ANIMATION_SCALE` : un nombre fini et positif, sinon 1.
pub fn animation_scale(value: Option<&str>) -> f64 {
    value
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|scale| scale.is_finite() && *scale > 0.0)
        .unwrap_or(1.0)
}

/// Temps des animations du plateau : celui d'egui divisé par le facteur de ralenti.
pub fn animation_time(time: f64, scale: f64) -> f64 {
    time / scale
}

/// Le plateau s'anime : figurine du héros (respiration, glissement) ou effacement en cours
/// (spec #5, C11), et animations permises (C14).
pub fn board_animated(input: &BoardInput<'_>) -> bool {
    input.animations
        && ((input.hero.is_some() && input.figure.is_some())
            || departing(input).next().is_some()
            || call_progress(input).is_some())
}

/// Les ennemis en train de s'effacer, chacun avec la part de sa hauteur et de son opacité qui
/// reste : de 1 à 0 en `DEPARTURE_SECONDS`, d'un mouvement qui ralentit à la fin (Q1).
pub(super) fn departing<'a>(
    input: &BoardInput<'a>,
) -> impl Iterator<Item = (&'a DepartingEnemy, f32)> {
    let departure = input.departure.filter(|_| input.animations);
    let progress = departure.map_or(1.0, |departure| {
        ((input.time - departure.started) / departure.seconds).max(0.0)
    });
    departure
        .filter(|_| progress < 1.0)
        .into_iter()
        .flat_map(|departure| departure.enemies)
        .map(move |enemy| (enemy, ((1.0 - progress) * (1.0 - progress)) as f32))
}

/// Où est la figurine pendant son glissement, en unités du plateau (spec 075, C35) : entre deux
/// cases du trajet ; `None` une fois arrivée, ou si le trajet ne mène pas à sa case (L6).
pub(super) fn walking_point(input: &BoardInput<'_>) -> Option<Pos2> {
    walking_point_of(input, input.viewer, input.figure)
}

/// Le trajet qui a mené `player` sur `figure`, arrêté à cette case.
pub(super) fn walk_to<'a>(
    input: &BoardInput<'a>,
    player: PlayerId,
    figure: Hex,
) -> Option<HeroWalk<'a>> {
    // C14 : sans animations, la figurine est aussitôt sur sa case.
    let walk = input
        .walk
        .filter(|walk| input.animations && walk.walker == player)?;
    let arrival = walk.path.iter().rposition(|hex| *hex == figure)?;
    let path = &walk.path[..=arrival];
    Some(HeroWalk { path, ..walk })
}

/// Où est la figurine de `player`, sur `figure`, pendant son glissement (spec #200, C15 : celle
/// de l'ordinateur aussi).
pub(super) fn walking_point_of(
    input: &BoardInput<'_>,
    player: PlayerId,
    figure: Option<Hex>,
) -> Option<Pos2> {
    let walk = walk_to(input, player, figure?)?;
    let path = walk.path;
    let elapsed = (input.time - walk.started).max(0.0);
    let step_seconds = walk.step_seconds;
    let step = (elapsed / step_seconds) as usize;
    if step + 1 >= path.len() {
        return None;
    }
    let progress = ((elapsed - step as f64 * step_seconds) / step_seconds) as f32;
    let (from, to) = (hex_center(path[step]), hex_center(path[step + 1]));
    Some(from + (to - from) * progress)
}

/// Spec #523 : ce que fait la figurine de `hero` (C1, C6, C9) ; rien sans animations (C11).
pub(super) fn hero_motion(
    input: &BoardInput<'_>,
    hero: Hero,
    player: PlayerId,
    figure: Option<Hex>,
) -> Option<(Hero, HeroMotion)> {
    if !input.animations {
        return None;
    }
    if let Some(walk) = input.walk
        && walking_point_of(input, player, figure).is_some()
    {
        let hexes = (input.time - walk.started).max(0.0) / walk.step_seconds;
        return Some((hero, HeroMotion::Walk((STEPS_PER_HEX * hexes) as f32)));
    }
    let arrival = input
        .arrivals
        .iter()
        .find(|arrival| arrival.player == player);
    let arrived = arrival.map_or(0.0, |arrival| arrival.at);
    Some((hero, HeroMotion::idle(input.time - arrived)))
}

/// Respiration de la figurine (C34) : sa hauteur multipliée par ce facteur, pieds posés.
pub(super) fn breathing(time: f64) -> f32 {
    let phase = std::f64::consts::TAU * time / BREATHING_PERIOD;
    1.0 + BREATHING_AMPLITUDE * phase.sin() as f32
}
