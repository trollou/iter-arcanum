//! Issue #422, P5 : ce que la situation et la carte disent d'une vue.

use std::path::Path;

use arcanum_cli::screen::{event, map, situation};
use arcanum_core::{CardId, CombatPhase, DeedCard, Hex, PlayerEvent, PlayerId, PlayerView, view};
use arcanum_persistance::load;

/// La vue de la partie préparée `name`.
fn prepared(name: &str) -> PlayerView {
    let parties = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/parties");
    let game = load(&parties.join(format!("{name}.json"))).unwrap();
    view(game.resume(Vec::new()).unwrap().state(), PlayerId(0))
}

/// La ligne de `lines` qui commence par `start`.
fn line<'a>(lines: &'a [String], start: &str) -> &'a str {
    lines
        .iter()
        .find(|line| line.starts_with(start))
        .unwrap_or_else(|| panic!("{start} : {lines:?}"))
}

#[test]
fn units_tell_whether_they_can_act() {
    let mut view = prepared("explications-combat");
    assert_eq!(line(&situation(&view), "UNITS"), "UNITS Peasants#1");
    view.units[0].ready = false;
    view.units[0].wounds = 1;
    view.units[0].banner = Some(CardId::new(DeedCard::Wound, 1));
    assert_eq!(
        line(&situation(&view), "UNITS"),
        "UNITS Peasants#1 spent wounds 1 with Wound"
    );
}

#[test]
fn a_combat_tells_the_state_of_each_enemy() {
    let mut view = prepared("explications-combat");
    let combat = view.combat.as_mut().unwrap();
    let token = combat.enemies[0].token;
    combat.phase = CombatPhase::AssignDamage;
    combat.assigning = Some((token, 4));
    combat.enemies[0].blocked = true;
    combat.enemies[0].summoned = Some(token);
    let lines = situation(&view);
    assert_eq!(line(&lines, "COMBAT"), "COMBAT AssignDamage");
    assert_eq!(
        line(&lines, "  Prowlers"),
        "  Prowlers#1[armor 3 attack Physical(4) fame 2] blocked \
         summoned Prowlers#1[armor 3 attack Physical(4) fame 2]"
    );
    assert_eq!(
        line(&lines, "  4 damage"),
        "  4 damage to assign from Prowlers#1"
    );
    view.combat.as_mut().unwrap().enemies[0].defeated = true;
    assert!(line(&situation(&view), "  Prowlers").contains("DEFEATED"));
}

#[test]
fn the_map_places_the_hero_enemies_and_shields() {
    let mut view = prepared("explications-combat");
    view.shields.insert(Hex::new(1, -3), PlayerId(0));
    let lines = map(&view);
    let row = |start: &str| line(&lines, start).to_string();
    assert!(row("0,-3").contains("1,-3foGlade* "), "{lines:?}");
    // 3,-3 a un ennemi errant visible ; le héros est en 2,-2.
    assert!(row("0,-3").contains("3,-3hi! "), "{lines:?}");
    assert!(row("        0,-2").contains("2,-2pl@"), "{lines:?}");
}

#[test]
fn the_map_shows_only_the_color_of_face_down_defenders() {
    let view = prepared("forteresse");
    let lines = map(&view);
    assert!(lines.contains(&"  2,-6 face down [Violet]".to_string()));
    let row = lines.iter().find(|line| line.contains(" 2,-6")).unwrap();
    assert!(row.contains("Tower!"), "{row}");
}

#[test]
fn a_long_event_is_cut() {
    let discarded = PlayerEvent::BannersReclaimed {
        player: PlayerId(0),
        banners: vec![CardId::new(DeedCard::Wound, 0); 100],
    };
    let text = event(&discarded).unwrap();
    assert!(text.ends_with('…'), "{text}");
    assert_eq!(text.chars().count(), 241);
}

#[test]
fn an_event_says_only_what_is_new() {
    let card = CardId::new(DeedCard::Wound, 0);
    let discarded = PlayerEvent::CardDiscarded {
        player: PlayerId(0),
        card,
    };
    assert_eq!(event(&discarded), Some("CardDiscarded(Wound)".into()));
    let moved = PlayerEvent::HeroMoved {
        player: PlayerId(0),
        from: Hex::ORIGIN,
        to: Hex::new(1, 0),
        cost: 2,
    };
    assert_eq!(event(&moved), None);
}
