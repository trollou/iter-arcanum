//! Scénarios de la spec #98 (zone de jeu plus visible) : la miniature de chaque carte jouée, le
//! mana posé dessus, la carte au survol et le vol de la carte depuis la main.
//!
//! La zone de jeu est remplie par l'événement `CardPlayed`, comme le moteur la remplit : l'écran
//! ne lit que la vue (spec #98, Information cachée).

use arcanum_core::{
    AttackKind, BasicAction, BasicColor, CardId, CardPlay, DeedCard, Effect, Element, Event,
    GameConfig, GameState, Hero, Hex, ManaColor, ManaPayment, PlayerId, PolarSource, Scenario,
    SidewaysEffect, Spell, Tactic, TileId, TilePosition, apply, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    CARD_FLIGHT_SECONDS, CardFlight, GameScreen, MANA_MARK, PaidMana, PlayedLine, ScreenMode,
    ScreenPhase, card_flight, card_illustration, flight_progress, game_screen,
    repository_assets_dir,
};
use eframe::egui::{Rect, pos2, vec2};

const SOLO: PlayerId = PlayerId::SOLO;

use BasicAction::*;
use BasicColor::*;

fn basic(color: BasicColor) -> ManaColor {
    ManaColor::Basic(color)
}

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn card(action: BasicAction, copy: u16) -> CardId {
    CardId::new(DeedCard::Basic(action), copy)
}

fn fireball() -> CardId {
    CardId::new(DeedCard::Spell(Spell::Fireball), 1)
}

/// Partie de `hero` dont la main est `hand`, avec la Source `dice`.
fn state_of(hero: Hero, hand: &[CardId], dice: &[ManaColor]) -> GameState {
    let mut events = vec![
        Event::GameStarted {
            config: GameConfig {
                seed: 0,
                scenario: Scenario::sandbox(),
                heroes: vec![hero],
                dummy_hero: Default::default(),
                player_names: Vec::new(),
                seats: Vec::new(),
            },
        },
        Event::TilePlaced {
            tile: TileId::StartingA,
            position: TilePosition::ORIGIN,
        },
        Event::DeckShuffled {
            player: SOLO,
            order: hand.to_vec(),
        },
    ];
    events.extend(
        hand.iter()
            .map(|&card| Event::CardDrawn { player: SOLO, card }),
    );
    events.push(Event::HeroFigurePlaced {
        player: SOLO,
        hex: Hex::ORIGIN,
    });
    events.push(Event::SourceRolled {
        dice: dice.to_vec(),
    });
    events.iter().fold(GameState::default(), apply)
}

fn state_with(hand: &[CardId], dice: &[ManaColor]) -> GameState {
    state_of(Hero::Tovak, hand, dice)
}

/// La carte jouée ainsi, comme le moteur la pose dans la zone de jeu.
fn played(state: GameState, card: CardId, play: CardPlay, effect: Effect) -> GameState {
    apply(
        state,
        &Event::CardPlayed {
            player: SOLO,
            card,
            play,
            effect,
        },
    )
}

fn strong(mana: ManaPayment) -> CardPlay {
    CardPlay::Strong {
        option: 0,
        discard: None,
        mana,
        set_dice: [None, None],
        with: None,
        extra_mana: None,
        gain: None,
    }
}

fn basic_play(option: u8, mana: Option<ManaPayment>) -> CardPlay {
    CardPlay::Basic {
        option,
        discard: None,
        mana,
        with: None,
        gain: None,
        die: None,
    }
}

fn attack(amount: u8) -> Effect {
    Effect::Attack {
        amount,
        element: Element::Physical,
        kind: AttackKind::Melee,
    }
}

fn screen_of(state: &GameState, catalog: &Catalog) -> GameScreen {
    let legal = legal_actions(state, SOLO);
    game_screen(
        &view(state, SOLO),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        &ScreenMode::Normal,
        catalog,
    )
}

fn lines(state: &GameState) -> Vec<PlayedLine> {
    screen_of(state, &french()).play_area
}

// Spec #98 C1 — MKUE p. 4, 2 : la carte jouée va dans la zone de jeu.
#[test]
fn played_line_carries_card_and_illustration() {
    let march = card(March, 1);
    let state = played(
        state_with(&[march], &[basic(Green)]),
        march,
        basic_play(0, None),
        Effect::Move(2),
    );
    let line = &lines(&state)[0];
    assert_eq!(line.card, march);
    assert_eq!(line.illustration, card_illustration(DeedCard::Basic(March)));
    assert!(!line.strong);
    assert_eq!(line.sideways, None);
    assert!(line.mana.is_empty());
    assert_eq!(line.text, "Marche : Mouvement 2");
}

// Spec #98 C2 — MKUE p. 5, 1.a : le dé pris pour renforcer, posé sur la carte.
#[test]
fn strong_with_die_puts_die_on_card() {
    let march = card(March, 1);
    let state = played(
        state_with(&[march], &[basic(Green), basic(Red)]),
        march,
        strong(ManaPayment::Die(0)),
        Effect::Move(4),
    );
    let line = &lines(&state)[0];
    assert_eq!(line.mana, [(PaidMana::Die, basic(Green))]);
    assert!(line.strong);
    assert_eq!(line.text, "Marche (renforcée avec \u{FFFC}) : Mouvement 4");
}

// Spec #98 C3 — MKUE p. 5, 1.b : le dé or garde sa face.
#[test]
fn gold_die_keeps_its_face() {
    let march = card(March, 1);
    let state = played(
        state_with(&[march], &[ManaColor::Gold, basic(Red)]),
        march,
        strong(ManaPayment::Die(0)),
        Effect::Move(4),
    );
    assert_eq!(lines(&state)[0].mana, [(PaidMana::Die, ManaColor::Gold)]);
}

// Spec #98 C4 — MKUE p. 5, 1.a : le cristal dépensé, montré sur la carte.
#[test]
fn strong_with_crystal_puts_crystal_on_card() {
    let rage = card(Rage, 1);
    let state = played(
        state_with(&[rage], &[basic(Green)]),
        rage,
        strong(ManaPayment::Crystal),
        attack(4),
    );
    assert_eq!(lines(&state)[0].mana, [(PaidMana::Crystal, basic(Red))]);
}

// Spec #98 C5 — MKUE p. 5, 1.a : le jeton de Concentration posé sur la carte qu'il renforce.
#[test]
fn strong_with_token_puts_token_on_card() {
    let (concentration, rage) = (card(Concentration, 1), card(Rage, 1));
    let state = played(
        state_with(&[concentration, rage], &[basic(Green)]),
        concentration,
        basic_play(2, None),
        Effect::GainToken(Red),
    );
    let state = played(state, rage, strong(ManaPayment::Token), attack(4));
    let lines = lines(&state);
    assert!(lines[0].mana.is_empty());
    assert_eq!(lines[1].mana, [(PaidMana::Token, basic(Red))]);
}

// Spec #473, C5 : une seule forme de ligne ; le repère laisse la place à l'icône du mana, dont
// `mana` dit la sorte et la couleur.
#[test]
fn strong_line_leaves_room_for_the_mana_icon() {
    let march = card(March, 1);
    let start = || state_with(&[march], &[basic(Green), basic(Red)]);
    let with_token = apply(
        start(),
        &Event::ManaTokenGained {
            player: SOLO,
            color: basic(Green),
        },
    );
    for (state, payment, kind) in [
        (start(), ManaPayment::Die(0), PaidMana::Die),
        (start(), ManaPayment::Crystal, PaidMana::Crystal),
        (with_token, ManaPayment::Token, PaidMana::Token),
    ] {
        let state = played(state, march, strong(payment), Effect::Move(4));
        let line = &lines(&state)[0];
        assert_eq!(
            line.text,
            format!("Marche (renforcée avec {MANA_MARK}) : Mouvement 4")
        );
        assert_eq!(line.mana, [(kind, basic(Green))]);
    }
}

// Spec #98 C6 — MKUE p. 5, 2.b : un sort renforcé, sa couleur puis le noir.
#[test]
fn spell_shows_its_color_then_black() {
    let state = played(
        state_with(&[fireball()], &[basic(Green)]),
        fireball(),
        CardPlay::Cast {
            option: 0,
            mana: ManaPayment::Crystal,
            black: Some(ManaPayment::Token),
            extra_mana: None,
            enemy: None,
            from_offer: false,
            targets: Default::default(),
        },
        attack(8),
    );
    let line = &lines(&state)[0];
    assert_eq!(
        line.mana,
        [
            (PaidMana::Crystal, basic(Red)),
            (PaidMana::Token, ManaColor::Black)
        ]
    );
    assert!(line.strong);
}

// Spec #98 C7 — MKUE p. 4, 6 : l'option de base payante montre son mana.
#[test]
fn paid_basic_option_shows_its_mana() {
    let crystallize = card(Crystallize, 1);
    let state = played(
        state_with(&[crystallize], &[basic(Red)]),
        crystallize,
        basic_play(0, Some(ManaPayment::Die(0))),
        Effect::PayForCrystal(Red),
    );
    let line = &lines(&state)[0];
    assert_eq!(line.mana, [(PaidMana::Die, basic(Red))]);
    assert!(!line.strong);
    // Payée d'un cristal, la couleur de l'option.
    let state = played(
        state_with(&[crystallize], &[basic(Green)]),
        crystallize,
        basic_play(0, Some(ManaPayment::Crystal)),
        Effect::PayForCrystal(Red),
    );
    assert_eq!(lines(&state)[0].mana, [(PaidMana::Crystal, basic(Red))]);
}

// Spec #98 C8 — MKUE p. 4, 3.e : la carte de côté, l'icône de l'effet obtenu.
#[test]
fn sideways_card_shows_its_effect() {
    let promise = card(Promise, 1);
    let state = played(
        state_with(&[promise], &[basic(Green)]),
        promise,
        CardPlay::Sideways(SidewaysEffect::Move),
        Effect::Move(1),
    );
    let line = &lines(&state)[0];
    assert_eq!(line.sideways, Some(SidewaysEffect::Move));
    assert!(line.mana.is_empty());
    assert!(!line.strong);
}

// Spec #98 C9 — la carte entière au survol, celle des fenêtres Offres.
#[test]
fn hovered_card_is_the_whole_card() {
    let march = card(March, 1);
    let state = played(
        state_with(&[march], &[basic(Green)]),
        march,
        basic_play(0, None),
        Effect::Move(2),
    );
    let whole = &lines(&state)[0].card_view;
    assert_eq!(whole.name, "Marche");
    assert_eq!(whole.color, Some(Green));
    assert_eq!(
        whole.illustration,
        card_illustration(DeedCard::Basic(March))
    );
    assert_eq!(whole.lines.len(), 2);
    assert!(whole.lines[0].contains("Mouvement 2"), "{:?}", whole.lines);
    assert!(whole.lines[1].contains("Mouvement 4"), "{:?}", whole.lines);
    assert_eq!(whole.take, None);
}

// Spec #98 C13 — le dé volé (spec 060), sa face lue sur la tactique.
#[test]
fn stolen_die_is_put_on_card() {
    let stamina = card(Stamina, 1);
    let state = state_with(&[stamina], &[basic(Green), basic(Blue)]);
    let state = apply(
        state,
        &Event::TacticChosen {
            player: SOLO,
            tactic: Tactic::ManaSteal,
        },
    );
    let state = apply(
        state,
        &Event::DieStolen {
            player: SOLO,
            die: 1,
        },
    );
    let state = played(
        state,
        stamina,
        strong(ManaPayment::StolenDie),
        Effect::Move(4),
    );
    assert_eq!(lines(&state)[0].mana, [(PaidMana::Die, basic(Blue))]);
}

// Spec #98 C14 — Invocation (spec 058) : le jeton de la couleur payée.
#[test]
fn invocation_puts_token_on_card() {
    let rage = card(Rage, 1);
    let wound = CardId::new(DeedCard::Wound, 1);
    let state = played(
        state_of(Hero::Arythea, &[rage, wound], &[basic(Green)]),
        rage,
        strong(ManaPayment::Invocation(wound)),
        attack(4),
    );
    assert_eq!(lines(&state)[0].mana, [(PaidMana::Token, basic(Red))]);
}

// Spec #98 C15 — Polarisation (spec 058) : le mana d'origine, pas la couleur payée.
#[test]
fn polarized_mana_shows_its_origin() {
    let rage = card(Rage, 1);
    let state = played(
        state_of(Hero::Arythea, &[rage], &[basic(Green)]),
        rage,
        strong(ManaPayment::Polarized {
            from: basic(Blue),
            source: PolarSource::Crystal,
        }),
        attack(4),
    );
    assert_eq!(lines(&state)[0].mana, [(PaidMana::Crystal, basic(Blue))]);
}

// Spec #98 L4 — le mana illimité d'un anneau : rien n'est dépensé, aucune pastille.
#[test]
fn endless_mana_puts_nothing_on_card() {
    let rage = card(Rage, 1);
    let state = played(
        state_with(&[rage], &[basic(Green)]),
        rage,
        strong(ManaPayment::Endless(basic(Red))),
        attack(4),
    );
    let line = &lines(&state)[0];
    assert!(line.mana.is_empty());
    assert!(line.strong);
}

// Spec #473, C6 : sans mana de la Source, de l'inventaire ou de la zone de jeu, la ligne ne laisse
// pas de place à une icône.
#[test]
fn line_without_spent_mana_has_no_mark() {
    let rage = card(Rage, 1);
    let wound = CardId::new(DeedCard::Wound, 1);
    for mana in [
        ManaPayment::Endless(basic(Red)),
        ManaPayment::Invocation(wound),
        ManaPayment::Polarized {
            from: basic(Blue),
            source: PolarSource::Crystal,
        },
        ManaPayment::StolenDie,
    ] {
        let state = played(
            state_of(Hero::Arythea, &[rage, wound], &[basic(Green)]),
            rage,
            strong(mana),
            attack(4),
        );
        assert_eq!(lines(&state)[0].text, "Rage : Attaque 4", "{mana:?}");
    }
}

fn hand_rect(x: f32) -> Rect {
    Rect::from_min_size(pos2(x, 600.0), vec2(120.0, 160.0))
}

// Spec #98 C10 — le vol part de la place de la carte dans la main, 0,35 s, ralenti à l'arrivée.
#[test]
fn flight_goes_from_hand_to_play_area() {
    let (march, rage) = (card(March, 1), card(Rage, 1));
    let hand = [(rage, hand_rect(0.0)), (march, hand_rect(130.0))];
    let flight = card_flight(&[rage], &[rage, march], &hand, true, 10.0).expect("le vol");
    assert_eq!(
        flight,
        CardFlight {
            card: march,
            from: hand_rect(130.0),
            start: 10.0,
        }
    );
    // Rien de neuf dans la zone de jeu : pas de vol.
    assert_eq!(card_flight(&[rage], &[rage], &hand, true, 10.0), None);

    assert_eq!(flight_progress(&flight, 10.0, 1.0), Some(0.0));
    let half = flight_progress(&flight, 10.0 + CARD_FLIGHT_SECONDS / 2.0, 1.0).expect("en vol");
    assert!(half > 0.5, "ralenti à l'arrivée : {half}");
    assert_eq!(
        flight_progress(&flight, 10.0 + CARD_FLIGHT_SECONDS, 1.0),
        None
    );
    // ARCANUM_ANIMATION_SCALE : dix fois plus lent.
    assert!(flight_progress(&flight, 10.0 + CARD_FLIGHT_SECONDS, 10.0).is_some());
}

// Spec #98 C11 — spec #5 : « Animations » décochée, la miniature est posée tout de suite.
#[test]
fn no_flight_without_animations() {
    let march = card(March, 1);
    let hand = [(march, hand_rect(0.0))];
    assert_eq!(card_flight(&[], &[march], &hand, false, 0.0), None);
}

// Spec #98 C12 — une carte qui ne vient pas de la main ne vole pas (sort lancé depuis l'offre,
// répétition d'Effet maximum, qui n'ajoute pas de ligne).
#[test]
fn card_not_from_hand_does_not_fly() {
    let march = card(March, 1);
    let hand = [(card(Rage, 1), hand_rect(0.0))];
    assert_eq!(card_flight(&[], &[fireball()], &hand, true, 0.0), None);
    assert_eq!(
        card_flight(&[march], &[march], &[(march, hand_rect(0.0))], true, 0.0),
        None
    );
}

// Spec #98 L2 — spec 024 : la carte reprise en main revole quand on la rejoue.
#[test]
fn undo_then_replay_flies_again() {
    let march = card(March, 1);
    let hand = [(march, hand_rect(0.0))];
    assert_eq!(card_flight(&[march], &[], &[], true, 1.0), None);
    let again = card_flight(&[], &[march], &hand, true, 2.0).expect("le vol");
    assert_eq!(again.card, march);
}
