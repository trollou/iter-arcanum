//! Les éléments debout du plateau : décor, sites, jetons, drapeaux et figurines (spec 075).

use arcanum_core::{CityState, EnemyColor, Feature, Hero, Hex, Site};
use eframe::egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};

use super::animation::{breathing, departing, hero_motion, walking_point, walking_point_of};
use super::critters::{critter_scene, critters_out};
use super::fog::fog_scene;
use super::geometry::hex_center;
use super::hero_pose::HeroMotion;
use super::images::{
    FOG_IMAGE, ImageId, MONASTERY_BURNED_IMAGE, MegapolisSide, PORTAL_CLOSED_IMAGE, enemy_color,
    feature_color, feature_image, figure_image, flag_image, hero_color, hero_figure_image,
    megapolis_image, relief_image, terrain_color,
};
use super::scene::HexScene;
use super::screen::{
    BoardInput, HexDrawing, adventure_site, adventure_tokens, city_at, first_token,
    holds_site_tokens, is_fortified_site, is_ruins, megapolis_half, owner_hero,
    printed_feature_shown,
};
use super::site_scenes::{SiteLook, hero_flag_scene, site_ground, site_scene};

/// Éléments debout (spec 075) : pied, en unités du plateau depuis le centre de la case, et taille,
/// en rayons de case. Les pieds sont rangés pour que le tri par profondeur donne, sur une case :
/// site (ou ennemi à sa place), drapeau ou défenseur à sa gauche, héros devant.
const SITE_FOOT: Vec2 = vec2(0.0, 0.1);

/// Le site, agrandi de 1,3 par rapport à l'échelle des figurines pour les dominer (Mathieu).
const SITE_SIZE: Vec2 = vec2(1.3, 1.3);

/// Spec #502 (C40) : une moitié de Mégapole, à la même échelle dans un cadre de 240 unités au lieu de
/// 200 ; le centre de la case est à 20 unités de son milieu, du côté de l'autre moitié
/// (`assets/images/site/README.md`).
const MEGAPOLIS_SIZE: Vec2 = vec2(1.56, 1.56);
const MEGAPOLIS_DX: f32 = 0.13;

/// Décor de relief : cadre de 1,8 × 2,4 rayons, le centre de la case à (0,5 ; 0,625) du cadre
/// (`assets/images/relief/README.md`).
const RELIEF_SIZE: Vec2 = vec2(1.8, 2.4);
const RELIEF_FOOT: Vec2 = vec2(0.5, 0.625);

/// Un ennemi debout : une figurine, plus haute que large (cadre 120 × 160).
const ENEMY_SIZE: Vec2 = vec2(0.75, 1.0);

/// Deux ennemis d'un Sombre Terrier, côte à côte et réduits (spec 044, C41).
const PAIR_DX: f32 = 0.3;
const PAIR_SIZE: Vec2 = vec2(0.5, 0.67);

/// Le défenseur, plus petit, à gauche du site (spec 043, C35).
const DEFENDER: (Vec2, Vec2) = (vec2(-0.5, 0.25), vec2(0.45, 0.6));

/// Spec #28 : l'arc des défenseurs d'une cité, pieds de x = −0,6 à +0,6, y = 0,25 aux bouts et
/// 0,45 au milieu ; à 4 et 5 défenseurs, des figurines réduites.
const ARC_HALF_WIDTH: f32 = 0.6;
const ARC_ENDS_Y: f32 = 0.25;
const ARC_BULGE: f32 = 0.2;
const DEFENDERS_REDUCED: Vec2 = vec2(0.38, 0.5);

/// Le drapeau du héros, à gauche du site, à la place du défenseur qu'un site conquis n'a plus :
/// à droite, la figurine restée sur le site le cachait (issue privée 292).
const FLAG: (Vec2, Vec2) = (vec2(-0.5, 0.25), vec2(0.38, 0.38));

/// La figurine du héros, devant le site et à droite de son centre.
pub(super) const HERO: (Vec2, Vec2) = (vec2(0.4, 0.55), vec2(0.6, 0.8));

/// Spec #192 (C21) : décalage vers la gauche de la `place`-ième figurine d'une case, pour que
/// plusieurs figurines s'y tiennent côte à côte.
const FIGURE_SPACING: f32 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    /// Décor de relief d'une forêt, de collines ou d'une montagne (spec 075, C12).
    Relief,
    Site,
    Rampaging,
    Figure,
    /// Drapeau du héros sur un site conquis ou un monastère incendié (spec 043, C38b).
    Flag,
    /// Défenseur d'un site fortifié, face cachée (dos de jeton) ou retourné (spec 043, C35).
    Defender,
    /// Jeton d'ennemi resté sur un site d'aventure (spec 044, C41) : pas un ennemi errant.
    SiteEnemy,
    /// Ennemi vaincu qui s'efface au retour sur le plateau (spec #5).
    Departing,
    /// Petite créature d'une case vide (spec #531) : ni survol, ni clic.
    Critter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub hex: Hex,
    pub kind: OverlayKind,
    pub rect: Rect,
    /// Point posé sur la case, qui range l'élément de l'arrière vers l'avant (spec 075, C13) :
    /// le milieu du bas du rectangle, sauf pour le décor de relief, posé par le centre de sa case.
    pub foot: Pos2,
    pub image: ImageId,
    pub fallback: Color32,
    /// Couleur qui multiplie l'image : blanc, sauf le brouillard, à la couleur de la pile du
    /// défenseur face cachée (spec 075, C18).
    pub tint: Color32,
    /// Socle d'un ennemi, à la couleur de sa catégorie, peint à plat sous ses pieds (spec #14, C9
    /// à C12) ; aucun pour les autres éléments.
    pub base: Option<Color32>,
    /// Part de la hauteur de l'image qui reste debout (spec #5) : 1, sauf un ennemi vaincu qui
    /// s'affaisse ; l'image garde sa largeur et s'écrase dans `rect`.
    pub sink: f32,
    /// Spec #523 : ce que fait la figurine articulée d'un héros ; `None`, l'image entière.
    pub motion: Option<(Hero, HeroMotion)>,
    /// Spec #531 : ce qui bouge à sa place ; `None`, l'image entière.
    pub scene: Option<HexScene>,
}

impl Overlay {
    /// Un élément debout posé par le milieu du bas de son rectangle, sans teinte.
    fn standing(
        hex: Hex,
        kind: OverlayKind,
        rect: Rect,
        image: ImageId,
        fallback: Color32,
    ) -> Overlay {
        Overlay {
            hex,
            kind,
            rect,
            foot: rect.center_bottom(),
            image,
            fallback,
            tint: Color32::WHITE,
            base: None,
            sink: 1.0,
            motion: None,
            scene: None,
        }
    }

    /// Un ennemi debout : repli et socle à la couleur de sa pile (spec #14, C9 à C11).
    fn enemy(
        hex: Hex,
        kind: OverlayKind,
        rect: Rect,
        image: ImageId,
        color: EnemyColor,
    ) -> Overlay {
        Overlay {
            base: Some(enemy_color(color)),
            ..Overlay::standing(hex, kind, rect, image, enemy_color(color))
        }
    }
}

/// Les éléments debout des cases dessinées (spec 075, C12 à C18), de l'arrière vers l'avant.
pub(super) fn standing_elements(input: &BoardInput<'_>, hexes: &[HexDrawing]) -> Vec<Overlay> {
    let mut overlays = vec![];
    for drawing in hexes {
        let hex = drawing.hex;
        let first_on_hex = overlays.len();
        push_occupants(input, hex, &mut overlays);
        let occupied = overlays.len() > first_on_hex || input.ruins.contains_key(&hex);
        push_relief(input, hex, occupied, &mut overlays);
    }
    push_critters(input, hexes, &mut overlays);
    push_departing(input, hexes, &mut overlays);
    // De l'arrière vers l'avant (spec 075, C13) : par le pied, du haut de l'écran vers le bas,
    // puis de gauche à droite. Tri stable : sur une même case, l'ordre d'ajout reste.
    overlays.sort_by(|a, b| {
        let (a, b) = (a.foot, b.foot);
        a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
    });
    overlays
}

/// Ce qui se tient sur la case, décor de relief à part.
fn push_occupants(input: &BoardInput<'_>, hex: Hex, overlays: &mut Vec<Overlay>) {
    push_site(input, hex, overlays);
    push_defenders(input, hex, overlays);
    push_flag(input, hex, overlays);
    push_figures(input, hex, overlays);
}

/// Spec #531 : les créatures des cases vides, posées comme le décor de relief, dont elles suivent le
/// cadre, et peintes après lui.
fn push_critters(input: &BoardInput<'_>, hexes: &[HexDrawing], overlays: &mut Vec<Overlay>) {
    if !input.animations {
        return;
    }
    let is_empty = |hex: Hex| {
        let site = |feature| matches!(feature, Feature::Site(_));
        let feature = input.map.space(hex).and_then(|space| space.feature);
        // Une case de site n'est jamais vide : inutile d'en calculer la scène.
        if feature.is_some_and(site) || input.ruins.contains_key(&hex) {
            return false;
        }
        let mut occupants = vec![];
        push_occupants(input, hex, &mut occupants);
        occupants.is_empty()
    };
    for (hex, outing, seconds) in critters_out(input.map, input.time, is_empty) {
        if !hexes.iter().any(|drawing| drawing.hex == hex) {
            continue;
        }
        if let Some(space) = input.map.space(hex)
            && let Some(scene) = critter_scene(space.terrain, hex, outing, seconds)
            && let Some(image) = scene.parts.first().map(|part| part.sprite.image)
        {
            let (rect, foot) = relief_place(input, hex);
            overlays.push(Overlay {
                foot,
                scene: Some(scene),
                ..Overlay::standing(hex, OverlayKind::Critter, rect, image, Color32::TRANSPARENT)
            });
        }
    }
}

/// Spec 075 : chaque élément est debout, son pied posé sur la case (en unités du plateau, depuis le
/// centre), sa taille en rayons de case, sans écrasement.
fn stand(input: &BoardInput<'_>, hex: Hex, (foot, size): (Vec2, Vec2)) -> Rect {
    let BoardInput { camera, area, .. } = *input;
    let foot = camera.to_screen(area, hex_center(hex) + foot);
    Rect::from_min_size(
        foot - vec2(size.x / 2.0, size.y) * camera.zoom,
        size * camera.zoom,
    )
}

/// Les jetons restés sur le site, le jeton errant, ou le symbole imprimé.
fn push_site(input: &BoardInput<'_>, hex: Hex, overlays: &mut Vec<Overlay>) {
    let map = input.map;
    let site_tokens = adventure_tokens(input, hex);
    if !site_tokens.is_empty() {
        // Spec 044, C41 : les jetons restés sur un site d'aventure, à la place du symbole
        // imprimé comme ceux des ennemis errants ; deux côte à côte, réduits.
        let pair = site_tokens.len() > 1;
        for (place, token) in site_tokens.iter().enumerate() {
            let rect = if pair {
                let dx = if place == 0 { -PAIR_DX } else { PAIR_DX };
                stand(input, hex, (vec2(dx, SITE_FOOT.y), PAIR_SIZE))
            } else {
                stand(input, hex, (SITE_FOOT, ENEMY_SIZE))
            };
            overlays.push(Overlay::enemy(
                hex,
                OverlayKind::SiteEnemy,
                rect,
                figure_image(token.enemy()),
                token.color(),
            ));
        }
    } else if let Some(token) = first_token(input, hex).filter(|_| !holds_site_tokens(input, hex)) {
        // Le jeton se pose sur le symbole imprimé et le cache (spec 030).
        overlays.push(Overlay::enemy(
            hex,
            OverlayKind::Rampaging,
            stand(input, hex, (SITE_FOOT, ENEMY_SIZE)),
            figure_image(token.enemy()),
            token.color(),
        ));
    } else if let Some(feature) = map
        .space(hex)
        .and_then(|content| content.feature)
        .filter(|feature| printed_feature_shown(*feature))
    {
        let half = megapolis_half(input, hex);
        let (kind, size) = match feature {
            Feature::Site(_) if half.is_some() => (OverlayKind::Site, MEGAPOLIS_SIZE),
            Feature::Site(_) => (OverlayKind::Site, SITE_SIZE),
            Feature::Rampaging(_) => (OverlayKind::Rampaging, ENEMY_SIZE),
        };
        let mut look = match feature {
            Feature::Site(site) => Some(SiteLook::Printed(site)),
            Feature::Rampaging(_) => None,
        };
        let (dx, image) = match half {
            Some((side, color)) => {
                look = Some(SiteLook::Megapolis(side, color));
                let dx = match side {
                    MegapolisSide::Left => MEGAPOLIS_DX,
                    MegapolisSide::Right => -MEGAPOLIS_DX,
                };
                (dx, megapolis_image(side, color))
            }
            // Spec #439 (C34) : le portail fermé, éteint.
            None if input.portal_closed && feature == Feature::Site(Site::Portal) => {
                look = None;
                (0.0, PORTAL_CLOSED_IMAGE)
            }
            // Spec #531 (C5) : un Bouclier sur un monastère dit qu'il est incendié (spec 041).
            None if input.shields.contains_key(&hex)
                && feature == Feature::Site(Site::Monastery) =>
            {
                look = Some(SiteLook::BurnedMonastery);
                (0.0, MONASTERY_BURNED_IMAGE)
            }
            // Spec #531 (C4) : on n'entre plus dans un antre ou un Sombre Terrier conquis ; plus d'yeux.
            None if input.shields.contains_key(&hex)
                && let Some(den @ SiteLook::Printed(Site::MonsterDen | Site::SpawningGrounds)) =
                    look =>
            {
                look = None;
                (0.0, site_ground(den))
            }
            None => (0.0, feature_image(feature)),
        };
        overlays.push(Overlay {
            scene: look
                .filter(|_| input.animations)
                .map(|look| site_scene(look, hex, input.time)),
            ..Overlay::standing(
                hex,
                kind,
                stand(input, hex, (SITE_FOOT + vec2(dx, 0.0), size)),
                image,
                feature_color(feature),
            )
        });
    }
}

/// Les défenseurs d'un site fortifié ou d'une cité.
fn push_defenders(input: &BoardInput<'_>, hex: Hex, overlays: &mut Vec<Overlay>) {
    // Spec 043 : le défenseur, plus petit, à gauche du site, qui reste visible ; face
    // cachée, un brouillard à la couleur de sa pile (spec 075, C18). Spec #28 : tous les
    // défenseurs d'une cité, en arc devant le site.
    let fortified = is_fortified_site(input, hex);
    let defenders = defenders_of(input, hex, fortified);
    let count = defenders.len();
    for (place, (image, color, tint)) in defenders.into_iter().enumerate() {
        overlays.push(Overlay {
            tint,
            scene: (input.animations && image == FOG_IMAGE)
                .then(|| fog_scene(hex, place, input.time)),
            ..Overlay::enemy(
                hex,
                OverlayKind::Defender,
                stand(input, hex, defender_place(place, count)),
                image,
                color,
            )
        });
    }
}

/// Le drapeau du héros sur un site conquis.
fn push_flag(input: &BoardInput<'_>, hex: Hex, overlays: &mut Vec<Overlay>) {
    // Spec 043, C38b : le drapeau du héros (en solo, le seul à poser des Boucliers),
    // planté à gauche du site, hors de la figurine (issue privée 292).
    // Spec 062 : une cité conquise aussi.
    // Spec #192 (C21) : le drapeau du héros de son propriétaire.
    let owner = input
        .shields
        .get(&hex)
        .copied()
        .or_else(|| city_at(input, hex).and_then(|city| city.leader));
    if (input.shields.contains_key(&hex)
        || city_at(input, hex).is_some_and(CityState::is_conquered))
        && let Some(hero) = owner_hero(input, owner)
    {
        overlays.push(Overlay {
            scene: input
                .animations
                .then(|| hero_flag_scene(hero, hex, input.time)),
            ..Overlay::standing(
                hex,
                OverlayKind::Flag,
                stand(input, hex, FLAG),
                flag_image(hero),
                hero_color(hero),
            )
        });
    }
}

/// La figurine du joueur, puis celles des autres.
fn push_figures(input: &BoardInput<'_>, hex: Hex, overlays: &mut Vec<Overlay>) {
    let BoardInput { camera, area, .. } = *input;
    // Spec 065 : la figurine est l'illustration du héros de la partie ; devant le site et
    // un peu à droite, pour ne pas en cacher le centre (spec 075, C14).
    if input.figure == Some(hex)
        && let Some(hero) = input.hero
    {
        // Essai d'animation (Q6) : le glissement le long du trajet, puis la respiration.
        let rect = match walking_point(input) {
            Some(point) => {
                let foot = camera.to_screen(area, point + HERO.0);
                Rect::from_min_size(
                    foot - vec2(HERO.1.x / 2.0, HERO.1.y) * camera.zoom,
                    HERO.1 * camera.zoom,
                )
            }
            None => stand(input, hex, HERO),
        };
        let breath = if input.animations {
            breathing(input.time)
        } else {
            1.0
        };
        let height = rect.height() * breath;
        let rect = Rect::from_min_max(pos2(rect.left(), rect.bottom() - height), rect.max);
        overlays.push(Overlay {
            motion: hero_motion(input, hero, input.viewer, input.figure),
            ..Overlay::standing(
                hex,
                OverlayKind::Figure,
                rect,
                hero_figure_image(hero),
                hero_color(hero),
            )
        });
    }
    // Spec #192 (C21) : les figurines des autres joueurs, à gauche de celle du joueur.
    let mine = usize::from(input.figure == Some(hex) && input.hero.is_some());
    for (index, other) in input
        .others
        .iter()
        .filter(|other| other.figure == Some(hex))
        .enumerate()
    {
        let place = (mine + index) as f32;
        let foot = HERO.0 - vec2(FIGURE_SPACING * place, 0.0);
        // Spec #200 (C15) : la figurine de l'ordinateur suit son trajet.
        let rect = match walking_point_of(input, other.player, other.figure) {
            Some(point) => {
                let foot = camera.to_screen(area, point + HERO.0);
                Rect::from_min_size(
                    foot - vec2(HERO.1.x / 2.0, HERO.1.y) * camera.zoom,
                    HERO.1 * camera.zoom,
                )
            }
            None => stand(input, hex, (foot, HERO.1)),
        };
        overlays.push(Overlay {
            motion: hero_motion(input, other.hero, other.player, other.figure),
            ..Overlay::standing(
                hex,
                OverlayKind::Figure,
                rect,
                hero_figure_image(other.hero),
                hero_color(other.hero),
            )
        });
    }
}

/// Le décor de relief du terrain.
fn push_relief(input: &BoardInput<'_>, hex: Hex, occupied: bool, overlays: &mut Vec<Overlay>) {
    let map = input.map;
    // Spec 075, C12 : le décor de relief, dégagé si la case porte autre chose.
    if let Some(content) = map.space(hex)
        && let Some(image) = relief_image(content.terrain, occupied)
    {
        let (rect, foot) = relief_place(input, hex);
        let fallback = terrain_color(content.terrain);
        overlays.push(Overlay {
            foot,
            ..Overlay::standing(hex, OverlayKind::Relief, rect, image, fallback)
        });
    }
}

/// Le cadre du décor de relief d'une case, et son pied : le centre de la case.
fn relief_place(input: &BoardInput<'_>, hex: Hex) -> (Rect, Pos2) {
    let BoardInput { camera, area, .. } = *input;
    let foot = camera.to_screen(area, hex_center(hex));
    let size = RELIEF_SIZE * camera.zoom;
    (Rect::from_min_size(foot - size * RELIEF_FOOT, size), foot)
}

/// Les ennemis vaincus qui s'effacent.
fn push_departing(input: &BoardInput<'_>, hexes: &[HexDrawing], overlays: &mut Vec<Overlay>) {
    // Spec #5 : les ennemis vaincus s'effacent là où le plateau les dessinait avant le combat.
    for (enemy, remaining) in departing(input) {
        let hex = enemy.hex;
        if !hexes.iter().any(|drawing| drawing.hex == hex) {
            continue;
        }
        let rect = if is_fortified_site(input, hex) {
            stand(input, hex, defender_place(enemy.place, enemy.of))
        } else if (adventure_site(input, hex).is_some() || is_ruins(input, hex)) && enemy.of > 1 {
            let dx = if enemy.place == 0 { -PAIR_DX } else { PAIR_DX };
            stand(input, hex, (vec2(dx, SITE_FOOT.y), PAIR_SIZE))
        } else {
            stand(input, hex, (SITE_FOOT, ENEMY_SIZE))
        };
        // Q1 : la figurine s'affaisse vers ses pieds en s'effaçant.
        let height = rect.height() * remaining;
        let rect = Rect::from_min_max(pos2(rect.left(), rect.bottom() - height), rect.max);
        let color = enemy_color(enemy.token.color()).gamma_multiply(remaining);
        overlays.push(Overlay {
            tint: Color32::WHITE.gamma_multiply(remaining),
            fallback: color,
            base: Some(color),
            sink: remaining,
            ..Overlay::enemy(
                hex,
                OverlayKind::Departing,
                rect,
                figure_image(enemy.token.enemy()),
                enemy.token.color(),
            )
        });
    }
}

/// Les défenseurs que le plateau dessine sur cette case, dans l'ordre de la vue : image, couleur
/// de la pile et teinte. Face cachée, un brouillard par défenseur (spec 043, spec #28) ; retournés,
/// la figurine de chacun, sur un site fortifié seulement.
fn defenders_of(
    input: &BoardInput<'_>,
    hex: Hex,
    fortified: bool,
) -> Vec<(ImageId, EnemyColor, Color32)> {
    match input.face_down_defenders.get(&hex) {
        Some(colors) if !colors.is_empty() => colors
            .iter()
            .map(|&color| (FOG_IMAGE, color, enemy_color(color)))
            .collect(),
        _ if fortified => input
            .enemy_tokens
            .get(&hex)
            .map(|tokens| {
                tokens
                    .iter()
                    .map(|token| (figure_image(token.enemy()), token.color(), Color32::WHITE))
                    .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// La place du défenseur `place` parmi les `count` de sa case (spec #28) : seul, à gauche du site
/// (`DEFENDER`) ; à plusieurs, en arc devant le site, de gauche à droite, le milieu plus en avant,
/// réduits à partir de 4 pour tenir dans la case.
fn defender_place(place: usize, count: usize) -> (Vec2, Vec2) {
    if count <= 1 {
        return DEFENDER;
    }
    let size = if count <= 3 {
        DEFENDER.1
    } else {
        DEFENDERS_REDUCED
    };
    let t = place as f32 / (count - 1) as f32;
    let x = -ARC_HALF_WIDTH + 2.0 * ARC_HALF_WIDTH * t;
    let bulge = 1.0 - (x / ARC_HALF_WIDTH).powi(2);
    (vec2(x, ARC_ENDS_Y + ARC_BULGE * bulge), size)
}
