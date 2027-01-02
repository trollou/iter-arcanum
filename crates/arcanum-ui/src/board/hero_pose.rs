//! Spec #523 : les figurines articulées des héros, calculées sans egui hors géométrie. Leurs pièces
//! (`figure-<héros>/*.svg`) partagent le gabarit 120 × 160 de la figurine ; chacune a sa
//! transformation à un instant donné.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use eframe::egui::{Pos2, pos2};

use arcanum_core::Hero;

use super::ImageId;

/// Gabarit des figurines.
pub const FIGURE_CANVAS: (f32, f32) = (120.0, 160.0);
/// Une séquence toutes les 15 s, comptées depuis l'arrivée sur la case (C1).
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
        // Avant l'arrivée, `idle` est négatif : au repos aussi.
        let phase = idle % FLOURISH_PERIOD;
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
    pub(super) const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub(super) fn shift(x: f32, y: f32) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }

    /// Rotation en degrés et étirement, sans pivot.
    pub(super) fn turn(degrees: f32, sx: f32, sy: f32) -> Affine {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Affine([cos * sx, sin * sx, -sin * sy, cos * sy, 0.0, 0.0])
    }

    /// Pose le point `from` du gabarit en `to`, l'image tournée et étirée autour de lui.
    fn place(from: (f32, f32), to: Pos2, degrees: f32, sx: f32, sy: f32) -> Affine {
        Affine::shift(to.x, to.y)
            .then(Affine::turn(degrees, sx, sy))
            .then(Affine::shift(-from.0, -from.1))
    }

    /// Inclinaison : chaque point glisse de `slope` fois sa hauteur `y`.
    pub(super) fn shear(slope: f32) -> Affine {
        Affine([1.0, 0.0, slope, 1.0, 0.0, 0.0])
    }

    /// `self` appliquée après `inner`.
    pub(super) fn then(self, inner: Affine) -> Affine {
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

/// Toutes les images d'un héros, à charger avant d'en peindre une : une pièce qui n'apparaît qu'au
/// milieu de la séquence ferait sinon revenir l'image fixe le temps de son chargement.
pub fn hero_piece_images(hero: Hero) -> impl Iterator<Item = ImageId> {
    let (dir, stems): (&'static str, &'static [&'static str]) = match hero {
        Hero::Arythea => (
            "figure-arythea",
            &[
                "ball",
                "cape",
                "chain",
                "forearm",
                "glow",
                "hand",
                "handle",
                "head",
                "leg-left",
                "leg-right",
                "pauldron",
                "shadow",
                "shield",
                "tabard",
                "torso",
            ],
        ),
        Hero::Tovak => (
            "figure-tovak",
            &[
                "cape",
                "fist-left",
                "fist-right",
                "forearm-left",
                "forearm-right",
                "head",
                "leg-left",
                "leg-right",
                "pauldron-left",
                "pauldron-right",
                "shadow",
                "sword",
                "torso",
                "trail",
            ],
        ),
        Hero::Goldyx => (
            "figure-goldyx",
            &[
                "arm-left",
                "arm-right",
                "foot-left",
                "foot-right",
                "glow-blue",
                "glow-green",
                "glow-white",
                "head",
                "orb-blue",
                "orb-green",
                "orb-white",
                "robe",
                "shadow",
                "tail",
                "torso",
            ],
        ),
        Hero::Norowas => (
            "figure-norowas",
            &[
                "arm-right",
                "cape",
                "glint",
                "hair",
                "hand",
                "head",
                "leg-left",
                "leg-right",
                "shadow",
                "sleeve",
                "sword",
                "torso",
                "trail",
            ],
        ),
    };
    stems.iter().map(move |stem| ImageId::new(dir, stem))
}

/// Les pièces d'un héros, de l'arrière vers l'avant.
pub fn hero_parts(hero: Hero, motion: HeroMotion) -> Vec<HeroPart> {
    match hero {
        Hero::Arythea => arythea_parts(motion),
        Hero::Tovak => tovak_parts(motion),
        Hero::Goldyx => goldyx_parts(motion),
        Hero::Norowas => norowas_parts(motion),
    }
}

/// Les pièces d'Arythea, de l'arrière vers l'avant.
fn arythea_parts(motion: HeroMotion) -> Vec<HeroPart> {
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

/// Valeur à l'instant `time` d'une suite de poses clés (instant, valeur), d'un passage doux.
fn keyed(time: f32, keys: &[(f32, f32)]) -> f32 {
    let next = keys.partition_point(|(at, _)| *at <= time);
    match (next.checked_sub(1).map(|index| keys[index]), keys.get(next)) {
        (Some((from, a)), Some(&(to, b))) => a + (b - a) * ease(from, to, time),
        (Some((_, value)), None) | (None, Some(&(_, value))) => value,
        (None, None) => 0.0,
    }
}

/// Le balancement de la marche, et l'instant de la séquence (0 hors d'elle).
fn gait(motion: HeroMotion) -> (f32, f32) {
    let time = match motion {
        HeroMotion::Flourish(time) => time,
        HeroMotion::Rest | HeroMotion::Walk(_) => 0.0,
    };
    (Drive::at(motion).sway, time)
}

/// Une pièce du dossier `dir`.
fn piece(dir: &'static str, stem: &'static str, transform: Affine, opacity: f32) -> HeroPart {
    HeroPart {
        image: ImageId::new(dir, stem),
        transform,
        opacity,
    }
}

/// Une pièce tournée et étirée sur place autour de son pivot.
fn pivot(at: (f32, f32), degrees: f32, sx: f32, sy: f32) -> Affine {
    Affine::place(at, pos2(at.0, at.1), degrees, sx, sy)
}

/// Un bras étiré pour que la main, en `hand` au repos, arrive en `target`.
fn limb(shoulder: (f32, f32), hand: (f32, f32), target: Pos2) -> Affine {
    let rest = (hand.0 - shoulder.0, hand.1 - shoulder.1);
    let aim = (target.x - shoulder.0, target.y - shoulder.1);
    let stretch = (aim.0.hypot(aim.1) / rest.0.hypot(rest.1)).max(0.45);
    Affine::place(
        (0.0, 0.0),
        pos2(shoulder.0, shoulder.1),
        aim.1.atan2(aim.0).to_degrees(),
        stretch,
        1.0,
    )
    .then(Affine::turn(-rest.1.atan2(rest.0).to_degrees(), 1.0, 1.0))
    .then(Affine::shift(-shoulder.0, -shoulder.1))
}

/// L'allure d'un héros : inclinaison du corps, hauteur du rebond, hauteur du pied levé.
struct Gait {
    lean: f32,
    bob: f32,
    lift: f32,
}

impl Gait {
    fn body(&self, sway: f32, tilt: f32, dy: f32, squash: f32) -> Affine {
        Affine::place(
            (60.0, 146.0),
            pos2(60.0 + sway * 1.6, 146.0 - sway.abs() * self.bob + dy),
            sway * self.lean + tilt,
            1.0,
            squash,
        )
    }

    /// Jambe de hanche `x` ; `side` vaut 1 à gauche de l'image, -1 à droite.
    fn leg(&self, x: f32, sway: f32, side: f32) -> Affine {
        let raised = (sway * side).max(0.0);
        Affine::place(
            (x, 106.0),
            pos2(x + sway * 1.2, 106.0 - raised * self.lift),
            side * raised * 5.0,
            1.0,
            1.0 - 0.2 * raised,
        )
    }
}

const TOVAK: &str = "figure-tovak";
const TOVAK_GAIT: Gait = Gait {
    lean: 2.5,
    bob: 3.0,
    lift: 4.0,
};

/// L'épée de Tovak à un instant de « la garde » : ses deux mains, l'angle de la lame (0, pointe au
/// sol) et l'inclinaison du corps qui suit le coup.
fn tovak_sword(time: f32) -> (Pos2, f32, f32) {
    let angle = keyed(
        time,
        &[
            (1.8, 0.0),
            (2.3, 128.0),
            (2.45, 135.0),
            (2.75, -100.0),
            (2.95, -118.0),
            (3.05, -128.0),
            (3.35, 100.0),
            (3.7, 108.0),
            (4.3, 0.0),
        ],
    );
    let x = keyed(
        time,
        &[
            (1.8, 60.0),
            (2.3, 42.0),
            (2.45, 40.0),
            (2.75, 80.0),
            (3.05, 82.0),
            (3.35, 40.0),
            (3.7, 40.0),
            (4.3, 60.0),
        ],
    );
    let y = keyed(
        time,
        &[
            (1.8, 73.0),
            (2.3, 80.0),
            (2.45, 79.0),
            (2.6, 90.0),
            (2.75, 84.0),
            (3.05, 79.0),
            (3.2, 90.0),
            (3.35, 84.0),
            (3.7, 84.0),
            (4.0, 66.0),
            (4.3, 73.0),
        ],
    );
    (pos2(x, y), angle, (60.0 - x) * -0.22)
}

/// Tovak, « la garde » : deux coups d'épée, à droite puis à gauche, et la lame replantée.
fn tovak_parts(motion: HeroMotion) -> Vec<HeroPart> {
    let part = |stem, transform| piece(TOVAK, stem, transform, 1.0);
    let (sway, time) = gait(motion);
    let (grip, angle, tilt) = tovak_sword(time);
    let guard = keyed(time, &[(1.8, 0.0), (2.2, 1.0), (3.7, 1.0), (4.3, 0.0)]);
    let thump = keyed(time, &[(4.2, 0.0), (4.32, 1.0), (4.6, 0.0)]);
    let body = TOVAK_GAIT.body(sway, tilt, 0.0, 1.0 - 0.03 * thump);
    // En marche, l'épée quitte le sol, gardée contre lui.
    let grip = pos2(grip.x, grip.y - 2.0 * sway.abs());
    let sword = body.then(Affine::place(
        (60.0, 73.0),
        grip,
        angle + sway * 2.0,
        1.0,
        1.0,
    ));
    let (left, right) = (pos2(grip.x - 6.0, grip.y), pos2(grip.x + 6.0, grip.y));

    let mut parts = vec![
        part("shadow", Affine::IDENTITY),
        part(
            "cape",
            body.then(pivot(
                (60.0, 58.0),
                -sway * 4.0 - tilt * 0.9,
                1.0 + 0.05 * sway.abs() + 0.06 * guard,
                1.0,
            )),
        ),
        part("leg-left", TOVAK_GAIT.leg(50.0, sway, 1.0)),
        part("leg-right", TOVAK_GAIT.leg(70.0, sway, -1.0)),
        part("torso", body),
    ];
    let mut weapon = Vec::new();
    if (2.45..2.9).contains(&time) || (3.05..3.5).contains(&time) {
        for index in (1..=6_u8).rev() {
            let back = f32::from(index);
            let (grip, angle, tilt) = tovak_sword(time - 0.018 * back);
            weapon.push(piece(
                TOVAK,
                "trail",
                TOVAK_GAIT.body(0.0, tilt, 0.0, 1.0).then(Affine::place(
                    (60.0, 73.0),
                    grip,
                    angle,
                    1.0,
                    1.0,
                )),
                0.5 - 0.07 * back,
            ));
        }
    }
    weapon.push(part("sword", sword));
    let arms = [
        part(
            "forearm-left",
            body.then(limb((33.0, 74.0), (54.0, 73.0), left)),
        ),
        part(
            "forearm-right",
            body.then(limb((87.0, 74.0), (66.0, 73.0), right)),
        ),
        part("pauldron-left", body),
        part("pauldron-right", body),
    ];
    let fists = [
        part(
            "fist-left",
            body.then(Affine::shift(left.x - 54.0, left.y - 73.0)),
        ),
        part(
            "fist-right",
            body.then(Affine::shift(right.x - 66.0, right.y - 73.0)),
        ),
    ];
    let head = part(
        "head",
        body.then(pivot((60.0, 62.0), -sway * 2.0 - tilt * 0.6, 1.0, 1.0)),
    );
    if guard > 0.4 {
        parts.extend(arms);
        parts.push(head);
        parts.append(&mut weapon);
        parts.extend(fists);
    } else {
        parts.append(&mut weapon);
        parts.extend(arms);
        parts.extend(fists);
        parts.push(head);
    }
    parts
}

const GOLDYX: &str = "figure-goldyx";
const GOLDYX_GAIT: Gait = Gait {
    lean: 5.0,
    bob: 2.5,
    lift: 3.5,
};

/// L'orbe de Goldyx à un instant du « jongleur de mana » : sa place et s'il passe derrière lui.
/// Son cercle incliné passe par la paume (100, 24), d'où il part et où il revient : entre les deux
/// tours, il la traverse sans s'arrêter. Il monte derrière les cornes, toujours visible.
fn goldyx_orb(time: f32) -> (Pos2, bool) {
    let (width, height) = (53.67, 42.0);
    let palm = (-28.0_f32 / height).asin();
    let (sin, cos) = (palm + 2.0 * TAU * ease(1.9, 4.0, time)).sin_cos();
    (pos2(60.0 + width * cos, 52.0 + height * sin), sin < 0.0)
}

/// Goldyx, « le jongleur de mana » : l'orbe fait deux tours autour de lui, vert, blanc, bleu.
fn goldyx_parts(motion: HeroMotion) -> Vec<HeroPart> {
    let part = |stem, transform| piece(GOLDYX, stem, transform, 1.0);
    let (sway, time) = gait(motion);
    let (orb, behind) = goldyx_orb(time);
    let out = keyed(time, &[(1.9, 0.0), (2.3, 1.0), (3.7, 1.0), (4.05, 0.0)]);
    let flash = keyed(time, &[(3.95, 0.0), (4.1, 1.0), (4.6, 0.0)]);
    let body = GOLDYX_GAIT.body(sway, 0.0, -1.5 * flash, 1.0);
    let sweep = keyed(time, &[(1.8, 0.0), (2.1, 1.0), (3.9, 1.0), (4.4, 0.0)]);
    let tail = sway * 12.0 + 14.0 * sweep * (TAU * (time - 1.8) / 1.25).sin();
    // Chaque couleur se pose sur la précédente, qui reste pleine dessous : l'orbe ne pâlit pas.
    let green = ease(2.35, 2.6, time);
    let white = ease(3.1, 3.35, time);
    let blue = ease(3.6, 3.85, time);
    let colors = [
        ("glow-blue", "orb-blue", 1.0, 1.0 - green),
        ("glow-green", "orb-green", green, green - white),
        ("glow-white", "orb-white", white, white - blue),
        ("glow-blue", "orb-blue", blue, blue),
    ];

    // Ce qui passe derrière lui, puis ce qui passe devant ; la traînée se partage entre les deux.
    let (mut back, mut front) = (Vec::new(), Vec::new());
    let glow = |at: Pos2, scale: f32, opacity: f32, mana: &mut Vec<HeroPart>| {
        for (glow, _, _, share) in colors.iter().filter(|color| color.3 > 0.02) {
            let place = Affine::place((100.0, 24.0), at, 0.0, scale, scale);
            mana.push(piece(GOLDYX, glow, place, share * opacity));
        }
    };
    if out > 0.0 {
        for index in (1..=7_u8).rev() {
            let age = f32::from(index);
            let (at, behind) = goldyx_orb(time - 0.03 * age);
            let mana = if behind { &mut back } else { &mut front };
            glow(
                body.apply(at.x, at.y),
                0.85 - 0.07 * age,
                (0.7 - 0.08 * age) * out,
                mana,
            );
        }
    }
    let at = body.apply(orb.x, orb.y);
    let mana = if behind { &mut back } else { &mut front };
    glow(at, 1.0 + 0.25 * out + 0.9 * flash, 1.0, mana);
    for (_, orb, share, _) in colors.iter().filter(|color| color.2 > 0.02) {
        let place = Affine::shift(at.x - 100.0, at.y - 24.0);
        mana.push(piece(GOLDYX, orb, place, *share));
    }

    let foot = |x: f32, side: f32| {
        let raised = (sway * side).max(0.0);
        Affine::place(
            (x, 140.0),
            pos2(x + sway * 1.2, 140.0 - raised * GOLDYX_GAIT.lift),
            side * raised * 4.0,
            1.0,
            1.0,
        )
    };
    let mut parts = vec![part("shadow", Affine::IDENTITY)];
    parts.append(&mut back);
    parts.extend([
        part("tail", body.then(pivot((46.0, 136.0), tail, 1.0, 1.0))),
        part("foot-left", foot(45.0, 1.0)),
        part("foot-right", foot(75.0, -1.0)),
        part(
            "robe",
            body.then(pivot(
                (60.0, 98.0),
                -sway * 4.0,
                1.0 + 0.03 * sway.abs(),
                1.0,
            )),
        ),
        part("torso", body),
        part(
            "arm-left",
            body.then(pivot(
                (42.0, 66.0),
                sway * 8.0 + (48.0 + 8.0 * (5.0 * time).sin()) * out,
                1.0,
                1.0,
            )),
        ),
    ]);
    parts.extend([
        part(
            "arm-right",
            body.then(pivot(
                (84.0, 70.0),
                sway * 3.0 + 8.4 * out * (4.0 * time).sin() - 4.0 * flash,
                1.0,
                1.0 + 0.06 * flash,
            )),
        ),
        // La tête suit l'orbe.
        part(
            "head",
            body.then(pivot(
                (60.0, 62.0),
                -sway * 3.0 + (orb.x - 100.0) / 130.0 * out * 9.0,
                1.0,
                1.0,
            )),
        ),
    ]);
    parts.append(&mut front);
    parts
}

const NOROWAS: &str = "figure-norowas";
const NOROWAS_GAIT: Gait = Gait {
    lean: 2.0,
    bob: 5.0,
    lift: 5.0,
};

/// L'épée de Norowas à un instant de « l'escrimeur » : sa main et l'angle de la lame, qui fait
/// deux tours avant de pointer vers le ciel.
fn norowas_sword(time: f32) -> (Pos2, f32) {
    let x = keyed(
        time,
        &[
            (1.8, 34.0),
            (2.3, 14.0),
            (3.2, 24.0),
            (3.75, 24.0),
            (4.1, 47.0),
            (4.5, 47.0),
            (FLOURISH_SECONDS, 34.0),
        ],
    );
    let y = keyed(
        time,
        &[
            (1.8, 101.0),
            (2.3, 66.0),
            (3.2, 42.0),
            (3.75, 42.0),
            (4.1, 84.0),
            (4.5, 84.0),
            (FLOURISH_SECONDS, 101.0),
        ],
    );
    let angle = keyed(
        time,
        &[
            (1.9, 0.0),
            (3.2, 870.0),
            (4.5, 870.0),
            (FLOURISH_SECONDS, 720.0),
        ],
    );
    (pos2(x, y), angle)
}

/// Norowas, « l'escrimeur » : la lame tournoie, pointe vers le ciel avec un reflet, puis salue.
fn norowas_parts(motion: HeroMotion) -> Vec<HeroPart> {
    let part = |stem, transform| piece(NOROWAS, stem, transform, 1.0);
    let (sway, time) = gait(motion);
    let (hand, angle) = norowas_sword(time);
    let raised = keyed(
        time,
        &[(1.8, 0.0), (2.3, 1.0), (4.5, 1.0), (FLOURISH_SECONDS, 0.0)],
    );
    let bow = keyed(time, &[(3.9, 0.0), (4.2, 1.0), (4.45, 1.0), (4.8, 0.0)]);
    let wind = keyed(time, &[(1.9, 0.0), (2.4, 1.0), (3.2, 1.0), (3.7, 0.0)]) * (7.0 * time).sin();
    let hand = pos2(hand.x - sway * 1.5, hand.y - sway.abs() * 2.0);
    let body = NOROWAS_GAIT.body(sway, -2.0 * raised * (1.0 - bow), 0.0, 1.0 - 0.02 * bow);
    let blade =
        |hand: Pos2, angle: f32| body.then(Affine::place((34.0, 101.0), hand, angle, 1.0, 1.0));
    let sword = blade(hand, angle);
    let head = body.then(Affine::place(
        (60.0, 62.0),
        pos2(60.0, 62.0 + 2.5 * bow),
        -sway * 2.0 + 4.0 * bow,
        1.0,
        1.0,
    ));

    let mut weapon = Vec::new();
    if (2.0..3.25).contains(&time) {
        for index in (1..=6_u8).rev() {
            let back = f32::from(index);
            let (hand, angle) = norowas_sword(time - 0.014 * back);
            weapon.push(piece(
                NOROWAS,
                "trail",
                blade(hand, angle),
                0.5 - 0.07 * back,
            ));
        }
    }
    weapon.push(part("sword", sword));
    let glint = keyed(time, &[(3.2, 0.0), (3.4, 1.0), (3.7, 0.0)]);
    if glint > 0.02 {
        // Le reflet court le long de la lame jusqu'à la pointe.
        let left = 1.0 - ease(3.2, 3.65, time);
        let at = sword.apply(8.0 + 10.0 * left, 146.0 - 16.0 * left);
        let size = 1.3 * glint;
        weapon.push(part(
            "glint",
            Affine::place((60.0, 80.0), at, 180.0 * (time - 3.2), size, size),
        ));
    }
    let sleeve = part("sleeve", body.then(limb((40.0, 66.0), (34.0, 101.0), hand)));
    let fist = part(
        "hand",
        body.then(Affine::shift(hand.x - 34.0, hand.y - 101.0)),
    );

    let mut parts = vec![
        part("shadow", Affine::IDENTITY),
        part(
            "cape",
            body.then(pivot(
                (60.0, 56.0),
                -sway * 6.0 + wind * 3.0,
                1.0 + 0.1 * sway.abs() + 0.06 * raised,
                1.0,
            )),
        ),
        part(
            "hair",
            head.then(pivot(
                (56.0, 14.0),
                -sway * 9.0 + wind * 7.0 + 5.0 * raised,
                1.0,
                1.0,
            )),
        ),
        part("leg-left", NOROWAS_GAIT.leg(52.0, sway, 1.0)),
        part("leg-right", NOROWAS_GAIT.leg(68.0, sway, -1.0)),
        part("torso", body),
        part(
            "arm-right",
            body.then(pivot((82.0, 66.0), -sway * 2.0, 1.0, 1.0)),
        ),
    ];
    let head = part("head", head);
    if raised > 0.4 {
        parts.extend([sleeve, head]);
        parts.append(&mut weapon);
        parts.push(fist);
    } else {
        parts.append(&mut weapon);
        parts.extend([sleeve, fist, head]);
    }
    parts
}
