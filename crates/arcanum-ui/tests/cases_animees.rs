//! Spec #531 : scènes des sites, créatures et brouillard (C1 à C18, L1 à L3), sans fenêtre. Aucune règle
//! du livret.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::sync::OnceLock;

use arcanum_core::{
    BasicColor, CityHalf, CityState, Direction, Enemy, EnemyColor, EnemyToken, Feature, Hero, Hex,
    Map, PlayerId, Site, Terrain, TileId, TilePosition,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    BoardCamera, BoardInput, BoardPlayer, BoardScreen, CRITTER_PERIOD, HexScene, ImageId, Overlay,
    OverlayKind, ScenePart, board_images, board_screen, critter_scene, feature_image, hex_center,
    repository_assets_dir, scene_images, scene_sprites, scenes_animated,
};
use eframe::egui::{Pos2, Rect, pos2, vec2};

mod support;

use support::{demo_board, map_input};

const CRITTER_TERRAINS: [Terrain; 8] = [
    Terrain::Plains,
    Terrain::Hills,
    Terrain::Forest,
    Terrain::Wasteland,
    Terrain::Desert,
    Terrain::Swamp,
    Terrain::Lake,
    Terrain::Mountain,
];

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        Catalog::load(
            &repository_assets_dir().join("i18n"),
            &Language("fr".into()),
        )
        .expect("fr.json du dépôt")
    })
}

/// Une zone assez grande pour que toutes les cases soient dessinées.
fn input(map: &Map) -> BoardInput<'_> {
    let camera = BoardCamera {
        center: Pos2::ZERO,
        zoom: 40.0,
    };
    let area = Rect::from_min_size(Pos2::ZERO, vec2(4000.0, 4000.0));
    map_input(map, camera, area, None)
}

fn at<'a>(input: &BoardInput<'a>, time: f64) -> BoardInput<'a> {
    BoardInput { time, ..*input }
}

fn screen(input: &BoardInput<'_>) -> BoardScreen {
    board_screen(input, catalog())
}

fn overlays(input: &BoardInput<'_>, kind: OverlayKind) -> Vec<Overlay> {
    let drawn = screen(input).overlays.into_iter();
    drawn.filter(|overlay| overlay.kind == kind).collect()
}

/// Le site de cette case, seule au milieu d'une petite zone : le reste du plateau n'est pas calculé.
fn site_overlay(input: &BoardInput<'_>, hex: Hex) -> Overlay {
    let mut near = at(input, input.time);
    near.camera.center = hex_center(hex);
    near.area = Rect::from_min_size(Pos2::ZERO, vec2(40.0, 40.0));
    let mut sites = overlays(&near, OverlayKind::Site).into_iter();
    sites.rfind(|overlay| overlay.hex == hex).expect("le site")
}

fn site_parts(input: &BoardInput<'_>, hex: Hex, time: f64) -> Vec<ScenePart> {
    let scene = site_overlay(&at(input, time), hex).scene;
    scene.expect("une scène").parts
}

fn hexes_of(map: &Map) -> Vec<Hex> {
    map.tiles()
        .flat_map(|(position, _)| position.hexes())
        .collect()
}

fn hex_with(map: &Map, site: Site) -> Hex {
    let wanted = Some(Feature::Site(site));
    hexes_of(map)
        .into_iter()
        .find(|hex| map.space(*hex).and_then(|space| space.feature) == wanted)
        .expect("ce site sur le plateau")
}

fn image(dir: &'static str, stem: &'static str) -> ImageId {
    ImageId::new(dir, stem)
}

fn of_image(parts: &[ScenePart], wanted: ImageId) -> Vec<&ScenePart> {
    parts
        .iter()
        .filter(|part| part.sprite.image == wanted)
        .collect()
}

fn center(part: &ScenePart) -> Pos2 {
    let count = part.points.len() as f32;
    let sum = part
        .points
        .iter()
        .fold(vec2(0.0, 0.0), |sum, point| sum + point.at.to_vec2());
    (sum / count).to_pos2()
}

fn area_of(part: &ScenePart) -> f32 {
    let at: Vec<Pos2> = part.points.iter().map(|point| point.at).collect();
    let next = at.iter().cycle().skip(1);
    let twice: f32 = at
        .iter()
        .zip(next)
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum();
    (twice / 2.0).abs()
}

fn nothing() -> BTreeMap<Hex, PlayerId> {
    BTreeMap::new()
}

// --- Sites ---

// C1
#[test]
fn every_site_moves() {
    let board = demo_board();
    let input = input(&board.map);
    let mut seen = BTreeSet::new();
    for hex in hexes_of(&board.map) {
        let Some(Feature::Site(site)) = board.map.space(hex).and_then(|space| space.feature) else {
            continue;
        };
        seen.insert(format!("{site:?}"));
        let first = site_parts(&input, hex, 7.3);
        for tenth in 0..40 {
            for part in site_parts(&input, hex, f64::from(tenth) * 0.5) {
                assert!(part.opacity <= 1.0, "{site:?} : {part:?}");
            }
        }
        // Yeux, cloche, éclat et corbeau attendent leur moment : dans les 20 s.
        let waits = matches!(
            site,
            Site::MonsterDen
                | Site::SpawningGrounds
                | Site::Monastery
                | Site::Mine(_)
                | Site::Ruins
        );
        let moves = if waits {
            (1..200).any(|tenth| site_parts(&input, hex, 7.3 + f64::from(tenth) / 10.0) != first)
        } else {
            site_parts(&input, hex, 10.3) != first
        };
        assert!(moves, "{site:?} en {hex:?}");
    }
    assert_eq!(seen.len(), 19, "{seen:?}");
}

// C2
#[test]
fn portal_spiral_turns_once_in_six_seconds() {
    let board = demo_board();
    let input = input(&board.map);
    let portal = hex_with(&board.map, Site::Portal);
    let spiral = |time| {
        let parts = site_parts(&input, portal, time);
        let spirals = of_image(&parts, image("site-anime/portal", "spiral"));
        assert_eq!(spirals.len(), 1);
        (center(spirals[0]), spirals[0].points[0].at)
    };
    let (middle, corner) = spiral(2.0);
    assert!((middle - pos2(99.0, 119.0)).length() < 0.1);
    let arm = corner - middle;
    for (after, turned) in [(6.0, arm), (3.0, -arm), (1.5, vec2(arm.y, -arm.x))] {
        let (still, corner) = spiral(2.0 + after);
        assert!((still - middle).length() < 0.1);
        assert!((corner - middle - turned).length() < 0.1, "après {after} s");
    }
}

/// L'ouverture des yeux de l'antre : de 0 (fermés) à 1.
fn den_eyes(input: &BoardInput<'_>, den: Hex, time: f64) -> f32 {
    let parts = site_parts(input, den, time);
    let eyes = of_image(&parts, image("site-anime/monster_den", "eyes"));
    eyes.first().map_or(0.0, |eyes| area_of(eyes) / 400.0)
}

// C3
#[test]
fn den_eyes_blink_now_and_then() {
    let board = demo_board();
    let input = input(&board.map);
    let den = hex_with(&board.map, Site::MonsterDen);
    let step = 0.02;
    let open: Vec<bool> = (0..3000)
        .map(|index| den_eyes(&input, den, f64::from(index) * step) > 0.9)
        .collect();
    let share = open.iter().filter(|open| **open).count() as f32 / open.len() as f32;
    assert!(share > 0.8, "ouverts {share}");
    // Les fermetures : début et durée.
    let mut closings: Vec<(f64, f64)> = vec![];
    for (index, open) in open.iter().enumerate() {
        let time = index as f64 * step;
        match closings.last_mut() {
            _ if *open => {}
            Some((start, length)) if (time - *start - *length).abs() < step / 2.0 => {
                *length += step
            }
            _ => closings.push((time, step)),
        }
    }
    assert!(closings.iter().any(|(_, length)| *length < 0.18));
    assert!(
        closings
            .iter()
            .any(|(_, length)| (0.8..1.2).contains(length))
    );
    assert!(
        closings.iter().all(|(_, length)| *length < 1.2),
        "{closings:?}"
    );
    // Le second clignement d'une paire, 0,3 s après le premier, ne compte pas dans l'intervalle.
    let starts: Vec<f64> = closings.iter().map(|(start, _)| *start).collect();
    let mut blinks = vec![starts[0]];
    for start in &starts[1..] {
        if start - blinks.last().expect("un clignement") > 0.5 {
            blinks.push(*start);
        }
    }
    assert!(blinks.len() > 9);
    // Certains clignements sont doubles.
    assert!(blinks.len() < starts.len(), "{starts:?}");
    for pair in blinks.windows(2) {
        assert!((2.9..6.1).contains(&(pair[1] - pair[0])), "{pair:?}");
    }
}

// C4
#[test]
fn conquered_den_has_no_eyes() {
    let board = demo_board();
    for (site, back) in [
        (Site::MonsterDen, image("site-anime/monster_den", "fond")),
        (
            Site::SpawningGrounds,
            image("site-anime/spawning_grounds", "fond"),
        ),
    ] {
        let hex = hex_with(&board.map, site);
        let shields = BTreeMap::from([(hex, PlayerId::SOLO)]);
        for animations in [true, false] {
            let free = BoardInput {
                animations,
                ..input(&board.map)
            };
            let conquered = BoardInput {
                shields: &shields,
                ..at(&free, 0.0)
            };
            assert_eq!(
                site_overlay(&free, hex).image,
                feature_image(Feature::Site(site))
            );
            let drawn = site_overlay(&conquered, hex);
            assert_eq!((drawn.image, drawn.scene), (back, None));
        }
    }
}

// C4
#[test]
fn conquered_dungeon_keeps_its_eyes() {
    let board = demo_board();
    let dungeon = hex_with(&board.map, Site::Dungeon);
    let shields = BTreeMap::from([(dungeon, PlayerId::SOLO)]);
    let free = input(&board.map);
    let conquered = BoardInput {
        shields: &shields,
        ..at(&free, 0.0)
    };
    let parts = site_parts(&conquered, dungeon, 3.0);
    assert_eq!(parts, site_parts(&free, dungeon, 3.0));
    let eyes = (0..20).map(|index| {
        let parts = site_parts(&conquered, dungeon, f64::from(index) / 2.0);
        of_image(&parts, image("site-anime/common", "disc")).len()
    });
    assert_eq!(eyes.max(), Some(2));
}

// C5
#[test]
fn monastery_bell_swings_now_and_then() {
    let board = demo_board();
    let input = input(&board.map);
    let monastery = hex_with(&board.map, Site::Monastery);
    let bell = |time| {
        let parts = site_parts(&input, monastery, time);
        of_image(&parts, image("site-anime/monastery", "bell"))[0].clone()
    };
    let bells: Vec<ScenePart> = (0..800)
        .map(|index| bell(f64::from(index) / 20.0))
        .collect();
    // Immobile, puis 4 s de balancement, deux fois en 40 s.
    let rest = bells
        .windows(2)
        .find(|pair| pair[0] == pair[1])
        .expect("un repos")[0]
        .clone();
    let moving = bells.iter().filter(|bell| **bell != rest).count() as f32 / 20.0;
    assert!((7.5..=8.1).contains(&moving), "{moving} s");
}

// C6
#[test]
fn similar_sites_are_out_of_step() {
    let board = demo_board();
    let input = input(&board.map);
    let villages: Vec<Hex> = hexes_of(&board.map)
        .into_iter()
        .filter(|hex| {
            board.map.space(*hex).and_then(|space| space.feature)
                == Some(Feature::Site(Site::Village))
        })
        .collect();
    assert!(villages.len() > 1);
    assert_ne!(
        site_parts(&input, villages[0], 4.0),
        site_parts(&input, villages[1], 4.0)
    );
}

// C7
#[test]
fn hero_flag_waves_from_its_pole() {
    let board = demo_board();
    let keep = hex_with(&board.map, Site::Keep);
    let shields = BTreeMap::from([(keep, PlayerId(0))]);
    let input = BoardInput {
        shields: &shields,
        hero: Some(Hero::Tovak),
        ..input(&board.map)
    };
    let cloth = |time| {
        let flags = overlays(&at(&input, time), OverlayKind::Flag);
        let scene = flags[0].scene.clone().expect("le drapeau ondule");
        assert_eq!(scene.base, Some(image("site-anime/hero-flag", "pole")));
        assert_eq!(scene.parts.len(), 1);
        assert_eq!(
            scene.parts[0].sprite.image,
            image("site-anime/hero-flag", "tovak")
        );
        let points: Vec<Pos2> = scene.parts[0].points.iter().map(|point| point.at).collect();
        // Une bande découpée en huit.
        assert_eq!(points.len(), 18);
        points
    };
    let (before, after) = (cloth(1.0), cloth(1.3));
    assert!((before[0] - after[0]).length() < 0.2);
    assert!((before[1] - after[1]).length() < 0.2);
    assert!((before[17] - after[17]).length() > 2.0);
    // C16
    let cut = BoardInput {
        animations: false,
        ..at(&input, 0.0)
    };
    assert!(overlays(&cut, OverlayKind::Flag)[0].scene.is_none());
}

// C8 ; un jeton errant ou un portail fermé non plus n'ont pas de scène.
#[test]
fn no_scene_under_site_enemies() {
    let board = demo_board();
    let den = hex_with(&board.map, Site::MonsterDen);
    let tokens = BTreeMap::from([(den, vec![EnemyToken::new(Enemy::Minotaur, 1)])]);
    let input = BoardInput {
        enemy_tokens: &tokens,
        portal_closed: true,
        ..input(&board.map)
    };
    let here: Vec<Overlay> = screen(&input)
        .overlays
        .into_iter()
        .filter(|overlay| overlay.hex == den && overlay.kind != OverlayKind::Relief)
        .collect();
    assert_eq!(here.len(), 1);
    assert_eq!(here[0].kind, OverlayKind::SiteEnemy);
    assert_eq!(here[0].scene, None);
    let portal = hex_with(&board.map, Site::Portal);
    assert_eq!(site_overlay(&input, portal).scene, None);
}

// Tableau des sites : « Mégapole », une moitié de chaque couleur.
#[test]
fn both_halves_of_a_megapolis_fly_their_colors() {
    let board = demo_board();
    let home = hex_with(&board.map, Site::City(BasicColor::Blue));
    let mut city = CityState::new(BasicColor::Blue, 5);
    city.second = Some(CityHalf {
        hex: home.neighbor(Direction::E),
        color: BasicColor::Red,
        level: 5,
    });
    let cities = BTreeMap::from([(home, city)]);
    let input = BoardInput {
        cities: &cities,
        ..input(&board.map)
    };
    let parts = site_parts(&input, home, 1.0);
    assert_eq!(of_image(&parts, image("site-anime/flag", "blue")).len(), 2);
    let base = site_overlay(&input, home)
        .scene
        .and_then(|scene| scene.base);
    assert_eq!(base, Some(image("site-anime/megapolis_left_blue", "fond")));
}

// --- Créatures ---

fn critters(input: &BoardInput<'_>, time: f64) -> Vec<Overlay> {
    overlays(&at(input, time), OverlayKind::Critter)
}

fn first_tiles(count: usize) -> Map {
    let mut map = Map::new();
    let tiles = [
        (TileId::StartingA, TilePosition::ORIGIN),
        (TileId::Countryside(1), TilePosition::from_lattice(1, 0)),
        (TileId::Countryside(2), TilePosition::from_lattice(0, 1)),
        (TileId::Countryside(4), TilePosition::from_lattice(1, 1)),
    ];
    for (tile, position) in tiles.into_iter().take(count) {
        map.place(tile, position).expect("emplacement libre");
    }
    map
}

// C9
#[test]
fn one_critter_for_two_tiles() {
    for (count, pairs) in [(1, 1), (2, 1), (3, 2), (4, 2)] {
        let map = first_tiles(count);
        let input = input(&map);
        let most = (0..90)
            .map(|index| critters(&input, f64::from(index) * 0.29).len())
            .max();
        assert_eq!(most, Some(pairs), "{count} tuiles");
    }
}

// C10
#[test]
fn critters_keep_to_empty_spaces() {
    let board = demo_board();
    let hexes = hexes_of(&board.map);
    let bare: Vec<Hex> = hexes
        .iter()
        .copied()
        .filter(|hex| {
            let space = board.map.space(*hex).expect("une case");
            !matches!(space.feature, Some(Feature::Site(_))) && space.terrain != Terrain::Sea
        })
        .collect();
    // Un tiers des cases nues sous un ennemi, un tiers sous un jeton de ruines.
    let third = |rest: usize| bare.iter().copied().skip(rest).step_by(3);
    let tokens: BTreeMap<_, _> = third(0)
        .map(|hex| (hex, vec![EnemyToken::new(Enemy::Prowlers, 1)]))
        .collect();
    let ruins: BTreeMap<_, _> = third(1).map(|hex| (hex, None)).collect();
    let input = BoardInput {
        enemy_tokens: &tokens,
        ruins: &ruins,
        ..input(&board.map)
    };
    let free: BTreeSet<Hex> = third(2).collect();
    let mut seen = BTreeSet::new();
    for index in 0..150 {
        for critter in critters(&input, f64::from(index) * 1.7) {
            assert!(free.contains(&critter.hex), "{:?}", critter.hex);
            let terrain = board.map.space(critter.hex).expect("une case").terrain;
            let parts = critter.scene.expect("une scène").parts;
            let known: BTreeSet<ImageId> = (0..40)
                .flat_map(|tenth| critter_scene(terrain, critter.hex, 0, f64::from(tenth) / 8.0))
                .flat_map(|scene| scene.parts)
                .map(|part| part.sprite.image)
                .collect();
            assert!(!known.is_empty());
            let own = |part: &ScenePart| known.contains(&part.sprite.image);
            assert!(parts.iter().any(own) || parts.is_empty(), "{terrain:?}");
            seen.insert(format!("{terrain:?}"));
        }
    }
    assert!(seen.len() > 5, "{seen:?}");
}

/// Les cases où sort tour à tour la créature de chaque paire, entre deux instants.
fn outings(input: &BoardInput<'_>, from: f64, seconds: f64) -> Vec<Vec<Hex>> {
    let tiles: Vec<TilePosition> = input.map.tiles().map(|(position, _)| position).collect();
    let pair_of = |hex: Hex| {
        let tile = tiles.iter().position(|tile| tile.hexes().contains(&hex));
        tile.expect("une tuile") / 2
    };
    let mut found = vec![vec![]; tiles.len().div_ceil(2)];
    for index in 0..seconds as u32 {
        for critter in critters(input, from + f64::from(index)) {
            let own: &mut Vec<Hex> = &mut found[pair_of(critter.hex)];
            if own.last() != Some(&critter.hex) {
                own.push(critter.hex);
            }
        }
    }
    found
}

// C11
#[test]
fn critters_move_from_space_to_space() {
    let map = first_tiles(4);
    let input = input(&map);
    for (pair, hexes) in outings(&input, 30.0, 300.0).into_iter().enumerate() {
        // La première et la dernière sortie peuvent être entamées ; aucune ne manque, même près de la mer.
        assert!((60..=61).contains(&hexes.len()), "paire {pair} : {hexes:?}");
        let places: BTreeSet<&Hex> = hexes.iter().collect();
        assert!(places.len() > 3, "paire {pair} : {hexes:?}");
    }
}

// D2 — Les paires sont décalées entre elles.
#[test]
fn pairs_are_out_of_step() {
    let map = first_tiles(4);
    let input = input(&map);
    // Les instants où une créature en remplace une autre, ramenés à une période.
    let mut changes = vec![BTreeSet::new(); 2];
    let split = map
        .tiles()
        .map(|(position, _)| position)
        .nth(2)
        .expect("trois tuiles");
    let first_pair: Vec<Hex> = hexes_of(&map).into_iter().take(14).collect();
    assert!(!first_pair.contains(&split.center()));
    let mut last = [None; 2];
    for index in 0..250 {
        let time = f64::from(index) / 10.0;
        for critter in critters(&input, time) {
            let pair = usize::from(!first_pair.contains(&critter.hex));
            if last[pair].replace(critter.hex) != Some(critter.hex) && index > 50 {
                changes[pair].insert(index % (CRITTER_PERIOD * 10.0) as u32);
            }
        }
    }
    assert!(!changes[0].is_empty() && !changes[1].is_empty());
    assert!(changes[0].is_disjoint(&changes[1]), "{changes:?}");
}

/// Dans la case, en unités de la scène : 200 pour un rayon, le centre en (0, 0), aplatie par la vue.
fn in_hex(point: Pos2) -> bool {
    let (x, y) = (point.x.abs(), point.y.abs() / 0.8);
    x <= 173.3 && y <= 200.0 - x / 3f32.sqrt() + 0.1
}

fn sample_hexes() -> Vec<Hex> {
    (0..6)
        .map(|index| Hex::new(index - 4, 3 - index / 2))
        .collect()
}

/// Chaque instant de chaque sortie, pour quelques cases.
fn every_outing(terrain: Terrain, mut check: impl FnMut(&str, &[Option<HexScene>])) {
    for hex in sample_hexes() {
        for outing in 0..12 {
            let film: Vec<Option<HexScene>> = (0..251)
                .map(|index| critter_scene(terrain, hex, outing, f64::from(index) / 50.0))
                .collect();
            check(&format!("{terrain:?} {hex:?} sortie {outing}"), &film);
        }
    }
}

// C12
#[test]
fn critters_come_and_go_without_a_jump() {
    let relief = [Terrain::Forest, Terrain::Hills, Terrain::Mountain];
    for terrain in CRITTER_TERRAINS {
        every_outing(terrain, |name, film| {
            let shown: Vec<&HexScene> = film.iter().flatten().collect();
            assert!(shown.len() > 125, "{name}");
            let weight = |scene: &HexScene| -> f32 {
                let parts = scene.parts.iter();
                parts.map(|part| area_of(part) * part.opacity).sum()
            };
            let most = shown.iter().map(|scene| weight(scene)).fold(0.0, f32::max);
            for end in [shown[0], shown[shown.len() - 1]] {
                assert!(
                    weight(end) < 0.1 * most,
                    "{name} : {} sur {most}",
                    weight(end)
                );
            }
            for part in shown.iter().flat_map(|scene| &scene.parts) {
                assert!(part.opacity <= 1.0, "{name} : {part:?}");
                for point in &part.points {
                    let decor = relief.contains(&terrain)
                        && point.at.x.abs() <= 180.0
                        && (-300.0..=0.0).contains(&point.at.y);
                    assert!(in_hex(point.at) || decor, "{name} : {part:?}");
                }
            }
        });
    }
}

// C13
#[test]
fn emerging_critters_are_cut_at_the_ground() {
    for (terrain, bodies) in [
        (Terrain::Desert, "critter/scorpion"),
        (Terrain::Swamp, "critter/swamp-eye"),
        (Terrain::Lake, "critter/fish"),
    ] {
        let sprites = scene_sprites();
        let body: Vec<ImageId> = sprites
            .iter()
            .map(|sprite| sprite.image)
            .filter(|image| {
                let path = image.path(std::path::Path::new(""));
                path.starts_with(bodies) && !path.ends_with("bubble.svg")
            })
            .collect();
        assert!(!body.is_empty(), "{bodies}");
        every_outing(terrain, |name, film| {
            let lowest = |scene: &HexScene| {
                let parts = scene.parts.iter();
                parts
                    .filter(|part| body.contains(&part.sprite.image))
                    .flat_map(|part| &part.points)
                    .map(|point| point.at.y)
                    .fold(f32::MIN, f32::max)
            };
            let depths: Vec<f32> = film.iter().flatten().map(lowest).collect();
            // La ligne de sol, que le corps touche plusieurs fois sans jamais passer dessous.
            let ground = depths.iter().copied().fold(f32::MIN, f32::max);
            let on_it = depths.iter().filter(|y| (**y - ground).abs() < 0.01);
            assert!(on_it.count() > 10, "{name}");
        });
    }
}

// --- Brouillard ---

fn fogs(input: &BoardInput<'_>, time: f64) -> Vec<Vec<ScenePart>> {
    let defenders = overlays(&at(input, time), OverlayKind::Defender).into_iter();
    defenders
        .map(|overlay| overlay.scene.expect("le brouillard bouge").parts)
        .collect()
}

// C14
#[test]
fn fog_says_nothing_of_the_enemy() {
    let board = demo_board();
    let keep = hex_with(&board.map, Site::Keep);
    let hidden = BTreeMap::from([(keep, vec![EnemyColor::Grey])]);
    let fog_of = |enemy: Enemy, time: f64| {
        let tokens = BTreeMap::from([(keep, vec![EnemyToken::new(enemy, 1)])]);
        let input = BoardInput {
            face_down_defenders: &hidden,
            enemy_tokens: &tokens,
            ..input(&board.map)
        };
        fogs(&input, time)
    };
    for time in [0.0, 2.3, 11.0] {
        let fog = fog_of(Enemy::Crossbowmen, time);
        assert_eq!(fog.len(), 1);
        assert_eq!(fog, fog_of(Enemy::Golems, time));
    }
    assert_ne!(fog_of(Enemy::Golems, 0.0), fog_of(Enemy::Golems, 1.0));
}

// C14, C16 — Ni brouillard animé sur un défenseur retourné, ni animation quand elles sont coupées.
#[test]
fn only_a_hidden_enemy_has_a_moving_fog() {
    let board = demo_board();
    let keep = hex_with(&board.map, Site::Keep);
    let hidden = BTreeMap::from([(keep, vec![EnemyColor::Grey])]);
    let tokens = BTreeMap::from([(keep, vec![EnemyToken::new(Enemy::Golems, 1)])]);
    let revealed = BoardInput {
        enemy_tokens: &tokens,
        ..input(&board.map)
    };
    let cut = BoardInput {
        face_down_defenders: &hidden,
        animations: false,
        ..input(&board.map)
    };
    for input in [revealed, cut] {
        let defenders = overlays(&input, OverlayKind::Defender);
        assert_eq!(defenders.len(), 1);
        assert!(defenders[0].scene.is_none());
    }
}

// C15
#[test]
fn city_fogs_are_out_of_step() {
    let board = demo_board();
    let hex = hex_with(&board.map, Site::City(BasicColor::Blue));
    let cities = BTreeMap::from([(hex, CityState::new(BasicColor::Blue, 5))]);
    let hidden = BTreeMap::from([(hex, vec![EnemyColor::Violet; 5])]);
    let input = BoardInput {
        face_down_defenders: &hidden,
        cities: &cities,
        ..input(&board.map)
    };
    let fogs = fogs(&input, 3.0);
    assert_eq!(fogs.len(), 5);
    for (index, fog) in fogs.iter().enumerate() {
        assert!(!fogs[..index].contains(fog), "brouillard {index}");
    }
}

// --- Images ---

// C17 — Le cadre d'une pièce est celui de son fichier : sinon elle serait peinte à côté de sa place.
#[test]
fn sprite_frames_match_their_files() {
    let images_dir = repository_assets_dir().join("images");
    assert!(!scene_sprites().is_empty());
    for sprite in scene_sprites() {
        let path = sprite.image.path(&images_dir);
        let text = fs::read_to_string(&path).unwrap_or_else(|_| panic!("{path:?} manque"));
        let [x, y, width, height] = sprite.frame;
        let view_box = format!("viewBox=\"{x} {y} {width} {height}\"");
        assert!(text.contains(&view_box), "{path:?} : {view_box}");
    }
}

// C18 — Origine : spec #523, C5.
#[test]
fn every_scene_part_is_preloaded() {
    let board = demo_board();
    let map = &board.map;
    let keep = hex_with(map, Site::Keep);
    let burned = hex_with(map, Site::Monastery);
    let hidden = BTreeMap::from([(keep, vec![EnemyColor::Grey])]);
    let shields = BTreeMap::from([(burned, PlayerId(0))]);
    let preloaded: BTreeSet<ImageId> = scene_images().into_iter().collect();
    let all: BTreeSet<ImageId> = board_images().into_iter().collect();
    assert!(preloaded.is_subset(&all));
    let mut drawn = BTreeSet::new();
    for shields in [&nothing(), &shields] {
        for hero in Hero::ALL {
            let input = BoardInput {
                face_down_defenders: &hidden,
                shields,
                hero: Some(hero),
                ..input(map)
            };
            for index in 0..40 {
                let scenes = screen(&at(&input, f64::from(index) * 0.77)).overlays;
                for scene in scenes.into_iter().filter_map(|overlay| overlay.scene) {
                    drawn.extend(scene.base);
                    drawn.extend(scene.parts.iter().map(|part| part.sprite.image));
                }
            }
        }
    }
    for terrain in CRITTER_TERRAINS {
        every_outing(terrain, |_, film| {
            let parts = film.iter().flatten().flat_map(|scene| &scene.parts);
            drawn.extend(parts.map(|part| part.sprite.image));
        });
    }
    // Les mines gardent leur image entière sous l'éclat.
    let missing: Vec<&ImageId> = drawn.iter().filter(|image| !all.contains(image)).collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert!(drawn.len() > 60, "{}", drawn.len());
    for sprite in scene_sprites() {
        assert!(preloaded.contains(&sprite.image), "{sprite:?}");
    }
}

// --- Cas limites ---

// L1
#[test]
fn critter_leaves_when_a_hero_arrives() {
    let map = first_tiles(2);
    let empty = input(&map);
    let time = (0..40)
        .map(|index| f64::from(index) / 4.0)
        .find(|time| !critters(&empty, *time).is_empty())
        .expect("une créature");
    let hex = critters(&empty, time)[0].hex;
    let mine = BoardInput {
        figure: Some(hex),
        hero: Some(Hero::Arythea),
        ..at(&empty, time)
    };
    let guest = BoardPlayer {
        player: PlayerId(1),
        hero: Hero::Tovak,
        figure: Some(hex),
        label: String::new(),
        stop_warning: None,
    };
    let others = [guest];
    let theirs = BoardInput {
        others: &others,
        ..at(&empty, time)
    };
    for occupied in [mine, theirs] {
        assert!(
            critters(&occupied, time)
                .iter()
                .all(|critter| critter.hex != hex)
        );
    }
}

// L2
#[test]
fn exploring_keeps_one_critter_for_two_tiles() {
    for index in 0..40 {
        let time = f64::from(index) * 0.6;
        for count in 1..=4 {
            let map = first_tiles(count);
            assert!(critters(&input(&map), time).len() <= count.div_ceil(2));
        }
    }
}

// L3 ; une paire à une seule case vide y revient.
#[test]
fn pair_without_empty_space_has_no_critter() {
    let map = first_tiles(2);
    let ruins: BTreeMap<_, _> = hexes_of(&map).into_iter().map(|hex| (hex, None)).collect();
    let full = BoardInput {
        ruins: &ruins,
        ..input(&map)
    };
    let spaces: BTreeSet<Hex> = outings(&input(&map), 0.0, 120.0)
        .concat()
        .into_iter()
        .collect();
    let only = *spaces.first().expect("une case vide");
    let mut but_one = ruins.clone();
    but_one.remove(&only);
    let lonely = BoardInput {
        ruins: &but_one,
        ..input(&map)
    };
    assert_eq!(outings(&full, 0.0, 30.0), [vec![]]);
    assert_eq!(outings(&lonely, 0.0, 30.0), [vec![only]]);
    // À peu de cases, jamais deux fois de suite la même.
    for free in [2, 3, 4] {
        let few: BTreeSet<Hex> = spaces.iter().copied().take(free).collect();
        let mut others = ruins.clone();
        others.retain(|hex, _| !few.contains(hex));
        let input = BoardInput {
            ruins: &others,
            ..input(&map)
        };
        let count = outings(&input, 0.0, 300.0)[0].len();
        assert!((60..=61).contains(&count), "{free} cases : {count} sorties");
    }
}

// Un joueur sans figurine (éliminé, spec #439) voit encore le plateau bouger.
#[test]
fn board_lives_without_a_figure() {
    let map = first_tiles(2);
    let board = input(&map);
    assert!(scenes_animated(&board));
    let cut = BoardInput {
        animations: false,
        ..at(&board, 0.0)
    };
    assert!(!scenes_animated(&cut));
    // Trop loin pour les éléments debout : rien ne bouge.
    let mut far = at(&board, 0.0);
    far.camera.zoom = arcanum_ui::OVERLAY_MIN_ZOOM - 1.0;
    assert!(!scenes_animated(&far));
    assert!(screen(&far).overlays.is_empty());
}
