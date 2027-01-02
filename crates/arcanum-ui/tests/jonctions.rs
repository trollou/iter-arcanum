//! Spec #531 : jonctions entre terrains (C19 à C25, L7, L9), sans fenêtre. Aucune règle du livret.

use std::collections::BTreeSet;

use arcanum_core::{Columns, Direction, Hex, Map, MapShape, Terrain, TileId, TilePosition};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    BoardCamera, BoardInput, BoardScreen, ImageId, OVERLAY_MIN_ZOOM, SeamGround, SeamKind,
    TerrainBlends, TerrainSeam, blend_mesh, board_screen, hex_center, hex_corners,
    repository_assets_dir, seam_shares,
};
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

mod support;

use support::{demo_board, map_input};

/// Côté `k` : du sommet `k` au sommet `k + 1` de `hex_corners`.
const SIDES: [Direction; 6] = [
    Direction::NE,
    Direction::E,
    Direction::SE,
    Direction::SW,
    Direction::W,
    Direction::NW,
];

/// Une unité de la spec, en rayons de case (une case en fait 173 de large).
const UNIT: f32 = 0.01;

const SHAPE: MapShape = MapShape::Wedge;

fn area() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(3000.0, 3000.0))
}

fn input(map: &Map, zoom: f32) -> BoardInput<'_> {
    let camera = BoardCamera {
        center: hex_center(Hex::new(2, -2)),
        zoom,
    };
    map_input(map, camera, area(), None)
}

fn screen_of(input: &BoardInput<'_>) -> BoardScreen {
    let catalog = Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt");
    board_screen(input, &catalog)
}

/// Tuile de départ et deux campagnes : de la mer, un lac, de la mer interdite et des emplacements libres.
fn start_map() -> Map {
    let mut map = Map::new();
    for (tile, position) in [
        (TileId::StartingA, TilePosition::ORIGIN),
        (TileId::Countryside(1), TilePosition::from_lattice(1, 0)),
        (TileId::Countryside(2), TilePosition::from_lattice(0, 1)),
    ] {
        map.place(tile, position).expect("emplacement libre");
    }
    map
}

/// Départ et une campagne dont le sud-est donne sur un emplacement libre.
fn open_map() -> Map {
    let mut map = Map::new();
    for (tile, position) in [
        (TileId::StartingA, TilePosition::ORIGIN),
        (TileId::Countryside(2), TilePosition::from_lattice(0, 1)),
    ] {
        map.place(tile, position).expect("emplacement libre");
    }
    map
}

fn hexes_of(map: &Map) -> Vec<Hex> {
    map.tiles()
        .flat_map(|(position, _)| position.hexes())
        .collect()
}

/// Ce que la spec appelle le sol d'une case, recalculé sans passer par le code testé.
fn ground(map: &Map, hex: Hex) -> Option<SeamGround> {
    match map.space(hex) {
        Some(content) => Some(SeamGround::Tile(content.terrain)),
        None if !SHAPE.allows(TilePosition::containing(hex)) => Some(SeamGround::ForbiddenSea),
        None => None,
    }
}

fn is_water(ground: SeamGround) -> bool {
    matches!(
        ground,
        SeamGround::ForbiddenSea | SeamGround::Tile(Terrain::Lake | Terrain::Sea)
    )
}

/// Chaque couple de cases voisines aux sols connus, avec son côté.
fn neighbours(map: &Map) -> Vec<(Hex, usize, SeamGround, SeamGround)> {
    let mut found = vec![];
    for hex in hexes_of(map) {
        for (side, direction) in SIDES.into_iter().enumerate() {
            if let (Some(own), Some(other)) =
                (ground(map, hex), ground(map, hex.neighbor(direction)))
            {
                found.push((hex, side, own, other));
            }
        }
    }
    found
}

fn share(map: &Map, hex: Hex, point: Pos2, of: SeamGround) -> f32 {
    seam_shares(map, SHAPE, hex, point)
        .into_iter()
        .filter(|(ground, _)| *ground == of)
        .map(|(_, share)| share)
        .sum()
}

/// Point du bord `side` à la fraction `along`, et la normale vers la voisine.
fn edge_point(hex: Hex, side: usize, along: f32) -> (Pos2, Vec2) {
    let corners = hex_corners(hex);
    let (from, to) = (corners[side], corners[(side + 1) % 6]);
    let out = hex_center(hex.neighbor(SIDES[side])) - hex_center(hex);
    (from + (to - from) * along, out.normalized())
}

fn image(dir: &'static str, stem: &'static str) -> ImageId {
    ImageId::new(dir, stem)
}

fn seams_at(screen: &BoardScreen, hex: Hex) -> Vec<SeamKind> {
    let seams = screen.seams.iter().filter(|seam| seam.hex == hex);
    seams.map(|seam| seam.kind).collect()
}

// Spec #531, C19.
#[test]
fn two_grounds_blend_evenly_across_their_edge() {
    let map = demo_board().map;
    let mut edges = 0;
    for (hex, side, own, other) in neighbours(&map) {
        if own == other || is_water(own) != is_water(other) {
            continue;
        }
        edges += 1;
        // Assez loin des sommets pour que seuls ces deux sols comptent.
        for along in [0.45, 0.5, 0.55] {
            let (edge, out) = edge_point(hex, side, along);
            let mut before = 1.0;
            let mut middle = None;
            for step in -40..=40 {
                let away = step as f32;
                let point = edge + out * (away * UNIT);
                let from = if step <= 0 {
                    hex
                } else {
                    hex.neighbor(SIDES[side])
                };
                let now = share(&map, from, point, own);
                assert!(
                    now <= before + 1e-4,
                    "{hex:?} {side} {away} : {before} puis {now}"
                );
                assert!((now + share(&map, from, point, other) - 1.0).abs() < 1e-4);
                if now <= 0.5 && middle.is_none() {
                    middle = Some(away);
                }
                before = now;
            }
            // Seule à 26 unités de part et d'autre, à l'ondulation de 8 unités près.
            assert_eq!(share(&map, hex, edge - out * (35.0 * UNIT), own), 1.0);
            assert_eq!(before, 0.0);
            let middle = middle.expect("un milieu");
            assert!(middle.abs() <= 9.0, "{hex:?} {side} : milieu à {middle}");
        }
    }
    assert!(edges > 50, "{edges}");
}

// Spec #531, C19 : ce qui est peint suit ces parts, la case restant seule en son centre.
#[test]
fn blend_mesh_covers_the_ground_by_the_share_of_its_neighbours() {
    let map = demo_board().map;
    let mut blended = 0;
    for hex in hexes_of(&map) {
        let Some(mesh) = blend_mesh(&map, SHAPE, hex) else {
            continue;
        };
        blended += 1;
        let own = ground(&map, hex).expect("une case de tuile");
        assert_eq!(mesh.points.len(), mesh.colors.len());
        assert!(!mesh.triangles.is_empty());
        for (point, color) in mesh.points.iter().zip(&mesh.colors) {
            let others = 1.0 - share(&map, hex, *point, own);
            assert!((f32::from(color.a()) / 255.0 - others).abs() < 0.01);
            if (*point - hex_center(hex)).length() < 0.4 {
                assert_eq!(color.a(), 0);
            }
        }
        let clear =
            |triangle: &[u32; 3]| triangle.iter().all(|at| mesh.colors[*at as usize].a() == 0);
        assert!(!mesh.triangles.iter().any(clear), "{hex:?}");
        // Rien ne manque : là où les voisines comptent, le maillage va jusqu'au sommet.
        for corner in hex_corners(hex) {
            let others = 1.0 - share(&map, hex, corner, own);
            let covered = mesh
                .points
                .iter()
                .any(|point| (*point - corner).length() < 1e-4);
            assert!(covered || others < 0.01, "{hex:?} {corner:?} {others}");
        }
    }
    assert!(blended > 50, "{blended}");
}

// Spec #531, C20 et C25.
#[test]
fn water_gets_a_shore() {
    let map = start_map();
    let screen = screen_of(&input(&map, 40.0));
    let (mut lakes, mut seas, mut forbidden) = (0, 0, 0);
    for (hex, side, own, other) in neighbours(&map) {
        if is_water(own) || !is_water(other) {
            continue;
        }
        let water = hex.neighbor(SIDES[side]);
        let banks = seams_at(&screen, hex)
            .into_iter()
            .filter(|kind| matches!(kind, SeamKind::Bank { side: of, .. } if *of == SIDES[side]));
        assert_eq!(banks.count(), 1, "{hex:?} {side}");
        let back = SIDES[(side + 3) % 6];
        let shallows: Vec<SeamKind> = seams_at(&screen, water)
            .into_iter()
            .filter(|kind| matches!(kind, SeamKind::Shallows { side: of, .. } if *of == back))
            .collect();
        let stem = ["sw", "w", "nw", "ne", "e", "se"][side];
        let dir = if other == SeamGround::Tile(Terrain::Lake) {
            "shore/lake"
        } else {
            "shore/sea"
        };
        assert_eq!(
            shallows,
            [SeamKind::Shallows {
                side: back,
                image: image(dir, stem)
            }]
        );
        // Pas de fondu : l'eau ne compte pas dans le sol.
        let (edge, _) = edge_point(hex, side, 0.5);
        assert_eq!(share(&map, hex, edge, other), 0.0);
        match other {
            SeamGround::Tile(Terrain::Lake) => lakes += 1,
            SeamGround::Tile(_) => seas += 1,
            SeamGround::ForbiddenSea => forbidden += 1,
        }
    }
    assert!(
        lakes > 0 && seas > 0 && forbidden > 0,
        "{lakes} {seas} {forbidden}"
    );
}

// Spec #531, C20 (D9, D11).
#[test]
fn no_reeds_by_the_sea() {
    let map = demo_board().map;
    let screen = screen_of(&input(&map, 40.0));
    let (mut lake, mut sea) = (0, 0);
    for (hex, side, own, other) in neighbours(&map) {
        let dir = match own {
            SeamGround::Tile(Terrain::Plains) => "shore/plains",
            SeamGround::Tile(Terrain::Forest) => "shore/forest",
            _ => continue,
        };
        if !is_water(other) {
            continue;
        }
        let stem = if other == SeamGround::Tile(Terrain::Lake) {
            lake += 1;
            ["ne", "e", "se", "sw", "w", "nw"][side]
        } else {
            sea += 1;
            ["ne-sea", "e-sea", "se-sea", "sw-sea", "w-sea", "nw-sea"][side]
        };
        let bank = SeamKind::Bank {
            side: SIDES[side],
            image: image(dir, stem),
        };
        assert!(seams_at(&screen, hex).contains(&bank), "{hex:?} {bank:?}");
    }
    assert!(lake > 0 && sea > 0, "{lake} {sea}");
}

// Spec #531, C21.
#[test]
fn no_seam_without_a_different_revealed_neighbour() {
    let map = start_map();
    let screen = screen_of(&input(&map, 40.0));
    let mut open = 0;
    for hex in hexes_of(&map) {
        let own = ground(&map, hex).expect("une case de tuile");
        let around = SIDES.map(|side| ground(&map, hex.neighbor(side)));
        let blended = around
            .iter()
            .flatten()
            .any(|other| *other != own && is_water(*other) == is_water(own));
        let shores = around
            .iter()
            .flatten()
            .filter(|other| is_water(**other) != is_water(own))
            .count();
        let kinds = seams_at(&screen, hex);
        assert_eq!(kinds.contains(&SeamKind::Blend), blended, "{hex:?}");
        assert_eq!(blend_mesh(&map, SHAPE, hex).is_some(), blended, "{hex:?}");
        assert_eq!(kinds.len(), shores + usize::from(blended), "{hex:?}");
        open += around.iter().filter(|other| other.is_none()).count();
    }
    assert!(open > 0);
    // Au large, la mer interdite reste nue.
    let bare = screen.forbidden.iter().filter(|drawing| {
        SIDES
            .iter()
            .all(|side| map.space(drawing.hex.neighbor(*side)).is_none())
    });
    let bare: BTreeSet<Hex> = bare.map(|drawing| drawing.hex).collect();
    assert!(!bare.is_empty());
    assert!(screen.seams.iter().all(|seam| !bare.contains(&seam.hex)));
}

// Spec #531, C22 : la mer interdite se fond aussi dans la mer des tuiles.
#[test]
fn blend_is_continuous_across_edges() {
    let map = start_map();
    let (mut mixed, mut seas) = (0, 0);
    for (hex, side, own, other) in neighbours(&map) {
        if is_water(own) != is_water(other) {
            continue;
        }
        let beyond = hex.neighbor(SIDES[side]);
        for step in 0..=20 {
            let (point, _) = edge_point(hex, side, step as f32 / 20.0);
            let sort = |mut shares: Vec<(SeamGround, f32)>| {
                shares.retain(|(_, share)| *share > 1e-4);
                shares.sort_by_key(|(ground, _)| format!("{ground:?}"));
                shares
            };
            let here = sort(seam_shares(&map, SHAPE, hex, point));
            let there = sort(seam_shares(&map, SHAPE, beyond, point));
            assert_eq!(here.len(), there.len(), "{hex:?} {side} {step}");
            for (a, b) in here.iter().zip(&there) {
                assert_eq!(a.0, b.0);
                assert!(
                    (a.1 - b.1).abs() < 1e-3,
                    "{hex:?} {side} {step} : {a:?} {b:?}"
                );
            }
            mixed += usize::from(here.len() == 3);
            seas += usize::from(
                here.iter()
                    .any(|(ground, _)| *ground == SeamGround::ForbiddenSea),
            );
        }
    }
    assert!(mixed > 0 && seas > 0, "{mixed} {seas}");
}

// Spec #531, C23.
#[test]
fn shores_are_drawn_over_the_blended_grounds() {
    let map = demo_board().map;
    let screen = screen_of(&input(&map, 40.0));
    let rank = |seam: &TerrainSeam| match seam.kind {
        SeamKind::Blend => 0,
        SeamKind::Shallows { .. } => 1,
        SeamKind::Bank { .. } => 2,
    };
    let ranks: Vec<i32> = screen.seams.iter().map(rank).collect();
    assert!(ranks.is_sorted(), "{ranks:?}");
    assert_eq!(ranks.iter().collect::<BTreeSet<_>>().len(), 3);
}

// Spec #531, C24.
#[test]
fn seams_stay_without_animations() {
    let map = start_map();
    let moving = screen_of(&input(&map, 40.0));
    let still = screen_of(&BoardInput {
        animations: false,
        time: 7.0,
        ..input(&map, 40.0)
    });
    assert!(!still.seams.is_empty());
    assert_eq!(moving.seams, still.seams);
}

// Spec #531, C25.
#[test]
fn shore_replaces_the_slab_by_the_forbidden_sea() {
    let map = open_map();
    let screen = screen_of(&input(&map, 40.0));
    let (mut shores, mut slabs) = (0, 0);
    for hex in hexes_of(&map) {
        for side in [Direction::SE, Direction::SW] {
            let slab = screen
                .slabs
                .iter()
                .any(|slab| slab.hex == hex && slab.side == side);
            let bank = seams_at(&screen, hex)
                .iter()
                .any(|kind| matches!(kind, SeamKind::Bank { side: of, .. } if *of == side));
            match ground(&map, hex.neighbor(side)) {
                None => {
                    assert!(slab && !bank, "{hex:?} {side:?}");
                    slabs += 1;
                }
                Some(SeamGround::ForbiddenSea) => {
                    assert!(!slab, "{hex:?} {side:?}");
                    shores += usize::from(bank);
                }
                Some(_) => assert!(!slab, "{hex:?} {side:?}"),
            }
        }
    }
    assert!(shores > 0 && slabs > 0, "{shores} {slabs}");
}

// Spec #531, L7.
#[test]
fn exploring_adds_seams_with_neighbours() {
    let after = start_map();
    let mut before = Map::new();
    for (position, tile) in after.tiles() {
        if tile != TileId::Countryside(2) {
            before.place(tile, position).expect("emplacement libre");
        }
    }
    let explored = TilePosition::from_lattice(0, 1).hexes();
    let old = screen_of(&input(&before, 40.0));
    let new = screen_of(&input(&after, 40.0));
    assert!(!old.seams.iter().any(|seam| explored.contains(&seam.hex)));
    assert!(new.seams.iter().any(|seam| explored.contains(&seam.hex)));
    // Une case déjà posée, voisine de la tuile, change de fondu ou gagne une rive.
    let changed = hexes_of(&before).into_iter().any(|hex| {
        seams_at(&old, hex) != seams_at(&new, hex)
            || blend_mesh(&before, SHAPE, hex) != blend_mesh(&after, SHAPE, hex)
    });
    assert!(changed);
}

// Spec #531, L9.
#[test]
fn no_seam_when_zoomed_out() {
    let map = start_map();
    assert!(!screen_of(&input(&map, OVERLAY_MIN_ZOOM)).seams.is_empty());
    assert_eq!(screen_of(&input(&map, OVERLAY_MIN_ZOOM - 1.0)).seams, []);
}

// Spec #531 : la rive déborde de sa case de 40 unités de chaque côté, l'eau peu profonde n'en sort pas.
#[test]
fn shore_images_fit_their_space() {
    let map = start_map();
    let screen = screen_of(&input(&map, 50.0));
    for seam in &screen.seams {
        let mut drawings = screen.hexes.iter().chain(&screen.forbidden);
        let space = drawings.find(|drawing| drawing.hex == seam.hex);
        let space = space.expect("une case affichée").rect;
        let margin = match seam.kind {
            SeamKind::Bank { .. } => vec2(0.4 * 50.0, 0.4 * 50.0 * arcanum_ui::BOARD_TILT),
            _ => Vec2::ZERO,
        };
        assert!((seam.rect.min - (space.min - margin)).length() < 0.01);
        assert!((seam.rect.max - (space.max + margin)).length() < 0.01);
    }
    assert!(!screen.seams.is_empty());
}

// Spec #531, D12 : un seul trait à 7 % entre deux cases, pas deux l'un sur l'autre.
#[test]
fn each_edge_is_drawn_once() {
    let map = start_map();
    let screen = screen_of(&input(&map, 40.0));
    let key = |[a, b]: &[Pos2; 2]| {
        let middle = pos2(a.x + b.x, a.y + b.y);
        (
            (middle.x * 4.0).round() as i32,
            (middle.y * 4.0).round() as i32,
        )
    };
    let drawn: BTreeSet<_> = screen.edges.iter().map(key).collect();
    assert_eq!(drawn.len(), screen.edges.len());
    let wanted: BTreeSet<_> = screen
        .hexes
        .iter()
        .flat_map(|drawing| (0..6).map(|k| [drawing.corners[k], drawing.corners[(k + 1) % 6]]))
        .map(|edge| key(&edge))
        .collect();
    assert_eq!(drawn, wanted);
    // De même pour le contour plus épais des tuiles, à 35 %.
    let painted = screen
        .tile_outlines
        .iter()
        .flat_map(|outline| &outline.segments[..outline.own]);
    let painted: Vec<_> = painted.map(key).collect();
    let once: BTreeSet<_> = painted.iter().copied().collect();
    assert_eq!(once.len(), painted.len());
    let segments = screen
        .tile_outlines
        .iter()
        .flat_map(|outline| &outline.segments);
    assert_eq!(once, segments.map(key).collect());
}

// Spec #531, L7 : les fondus gardés suivent la carte.
#[test]
fn kept_blends_follow_the_map() {
    let after = start_map();
    let mut before = Map::new();
    before
        .place(TileId::StartingA, TilePosition::ORIGIN)
        .expect("plateau vide");
    let mut blends = TerrainBlends::default();
    for map in [&before, &after] {
        let seams = screen_of(&input(map, 40.0)).seams;
        blends.update(map, SHAPE, &seams);
        for seam in seams.iter().filter(|seam| seam.kind == SeamKind::Blend) {
            let wanted = blend_mesh(map, SHAPE, seam.hex);
            assert!(wanted.is_some());
            assert_eq!(blends.get(&seam.hex), wanted.as_ref());
        }
    }
}

// Spec #531, C21 : une autre forme déplace la mer interdite, pour les mêmes tuiles.
#[test]
fn kept_blends_follow_the_shape() {
    let map = start_map();
    let seams = screen_of(&input(&map, 40.0)).seams;
    let open = MapShape::Open(Columns::Five);
    let mut blends = TerrainBlends::default();
    blends.update(&map, SHAPE, &seams);
    blends.update(&map, open, &seams);
    let mut changed = 0;
    for seam in seams.iter().filter(|seam| seam.kind == SeamKind::Blend) {
        let wanted = blend_mesh(&map, open, seam.hex);
        assert_eq!(blends.get(&seam.hex), wanted.as_ref());
        changed += usize::from(wanted != blend_mesh(&map, SHAPE, seam.hex));
    }
    assert!(changed > 0);
}
