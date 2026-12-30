//! Spec #200 (C15 à C18) : les coups animés de l'ordinateur à l'écran. La session dit quoi animer
//! et quand (`GameSession::ai_move`) ; ici, les places relevées pendant le dessin des panneaux et
//! du plateau, et le dessin des pulsations et des vols par-dessus. Le vol des cartes jouées est
//! celui de la zone de jeu (`played.rs`), le trajet et le départ des ennemis ceux du plateau.

use arcanum_core::{BasicColor, ManaColor, Skill};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, Vec2, vec2};

use super::IterArcanumApp;
use super::bottom_panel::card_content_size;
use super::icons::CardIcons;
use super::widgets::mana_color;
use crate::{AiAnimation, AiAnimationKind, AiMoveRecord, GainTarget, GameScreen, crystal_image};

/// Le liseré d'une unité activée ou d'une compétence utilisée, et celui d'une unité blessée.
const PULSE_COLOR: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x4C);
const WOUND_PULSE_COLOR: Color32 = Color32::from_rgb(0xE0, 0x3C, 0x31);
/// Un gain en vol est une carte réduite de moitié.
const GAIN_SCALE: f32 = 0.5;

/// Les places où vont les animations de l'ordinateur, relevées à chaque image.
#[derive(Clone, Debug, Default)]
pub(super) struct AiTargets {
    pub hidden_hand: Vec<Rect>,
    pub units: Vec<Rect>,
    pub skills: Vec<(Skill, Rect)>,
    pub deck: Option<Rect>,
    pub inventory: Option<Rect>,
    /// La case de la figurine de l'ordinateur, à l'écran.
    pub figure: Option<Pos2>,
}

impl AiTargets {
    /// La dernière carte de la main masquée, d'où part une carte jouée et où arrive une Blessure.
    pub fn hand_card(&self) -> Option<Rect> {
        self.hidden_hand.last().copied()
    }
}

/// Où en est une animation à `now` (heure d'egui), de 0 à 1 ; `None` avant son début ou après sa
/// fin. `scale` : le ralenti des captures (`ARCANUM_ANIMATION_SCALE`).
fn progress(animation: &AiAnimation, started: f64, now: f64, scale: f64) -> Option<f32> {
    let begin = started + animation.delay.as_secs_f64() * scale;
    let duration = animation.duration.as_secs_f64() * scale;
    let elapsed = now - begin;
    (elapsed >= 0.0 && elapsed < duration).then_some((elapsed / duration) as f32)
}

impl IterArcanumApp {
    /// Le dernier coup animé de l'ordinateur dont le côté est à l'écran, et l'instant où ses
    /// animations ont commencé.
    pub(super) fn ai_move_shown(
        &mut self,
        screen: &GameScreen,
        now: f64,
    ) -> Option<(AiMoveRecord, f64)> {
        let record = self.client.game()?.ai_move()?.clone();
        let started = match self.ai_move_start {
            Some((known, started)) if known == record.id => started,
            _ => {
                self.ai_move_start = Some((record.id, now));
                now
            }
        };
        (screen.shown_player == record.player).then_some((record, started))
    }

    /// Le début du vol d'une carte jouée par l'ordinateur et son facteur de durée (C15, C19).
    pub(super) fn ai_card_flight(
        &mut self,
        screen: &GameScreen,
        card: arcanum_core::CardId,
        now: f64,
    ) -> Option<(Rect, f64, f64)> {
        let from = self.ai_targets.hand_card()?;
        let (record, started) = self.ai_move_shown(screen, now)?;
        let animation = record
            .animations
            .iter()
            .find(|animation| animation.kind == AiAnimationKind::CardPlayed { card })?;
        Some((
            from,
            started + animation.delay.as_secs_f64() * self.animation_scale,
            record.factor * self.animation_scale,
        ))
    }

    /// Par-dessus l'écran : les pulsations des unités et compétences, les Blessures qui volent
    /// vers la main masquée et les gains qui volent de la figurine vers leur place (C16 à C18).
    pub(super) fn paint_ai_move(&mut self, ctx: &egui::Context, screen: &GameScreen) {
        let now = ctx.input(|input| input.time);
        let Some((record, started)) = self.ai_move_shown(screen, now) else {
            return;
        };
        let scale = self.animation_scale;
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("ai_move"),
        ));
        let mut running = false;
        for animation in &record.animations {
            let end = started + (animation.delay + animation.duration).as_secs_f64() * scale;
            running |= now < end;
            match animation.kind {
                AiAnimationKind::UnitPulse { index, wounded } => {
                    if let (Some(t), Some(rect)) = (
                        progress(animation, started, now, scale),
                        self.ai_targets.units.get(index),
                    ) {
                        let color = if wounded {
                            WOUND_PULSE_COLOR
                        } else {
                            PULSE_COLOR
                        };
                        pulse(&painter, *rect, color, t);
                    }
                }
                AiAnimationKind::SkillPulse { skill } => {
                    let rect = self
                        .ai_targets
                        .skills
                        .iter()
                        .find(|(known, _)| *known == skill)
                        .map(|(_, rect)| *rect);
                    if let (Some(t), Some(rect)) = (progress(animation, started, now, scale), rect)
                    {
                        pulse(&painter, rect, PULSE_COLOR, t);
                    }
                }
                AiAnimationKind::WoundsToHand { count } => {
                    let (Some(from), Some(to)) =
                        (self.ai_targets.figure, self.ai_targets.hand_card())
                    else {
                        continue;
                    };
                    for rank in 0..count {
                        let wound = AiAnimation {
                            delay: animation.delay
                                + crate::AI_WOUND_STAGGER.mul_f64(record.factor * rank as f64),
                            duration: crate::AI_CARD_FLIGHT.mul_f64(record.factor),
                            ..*animation
                        };
                        if let Some(t) = progress(&wound, started, now, scale) {
                            let start = Rect::from_center_size(from, to.size() * GAIN_SCALE);
                            let rect = flight_rect(start, to, t);
                            self.paint_flying(ctx, &painter, rect, Flying::Back);
                        }
                    }
                }
                AiAnimationKind::Gain { target } => {
                    let to = match target {
                        GainTarget::Unit => self.ai_targets.units.last().copied(),
                        GainTarget::Skill => self.ai_targets.skills.last().map(|(_, rect)| *rect),
                        GainTarget::Deck => self.ai_targets.deck,
                        GainTarget::Crystal(_) => self.ai_targets.inventory,
                    };
                    let (Some(t), Some(from), Some(to)) = (
                        progress(animation, started, now, scale),
                        self.ai_targets.figure,
                        to,
                    ) else {
                        continue;
                    };
                    let size = card_content_size() * GAIN_SCALE;
                    let flying = match target {
                        GainTarget::Crystal(color) => Flying::Crystal(color),
                        _ => Flying::Back,
                    };
                    let end = Rect::from_center_size(to.center(), size * 0.6);
                    let rect = flight_rect(Rect::from_center_size(from, size), end, t);
                    self.paint_flying(ctx, &painter, rect, flying);
                }
                AiAnimationKind::CardPlayed { .. }
                | AiAnimationKind::Walk { .. }
                | AiAnimationKind::EnemiesDepart => {}
            }
        }
        if running {
            ctx.request_repaint();
        }
    }
}

/// Une pulsation : un liseré qui s'allume puis s'éteint.
fn pulse(painter: &egui::Painter, rect: Rect, color: Color32, t: f32) {
    let alpha = (std::f32::consts::PI * t).sin();
    painter.rect_stroke(
        rect.expand(2.0),
        6.0,
        Stroke::new(4.0, color.gamma_multiply(alpha)),
        StrokeKind::Outside,
    );
}

/// Ce qui vole : un dos de carte, ou un cristal de sa couleur.
#[derive(Clone, Copy)]
enum Flying {
    Back,
    Crystal(BasicColor),
}

/// Où est un vol de `from` à `to`, ralenti à l'arrivée comme celui d'une carte jouée (spec #98).
fn flight_rect(from: Rect, to: Rect, t: f32) -> Rect {
    let t = 1.0 - (1.0 - t).powi(3);
    let lerp = |a: Pos2, b: Pos2| a + (b - a) * t;
    Rect::from_min_max(lerp(from.min, to.min), lerp(from.max, to.max))
}

impl IterArcanumApp {
    /// Ce qui vole, à sa place : un dos de carte (celui de la main masquée), ou un cristal.
    fn paint_flying(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: Rect,
        flying: Flying,
    ) {
        match flying {
            Flying::Back => {
                painter.rect_filled(rect.expand(3.0), 6.0, Color32::from_black_alpha(90));
                self.paint_card_back(ctx, painter, rect);
            }
            Flying::Crystal(color) => {
                let center = rect.center();
                if let Some(texture) = CardIcons::read(ctx).get(crystal_image(color)) {
                    let place = Rect::from_center_size(center, Vec2::splat(rect.height() * 0.8));
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    painter.image(texture, place, uv, Color32::WHITE);
                    return;
                }
                let half: Vec2 = vec2(rect.width() * 0.25, rect.height() * 0.4);
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        center + vec2(0.0, -half.y),
                        center + vec2(half.x, 0.0),
                        center + vec2(0.0, half.y),
                        center + vec2(-half.x, 0.0),
                    ],
                    mana_color(ManaColor::Basic(color)),
                    Stroke::new(1.5, Color32::from_black_alpha(200)),
                ));
            }
        }
    }
}
