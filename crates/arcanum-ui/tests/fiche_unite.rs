//! Issue #417 : la fiche d'unité en icônes, et le choix des deux jetons des Mages d'Altem.

use arcanum_core::{
    Action, BasicColor, Effect, Element, Event, EventLog, GameRunner, GameState, ManaColor,
    RecruitSite, RngPositions, Unit, UnitCard, apply, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    Command, EffectFace, GameScreen, GameSession, Icon, ImageId, ScreenMode, ScreenPhase, Shortcut,
    TokenPicker, UnitChip, UnitFace, UnitRow, game_screen, human_player, repository_assets_dir,
};

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn screen_in(state: &GameState, mode: &ScreenMode) -> GameScreen {
    let legal = legal_actions(state, SOLO);
    game_screen(
        &view(state, SOLO),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        mode,
        &french(),
    )
}

fn owning(unit: Unit) -> GameState {
    Units {
        level: 9,
        owned: vec![UnitCard::new(unit, 1)],
        ..Units::default()
    }
    .state()
}

fn face(unit: Unit) -> UnitFace {
    let screen = screen_in(&owning(unit), &ScreenMode::Normal);
    let info = &screen.units.units[0].info;
    assert!(info.lines.is_empty(), "{:?}", info.lines);
    *info.unit.clone().expect("fiche d'unité")
}

/// Les points des chips d'une ligne : (icône, valeur).
fn points(row: &UnitRow) -> Vec<(Icon, String)> {
    row.chips
        .iter()
        .filter_map(|chip| match chip {
            UnitChip::Effect {
                face: EffectFace::Icon(value),
                ..
            } => Some((value.icon, value.value.clone())),
            _ => None,
        })
        .collect()
}

fn attack_and_block(element: Element, points: u8) -> Vec<(Icon, String)> {
    let kind = arcanum_core::AttackKind::Melee;
    vec![
        (Icon::Attack { kind, element }, points.to_string()),
        (Icon::Block(element), points.to_string()),
    ]
}

const BLUE: ManaColor = ManaColor::Basic(BasicColor::Blue);
const RED: ManaColor = ManaColor::Basic(BasicColor::Red);

#[test]
fn unit_face_shows_values_as_icons() {
    let face = face(Unit::UtemSwordsmen);
    assert!(!face.elite);
    assert_eq!(face.rank, "Régulière");
    assert_eq!(face.level, "II");
    assert_eq!(face.cost.value, "6");
    assert_eq!(face.armor.value, "4");
    assert!(face.resistances.is_empty());
    assert_eq!(
        face.sites,
        [(ImageId::new("site", "keep"), "Forteresse".to_owned())]
    );
    assert_eq!(face.rows.len(), 2);
    assert_eq!(
        points(&face.rows[0]),
        attack_and_block(Element::Physical, 3)
    );
    assert_eq!(
        points(&face.rows[1]),
        attack_and_block(Element::Physical, 6)
    );
    assert!(!face.rows[0].wounding);
    assert!(face.rows[1].wounding);
    assert!(face.rows.iter().all(|row| row.text.is_none()));
    assert_eq!(
        face.rows[1].tooltip,
        "Attaque ou Parade 6, l'unité est blessée"
    );
}

#[test]
fn priced_rows_group_the_options_that_cost_the_same() {
    let face = face(Unit::AltemMages);
    assert!(face.elite);
    assert_eq!(face.rank, "Élite");
    assert_eq!(face.resistances.len(), 2);
    let rows = &face.rows;
    assert_eq!(rows.len(), 5, "{rows:#?}");
    assert_eq!(rows[0].chips, [UnitChip::AnyTokens(2)]);
    assert_eq!(rows[0].text.as_deref(), Some("2 jetons au choix"));
    assert!(rows[1].mana.is_empty());
    assert_eq!(points(&rows[1]), attack_and_block(Element::ColdFire, 5));
    // « bleu » ou « rouge » donnent le même 7 : une seule ligne.
    assert_eq!(rows[2].mana, [vec![BLUE], vec![RED]]);
    assert_eq!(points(&rows[2]), attack_and_block(Element::ColdFire, 7));
    assert_eq!(rows[3].mana, [vec![BLUE, RED]]);
    assert_eq!(points(&rows[3]), attack_and_block(Element::ColdFire, 9));
    assert_eq!(rows[4].mana, [vec![ManaColor::Black]]);
    assert!(rows[4].chips.is_empty());
    assert_eq!(
        rows[4].text.as_deref(),
        Some("Vos attaques deviennent de feu glacé, ou de siège en plus")
    );
}

#[test]
fn unit_face_writes_only_what_icons_cannot_say() {
    // Une capacité sans points : son texte, le mana en pastille et non entre parenthèses.
    let illusionists = face(Unit::Illusionists);
    assert_eq!(
        illusionists.rows[1].mana,
        [vec![ManaColor::Basic(BasicColor::White)]]
    );
    assert_eq!(
        illusionists.rows[1].text.as_deref(),
        Some("Un ennemi [[fortified]]non fortifié n'attaque pas")
    );
    assert!(matches!(
        illusionists.rows[2].chips[..],
        [UnitChip::Effect {
            face: EffectFace::Crystal { .. },
            ..
        }]
    ));
    // Bûcherons : les points en icône, le reste (les terrains) en texte.
    let foresters = face(Unit::Foresters);
    assert_eq!(points(&foresters.rows[0]), [(Icon::Move, "2".to_owned())]);
    assert!(foresters.rows[0].text.is_some());
    // Spec #27, C20 : la Parade vive garde l'icône Vif.
    let guardsmen = face(Unit::UtemGuardsmen);
    assert!(matches!(
        &guardsmen.rows[1].chips[..],
        [UnitChip::Effect {
            condition: Some(_),
            ..
        }]
    ));
    assert_eq!(
        face(Unit::Peasants).sites,
        [(ImageId::new("site", "village"), "Village".to_owned())]
    );
    let _ = RecruitSite::Village;
}

// Spec #473, C4 — MKUE p. 5, « Gain » : le cristal des Illusionnistes se garde, le jeton des
// Herboristes se perd à la fin du tour.
#[test]
fn unit_face_tells_tokens_from_crystals() {
    let gain = |unit| match face(unit).rows[2].chips[..] {
        [UnitChip::Effect { ref face, .. }] => face.clone(),
        ref chips => panic!("{chips:?}"),
    };
    assert!(matches!(
        gain(Unit::Illusionists),
        EffectFace::Crystal {
            color: BasicColor::White,
            ..
        }
    ));
    assert!(matches!(
        gain(Unit::Herbalists),
        EffectFace::Token {
            color: BasicColor::Green,
            ..
        }
    ));
}

fn picker(screen: &GameScreen) -> &TokenPicker {
    screen.units.units[0].tokens.as_ref().expect("les jetons")
}

fn pick(first: ManaColor) -> ScreenMode {
    ScreenMode::PickingToken {
        unit: UnitCard::new(Unit::AltemMages, 1),
        ability: 0,
        first,
    }
}

/// L'action légale qui gagne ces deux jetons.
fn gain(state: &GameState, first: ManaColor, second: ManaColor) -> Command {
    let printed = &Unit::AltemMages.definition().abilities[0];
    let index = legal_actions(state, SOLO)
        .iter()
        .position(|action| {
            matches!(action, Action::ActivateUnit { ability: 0, option, .. }
                if printed.options()[usize::from(*option)].effect
                    == Effect::GainTokens(first, second))
        })
        .expect("la paire de jetons est légale");
    Command::Play(index)
}

#[test]
fn two_tokens_are_picked_with_six_colors() {
    let state = owning(Unit::AltemMages);
    let screen = screen_in(&state, &ScreenMode::Normal);
    let line = &screen.units.units[0];
    // Les 21 boutons « Jetons … et … » ont disparu.
    assert!(
        line.effects
            .iter()
            .all(|button| !button.tooltip.starts_with("Jetons")),
        "{:?}",
        line.effects
    );
    let picker = picker(&screen);
    assert_eq!(picker.prompt, "2 jetons :");
    assert_eq!(picker.chosen, None);
    let colors: Vec<_> = picker.colors.iter().map(|choice| choice.color).collect();
    assert_eq!(colors, ManaColor::ALL);
    for choice in &picker.colors {
        assert_eq!(
            choice.command,
            Some(Command::PickToken {
                unit: UnitCard::new(Unit::AltemMages, 1),
                ability: 0,
                color: choice.color,
            })
        );
    }
}

#[test]
fn the_second_token_plays_the_pair_even_twice_the_same() {
    let state = owning(Unit::AltemMages);
    let screen = screen_in(&state, &pick(BLUE));
    let picker = picker(&screen);
    assert_eq!(picker.chosen, Some(BLUE));
    for choice in &picker.colors {
        // L'ordre des deux jetons est celui de `ManaColor::ALL`.
        let position = |color| ManaColor::ALL.iter().position(|&c| c == color);
        let (first, second) = if position(choice.color) < position(BLUE) {
            (choice.color, BLUE)
        } else {
            (BLUE, choice.color)
        };
        assert_eq!(choice.command, Some(gain(&state, first, second)));
    }
}

/// Une partie ouverte sur les Mages d'Altem possédés.
fn session() -> GameSession {
    let mut log = EventLog::default();
    let events = Units {
        level: 9,
        owned: vec![UnitCard::new(Unit::AltemMages, 1)],
        ..Units::default()
    }
    .events();
    for event in events {
        log.push(0, event);
    }
    let (player, human) = human_player();
    let runner = GameRunner::resume(log, RngPositions::new(), vec![Box::new(player)])
        .expect("journal valide");
    let mut session = GameSession::with_runner(runner, human);
    session.run_frame();
    session
}

fn shown(session: &GameSession) -> TokenPicker {
    picker(&session.screen(&french())).clone()
}

// De bout en bout dans la session : un jeton, retiré d'un clic ou par Échap, puis deux.
#[test]
fn the_session_picks_takes_back_and_plays_tokens() {
    let mut session = session();
    let red = shown(&session).colors[0].command.expect("le rouge");
    session.command(red);
    assert_eq!(shown(&session).chosen, Some(RED));
    session.command(Command::CancelChoice);
    assert_eq!(shown(&session).chosen, None);
    session.command(red);
    session.shortcut(Shortcut::Cancel);
    assert_eq!(shown(&session).chosen, None);
    session.command(red);
    // Deux fois le rouge.
    session.command(shown(&session).colors[0].command.expect("encore le rouge"));
    session.run_frame();
    let screen = session.screen(&french());
    assert!(picker(&screen).colors.iter().all(|c| c.command.is_none()));
    assert_eq!(screen.tokens.expect("jetons gagnés").tokens.len(), 2);
}

// Le premier jeton d'un exemplaire ne s'affiche pas sur l'autre.
#[test]
fn a_picked_token_belongs_to_its_unit() {
    let state = Units {
        level: 9,
        owned: vec![
            UnitCard::new(Unit::AltemMages, 1),
            UnitCard::new(Unit::AltemMages, 2),
        ],
        ..Units::default()
    }
    .state();
    let screen = screen_in(&state, &pick(RED));
    let chosen: Vec<_> = screen
        .units
        .units
        .iter()
        .map(|line| line.tokens.as_ref().and_then(|picker| picker.chosen))
        .collect();
    assert_eq!(chosen, [Some(RED), None]);
}

// Le premier jeton choisi ne change rien d'autre à l'écran.
#[test]
fn picking_a_token_keeps_the_rest_of_the_screen() {
    let state = owning(Unit::AltemMages);
    let normal = screen_in(&state, &ScreenMode::Normal);
    let picking = screen_in(&state, &pick(RED));
    assert_eq!(picking.hand, normal.hand);
    assert_eq!(
        picking.units.units[0].effects,
        normal.units.units[0].effects
    );
    // Au village, ce que seul le mode normal montre.
    assert!(normal.interact.is_some());
    assert_eq!(picking.interact, normal.interact);
}

#[test]
fn spent_mages_cannot_pick_tokens() {
    let mages = UnitCard::new(Unit::AltemMages, 1);
    let state = apply(
        owning(Unit::AltemMages),
        &Event::UnitActivated {
            enemy: None,
            player: SOLO,
            unit: mages,
            ability: 0,
            option: 0,
            effect: Effect::Move(0),
        },
    );
    for mode in [ScreenMode::Normal, pick(RED)] {
        let screen = screen_in(&state, &mode);
        let picker = picker(&screen);
        assert_eq!(picker.chosen, None, "{mode:?}");
        assert!(picker.colors.iter().all(|choice| choice.command.is_none()));
    }
}
