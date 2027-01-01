//! Scénarios de la spec #502 côté affichage (Mégapole), sans fenêtre : plateau, infobulle, interaction
//! et assaut coopératif (C31 à C33, C40). L'étape Options, l'infobulle des cités conquises et le score :
//! `cites_reglables.rs`.

use arcanum_core::{
    Action, AdvancedAction, Artifact, BasicAction::March, BasicColor, CardId, CommonDeck, DeedCard,
    Enemy, EnemyToken, Event, GameState, Hex, Offer, PlayerId, Spell, TileId, Unit, UnitCard,
    apply, legal_actions, view,
};
use arcanum_ui::{
    BoardCamera, BoardInput, BoardScreen, CombatChoice, GameScreen, MegapolisSide, Overlay,
    OverlayKind, ScreenMode, ScreenPhase, board_players, board_screen, combat_screen,
    cooperative_entry_city, feature_image, flag_image, game_screen, hex_center, megapolis_image,
    proposing_cooperative_assault,
};
use eframe::egui::{Rect, pos2, vec2};

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
#[path = "../../arcanum-core/tests/cooperatif/mod.rs"]
mod cooperatif;
mod support;

use arene::*;
use cooperatif::{LEA, SAM};
use support::scenarios::french;

// --- Outils ---

const HALVES: [Hex; 2] = [CITY, RIGHT_HALF];

fn screen_in(state: &GameState, player: PlayerId, mode: &ScreenMode) -> GameScreen {
    let legal = legal_actions(state, player);
    game_screen(
        &view(state, player),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        mode,
        &french(),
    )
}

fn screen_of(state: &GameState, player: PlayerId) -> GameScreen {
    screen_in(state, player, &ScreenMode::Normal)
}

/// Le plateau de `player` centré sur la Mégapole, la souris sur `cursor`.
fn board(state: &GameState, player: PlayerId, cursor: Hex) -> BoardScreen {
    let seen = view(state, player);
    let legal = legal_actions(state, player);
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
    let camera = BoardCamera {
        center: hex_center(CITY),
        zoom: 40.0,
    };
    let cursor = camera.to_screen(area, hex_center(cursor));
    board_screen(
        &support::board_input(&seen, &legal, camera, area, Some(cursor)),
        &french(),
    )
}

/// Les éléments de cette sorte posés sur `hex`.
fn overlays(state: &GameState, hex: Hex, kind: OverlayKind) -> Vec<Overlay> {
    board(state, SOLO, hex)
        .overlays
        .into_iter()
        .filter(|overlay| overlay.hex == hex && overlay.kind == kind)
        .collect()
}

/// L'infobulle, la même sur les deux cases, jusqu'au coût pour venir à chacune.
fn tooltip(state: &GameState) -> Vec<String> {
    let [left, right] = HALVES.map(|hex| {
        let lines = board(state, SOLO, hex).hover_lines;
        let city = lines.into_iter();
        city.take_while(|line| !line.starts_with("Coût de déplacement"))
            .collect::<Vec<_>>()
    });
    assert_eq!(left, right);
    left
}

fn assert_lines(lines: &[String], wanted: &[&str]) {
    for line in wanted {
        let count = lines.iter().filter(|read| read == line).count();
        assert_eq!(count, 1, "{line} dans {lines:?}");
    }
}

// --- Plateau (C40) ---

// C40 — une image par moitié, de sa couleur ; les deux se rejoignent sur leur bord commun.
#[test]
fn each_half_has_its_own_image() {
    let mut decor = standing_megapolis(VILLAGE);
    decor.right.as_mut().expect("moitié droite").color = BasicColor::Red;
    let state = decor.state();
    let [left, right] = HALVES.map(|hex| {
        let [site] = overlays(&state, hex, OverlayKind::Site)
            .try_into()
            .expect("un site par moitié");
        site
    });
    assert_eq!(
        left.image,
        megapolis_image(MegapolisSide::Left, BasicColor::Blue)
    );
    assert_eq!(
        right.image,
        megapolis_image(MegapolisSide::Right, BasicColor::Red)
    );
    // Cadre de 240 unités, 200 pour 1,3 rayon ; centre de la case à 100 (gauche) et 140 (droite).
    let unit = 1.3 * 40.0 / 200.0;
    for half in [&left, &right] {
        assert!((half.rect.width() - 240.0 * unit).abs() < 0.01);
        assert!((half.rect.height() - 240.0 * unit).abs() < 0.01);
    }
    let seam = (
        left.rect.left() + (100.0 + 133.2) * unit,
        right.rect.left() + (140.0 - 133.2) * unit,
    );
    assert!((seam.0 - seam.1).abs() < 0.05, "{seam:?}");
    assert_eq!(left.rect.bottom(), right.rect.bottom());

    // Une cité ordinaire garde la sienne, à sa place.
    let [city] = overlays(&City::default().state(), CITY, OverlayKind::Site)
        .try_into()
        .expect("le site de la cité");
    let blue = arcanum_core::Feature::Site(arcanum_core::Site::City(BasicColor::Blue));
    assert_eq!(city.image, feature_image(blue));
    assert!((city.rect.width() - 200.0 * unit).abs() < 0.01);
}

// Interface, Plateau de jeu : chaque moitié a ses propres défenseurs ; conquise, un drapeau sur les deux.
#[test]
fn each_half_shows_its_defenders_then_the_flag() {
    let state = standing_megapolis(VILLAGE).state();
    let conquered = led_megapolis(TileId::Core(6), BasicColor::Green, VILLAGE, Vec::new());
    for hex in HALVES {
        assert_eq!(overlays(&state, hex, OverlayKind::Defender).len(), 3);
        assert!(overlays(&state, hex, OverlayKind::Flag).is_empty());
        assert!(overlays(&state, hex, OverlayKind::Rampaging).is_empty());
        assert_eq!(overlays(&conquered, hex, OverlayKind::Flag).len(), 1);
    }
}

// Interface, Plateau de jeu : à plusieurs, le drapeau de chaque moitié est celui du Seigneur de la cité.
#[test]
fn both_halves_fly_the_flag_of_their_leader() {
    let state = apply(
        cooperatif::megapolis_cooperation(BELOW_RIGHT),
        &Event::CityConquered {
            hex: CITY,
            leader: SAM,
        },
    );
    let (seen, legal) = (view(&state, LEA), legal_actions(&state, LEA));
    let others = board_players(&seen, &french());
    let hero = others
        .iter()
        .find(|other| other.player == SAM)
        .expect("Sam")
        .hero;
    assert_ne!(Some(hero), seen.hero);
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
    let camera = BoardCamera {
        center: hex_center(CITY),
        zoom: 40.0,
    };
    let screen = board_screen(
        &BoardInput {
            others: &others,
            ..support::board_input(&seen, &legal, camera, area, None)
        },
        &french(),
    );
    for hex in HALVES {
        let flags: Vec<_> = screen
            .overlays
            .iter()
            .filter(|overlay| overlay.hex == hex && overlay.kind == OverlayKind::Flag)
            .map(|overlay| overlay.image)
            .collect();
        assert_eq!(flags, [flag_image(hero)], "{hex:?}");
    }
}

// C10, C18 : les deux moitiés sont des cibles d'assaut ; conquises, des cases ordinaires traversées.
#[test]
fn both_halves_are_assaulted_then_crossed() {
    let assaults = |state: &GameState| -> Vec<(Hex, bool, u8)> {
        board(state, SOLO, VILLAGE)
            .move_marks
            .iter()
            .filter(|mark| HALVES.contains(&mark.hex))
            .map(|mark| (mark.hex, mark.assault, mark.cost))
            .collect()
    };
    let state = done(
        &standing_megapolis(NEAR_BOTH).state(),
        basic(card(March, 1)),
    );
    let mut marks = assaults(&state);
    marks.sort();
    assert_eq!(marks, [(CITY, true, 2), (RIGHT_HALF, true, 2)]);

    let marching = |figure| {
        let state = led_megapolis(TileId::Core(6), BasicColor::Green, figure, Vec::new());
        let state = done(&state, basic(card(March, 1)));
        done(&state, basic(card(March, 2)))
    };
    let state = marching(NEAR_RIGHT);
    let mut marks = assaults(&state);
    marks.sort();
    assert_eq!(marks, [(CITY, false, 4), (RIGHT_HALF, false, 2)]);
    // Conquise, la moitié droite est sécurisée, même sur un lac imprimé.
    let unsafe_space = french().text("board.hover.unsafe_space");
    let lines = board(&state, SOLO, RIGHT_HALF).hover_lines;
    assert!(!lines.contains(&unsafe_space), "{lines:?}");
}

// --- Infobulle (C31) ---

// C31 — MKUE p. 18 : une grande cité, une infobulle : tous les défenseurs, les bonus des deux.
#[test]
fn megapolis_tooltip_is_the_same_on_both_spaces() {
    let catalog = french();
    let revealed = standing_megapolis(VILLAGE);
    let hidden = City {
        face_up: false,
        ..revealed.clone()
    };
    let common = [
        "Mégapole (Cité bleue + Cité verte), niveau 9",
        "Bonus des défenseurs : attaque de glace ou de feu +2, de feu glacé +1",
        "Bonus des défenseurs : [[poison]]toxique si leur attaque est physique",
        "On y achète des sorts : 7 [[influence]]Influence et un mana",
        "On y achète des actions avancées : 6 [[influence]]Influence",
        "Finir le tour ici ou à côté : limite de main +1, +2 pour le Seigneur",
    ];
    let lines = tooltip(&hidden.state());
    assert_eq!(lines[0], common[0]);
    assert_lines(&lines, &common);
    let groups = ["violet", "violet", "white", "grey", "brown", "white"];
    let groups = groups.map(|color| catalog.text(&format!("enemy.color.{color}")));
    assert_lines(
        &lines,
        &[&format!("Défenseurs face cachée : {}", groups.join(", "))],
    );

    let lines = tooltip(&revealed.state());
    assert_lines(&lines, &common);
    let garrison: Vec<EnemyToken> = [blue_defenders(), green_defenders()].concat();
    let names = arcanum_ui::token_names(garrison, &catalog);
    assert_lines(&lines, &[&format!("Défenseurs : {names}")]);

    // L'assaut par l'une ou l'autre moitié : la fortification de toute la garnison.
    let next = done(
        &City {
            figure: NEAR_BOTH,
            ..revealed
        }
        .state(),
        basic(card(March, 1)),
    );
    assert_lines(
        &tooltip(&next),
        &[
            "⚔ Assaut : Réputation −1, combat obligatoire",
            "Défenseur [[fortified]]fortifié : siège seulement à distance",
            "Défenseur doublement [[fortified]]fortifié : aucun tir à distance",
        ],
    );

    let lines = tooltip(&led_megapolis(
        TileId::Core(6),
        BasicColor::Green,
        VILLAGE,
        Vec::new(),
    ));
    assert_lines(
        &lines,
        &[
            common[0],
            common[3],
            common[4],
            common[5],
            "Vos Boucliers : 4",
            "Conquise : vous en êtes le Seigneur",
        ],
    );
    assert!(!lines.iter().any(|line| line.contains("défenseurs")));
}

// --- Le nom (C32) ---

// C32 — le fait du tour, l'interaction et les lieux de recrutement disent « Mégapole ».
#[test]
fn screen_names_the_megapolis() {
    let foresters = UnitCard::new(Unit::Foresters, 1);
    for figure in HALVES {
        let offer = unit_events(&[], &[foresters]);
        let state = led_megapolis(TileId::Core(5), BasicColor::White, figure, offer);
        let screen = screen_of(&state, SOLO);
        assert!(
            screen.turn_facts.contains(&"Mégapole conquise".to_string()),
            "{:?}",
            screen.turn_facts
        );
        for hex in HALVES {
            let place = screen.recruit_places.iter().find(|place| place.hex == hex);
            assert_eq!(
                place.expect("lieu de recrutement").title,
                "Recrutement : Mégapole"
            );
        }
        let menu = screen_of(&done(&state, Action::Interact), SOLO).site_menu;
        assert_eq!(menu.expect("menu du site").title, "Interaction : Mégapole");
    }
}

// Règles, « la cité » vaut pour les deux cases — spec #355, C13 : pendant l'interaction, le menu dit déjà
// tout, aucune des deux moitiés ne garde sa pastille.
#[test]
fn interaction_hides_the_recruit_marks_of_both_halves() {
    for figure in HALVES {
        let state = led_megapolis(TileId::Core(5), BasicColor::White, figure, Vec::new());
        let marked = |state: &GameState| -> Vec<Hex> {
            let places = screen_of(state, SOLO).recruit_places;
            places.iter().map(|place| place.hex).collect()
        };
        let before = marked(&state);
        assert!(HALVES.iter().all(|hex| before.contains(hex)));
        // Les autres lieux gardent la leur.
        let others: Vec<Hex> = before
            .into_iter()
            .filter(|hex| !HALVES.contains(hex))
            .collect();
        assert!(!others.is_empty());
        assert_eq!(
            marked(&done(&state, Action::Interact)),
            others,
            "{figure:?}"
        );
    }
}

// C32 — MKUE p. 13 : l'assaut coopératif : bouton, fenêtre, invitation et panneau.
#[test]
fn cooperative_assault_names_the_megapolis() {
    let state = cooperatif::megapolis_cooperation(BELOW_RIGHT);
    let mode = proposing_cooperative_assault(&view(&state, LEA), CITY).expect("offre");
    let window = screen_in(&state, LEA, &mode)
        .cooperative_proposal
        .expect("fenêtre de proposition");
    assert_eq!(window.title, "Assaut coopératif : Mégapole, niveau 8");

    let state = cooperatif::act(&state, cooperatif::propose(&[(LEA, 3), (SAM, 3)]));
    let banner = screen_of(&state, SAM).cooperative.expect("invitation");
    assert_eq!(
        banner.lines[0],
        "Léa propose un assaut coopératif de : Mégapole, niveau 8."
    );
    let state = cooperatif::act(&state, cooperatif::ACCEPT);
    let panel = screen_of(&state, LEA).cooperative_panel.expect("panneau");
    assert_eq!(panel.title, "Assaut coopératif : Mégapole");

    // Deux cités à portée : le bouton de chacune la nomme.
    let two = apply(
        cooperatif::two_cities(),
        &Event::MegapolisPlaced {
            city: CITY,
            hex: RIGHT_HALF,
            color: BasicColor::Green,
            level: 4,
        },
    );
    let banner = screen_of(&two, LEA).cooperative.expect("bandeau");
    let labels: Vec<&str> = banner.buttons.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Proposer un assaut coopératif : Mégapole",
            "Proposer un assaut coopératif : Cité rouge"
        ]
    );
}

// Interface — MKUE p. 13, 6 : on entre par la moitié voisine de sa case ; les deux si elle touche les deux.
#[test]
fn cooperative_entry_shows_the_adjacent_halves() {
    let marked = |state: &GameState, player| -> Vec<Hex> {
        let mut hexes: Vec<Hex> = board(state, player, VILLAGE)
            .move_marks
            .iter()
            .map(|mark| mark.hex)
            .collect();
        hexes.sort();
        hexes
    };
    for (figure, halves) in [
        (NEAR_CITY, vec![CITY]),
        (BELOW_RIGHT, vec![RIGHT_HALF]),
        (NEAR_BOTH, vec![CITY, RIGHT_HALF]),
    ] {
        // Sam voisin de la seule moitié droite, hors du chemin de Léa.
        let state = cooperatif::megapolis_cooperation(NEAR_RIGHT);
        let state = cooperatif::placed(&state, LEA, figure);
        let state = cooperatif::act(&state, cooperatif::propose(&[(LEA, 3), (SAM, 3)]));
        let state = cooperatif::act(&state, cooperatif::ACCEPT);
        assert_eq!(marked(&state, LEA), halves, "{figure:?}");
        // Entrée dans sa moitié, elle n'est plus attendue.
        for half in halves {
            let inside = cooperatif::placed(&state, LEA, half);
            assert_eq!(cooperative_entry_city(&view(&inside, LEA)), None);
        }
    }
}

// --- Interaction (C33) ---

// C33 — MKUE p. 18 ; p. 8, 4.e : les achats des deux couleurs, chacun une fois, des deux cases.
#[test]
fn megapolis_interaction_shows_both_purchases() {
    let artifacts: Vec<CardId> = Artifact::ALL.map(artifact).to_vec();
    let actions = [advanced(AdvancedAction::IceShield)];
    for figure in HALVES {
        let mut extra = deal(CommonDeck::Artifacts, Offer::Spells, &artifacts, 0);
        extra.extend(deal(
            CommonDeck::AdvancedActions,
            Offer::AdvancedActions,
            &actions,
            1,
        ));
        let state = led_megapolis(TileId::Core(5), BasicColor::Red, figure, extra);
        let screen = screen_of(&done(&state, Action::Interact), SOLO);
        let labels: Vec<&str> = screen.purchases.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Acheter : Bouclier de glace (6)",
                "Acheter la carte du dessus de la pioche d'actions avancées (6)",
                "Acheter un artefact (12)",
            ]
        );
    }

    // Bleue à droite : les sorts aussi.
    let fireball = CardId::new(DeedCard::Spell(Spell::Fireball), 1);
    let state = led_megapolis(
        TileId::Core(7),
        BasicColor::Blue,
        CITY,
        spell_offer(&[fireball]),
    );
    let screen = screen_of(&done(&state, Action::Interact), SOLO);
    assert_eq!(screen.purchases.len(), 2);
    assert_eq!(
        screen.purchases[0].label,
        "Ajouter une unité d'élite à l'offre (2)"
    );
}

// --- Combat ---

// Interface, Combat : les deux bonus se lisent sur chaque défenseur (C12).
#[test]
fn combat_shows_both_abilities() {
    let gargoyle = token(Enemy::Gargoyle, 1);
    let decor = City {
        tile: TileId::Core(8),
        defenders: vec![gargoyle],
        ..standing_megapolis(NEAR_BOTH)
    };
    let state = done(&decor.state(), basic(card(March, 1)));
    let state = done(&state, Action::MoveHero { to: RIGHT_HALF });
    let state = done(&state, Action::StartCombat);
    let screen = combat_screen(
        &view(&state, SOLO),
        &legal_actions(&state, SOLO),
        &CombatChoice::default(),
        arcanum_core::UndoStatus::Possible,
        &french(),
    )
    .expect("écran de combat");
    assert_eq!(screen.enemies.len(), 4);
    let enemy = screen.enemies.iter().find(|enemy| enemy.token == gargoyle);
    let titles: Vec<&str> = enemy
        .expect("la Gargouille")
        .abilities
        .iter()
        .map(|value| value.tooltip.as_str())
        .collect();
    assert!(titles.contains(&"Brutal (cité)"), "{titles:?}");
    assert!(titles.contains(&"Toxique (cité)"), "{titles:?}");
}
