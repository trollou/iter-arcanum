//! Spec #523 : les figurines animées des quatre héros, leurs séquences et leur marche. Aucune
//! règle du livret ; les gestes eux-mêmes se vérifient à l'œil.

mod support;

use arcanum_core::{Action, Direction, Hero, Hex, PlayerId};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::{SaveGame, save_auto};
use arcanum_ui::{
    BoardCamera, BoardInput, BoardPlayer, ClientSession, Command, FIGURE_CANVAS, HeroArrival,
    HeroArrivals, HeroMotion, HeroPart, HeroWalk, WALK_STEP_SECONDS, board_screen, hero_parts,
    hero_piece_images, repository_assets_dir,
};
use eframe::egui::{Pos2, Rect, pos2, vec2};

use support::{
    DemoBoard, demo_board, first_reconnaissance_config, map_input, past_tactic_choice,
    started_session,
};

const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);

/// Durée d'une séquence, et l'instant où elle commence dans sa période de 15 s.
const SEQUENCE: f32 = 4.9;
const SEQUENCE_START: f64 = 10.1;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn area() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0))
}

/// Le plateau vu par Léa (Arythea), sa figurine sur `figure`.
fn input(demo: &DemoBoard, figure: Hex, time: f64) -> BoardInput<'_> {
    BoardInput {
        figure: Some(figure),
        hero: Some(Hero::Arythea),
        viewer: LEA,
        time,
        ..map_input(
            &demo.map,
            BoardCamera::initial(&demo.map, area()),
            area(),
            None,
        )
    }
}

fn other(player: PlayerId, hero: Hero, figure: Hex) -> BoardPlayer {
    BoardPlayer {
        player,
        hero,
        figure: Some(figure),
        label: String::new(),
        stop_warning: None,
    }
}

/// Le mouvement de la figurine de `hero`, avec les arrivées retenues par `arrivals`.
fn motion<'a>(arrivals: &'a mut HeroArrivals, mut input: BoardInput<'a>, hero: Hero) -> HeroMotion {
    input.arrivals = arrivals.update(&input);
    board_screen(&input, &french())
        .overlays
        .iter()
        .filter_map(|overlay| overlay.motion)
        .find(|(moving, _)| *moving == hero)
        .expect("figurine animée")
        .1
}

fn walk(path: &[Hex], started: f64, walker: PlayerId) -> HeroWalk<'_> {
    HeroWalk {
        path,
        started,
        walker,
        step_seconds: WALK_STEP_SECONDS,
    }
}

/// Le temps écoulé depuis le début de la séquence.
fn flourish(motion: HeroMotion) -> f32 {
    match motion {
        HeroMotion::Flourish(time) => time,
        HeroMotion::Rest | HeroMotion::Walk(_) => panic!("{motion:?}"),
    }
}

/// Les instants d'une séquence, assez serrés pour ne rien manquer.
fn instants() -> impl Iterator<Item = f32> {
    (0..=490).map(|index| index as f32 / 100.0)
}

/// Où va un point du gabarit de la pièce `stem`.
fn point_of(parts: &[HeroPart], stem: &str, point: (f32, f32)) -> Pos2 {
    parts
        .iter()
        .find(|part| is(part, stem))
        .unwrap_or_else(|| panic!("pièce {stem}"))
        .transform
        .apply(point.0, point.1)
}

fn is(part: &HeroPart, stem: &str) -> bool {
    part.image
        .path(std::path::Path::new(""))
        .file_stem()
        .is_some_and(|name| name == stem)
}

// --- Séquence ---

// C1.
#[test]
fn hero_plays_its_sequence_every_fifteen_seconds() {
    let demo = demo_board();
    let arrivals = [HeroArrival {
        player: LEA,
        hex: demo.figure,
        at: 100.0,
    }];
    let at = |idle: f64| {
        let input = BoardInput {
            arrivals: &arrivals,
            ..input(&demo, demo.figure, 100.0 + idle)
        };
        let board = board_screen(&input, &french());
        let mut motions = board.overlays.iter().filter_map(|overlay| overlay.motion);
        motions.next().expect("figurine animée").1
    };
    assert_eq!(at(5.0), HeroMotion::Rest);
    assert!((flourish(at(12.0)) - 1.9).abs() < 1e-3);
    assert_eq!(at(16.0), HeroMotion::Rest);
    assert!((flourish(at(27.0)) - 1.9).abs() < 1e-3);
}

// C2.
#[test]
fn sequence_starts_and_ends_at_rest() {
    for hero in Hero::ALL {
        let rest = hero_parts(hero, HeroMotion::Rest);
        assert!(!rest.is_empty(), "{hero:?}");
        for time in [0.0, SEQUENCE] {
            let parts = hero_parts(hero, HeroMotion::Flourish(time));
            for still in &rest {
                let moving = parts
                    .iter()
                    .find(|part| part.image == still.image)
                    .unwrap_or_else(|| panic!("{:?} absente à {time}", still.image));
                for (x, y) in [(0.0, 0.0), FIGURE_CANVAS] {
                    let gap = moving
                        .transform
                        .apply(x, y)
                        .distance(still.transform.apply(x, y));
                    assert!(gap < 1.0, "{:?} à {time} : {gap}", still.image);
                }
            }
        }
    }
}

// C3.
#[test]
fn each_hero_has_its_own_gesture() {
    let sampled = |hero, stem, point| {
        instants()
            .map(|time| point_of(&hero_parts(hero, HeroMotion::Flourish(time)), stem, point))
            .collect::<Vec<Pos2>>()
    };
    // Le haut du casque d'Arythea et de la coiffe de Norowas est vers 16 (gabarit).
    let above = |points: &[Pos2]| points.iter().any(|point| point.y < 10.0);
    assert!(above(&sampled(Hero::Arythea, "ball", (103.0, 127.0))));
    assert!(above(&sampled(Hero::Norowas, "sword", (8.0, 146.0))));
    // La pointe de la lame de Tovak, d'un côté du corps (18 à 102) puis de l'autre, deux fois.
    let blade = sampled(Hero::Tovak, "sword", (60.0, 146.0));
    let mut sides: Vec<bool> = blade
        .iter()
        .filter(|tip| !(18.0..=102.0).contains(&tip.x))
        .map(|tip| tip.x > 60.0)
        .collect();
    sides.dedup();
    assert!(sides.len() >= 3, "{sides:?}");
    // L'orbe de Goldyx passe deux fois derrière son torse, puis revient devant.
    let mut behind: Vec<bool> = instants()
        .map(|time| {
            let parts = hero_parts(Hero::Goldyx, HeroMotion::Flourish(time));
            let place = |stem| parts.iter().position(|part| is(part, stem));
            place("orb-blue") < place("torso")
        })
        .collect();
    behind.dedup();
    let passages = behind.windows(2).filter(|pair| *pair == [true, false]);
    assert_eq!(passages.count(), 2, "{behind:?}");
}

// C4.
#[test]
fn goldyx_orb_never_fades() {
    for time in instants() {
        let parts = hero_parts(Hero::Goldyx, HeroMotion::Flourish(time));
        let orb = |part: &&HeroPart| {
            ["orb-blue", "orb-green", "orb-white"]
                .iter()
                .any(|stem| is(part, stem))
        };
        assert!(
            parts.iter().filter(orb).any(|part| part.opacity >= 0.999),
            "à {time}"
        );
    }
}

// C5.
#[test]
fn every_part_is_preloaded() {
    for hero in Hero::ALL {
        let loaded: Vec<_> = hero_piece_images(hero).collect();
        assert!(!loaded.is_empty(), "{hero:?}");
        let walking = instants().map(HeroMotion::Walk);
        let motions = instants().map(HeroMotion::Flourish).chain(walking);
        for motion in motions.chain([HeroMotion::Rest]) {
            for part in hero_parts(hero, motion) {
                assert!(loaded.contains(&part.image), "{:?}", part.image);
            }
        }
    }
}

// --- Déplacement ---

// C6.
#[test]
fn moving_hero_walks_two_steps_per_space() {
    let demo = demo_board();
    let a = Hex::ORIGIN;
    let b = a.neighbor(Direction::E);
    let c = b.neighbor(Direction::E);
    let path = [a, b, c];
    let at = |elapsed: f64| {
        let input = BoardInput {
            walk: Some(walk(&path, 10.0, LEA)),
            ..input(&demo, c, 10.0 + elapsed)
        };
        motion(&mut HeroArrivals::default(), input, Hero::Arythea)
    };
    // Avant le départ (les cartes de l'ordinateur volent d'abord), la figurine attend, immobile.
    let walked = [
        (-0.4, 0.0),
        (0.0, 0.0),
        (0.275, 1.0),
        (0.55, 2.0),
        (0.825, 3.0),
    ];
    for (elapsed, steps) in walked {
        let HeroMotion::Walk(walked) = at(elapsed) else {
            panic!("en marche à {elapsed} : {:?}", at(elapsed));
        };
        assert!((walked - steps).abs() < 1e-3, "{walked} pas à {elapsed}");
    }
    assert_eq!(at(1.1001), HeroMotion::Rest);
}

// C7.
#[test]
fn move_restarts_the_sequence_clock() {
    let demo = demo_board();
    let (a, b) = (Hex::ORIGIN, Hex::ORIGIN.neighbor(Direction::E));
    let mut arrivals = HeroArrivals::default();
    let mut at = |figure, time, path: Option<&[Hex]>| {
        let input = BoardInput {
            walk: path.map(|path| walk(path, 12.0, LEA)),
            ..input(&demo, figure, time)
        };
        motion(&mut arrivals, input, Hero::Arythea)
    };
    assert_eq!(at(a, 0.0, None), HeroMotion::Rest);
    flourish(at(a, 11.9, None));
    let path = [a, b];
    let moving = at(b, 12.1, Some(&path));
    assert!(matches!(moving, HeroMotion::Walk(_)), "{moving:?}");
    // Arrivée à 12,55 s : la séquence suivante commence 10,1 s plus tard.
    let arrived = 12.0 + WALK_STEP_SECONDS;
    assert_eq!(at(b, arrived + 0.01, Some(&path)), HeroMotion::Rest);
    let before = at(b, arrived + SEQUENCE_START - 0.05, Some(&path));
    assert_eq!(before, HeroMotion::Rest);
    let after = at(b, arrived + SEQUENCE_START + 0.05, Some(&path));
    assert!((flourish(after) - 0.05).abs() < 1e-3);
}

// L2, C7 : revenu en arrière, le héros est posé sur sa case d'avant, où tout recommence.
#[test]
fn undone_move_restarts_the_sequence_clock() {
    let demo = demo_board();
    let (a, b) = (Hex::ORIGIN, Hex::ORIGIN.neighbor(Direction::E));
    let mut arrivals = HeroArrivals::default();
    let mut at = |figure, time| motion(&mut arrivals, input(&demo, figure, time), Hero::Arythea);
    at(a, 0.0);
    flourish(at(a, 11.0));
    assert_eq!(at(b, 12.0), HeroMotion::Rest);
    flourish(at(b, 12.0 + SEQUENCE_START + 0.1));
}

// L2, C10 : une partie nouvelle ou chargée par-dessus une autre a ses propres horloges ; le retour en
// arrière garde celles des autres joueurs.
#[test]
fn every_shown_game_has_its_own_clocks() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut saved = started_session(first_reconnaissance_config(3));
    past_tactic_choice(&mut saved);
    let save = SaveGame::from_runner(saved.runner(), "2027-01-01 20:00").expect("sauvegarde");
    save_auto(dir.path(), &save).expect("écriture");

    let mut client = ClientSession::launch(Some(dir.path().to_path_buf())).with_seed_source(|| 7);
    client.command(Command::ContinueGame);
    client.run_frame();
    let resumed = client.shown_game();
    client.command(Command::OpenLoad);
    client.command(Command::Load(0));
    client.run_frame();
    let loaded = client.shown_game();
    assert_ne!(loaded, resumed);

    let epoch = |client: &ClientSession| client.game().expect("partie").log_epoch();
    let before = epoch(&client);
    let card = client
        .game()
        .expect("partie")
        .legal_actions()
        .iter()
        .position(|action| matches!(action, Action::PlayCard { .. }))
        .expect("une carte");
    client.command(Command::Play(card));
    client.run_frame();
    client.command(Command::Undo);
    client.run_frame();
    assert_ne!(epoch(&client), before, "retour en arrière fait");
    assert_eq!(client.shown_game(), loaded);
}

// --- Plusieurs héros ---

// C9.
#[test]
fn other_players_heroes_play_their_sequence() {
    let demo = demo_board();
    let away = Hex::ORIGIN.neighbor(Direction::E);
    let others = [other(SAM, Hero::Goldyx, away)];
    // Une même arrivée pour les deux : leurs séquences tombent ensemble.
    let arrivals = [(LEA, demo.figure), (SAM, away)].map(|(player, hex)| HeroArrival {
        player,
        hex,
        at: 0.0,
    });
    let input = BoardInput {
        others: &others,
        arrivals: &arrivals,
        ..input(&demo, demo.figure, 12.0)
    };
    let mut motions: Vec<_> = board_screen(&input, &french())
        .overlays
        .iter()
        .filter_map(|overlay| overlay.motion)
        .map(|(hero, motion)| (hero, (flourish(motion) * 10.0).round() as i32))
        .collect();
    motions.sort();
    assert_eq!(motions, [(Hero::Arythea, 19), (Hero::Goldyx, 19)]);
}

// C10.
#[test]
fn sequences_are_staggered() {
    let demo = demo_board();
    // Léa est à l'écran ; les autres sont donnés dans un ordre quelconque.
    let others = [
        other(PlayerId(3), Hero::Norowas, demo.figure),
        other(PlayerId(1), Hero::Tovak, demo.figure),
        other(PlayerId(2), Hero::Goldyx, demo.figure),
    ];
    let mut arrivals = HeroArrivals::default();
    let input = BoardInput {
        others: &others,
        ..input(&demo, demo.figure, 50.0)
    };
    let mut started: Vec<_> = arrivals
        .update(&input)
        .iter()
        .map(|arrival| (arrival.player, arrival.at))
        .collect();
    started.sort_by_key(|(player, _)| *player);
    let expected = [50.0, 53.75, 57.5, 61.25];
    let expected: Vec<_> = (0..4).map(PlayerId).zip(expected).collect();
    assert_eq!(started, expected);
}

// L1 : la case de Sam est sur le trajet de Léa ; ni ce trajet, ni le même encore gardé quand la
// main revient à Sam ne touchent à sa séquence.
#[test]
fn another_move_does_not_disturb_a_sequence() {
    let demo = demo_board();
    let (a, b) = (Hex::ORIGIN, Hex::ORIGIN.neighbor(Direction::E));
    let c = b.neighbor(Direction::E);
    let others = [other(SAM, Hero::Goldyx, b)];
    let path = [a, b, c];
    let mut arrivals = HeroArrivals::default();
    // Deuxième joueur sur deux : sa séquence commence 7,5 s après celle de Léa.
    arrivals.update(&BoardInput {
        others: &others,
        ..input(&demo, a, 0.0)
    });
    let start = SEQUENCE_START + 7.5;
    let mut at = |figure, time, walker: Option<PlayerId>| {
        let input = BoardInput {
            others: &others,
            walk: walker.map(|walker| walk(&path, 20.0, walker)),
            ..input(&demo, figure, time)
        };
        flourish(motion(&mut arrivals, input, Hero::Goldyx))
    };
    for (figure, time, walker) in [
        (a, 19.9, None),
        (c, 20.0, Some(LEA)),
        (c, 21.0, Some(LEA)),
        (c, 21.5, Some(SAM)),
    ] {
        let expected = (time - start) as f32;
        assert!((at(figure, time, walker) - expected).abs() < 1e-3, "{time}");
    }
}
