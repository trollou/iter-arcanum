//! Maquette : la figurine d'Arythea articulée, calculée sans egui hors géométrie. Ses pièces
//! (`figure-arythea/*.svg`) partagent le gabarit 120 × 160 de la figurine ; chacune a sa
//! transformation à un instant donné.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use eframe::egui::{Pos2, pos2};

use super::ImageId;

/// Gabarit des figurines.
pub const FIGURE_CANVAS: (f32, f32) = (120.0, 160.0);
/// Une séquence toutes les 15 s, comptées depuis le dernier déplacement.
pub const FLOURISH_PERIOD: f64 = 15.0;

/// Marche sur place, bras qui monte, moulinet, arme brandie, retour à la pose.
const WALK_END: f32 = 1.8;
const ARM_UP: f32 = 2.4;
const SPIN_END: f32 = 3.5;
const HOLD_END: f32 = 4.3;
const FLOURISH_SECONDS: f32 = 4.9;
/// Durée d'un pas de la marche sur place.
const FOOTSTEP: f32 = 0.45;

/// Ce que fait la figurine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeroMotion {
    Rest,
    /// Un déplacement : la part du chemin parcourue, en pas (deux par case).
    Walk(f32),
    /// Secondes depuis le début de la séquence.
    Flourish(f32),
}

impl HeroMotion {
    /// La figurine posée depuis `idle` secondes : la séquence finit chaque période de 15 s.
    pub fn idle(idle: f64) -> HeroMotion {
        let start = FLOURISH_PERIOD - f64::from(FLOURISH_SECONDS);
        let phase = idle.max(0.0) % FLOURISH_PERIOD;
        if phase < start {
            HeroMotion::Rest
        } else {
            HeroMotion::Flourish((phase - start) as f32)
        }
    }
}

/// Transformation affine du gabarit : `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine([f32; 6]);

impl Affine {
    const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn shift(x: f32, y: f32) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }

    /// Rotation en degrés et étirement, sans pivot.
    fn turn(degrees: f32, sx: f32, sy: f32) -> Affine {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Affine([cos * sx, sin * sx, -sin * sy, cos * sy, 0.0, 0.0])
    }

    /// Pose le point `from` du gabarit en `to`, l'image tournée et étirée autour de lui.
    fn place(from: (f32, f32), to: Pos2, degrees: f32, sx: f32, sy: f32) -> Affine {
        Affine::shift(to.x, to.y)
            .then(Affine::turn(degrees, sx, sy))
            .then(Affine::shift(-from.0, -from.1))
    }

    /// `self` appliquée après `inner`.
    fn then(self, inner: Affine) -> Affine {
        let (m, n) = (self.0, inner.0);
        Affine([
            m[0] * n[0] + m[2] * n[1],
            m[1] * n[0] + m[3] * n[1],
            m[0] * n[2] + m[2] * n[3],
            m[1] * n[2] + m[3] * n[3],
            m[0] * n[4] + m[2] * n[5] + m[4],
            m[1] * n[4] + m[3] * n[5] + m[5],
        ])
    }

    pub fn apply(self, x: f32, y: f32) -> Pos2 {
        let m = self.0;
        pos2(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }
}

/// Une pièce à peindre, de l'arrière vers l'avant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroPart {
    pub image: ImageId,
    pub transform: Affine,
    pub opacity: f32,
}

fn part(stem: &'static str, transform: Affine) -> HeroPart {
    HeroPart {
        image: ImageId::new("figure-arythea", stem),
        transform,
        opacity: 1.0,
    }
}

/// Passage doux de 0 à 1 entre `from` et `to`.
fn ease(from: f32, to: f32, time: f32) -> f32 {
    let t = ((time - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Les grandeurs qui pilotent la pose, toutes nulles au repos.
struct Drive {
    /// Balancement de la marche, de -1 (pied droit levé) à 1 (pied gauche levé).
    sway: f32,
    raise: f32,
    blaze: f32,
    spin: f32,
    /// Angle de la boule pendant le moulinet.
    angle: f32,
}

impl Drive {
    fn at(motion: HeroMotion) -> Drive {
        let mut drive = Drive {
            sway: 0.0,
            raise: 0.0,
            blaze: 0.0,
            spin: 0.0,
            angle: FRAC_PI_2,
        };
        match motion {
            HeroMotion::Rest => {}
            HeroMotion::Walk(steps) => drive.sway = (PI * steps).sin(),
            HeroMotion::Flourish(t) => {
                let walking = ease(0.0, 0.2, t) * (1.0 - ease(WALK_END - 0.2, WALK_END, t));
                let lowering = 1.0 - ease(HOLD_END, FLOURISH_SECONDS, t);
                drive.sway = (PI * t / FOOTSTEP).sin() * walking;
                drive.raise = ease(WALK_END, ARM_UP, t) * lowering;
                drive.blaze = ease(WALK_END + 0.2, ARM_UP + 0.3, t) * lowering;
                drive.spin = ease(WALK_END + 0.35, ARM_UP + 0.1, t)
                    * (1.0 - ease(SPIN_END - 0.25, SPIN_END + 0.2, t));
                let turns = (t - WALK_END - 0.3) / (SPIN_END - WALK_END - 0.3);
                drive.angle = FRAC_PI_2 + 2.0 * TAU * turns.clamp(0.0, 1.0);
            }
        }
        drive
    }
}

/// Le bras, le manche et la boule du fléau.
struct Flail {
    arm: Affine,
    handle: Affine,
    hand: Affine,
    chain: Affine,
    ball: Pos2,
}

fn body(drive: &Drive) -> Affine {
    let Drive { sway, raise, .. } = *drive;
    let foot = pos2(60.0 + sway * 1.6, 146.0 - sway.abs() * 4.0 - raise * 1.5);
    Affine::place((60.0, 146.0), foot, sway * 3.0, 1.0, 1.0 + 0.015 * raise)
}

fn flail(drive: &Drive, body: Affine) -> Flail {
    let Drive {
        sway,
        raise,
        spin,
        angle,
        ..
    } = *drive;
    let shoulder = (81.0, 70.0);
    let arm = body.then(Affine::place(
        shoulder,
        pos2(shoulder.0, shoulder.1),
        -sway * 9.0 - 136.0 * raise,
        1.0,
        1.0 + 0.55 * raise,
    ));
    let hand = arm.apply(88.0, 95.0);
    let handle = Affine::place(
        (88.0, 95.0),
        hand,
        -sway * 9.0 - 48.0 * raise - 35.0 * spin,
        1.0,
        1.0,
    );
    let tip = handle.apply(101.0, 101.5);
    // La boule pend, ou tourne au-dessus de la tête sur un cercle vu de côté.
    let (swing, drop) = (sway * 14.0).to_radians().sin_cos();
    let hanging = (swing * 26.0 + 2.5 * (1.0 - raise), drop * 26.0);
    let circling = (angle.cos() * 36.0 - 6.0 * spin, angle.sin() * 10.0 - 10.0);
    let dx = hanging.0 + (circling.0 - hanging.0) * spin;
    let dy = hanging.1 + (circling.1 - hanging.1) * spin;
    let stretch = ((dx.hypot(dy) - 8.0) / 18.0).max(0.3);
    Flail {
        arm,
        handle,
        hand: Affine::shift(hand.x - 88.0, hand.y - 95.0),
        chain: Affine::place(
            (100.0, 100.0),
            tip,
            dy.atan2(dx).to_degrees() - 90.0,
            1.0,
            stretch,
        ),
        ball: pos2(tip.x + dx, tip.y + dy),
    }
}

/// Les pièces d'Arythea, de l'arrière vers l'avant.
pub fn arythea_parts(motion: HeroMotion) -> Vec<HeroPart> {
    let drive = Drive::at(motion);
    let Drive {
        sway, raise, blaze, ..
    } = drive;
    let lift = sway.abs();
    let (left, right) = (sway.max(0.0), (-sway).max(0.0));
    let body = body(&drive);
    let on_body = |pivot: (f32, f32), degrees, sx, sy, dy| {
        body.then(Affine::place(
            pivot,
            pos2(pivot.0, pivot.1 + dy),
            degrees,
            sx,
            sy,
        ))
    };
    let leg = |x: f32, raised: f32, side: f32| {
        Affine::place(
            (x, 106.0),
            pos2(x + sway * 1.2, 106.0 - raised * 4.0),
            side * raised * 5.0,
            1.0,
            1.0 - 0.2 * raised,
        )
    };
    let arm = flail(&drive, body);
    let glow = |at: Pos2, scale: f32| Affine::place((103.0, 126.0), at, 0.0, scale, scale);

    let mut weapon = vec![
        part("glow", glow(arm.ball, 1.0 + 0.9 * blaze)),
        part("chain", arm.chain),
        part(
            "ball",
            Affine::place(
                (103.0, 127.0),
                arm.ball,
                drive.spin * drive.angle.to_degrees(),
                1.0 + 0.12 * blaze,
                1.0 + 0.12 * blaze,
            ),
        ),
    ];
    // La traînée de feu : la lueur, là où était la boule un peu plus tôt.
    if let HeroMotion::Flourish(time) = motion
        && drive.spin > 0.3
    {
        for index in 1..=7_u8 {
            let back = f32::from(index);
            let earlier = Drive::at(HeroMotion::Flourish(time - 0.022 * back));
            let ball = flail(&earlier, self::body(&earlier)).ball;
            weapon.push(HeroPart {
                opacity: drive.spin * (0.75 - 0.09 * back),
                ..part("glow", glow(ball, 1.1 - 0.08 * back))
            });
        }
    }
    let forearm = [
        part("forearm", arm.arm),
        part("handle", arm.handle),
        part("hand", arm.hand),
    ];
    let pauldron = part("pauldron", body);
    let head = part(
        "head",
        on_body(
            (60.0, 62.0),
            -sway * 2.5 - raise * 3.0,
            1.0,
            1.0,
            -0.8 * raise,
        ),
    );

    let mut parts = vec![
        part("shadow", Affine::IDENTITY),
        part(
            "cape",
            on_body(
                (60.0, 56.0),
                -sway * 4.0 - raise * 2.0,
                1.0 + 0.05 * lift + 0.1 * raise,
                1.0 - 0.02 * lift,
                0.0,
            ),
        ),
        part("leg-left", leg(50.0, left, 1.0)),
        part("leg-right", leg(68.0, right, -1.0)),
        part("tabard", on_body((60.0, 104.0), -sway * 5.0, 1.0, 1.0, 0.0)),
        part("torso", body),
        part(
            "shield",
            on_body(
                (36.0, 62.0),
                sway * 5.0 + raise * 6.0,
                1.0,
                1.0,
                -2.0 * raise,
            ),
        ),
    ];
    if raise > 0.35 {
        // Bras levé : il passe derrière la tête, et la boule aussi sur l'arrière de son cercle.
        let behind = drive.spin > 0.5 && drive.angle.sin() < 0.0;
        if behind {
            parts.append(&mut weapon);
        }
        parts.extend(forearm);
        parts.extend([pauldron, head]);
        parts.append(&mut weapon);
    } else {
        parts.append(&mut weapon);
        parts.push(pauldron);
        parts.extend(forearm);
        parts.push(head);
    }
    parts
}
