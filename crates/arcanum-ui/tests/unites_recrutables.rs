//! Spec #355 : les unités recrutables d'un lieu, vues de loin. Pastilles du plateau et liste de
//! consultation ; les lieux et leurs unités sont testés dans arcanum-core (`unites.rs`). Les
//! parties préparées viennent de `scripts/parties/`.

use std::path::Path;
use std::time::{Duration, Instant};

use arcanum_core::{
    Action, BasicAction, BasicColor, DeedCard, Event, GameState, Hex, PlayerId, Skill, Spell,
    TimeOfDay, Unit, UnitCard, apply, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    BoardCamera, BoardInput, BoardScreen, CastChoice, CastPicks, Command, GameScreen, GameSession,
    IconValue, RecruitMark, RecruitPlace, ScreenMode, ScreenPhase, Shortcut, SkillChoice,
    board_screen, game_screen, hex_center, repository_assets_dir,
};
use eframe::egui::{Pos2, Rect, pos2, vec2};

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::{
    CITY, MONASTERY, Monastery, ORCS_2, PLAIN_SW, PLAIN_W, SOLO, Sandbox, Units, VILLAGE, basic,
    card, challenge, conquered_city, option, prowlers, state_of, unit_events,
};

mod support;
use support::{board_input, play, session_of};

// --- Outils ---

/// Le village de la campagne 2 (`docs/reference/bac-a-sable.md`).
const OTHER_VILLAGE: Hex = Hex::new(4, -2);

fn catalog(language: &str) -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language(language.into()),
    )
    .expect("libellés du dépôt")
}

fn french() -> Catalog {
    catalog("fr")
}

fn unit(unit: Unit) -> UnitCard {
    UnitCard::new(unit, 1)
}

/// Le village et le monastère de la campagne 5 (qui donne une action avancée à l'offre d'unités),
/// la figurine sur `figure`.
fn two_places(figure: Hex, offer: &[UnitCard]) -> Vec<Event> {
    Monastery {
        figure,
        offer: offer.to_vec(),
        ..Monastery::default()
    }
    .events()
}

/// Herboristes (village, monastère), Illusionnistes (monastère), Paysans (village).
fn three_units() -> Vec<UnitCard> {
    vec![
        unit(Unit::Herbalists),
        unit(Unit::Illusionists),
        unit(Unit::Peasants),
    ]
}

fn march() -> Action {
    option(card(BasicAction::March, 1), 0)
}

/// Interagit au village, avec 4 points d'Influence.
fn interact_with_four(session: &mut GameSession) {
    play(session, &Action::Interact);
    play(session, &basic(card(BasicAction::Promise, 1)));
    play(session, &basic(card(BasicAction::Threaten, 1)));
}

fn recruit(unit: UnitCard) -> Action {
    Action::RecruitUnit {
        unit,
        disband: None,
        bonds: false,
    }
}

/// Les cases des pastilles de l'écran.
fn marked(session: &GameSession) -> Vec<Hex> {
    hexes(&session.screen(&french()))
}

fn hexes(screen: &GameScreen) -> Vec<Hex> {
    screen
        .recruit_places
        .iter()
        .map(|place| place.hex)
        .collect()
}

#[track_caller]
fn place(session: &GameSession, hex: Hex) -> RecruitPlace {
    session
        .screen(&french())
        .recruit_places
        .into_iter()
        .find(|place| place.hex == hex)
        .unwrap_or_else(|| panic!("pas de pastille en {hex:?}"))
}

fn names(place: &RecruitPlace) -> Vec<&str> {
    place.units.iter().map(|line| line.name.as_str()).collect()
}

fn opened(session: &GameSession) -> Option<Hex> {
    session.screen(&french()).recruit_open
}

/// Clique la pastille de `hex`, puis une image.
fn toggle(session: &mut GameSession, hex: Hex) {
    session.command(Command::ToggleRecruitPlace(hex));
    session.run_frame();
}

#[track_caller]
fn open(session: &mut GameSession, hex: Hex) {
    toggle(session, hex);
    assert_eq!(opened(session), Some(hex), "la liste s'ouvre");
}

fn area() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0))
}

fn camera(zoom: f32) -> BoardCamera {
    BoardCamera {
        center: hex_center(VILLAGE),
        zoom,
    }
}

/// Le plateau de la session comme l'application le dessine.
fn board(session: &GameSession, zoom: f32, cursor: Option<Pos2>) -> BoardScreen {
    let catalog = french();
    let screen = session.screen(&catalog);
    let seen = session.view();
    let legal = session.legal_actions();
    board_screen(
        &BoardInput {
            actions: &screen.board_actions,
            recruit_places: &screen.recruit_places,
            recruit_open: screen.recruit_open,
            ..board_input(&seen, &legal, camera(zoom), area(), cursor)
        },
        &catalog,
    )
}

#[track_caller]
fn mark(session: &GameSession, zoom: f32, hex: Hex) -> RecruitMark {
    board(session, zoom, None)
        .recruit_marks
        .into_iter()
        .find(|mark| mark.hex == hex)
        .unwrap_or_else(|| panic!("pas de pastille en {hex:?}"))
}

/// Le plateau, curseur sur la pastille de `hex`.
fn over_mark(session: &GameSession, hex: Hex) -> BoardScreen {
    let center = mark(session, 40.0, hex).rect.center();
    board(session, 40.0, Some(center))
}

/// Une partie préparée du dépôt (`docs/verification-manuelle.md`).
fn prepared(name: &str) -> GameSession {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/parties")
        .join(format!("{name}.json"));
    let mut session = GameSession::from_save(&path).expect("partie préparée");
    session.run_frame();
    session
}

/// Le premier lieu de l'écran qui a au moins une unité.
#[track_caller]
fn some_place(session: &GameSession) -> Hex {
    session
        .screen(&french())
        .recruit_places
        .iter()
        .find(|place| !place.units.is_empty())
        .expect("un lieu avec une unité")
        .hex
}

fn end_turn(session: &mut GameSession) {
    let action = session
        .legal_actions()
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    play(session, &action);
}

/// Fait passer images et animations jusqu'à ce que `stop` dise d'arrêter.
fn frames_until(session: &mut GameSession, stop: impl Fn(&GameSession) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !stop(session) {
        assert!(Instant::now() < deadline, "la condition n'est jamais venue");
        if !session.ai_hold().is_zero() {
            session.advance_play_time(session.ai_hold(), true);
        }
        session.run_frame();
        std::thread::sleep(Duration::from_millis(1));
    }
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

// --- Pastille ---

// Spec #355, C8 et L2 : deux exemplaires d'une unité comptent pour deux, l'action avancée du
// monastère ne compte pas.
#[test]
fn each_place_shows_its_count() {
    let session = session_of(two_places(
        PLAIN_W,
        &[
            unit(Unit::Peasants),
            UnitCard::new(Unit::Peasants, 2),
            unit(Unit::Illusionists),
        ],
    ));
    let mut counts: Vec<(Hex, usize)> = board(&session, 40.0, None)
        .recruit_marks
        .iter()
        .map(|mark| (mark.hex, mark.count))
        .collect();
    counts.sort_unstable();
    assert_eq!(counts, [(VILLAGE, 2), (OTHER_VILLAGE, 2), (MONASTERY, 1)]);
}

// Spec #355, C9.
#[test]
fn mark_tooltip_replaces_the_hex() {
    let mut session = session_of(two_places(PLAIN_W, &three_units()));
    let hovered = over_mark(&session, VILLAGE);
    assert_eq!(
        hovered.hover_lines,
        [
            "Unités de l'offre recrutables ici : 2",
            "Cliquez pour les voir"
        ]
    );
    assert_eq!(hovered.hovered, None, "la case n'est plus survolée");
    open(&mut session, VILLAGE);
    assert_eq!(
        over_mark(&session, VILLAGE).hover_lines,
        ["Unités de l'offre recrutables ici : 2"]
    );
    assert!(mark(&session, 40.0, VILLAGE).open);
}

// Spec #355, C10 et D1 : le village est atteignable, sa pastille ouvre pourtant la liste.
#[test]
fn mark_click_does_not_move() {
    let mut session = session_of(two_places(PLAIN_W, &three_units()));
    play(&mut session, &march());
    let click = over_mark(&session, VILLAGE).click;
    assert_eq!(click, Some(Command::ToggleRecruitPlace(VILLAGE)));
    session.command(click.expect("un clic"));
    session.run_frame();
    assert_eq!(opened(&session), Some(VILLAGE));
    assert_eq!(session.view().figure, Some(PLAIN_W));

    // À côté de la pastille, la case garde son clic.
    let center = camera(40.0).to_screen(area(), hex_center(VILLAGE));
    assert!(!mark(&session, 40.0, VILLAGE).rect.contains(center));
    let Some(Command::Play(index)) = board(&session, 40.0, Some(center)).click else {
        panic!("la case mène au village");
    };
    assert_eq!(
        session.legal_actions()[index],
        Action::MoveHero { to: VILLAGE }
    );
}

// Spec #355, C10 : au bord haut de la zone, « Interagir » descend sur la pastille ; c'est le bouton
// qui agit.
#[test]
fn action_button_wins_over_the_mark() {
    let session = session_of(two_places(VILLAGE, &three_units()));
    let catalog = french();
    let screen = session.screen(&catalog);
    let (seen, legal) = (session.view(), session.legal_actions());
    // Le centre du village 5 points au-dessus du bord haut : sa pastille, plus bas, reste visible.
    let below = area().center() + vec2(0.0, area().height() / 2.0 + 5.0);
    let camera = BoardCamera {
        center: camera(40.0).to_board(area(), below),
        zoom: 40.0,
    };
    let board = |cursor| {
        board_screen(
            &BoardInput {
                actions: &screen.board_actions,
                recruit_places: &screen.recruit_places,
                ..board_input(&seen, &legal, camera, area(), cursor)
            },
            &catalog,
        )
    };
    let drawn = board(None);
    let mark = drawn
        .recruit_marks
        .iter()
        .find(|mark| mark.hex == VILLAGE)
        .expect("la pastille du village");
    let button = drawn
        .actions
        .iter()
        .find(|action| action.button.hex == VILLAGE)
        .expect("« Interagir »");
    let shared = button.center.clamp(mark.rect.min, mark.rect.max);
    assert!(
        button.center.distance(shared) < button.radius,
        "le bouton recouvre la pastille"
    );
    assert!(button.button.command.is_some());
    assert_eq!(board(Some(shared)).click, button.button.command);
}

// Spec #355, C11, D4 et L3 : offre vide, la pastille pâle ne fait que le dire, même sur une case
// atteignable.
#[test]
fn empty_place_only_says_so() {
    let mut session = session_of(two_places(PLAIN_W, &[]));
    play(&mut session, &march());
    assert_eq!(mark(&session, 40.0, VILLAGE).count, 0);
    let hovered = over_mark(&session, VILLAGE);
    assert_eq!(
        hovered.hover_lines,
        ["Aucune unité de l'offre ne se recrute ici"]
    );
    assert_eq!(hovered.click, None);
    toggle(&mut session, VILLAGE);
    assert_eq!(opened(&session), None);
}

// Spec #355, L5 : au plus petit zoom, la pastille garde 15 points de haut.
#[test]
fn mark_stays_readable_when_zoomed_out() {
    let session = session_of(two_places(PLAIN_W, &three_units()));
    let height = |zoom| mark(&session, zoom, VILLAGE).rect.height();
    assert!((height(arcanum_ui::MIN_ZOOM) - 15.0).abs() < 0.01);
    assert!((height(arcanum_ui::MAX_ZOOM) - 26.0).abs() < 0.01);
}

// Spec #355, C12 : ni pendant un combat, « Voir le plateau » compris, ni pendant le choix d'une
// arrivée sur le plateau.
#[test]
fn no_mark_while_fighting_or_landing() {
    let mut session = session_of(
        Units {
            placed: vec![(prowlers(), ORCS_2)],
            offer: three_units(),
            ..Units::default()
        }
        .events(),
    );
    assert_eq!(marked(&session), [VILLAGE, OTHER_VILLAGE]);
    play(&mut session, &challenge(ORCS_2));
    assert!(marked(&session).is_empty());
    session.command(Command::ToggleCombatBoard);
    assert!(marked(&session).is_empty());

    // Voyage souterrain, un seul paiement : les arrivées sont sur le plateau.
    let spell = arcanum_core::CardId::new(DeedCard::Spell(Spell::UndergroundTravel), 1);
    let mut events = Sandbox {
        figure: Some(PLAIN_W),
        hand: vec![spell],
        dice: vec![arcanum_core::ManaColor::Basic(BasicColor::Blue)],
        ..Sandbox::default()
    }
    .events();
    events.push(Event::CrystalGained {
        player: SOLO,
        color: BasicColor::Green,
    });
    let state = state_of(&events);
    assert_eq!(
        hexes(&screen_in(&state, &ScreenMode::Normal)),
        [VILLAGE, OTHER_VILLAGE]
    );
    let landing = screen_in(
        &state,
        &ScreenMode::Casting(CastChoice {
            card: spell,
            option: Some((false, 0)),
            from_offer: false,
            picks: CastPicks::default(),
        }),
    );
    assert!(!landing.cast_destinations.is_empty());
    assert!(hexes(&landing).is_empty());

    // Vol.
    let state = apply(
        Units::default().state(),
        &Event::SkillGained {
            player: SOLO,
            skill: Skill::Flight,
        },
    );
    assert_eq!(
        hexes(&screen_in(&state, &ScreenMode::Normal)),
        [VILLAGE, OTHER_VILLAGE]
    );
    let landing = screen_in(
        &state,
        &ScreenMode::ChoosingSkillTarget(SkillChoice {
            skill: Skill::Flight,
            option: 0,
            card: None,
        }),
    );
    assert!(!landing.cast_destinations.is_empty());
    assert!(hexes(&landing).is_empty());
}

// Spec #355, C13.
#[test]
fn no_mark_under_the_site_menu() {
    let mut session = session_of(two_places(VILLAGE, &three_units()));
    let mut before = marked(&session);
    before.sort_unstable();
    assert_eq!(before, [VILLAGE, OTHER_VILLAGE, MONASTERY]);
    play(&mut session, &Action::Interact);
    assert_eq!(marked(&session), [OTHER_VILLAGE, MONASTERY]);
}

// Spec #355, C14 : pendant la défausse de fin de tour, la case n'a plus de clic, la pastille si.
#[test]
fn marks_stay_while_ending_the_turn() {
    let mut session = session_of(two_places(PLAIN_W, &three_units()));
    play(&mut session, &march());
    session.command(Command::OpenEndTurn);
    session.run_frame();
    assert!(session.screen(&french()).end_turn_prompt.is_some());
    assert!(marked(&session).contains(&VILLAGE));
    open(&mut session, VILLAGE);
    assert!(
        session.screen(&french()).end_turn_prompt.is_some(),
        "la défausse continue"
    );
}

// --- Liste ---

fn influence(value: &str) -> IconValue {
    IconValue {
        icon: arcanum_ui::Icon::Influence,
        value: value.into(),
        tooltip: "Influence".into(),
        rule: None,
    }
}

// Spec #355, C15 et D3 : coût de la carte, sans Réputation ni Loyauté sans faille.
#[test]
fn list_shows_printed_costs() {
    let mut events = two_places(PLAIN_W, &three_units());
    events.push(Event::ReputationChanged {
        player: SOLO,
        change: -3,
    });
    events.push(Event::SkillGained {
        player: SOLO,
        skill: Skill::BondsOfLoyalty,
    });
    let session = session_of(events);
    let village = place(&session, VILLAGE);
    assert_eq!(village.title, "Recrutement : Village");
    assert_eq!(names(&village), ["Herboristes", "Paysans"]);
    let costs: Vec<IconValue> = village.units.iter().map(|line| line.cost.clone()).collect();
    assert_eq!(costs, [influence("3"), influence("4")]);
    assert_eq!(place(&session, MONASTERY).title, "Recrutement : Monastère");
    let english = session.screen(&catalog("en"));
    assert_eq!(
        english
            .recruit_places
            .iter()
            .find(|place| place.hex == VILLAGE)
            .map(|place| place.title.as_str()),
        Some("Recruit: Village")
    );
}

// Spec #355, C15 : le nom de la cité dit sa couleur (MKUE p. 8, 4.e).
#[test]
fn city_list_names_the_city() {
    let mut events = conquered_city(
        arcanum_core::TileId::Core(7),
        VILLAGE,
        1,
        SOLO,
        Units::default().hand,
    );
    events.extend(unit_events(&[], &three_units()));
    let city = place(&session_of(events), CITY);
    assert_eq!(city.title, "Recrutement : Cité blanche");
    assert_eq!(names(&city), ["Herboristes", "Illusionnistes", "Paysans"]);
}

// Spec #355, C16 : même avec de quoi recruter, la liste ne porte qu'une commande, « Fermer ».
#[test]
fn list_recruits_nothing() {
    let mut session = session_of(two_places(VILLAGE, &three_units()));
    interact_with_four(&mut session);
    let monastery = place(&session, MONASTERY);
    assert_eq!(names(&monastery), ["Herboristes", "Illusionnistes"]);
    assert_eq!(monastery.close.label, "Fermer");
    assert_eq!(monastery.close.command, Command::CloseRecruitPlace);
    assert_eq!(format!("{monastery:?}").matches("command:").count(), 1);
}

// Spec #355, C17 : « Fermer », un second clic ou Échap ; un seul lieu à la fois.
#[test]
fn list_closes_and_switches() {
    let mut session = session_of(two_places(PLAIN_W, &three_units()));
    open(&mut session, VILLAGE);
    session.command(Command::CloseRecruitPlace);
    assert_eq!(opened(&session), None);
    open(&mut session, VILLAGE);
    toggle(&mut session, VILLAGE);
    assert_eq!(opened(&session), None);
    open(&mut session, VILLAGE);
    open(&mut session, MONASTERY);
    session.shortcut(Shortcut::Cancel);
    assert_eq!(opened(&session), None);
}

// Spec #355, C17 : Échap ferme d'abord la fenêtre, puis la liste, puis annule le choix en cours.
#[test]
fn escape_closes_the_list_between_window_and_choice() {
    let catalog = french();
    let mut session = session_of(two_places(PLAIN_W, &three_units()));
    open(&mut session, VILLAGE);
    session.command(Command::OpenOffers);
    session.command(Command::OpenEndTurn);
    session.shortcut(Shortcut::Cancel);
    assert_eq!(session.offers_window(&catalog), None);
    assert_eq!(opened(&session), Some(VILLAGE));
    session.shortcut(Shortcut::Cancel);
    assert_eq!(opened(&session), None);
    assert!(session.screen(&catalog).end_turn_prompt.is_some());
    session.shortcut(Shortcut::Cancel);
    assert!(session.screen(&catalog).end_turn_prompt.is_none());
}

// Spec #355, C18 : cartes jouées, déplacement, puis une unité qui quitte l'offre.
#[test]
fn list_follows_the_offer() {
    let mut session = session_of(two_places(PLAIN_W, &three_units()));
    open(&mut session, MONASTERY);
    play(&mut session, &march());
    play(&mut session, &Action::MoveHero { to: VILLAGE });
    interact_with_four(&mut session);
    assert_eq!(opened(&session), Some(MONASTERY));
    assert_eq!(
        names(&place(&session, MONASTERY)),
        ["Herboristes", "Illusionnistes"]
    );
    play(&mut session, &recruit(unit(Unit::Herbalists)));
    assert_eq!(opened(&session), Some(MONASTERY));
    assert_eq!(names(&place(&session, MONASTERY)), ["Illusionnistes"]);
}

/// Revient en arrière jusqu'à ce que `done` soit vrai.
#[track_caller]
fn undo_until(session: &mut GameSession, done: impl Fn(&GameSession) -> bool) {
    for _ in 0..5 {
        if done(session) {
            return;
        }
        session.command(Command::Undo);
        session.run_frame();
    }
    panic!("retour en arrière impossible");
}

// Spec #355, C19 : la pastille disparaît (interaction, combat, choix d'une arrivée) ; elle revient,
// pas la liste.
#[test]
fn list_closes_with_its_mark() {
    // Interaction sur place, puis reprise.
    let mut session = session_of(two_places(VILLAGE, &three_units()));
    open(&mut session, VILLAGE);
    play(&mut session, &Action::Interact);
    assert_eq!(opened(&session), None);
    undo_until(&mut session, |session| marked(session).contains(&VILLAGE));
    assert_eq!(opened(&session), None);

    // Combat, puis retour en arrière.
    let mut session = session_of(
        Units {
            placed: vec![(prowlers(), ORCS_2)],
            offer: three_units(),
            ..Units::default()
        }
        .events(),
    );
    open(&mut session, VILLAGE);
    play(&mut session, &challenge(ORCS_2));
    undo_until(&mut session, |session| marked(session).contains(&VILLAGE));
    assert_eq!(opened(&session), None);

    // Choix de l'arrivée de Vol, puis « Annuler ».
    let mut events = Units {
        offer: three_units(),
        ..Units::default()
    }
    .events();
    events.push(Event::SkillGained {
        player: SOLO,
        skill: Skill::Flight,
    });
    let mut session = session_of(events);
    open(&mut session, VILLAGE);
    session.command(Command::ChooseSkillTarget(SkillChoice {
        skill: Skill::Flight,
        option: 0,
        card: None,
    }));
    session.run_frame();
    assert!(marked(&session).is_empty());
    session.command(Command::CancelChoice);
    session.run_frame();
    assert_eq!(marked(&session), [VILLAGE, OTHER_VILLAGE]);
    assert_eq!(opened(&session), None);
}

// Spec #355, C19 : la dernière unité du lieu quitte l'offre, la pastille tombe à 0.
#[test]
fn list_closes_when_its_place_is_empty() {
    let mut session = session_of(two_places(VILLAGE, &[unit(Unit::Herbalists)]));
    open(&mut session, MONASTERY);
    interact_with_four(&mut session);
    assert_eq!(opened(&session), Some(MONASTERY));
    play(&mut session, &recruit(unit(Unit::Herbalists)));
    assert_eq!(names(&place(&session, MONASTERY)), Vec::<&str>::new());
    assert_eq!(opened(&session), None);
    undo_until(&mut session, |session| {
        !place(session, MONASTERY).units.is_empty()
    });
    assert_eq!(opened(&session), None);
}

// Spec #355, C19 : une partie chargée commence sans liste.
#[test]
fn list_closes_on_load() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = session_of(two_places(PLAIN_W, &three_units()))
        .with_saves_dir(Some(dir.path().to_path_buf()));
    open(&mut session, VILLAGE);
    session.command(Command::Save);
    session.command(Command::OpenLoad);
    session.command(Command::Load(0));
    session.run_frame();
    assert!(marked(&session).contains(&VILLAGE));
    assert_eq!(opened(&session), None);
}

// Spec #355, C19 et C20 : la liste s'ouvre sous le bandeau de passage, reste quand le joueur voit sa
// main, et se ferme quand l'écran passe à l'autre joueur.
#[test]
fn list_opens_under_the_hand_over_and_closes_with_the_player() {
    let mut session = prepared("conquete-cite-partagee");
    let sam = session.hand_over().expect("le bandeau de Sam");
    let hex = some_place(&session);
    open(&mut session, hex);
    session.command(Command::RevealHand);
    session.run_frame();
    assert_eq!(session.screen_player(), sam);
    assert_eq!(opened(&session), Some(hex));
    end_turn(&mut session);
    assert_ne!(session.screen_player(), sam);
    assert_eq!(opened(&session), None);
}

// Spec #355, C20 : pendant le tour de l'ordinateur et sa pause, les pastilles sont celles du joueur
// de l'écran, et la liste s'ouvre.
#[test]
fn list_opens_when_only_consulting() {
    const LEA: PlayerId = PlayerId(0);
    let mut session = prepared("ordinateur-solo");
    let hex = some_place(&session);
    end_turn(&mut session);
    frames_until(&mut session, |session| {
        session.shown_player() != LEA && session.ai_pause().is_none()
    });
    assert_eq!(session.screen_player(), LEA);
    toggle(&mut session, hex);
    assert_eq!(opened(&session), Some(hex), "pendant le tour");
    session.command(Command::CloseRecruitPlace);
    frames_until(&mut session, |session| session.ai_pause().is_some());
    open(&mut session, hex);
    session.shortcut(Shortcut::Cancel);
    assert_eq!(opened(&session), None);
    open(&mut session, hex);
    session.command(Command::CloseRecruitPlace);
    assert_eq!(opened(&session), None);
}

// Spec #355, C20 : sous une explication du tutoriel (la première Nuit).
#[test]
fn list_opens_under_an_explanation() {
    let mut events = Sandbox {
        figure: Some(PLAIN_SW),
        hand: Units::default().hand,
        time: TimeOfDay::Night,
        ..Sandbox::default()
    }
    .events();
    events.extend(unit_events(&[], &three_units()));
    let mut session = session_of(events).with_explanations();
    session.run_frame();
    assert!(session.explanation().is_some());
    open(&mut session, VILLAGE);
    session.command(Command::CloseRecruitPlace);
    assert_eq!(opened(&session), None);
}
