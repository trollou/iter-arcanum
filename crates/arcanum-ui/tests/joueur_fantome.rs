//! Spec 061 côté affichage (Joueur fantôme) : section du panneau de droite, fenêtre de sa
//! défausse, ligne d'ordre du tour, bandeau du dernier tour, étape Options de la nouvelle partie
//! et fiche de Première reconnaissance.

use std::path::Path;

use arcanum_core::{
    Action, BasicColor, CardId, DummyHeroChoice, Event, GameConfig, GameState, Hero, Scenario,
    ScenarioId, Skill, Tactic, TimeOfDay, apply, legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::{SaveGame, save_auto};
use arcanum_ui::{
    CellMark, ClientSession, Command, DUMMY_FLIP_SECONDS, DummyFlip, DummyOption, DummyPile,
    DummySection, GameScreen, NewGameScreen, NewGameSheet, NewGameStep, OptionsSheet,
    PILE_CELL_GAP, PILE_CELL_MIN_VISIBLE, PILE_CELL_WIDTH, ScreenMode, ScreenPhase, Shortcut,
    animation_repaint, dummy_discard_window, dummy_flip_animated, dummy_flip_pending,
    dummy_section_at, game_screen, pile_cell_step, repository_assets_dir, scenario_sheet,
    sheet_keys_of_scenario,
};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

mod support;
use support::{bar_of, play, session_of};

use arcanum_core::BasicAction::{
    Concentration, Determination, Improvisation, March, Promise, Rage, Stamina, Swiftness,
    Threaten, Tranquility,
};

// --- Outils ---

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn state_of(events: &[Event]) -> GameState {
    events.iter().fold(GameState::default(), apply)
}

fn then(mut events: Vec<Event>, action: Action) -> Vec<Event> {
    let state = state_of(&events);
    assert!(
        legal_actions(&state, SOLO).contains(&action),
        "{action:?} doit être légale"
    );
    events.extend(events_of(&state, &action));
    events
}

fn screen_of(events: &[Event], catalog: &Catalog) -> GameScreen {
    let state = state_of(events);
    let legal = legal_actions(&state, SOLO);
    game_screen(
        &view(&state, SOLO),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        &ScreenMode::Normal,
        catalog,
    )
}

/// Le deck du fantôme, dessus en premier : Rage, Célérité, Marche (verte), Endurance, Promesse,
/// puis 11 autres cartes (exemplaires n° 101 et plus, spec 061, *Identité des cartes*).
fn dummy_deck() -> Vec<CardId> {
    let mut deck = vec![
        card(Rage, 101),
        card(Swiftness, 101),
        card(March, 101),
        card(Stamina, 101),
        card(Promise, 101),
    ];
    deck.extend(
        [
            Threaten,
            Determination,
            Tranquility,
            Concentration,
            Improvisation,
            Rage,
            Swiftness,
            March,
            Stamina,
            Promise,
            Threaten,
        ]
        .into_iter()
        .zip([101, 101, 101, 101, 101, 102, 102, 102, 102, 102, 102])
        .map(|(action, copy)| card(action, copy)),
    );
    deck
}

/// Première reconnaissance avec fantôme : Tovak sur une plaine, la tactique de jour à choisir ;
/// deck du joueur vide ; le fantôme Goldyx (cristaux vert, vert, bleu), deux compétences dans sa pile.
fn decor() -> Vec<Event> {
    decor_with(dummy_deck())
}

/// Le décor commun, le fantôme avec le deck `dummy_deck`.
fn decor_with(dummy_deck: Vec<CardId>) -> Vec<Event> {
    let hand = vec![card(March, 1), card(Rage, 1)];
    let mut events = Sandbox {
        scenario: Scenario::first_reconnaissance(),
        hero: Hero::Tovak,
        figure: Some(PLAIN_W),
        hand: hand.clone(),
        time: TimeOfDay::Day,
        tactic_pending: true,
        ..Sandbox::default()
    }
    .events();
    // Deck du joueur vide : l'annonce de la fin de la manche est possible (C40).
    events.push(Event::DeckShuffled {
        player: SOLO,
        order: hand.clone(),
    });
    events.extend(
        hand.iter()
            .map(|&card| Event::CardDrawn { player: SOLO, card }),
    );
    events.push(Event::DummySetUp {
        hero: Hero::Goldyx,
        crystals: vec![BasicColor::Green, BasicColor::Green, BasicColor::Blue],
        skills: vec![Skill::FreezingPower, Skill::PotionMaking],
        deck: dummy_deck,
    });
    events
}

/// Le joueur prend Planification (4) ; le fantôme tire Faux départ (2, générateur des tests) et
/// joue avant le tour 1 : Rage, Célérité, Marche, puis 2 de plus pour ses 2 cristaux verts.
fn dummy_played_first() -> Vec<Event> {
    then(
        decor(),
        Action::ChooseTactic {
            tactic: Tactic::Planning,
        },
    )
}

// --- Section du panneau ---

// Spec 061, C37 (C31) — MKUE p. 15, *Note 1* : la section montre le héros, la tactique, le deck en
// évidence, la défausse, les cristaux et le dernier tour.
#[test]
fn dummy_panel_lines() {
    let catalog = french();
    let events = dummy_played_first();
    assert!(
        events.contains(&Event::DummyTacticDrawn {
            tactic: Tactic::Rethink
        }),
        "décor : le fantôme tire Faux départ"
    );
    let section = screen_of(&events, &catalog)
        .dummy
        .expect("la section du fantôme");
    assert_eq!(section.portrait.name, "Goldyx");
    assert_eq!(section.title, "Joueur fantôme : Goldyx");
    assert_eq!(section.tactic.as_deref(), Some("Faux départ"));
    // Spec #21 : le deck et la défausse en barres (dummy_piles_show_one_cell_per_card).
    assert_eq!(section.deck.label, "Deck (11)");
    assert_eq!(section.discard.label, "Défausse (5)");
    assert_eq!(section.discard.command, Some(Command::OpenDummyDiscard));
    // Retour de Mathieu : l'icône colorée de l'inventaire, une par cristal, à la suite, rangées par
    // couleur, sans emplacement vide.
    assert_eq!(
        section.crystals.crystals,
        [BasicColor::Blue, BasicColor::Green, BasicColor::Green]
    );
    assert_eq!(
        section.crystals.tooltip,
        "<blue>bleu</blue> : 1, <green>vert</green> : 2"
    );
    assert_eq!(section.announced, None);
}

// Spec 061, C37 : avant son premier tour, ni carte retournée ni défausse (bouton grisé).
#[test]
fn dummy_panel_before_its_first_turn() {
    let catalog = french();
    let events = then(
        decor(),
        Action::ChooseTactic {
            tactic: Tactic::EarlyBird,
        },
    );
    let section = screen_of(&events, &catalog)
        .dummy
        .expect("la section du fantôme");
    // Spec #21 : le deck et la défausse en barres (dummy_piles_before_its_first_turn).
    assert_eq!(section.deck.label, "Deck (16)");
    assert_eq!(section.discard.label, "Défausse (0)");
    assert_eq!(section.discard.command, None);
}

// Spec 061, C37 (issue #464) : trois cartes retournées (tour posé), pas de « de plus » dans les
// infobulles ; tactique pas encore tirée.
#[test]
fn dummy_panel_three_cards_without_extra() {
    let catalog = french();
    let mut events = decor();
    events.push(Event::DummyTurnPlayed {
        cards: vec![card(Rage, 101), card(Swiftness, 101), card(March, 101)],
    });
    let section = screen_of(&events, &catalog)
        .dummy
        .expect("la section du fantôme");
    let names = ["Rage", "Célérité", "Marche"];
    for (cell, name) in section.discard.cells.iter().zip(names) {
        assert_eq!(
            cell.tooltip,
            format!("{name}\nCliquer pour voir sa défausse.")
        );
    }
    assert_eq!(section.tactic, None);
}

// Spec 061, C37 : sans fantôme (bac à sable, ou case décochée), ni section.
#[test]
fn no_dummy_section_without_dummy() {
    let catalog = french();
    let events = Sandbox {
        figure: Some(PLAIN_W),
        hand: vec![card(March, 1)],
        ..Sandbox::default()
    }
    .events();
    let screen = screen_of(&events, &catalog);
    assert_eq!(screen.dummy, None);
}

// --- Fenêtre de la défausse ---

// Spec 061, C38 : un clic sur la défausse du fantôme ouvre la fenêtre de la spec 073 avec ses
// cartes, la dernière retournée en tête, et le titre « Défausse du joueur fantôme ».
#[test]
fn dummy_discard_window_lists_cards() {
    let catalog = french();
    let events = dummy_played_first();
    let state = state_of(&events);
    let window = dummy_discard_window(&view(&state, SOLO), &catalog).expect("la fenêtre");
    assert_eq!(window.title, "Défausse du joueur fantôme");
    let names: Vec<&str> = window
        .cards
        .iter()
        .map(|shown| shown.card.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Promesse", "Endurance", "Marche", "Célérité", "Rage"]
    );
    // Issue #153 : les effets se lisent dans la fenêtre.
    assert!(window.cards.iter().all(|shown| shown.card.lines.len() == 2
        && shown.card.lines.iter().all(|line| !line.is_empty())
        && shown.card.take.is_none()
        && shown.select.is_none()));
    assert_eq!(window.validate, None);
    assert_eq!(
        window.close.as_ref().map(|close| close.command),
        Some(Command::CloseDiscard)
    );

    let mut session = session_of(events);
    assert_eq!(session.discard_window(&catalog), None);
    session.command(Command::OpenDummyDiscard);
    assert_eq!(session.discard_window(&catalog), Some(window));
    session.command(Command::CloseDiscard);
    assert_eq!(session.discard_window(&catalog), None);
}

// Spec 061, C38 : défausse du fantôme vide, pas de fenêtre.
#[test]
fn no_dummy_discard_window_when_empty() {
    let catalog = french();
    let state = state_of(&decor());
    assert_eq!(dummy_discard_window(&view(&state, SOLO), &catalog), None);
}

// --- Ordre du tour ---

// Spec 061, C39 ; issue #468 — MKUE p. 4, 3.c : le ruban suit les deux tactiques.
#[test]
fn ribbon_follows_the_round_order() {
    let catalog = french();
    let ribbon = |events: &[Event]| -> Vec<(Option<String>, String)> {
        screen_of(events, &catalog)
            .turn_order
            .expect("ruban")
            .cards
            .into_iter()
            .map(|card| (card.number, card.chip))
            .collect()
    };
    let seat = |number: Option<&str>, chip: &str| (number.map(str::to_owned), chip.to_owned());
    let first = ribbon(&dummy_played_first());
    assert_eq!(first[0], seat(Some("2"), "Fantôme"));
    assert_eq!(first[1].1, "Vous");
    let player_first = then(
        decor(),
        Action::ChooseTactic {
            tactic: Tactic::EarlyBird,
        },
    );
    assert_eq!(
        ribbon(&player_first),
        [seat(Some("1"), "Vous"), seat(Some("3"), "Fantôme")]
    );
    // Avant sa tactique, pas de numéro.
    assert!(ribbon(&decor()).contains(&seat(None, "Vous")));
}

// --- Dernier tour ---

// Spec 061, C40 — MKUE p. 15 : le fantôme a annoncé la fin de la manche ; un seul message, dans sa
// section (retour de Mathieu), et plus de bouton « Finir la manche… ».
#[test]
fn dummy_announcement_line() {
    let catalog = french();
    let events = dummy_played_first();
    let announce_label = catalog.text("round.announce.button_short");
    let has_announce = |screen: &GameScreen| {
        screen
            .bottom_buttons
            .iter()
            .any(|button| button.label == announce_label)
    };
    let before = screen_of(&events, &catalog);
    assert!(has_announce(&before), "décor : deck vide, annonce possible");

    let mut announced = events;
    announced.push(Event::DummyAnnouncedEndOfRound);
    let screen = screen_of(&announced, &catalog);
    let section = screen.dummy.clone().expect("la section du fantôme");
    assert_eq!(
        section.announced.as_deref(),
        Some("A annoncé la fin de la manche : c'est votre dernier tour.")
    );
    assert!(!has_announce(&screen));
}

// --- Spec #369 : bandeau du dernier tour de la manche ---

const DUMMY_ANNOUNCED: &str = "Dernier tour de la manche : le joueur fantôme a annoncé la fin";

/// Le fantôme a annoncé la fin de la manche, le joueur a pris `tactic`.
fn dummy_announced(tactic: Tactic) -> Vec<Event> {
    let mut events = then(decor(), Action::ChooseTactic { tactic });
    events.push(Event::DummyAnnouncedEndOfRound);
    events
}

fn banner(events: &[Event]) -> Option<String> {
    screen_of(events, &french()).round_last_turn
}

fn round_line(events: &[Event]) -> String {
    bar_of(&view(&state_of(events), SOLO), &french()).round
}

// Spec #369, C1 — MKUE p. 6, 3 : le bandeau nomme le fantôme, cartes jouées ou non ; rien avant
// l'annonce.
#[test]
fn round_last_turn_banner_names_the_dummy() {
    assert_eq!(banner(&dummy_played_first()), None);
    let events = dummy_announced(Tactic::Planning);
    assert_eq!(banner(&events).as_deref(), Some(DUMMY_ANNOUNCED));
    let events = then(events, sideways(card(March, 1)));
    assert_eq!(banner(&events).as_deref(), Some(DUMMY_ANNOUNCED));
}

// Issue #470 — MKUE p. 18, *Scenario End* : cité révélée après l'annonce du fantôme, la partie finit
// avec la manche ; aucun autre dernier tour n'est promis.
#[test]
fn no_further_last_turn_promised_when_the_round_is_ending() {
    let mut events = dummy_announced(Tactic::Planning);
    events.push(Event::LastTurnAnnounced { player: SOLO });
    let screen = screen_of(&events, &french());
    assert_eq!(screen.round_last_turn.as_deref(), Some(DUMMY_ANNOUNCED));
    assert_eq!(screen.last_turn_next, None);
}

// Spec #369, C3 — MKUE p. 6, 3 : la barre de menu dit le dernier tour au lieu du numéro.
#[test]
fn menu_bar_says_last_turn_of_the_round() {
    assert_eq!(round_line(&dummy_played_first()), "Manche 1/4 (tour 1)");
    assert_eq!(
        round_line(&dummy_announced(Tactic::Planning)),
        "Manche 1/4 (dernier tour)"
    );
}

// Spec #369, C4 — carte *The Right Moment* ; Compendium, *Tactic Cards* : un tour de plus suit, le
// tour en cours n'est pas le dernier ; le bandeau revient au tour de plus.
#[test]
fn right_moment_hides_the_last_turn_banner() {
    let events = dummy_announced(Tactic::TheRightMoment);
    assert_eq!(banner(&events).as_deref(), Some(DUMMY_ANNOUNCED));
    let events = then(events, Action::AnnounceRightMoment);
    assert_eq!(banner(&events), None);
    assert_eq!(round_line(&events), "Manche 1/4 (tour 1)");
    let events = then(events, sideways(card(March, 1)));
    let end = legal_actions(&state_of(&events), SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("la fin du tour");
    let events = then(events, end);
    assert_eq!(banner(&events).as_deref(), Some(DUMMY_ANNOUNCED));
    assert_eq!(round_line(&events), "Manche 1/4 (dernier tour)");
}

// Spec #369, C5 — MKUE p. 6, 3 : ni entre deux manches, ni pendant le retrait d'une tactique, ni la
// partie finie.
#[test]
fn no_last_turn_banner_between_rounds() {
    let catalog = french();
    let events = dummy_announced(Tactic::Planning);
    let shown = |view: &arcanum_core::PlayerView| {
        let phase = ScreenPhase::Playing { legal_actions: &[] };
        game_screen(view, phase, &ScreenMode::Normal, &catalog).round_last_turn
    };
    let playing = view(&state_of(&events), SOLO);
    assert_eq!(shown(&playing).as_deref(), Some(DUMMY_ANNOUNCED));
    let mut removing = playing.clone();
    removing.team_removal = vec![Tactic::EarlyBird];
    assert_eq!(shown(&removing), None);
    let mut finished = playing;
    finished.game_end = Some(arcanum_core::GameEndReason::LastRound);
    assert_eq!(shown(&finished), None);

    let mut events = events;
    events.extend([
        Event::RoundEnded { round: 1 },
        Event::RoundStarted {
            round: 2,
            time_of_day: TimeOfDay::Night,
        },
    ]);
    assert_eq!(banner(&events), None);
    assert_eq!(round_line(&events), "Manche 2/4 (tour 1)");
}

// --- Spec #21 : barres du deck et de la défausse ---

fn dummy_section(events: &[Event]) -> DummySection {
    screen_of(events, &french())
        .dummy
        .expect("la section du fantôme")
}

fn colors(pile: &DummyPile) -> Vec<Option<BasicColor>> {
    pile.cells.iter().map(|cell| cell.color).collect()
}

fn marks(pile: &DummyPile) -> Vec<CellMark> {
    pile.cells.iter().map(|cell| cell.mark).collect()
}

// Spec #21, C1 (spec 061, C31) : une case par carte ; le deck en dos de carte, la défausse dans
// son ordre, chaque case à la couleur de sa carte.
#[test]
fn dummy_piles_show_one_cell_per_card() {
    let section = dummy_section(&dummy_played_first());
    assert_eq!(section.deck.label, "Deck (11)");
    assert_eq!(colors(&section.deck), vec![None; 11]);
    assert_eq!(section.deck.command, None);
    assert_eq!(section.discard.label, "Défausse (5)");
    use BasicColor::{Blue, Green, Red, White};
    assert_eq!(
        colors(&section.discard),
        [Red, White, Green, Blue, White].map(Some)
    );
}

// Spec #21, C2 — MKUE p. 15 : les 3 cartes du dernier tour, puis celles en plus.
#[test]
fn last_turn_cells_mark_extra_cards() {
    let section = dummy_section(&dummy_played_first());
    use CellMark::{Extra, Turn};
    assert_eq!(marks(&section.discard), [Turn, Turn, Turn, Extra, Extra]);
    assert!(
        marks(&section.deck)
            .iter()
            .all(|&mark| mark == CellMark::None)
    );
}

// Spec #21, C3 : un nouveau tour du fantôme ; seules ses cartes restent marquées.
#[test]
fn only_last_turn_cells_are_marked() {
    let mut events = dummy_played_first();
    events.push(Event::DummyTurnPlayed {
        cards: vec![
            card(Concentration, 101),
            card(Determination, 101),
            card(Threaten, 101),
        ],
    });
    let section = dummy_section(&events);
    use CellMark::{None, Turn};
    assert_eq!(
        marks(&section.discard),
        [None, None, None, None, None, Turn, Turn, Turn]
    );
}

// Spec #21, C4 : avant son premier tour, le deck entier et aucune défausse.
#[test]
fn dummy_piles_before_its_first_turn() {
    let section = dummy_section(&then(
        decor(),
        Action::ChooseTactic {
            tactic: Tactic::EarlyBird,
        },
    ));
    assert_eq!(section.deck.label, "Deck (16)");
    assert_eq!(section.deck.cells.len(), 16);
    assert_eq!(section.discard.label, "Défausse (0)");
    assert!(section.discard.cells.is_empty());
    assert_eq!(section.discard.command, None);
}

// Spec #21, C5 (spec 061, C24) : après le mélange de la nouvelle manche, plus de défausse ni de
// marque.
#[test]
fn dummy_piles_after_reshuffle() {
    let mut events = dummy_played_first();
    let mut order = dummy_deck();
    order.push(card(Rage, 103));
    events.push(Event::DummyDeckShuffled { order });
    let section = dummy_section(&events);
    assert_eq!(section.deck.cells.len(), 17);
    assert!(section.discard.cells.is_empty());
    assert!(
        marks(&section.deck)
            .iter()
            .all(|&mark| mark == CellMark::None)
    );
}

// Issue #464 : les cartes en plus du dernier tour, dans l'infobulle de toutes ses cartes et d'elles
// seules.
#[test]
fn last_turn_cells_tell_the_extra_cards() {
    let extra = "\n<green>vert</green> : 2 carte(s) de plus\n";
    let mut events = dummy_played_first();
    let section = dummy_section(&events);
    assert_eq!(section.discard.cells.len(), 5);
    for cell in &section.discard.cells {
        assert!(cell.tooltip.contains(extra), "{}", cell.tooltip);
    }
    // Un tour de quatre cartes ensuite : une seule en plus, et rien sur les cartes d'avant.
    events.push(Event::DummyTurnPlayed {
        cards: [Concentration, Determination, Rage, Threaten]
            .map(|action| card(action, 101))
            .to_vec(),
    });
    let section = dummy_section(&events);
    let (before, last) = section.discard.cells.split_at(5);
    for cell in before {
        assert!(!cell.tooltip.contains("de plus"), "{}", cell.tooltip);
    }
    for cell in last {
        assert!(
            cell.tooltip
                .contains("\n<red>rouge</red> : 1 carte(s) de plus\n"),
            "{}",
            cell.tooltip
        );
    }
}

// Spec #21, C6 (Q2) : chaque case de la défausse nomme sa carte ; la barre ouvre la fenêtre.
#[test]
fn discard_cells_name_their_card() {
    let section = dummy_section(&dummy_played_first());
    let tooltips: Vec<&str> = section
        .discard
        .cells
        .iter()
        .map(|cell| cell.tooltip.as_str())
        .collect();
    assert!(tooltips[0].starts_with("Rage\n"), "{}", tooltips[0]);
    assert!(tooltips[4].starts_with("Promesse\n"), "{}", tooltips[4]);
    for tooltip in tooltips {
        assert!(
            tooltip.ends_with("\nCliquer pour voir sa défausse."),
            "{tooltip}"
        );
    }
    assert_eq!(section.discard.command, Some(Command::OpenDummyDiscard));
    assert_eq!(
        section.deck.cells[0].tooltip,
        "Cartes face cachée : leur ordre reste secret."
    );
}

// --- Spec #21 : relevé du tour du fantôme par la session ---

fn planning() -> Action {
    Action::ChooseTactic {
        tactic: Tactic::Planning,
    }
}

/// Finit le tour du joueur : sa première fin de tour légale.
#[track_caller]
fn end_turn(session: &mut arcanum_ui::GameSession) {
    let action = session
        .legal_actions()
        .iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .cloned()
        .expect("fin du tour légale");
    play(session, &action);
}

// Spec #21, C8 : la session relève chaque tour du fantôme, avec le nombre de cartes retournées.
#[test]
fn session_reports_each_dummy_turn() {
    let mut session = session_of(decor());
    assert_eq!(session.last_dummy_turn(), None);
    play(&mut session, &planning());
    let (first, cards) = session.last_dummy_turn().expect("le tour du fantôme");
    assert_eq!(cards, 5);
    end_turn(&mut session);
    let (second, _) = session.last_dummy_turn().expect("son tour suivant");
    assert_ne!(first, second);
}

// Spec #21, C9 : une partie chargée n'a pas de retournement en cours.
#[test]
fn dummy_flip_is_dropped_on_load() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = session_of(decor()).with_saves_dir(Some(dir.path().to_path_buf()));
    play(&mut session, &planning());
    assert!(session.last_dummy_turn().is_some());
    session.command(Command::Save);
    session.command(Command::OpenLoad);
    session.command(Command::Load(0));
    session.run_frame();
    assert_eq!(session.last_dummy_turn(), None);
}

// Spec #21, C12 : le fantôme qui annonce la fin de la manche ne retourne rien.
#[test]
fn announcement_flips_nothing() {
    let mut session = session_of(decor_with(Vec::new()));
    play(&mut session, &planning());
    assert!(
        session
            .runner()
            .log()
            .entries()
            .iter()
            .any(|entry| entry.event == Event::DummyAnnouncedEndOfRound),
        "décor : le fantôme annonce"
    );
    assert_eq!(session.last_dummy_turn(), None);
}

// --- Écran de nouvelle partie ---

/// Spec #156 : tutoriel décoché, pour lancer la partie du formulaire.
fn launch(dir: Option<&Path>) -> ClientSession {
    let mut client = ClientSession::launch(dir.map(Path::to_path_buf)).with_seed_source(|| 7);
    client.command(Command::ToggleTutorial);
    client
}

fn screen_at(client: &ClientSession, catalog: &Catalog) -> NewGameScreen {
    client
        .new_game_screen(catalog)
        .expect("écran de nouvelle partie")
}

fn options_of(screen: &NewGameScreen) -> &OptionsSheet {
    match &screen.sheet {
        NewGameSheet::Options(sheet) => sheet,
        other => panic!("étape Options attendue : {other:?}"),
    }
}

fn dummy_option(screen: &NewGameScreen) -> &DummyOption {
    options_of(screen)
        .dummy
        .as_ref()
        .expect("la case du fantôme")
}

fn started_config(client: &ClientSession) -> GameConfig {
    client
        .game()
        .expect("une partie en cours")
        .config()
        .expect("partie commencée")
}

fn start(client: &mut ClientSession) {
    client.command(Command::StartNewGame);
    client.run_frame();
}

// Spec 061, C41 — Q1 : l'étape Options suit Héros ; la case du fantôme est cochée par défaut pour
// Première reconnaissance ; décochée, la partie se crée sans fantôme et le récapitulatif le dit.
#[test]
fn options_step_toggles_dummy() {
    let catalog = french();
    let mut client = launch(None);
    let tabs: Vec<(u8, String)> = screen_at(&client, &catalog)
        .steps
        .iter()
        .map(|tab| (tab.number, tab.label.clone()))
        .collect();
    assert_eq!(
        tabs,
        [
            (1, "Scénario".to_owned()),
            (2, "Joueurs".to_owned()),
            (3, "Héros".to_owned()),
            (4, "Plateau".to_owned()),
            (5, "Options".to_owned())
        ]
    );
    client.command(Command::ChooseStep(NewGameStep::Board));
    client.shortcut(Shortcut::NextStep);
    let screen = screen_at(&client, &catalog);
    assert_eq!(screen.step, NewGameStep::Options);
    assert_eq!(screen.list_title, "Options");
    let option = dummy_option(&screen);
    assert_eq!(option.label, "Joueur fantôme");
    assert!(option.checked);
    assert!(option.hero_enabled);
    assert_eq!(option.command, Command::ToggleDummy);
    assert_eq!(option.help, catalog.text("new_game.options.dummy_help"));
    assert_eq!(options_of(&screen).none, None);
    assert_eq!(screen.recap, "Première reconnaissance · Arythea");

    client.command(Command::ToggleDummy);
    let screen = screen_at(&client, &catalog);
    let option = dummy_option(&screen);
    assert!(!option.checked);
    assert!(!option.hero_enabled);
    assert_eq!(
        screen.recap,
        "Première reconnaissance · Arythea · sans joueur fantôme"
    );
    client.shortcut(Shortcut::PreviousStep);
    assert_eq!(screen_at(&client, &catalog).step, NewGameStep::Board);

    start(&mut client);
    let config = started_config(&client);
    assert_eq!(
        config.scenario,
        Scenario::first_reconnaissance().without_dummy()
    );
    assert_eq!(client.game().expect("partie").view().dummy, None);
}

// Spec 061, C41 : le bac à sable n'a pas de fantôme ; spec #438 : il a les options des cités.
#[test]
fn sandbox_has_no_dummy_option() {
    let catalog = french();
    let mut client = launch(None);
    client.command(Command::ChooseScenario(ScenarioId::Sandbox));
    client.command(Command::ChooseStep(NewGameStep::Options));
    let screen = screen_at(&client, &catalog);
    let options = options_of(&screen);
    assert_eq!(options.dummy, None);
    assert_eq!(options.none, None);
    assert_eq!(screen.recap, "Bac à sable · Arythea");
}

// Spec 061, C41 — Q2 : la liste du héros du fantôme, « Au hasard » en tête puis les trois autres
// héros ; un héros choisi passe dans la partie et le récapitulatif ; prendre ce héros à l'étape
// Héros ramène la liste à « Au hasard ».
#[test]
fn options_step_chooses_dummy_hero() {
    let catalog = french();
    let mut client = launch(None);
    client.command(Command::ChooseHero(Hero::Tovak));
    client.command(Command::ChooseStep(NewGameStep::Options));
    let screen = screen_at(&client, &catalog);
    let option = dummy_option(&screen);
    assert_eq!(option.hero_label, "Héros du joueur fantôme");
    assert_eq!(option.hero_selected, "Au hasard");
    let items: Vec<(&str, bool, Command)> = option
        .heroes
        .iter()
        .map(|item| (item.label.as_str(), item.selected, item.command))
        .collect();
    let choose = |hero| Command::ChooseDummyHero(DummyHeroChoice::Hero(hero));
    assert_eq!(
        items,
        [
            (
                "Au hasard",
                true,
                Command::ChooseDummyHero(DummyHeroChoice::Random)
            ),
            ("Arythea", false, choose(Hero::Arythea)),
            ("Goldyx", false, choose(Hero::Goldyx)),
            ("Norowas", false, choose(Hero::Norowas)),
        ]
    );

    client.command(choose(Hero::Goldyx));
    let screen = screen_at(&client, &catalog);
    assert_eq!(dummy_option(&screen).hero_selected, "Goldyx");
    assert_eq!(
        screen.recap,
        "Première reconnaissance · Tovak · joueur fantôme : Goldyx"
    );

    // Le joueur prend Goldyx : la liste revient à « Au hasard ».
    client.command(Command::ChooseHero(Hero::Goldyx));
    let screen = screen_at(&client, &catalog);
    assert_eq!(dummy_option(&screen).hero_selected, "Au hasard");
    assert_eq!(screen.recap, "Première reconnaissance · Goldyx");

    client.command(Command::ChooseHero(Hero::Tovak));
    client.command(choose(Hero::Norowas));
    start(&mut client);
    let config = started_config(&client);
    assert_eq!(config.dummy_hero, DummyHeroChoice::Hero(Hero::Norowas));
    let dummy = client
        .game()
        .expect("partie")
        .view()
        .dummy
        .expect("le fantôme");
    assert_eq!(dummy.hero, Hero::Norowas);
}

// Spec 061, C41 (retour de Mathieu du 2026-11-19) : la case et le héros du fantôme ne sont pas
// retenus ; chaque nouvelle partie repart de la case cochée et de « Au hasard », en cours de partie
// (Ctrl+N) comme au lancement (sauvegarde automatique). Scénario et héros restent repris (spec 078).
#[test]
fn options_reset_to_defaults_for_next_game() {
    let catalog = french();
    let mut client = launch(None);
    client.command(Command::ChooseHero(Hero::Tovak));
    client.command(Command::ChooseDummyHero(DummyHeroChoice::Hero(
        Hero::Goldyx,
    )));
    client.command(Command::ToggleDummy);
    start(&mut client);
    client.shortcut(Shortcut::NewGame);
    // Spec #156 : le tutoriel revient coché lui aussi, et fige le fantôme ; on le décoche.
    client.command(Command::ToggleTutorial);
    client.command(Command::ChooseStep(NewGameStep::Options));
    let screen = screen_at(&client, &catalog);
    assert!(dummy_option(&screen).checked);
    assert_eq!(dummy_option(&screen).hero_selected, "Au hasard");
    assert_eq!(screen.recap, "Première reconnaissance · Tovak");

    client.command(Command::ChooseDummyHero(DummyHeroChoice::Hero(
        Hero::Norowas,
    )));
    start(&mut client);
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = SaveGame::from_runner(
        client.game().expect("partie").runner(),
        "2026-11-19T12:00:00+01:00",
    )
    .expect("partie commencée");
    save_auto(dir.path(), &game).expect("écriture");
    let mut relaunched = launch(Some(dir.path()));
    relaunched.command(Command::ChooseStep(NewGameStep::Options));
    let screen = screen_at(&relaunched, &catalog);
    assert!(dummy_option(&screen).checked);
    assert_eq!(dummy_option(&screen).hero_selected, "Au hasard");
    assert_eq!(screen.recap, "Première reconnaissance · Tovak");
}

// --- Fiche du scénario ---

// Spec 061, C42 : plus de ligne « Pas encore dans le jeu » ; les règles spéciales parlent du
// fantôme.
#[test]
fn first_reconnaissance_sheet_mentions_dummy() {
    let catalog = french();
    let sheet = scenario_sheet(ScenarioId::FirstReconnaissance, &catalog);
    assert_eq!(sheet.missing, None);
    let rules = &sheet.sections[1].bullets;
    assert_eq!(rules.len(), 4);
    assert_eq!(
        rules[3],
        "Joueur fantôme : il retourne des cartes de son deck à chaque tour et annonce la fin de la \
         manche quand il est vide."
    );
    assert!(
        !sheet_keys_of_scenario(ScenarioId::FirstReconnaissance)
            .contains(&"scenario.first_reconnaissance.missing".to_owned())
    );
}

// --- Spec #21 : débordement des barres ---

// Spec #21, L1 : les cases gardent leur taille ; au-delà de la largeur, elles se superposent,
// chacune gardant une bande visible d'au moins 3 points.
#[test]
fn dummy_pile_cells_fit_panel_width() {
    let width = 200.0;
    let span = |cards: usize| PILE_CELL_WIDTH + (cards - 1) as f32 * pile_cell_step(cards, width);
    assert_eq!(pile_cell_step(5, width), PILE_CELL_WIDTH + PILE_CELL_GAP);
    assert!(span(5) <= width);
    for cards in [16, 21, 40] {
        let step = pile_cell_step(cards, width);
        assert!(
            span(cards) <= width + 0.01,
            "{cards} cartes : {}",
            span(cards)
        );
        assert!(step >= PILE_CELL_MIN_VISIBLE, "{cards} cartes : pas {step}");
        assert!(step < PILE_CELL_WIDTH + PILE_CELL_GAP, "{cards} cartes");
    }
    // Trop de cartes : la bande minimale l'emporte.
    assert_eq!(pile_cell_step(200, width), PILE_CELL_MIN_VISIBLE);
}

// --- Spec #21 : retournement animé ---

/// Le temps des animations au relevé du tour (arbitraire).
const STARTED: f64 = 10.0;

fn flip() -> Option<DummyFlip> {
    Some(DummyFlip {
        cards: 5,
        started: STARTED,
    })
}

/// La section de l'exemple commun, `elapsed` secondes après le relevé du tour.
fn section_after(elapsed: f64, animations: bool) -> DummySection {
    let state = state_of(&dummy_played_first());
    let pending = dummy_flip_pending(flip(), STARTED + elapsed, animations);
    dummy_section_at(&view(&state, SOLO), &french(), pending).expect("la section du fantôme")
}

// Spec #21, C7 : une carte passe du deck à la défausse toutes les 250 ms, la première aussitôt.
#[test]
fn dummy_flip_moves_one_card_per_interval() {
    assert_eq!(DUMMY_FLIP_SECONDS, 0.25);
    for (elapsed, deck, discard) in [(0.0, 15, 1), (0.5, 13, 3), (1.0, 11, 5), (3.0, 11, 5)] {
        let section = section_after(elapsed, true);
        assert_eq!(
            section.deck.label,
            format!("Deck ({deck})"),
            "à {elapsed} s"
        );
        assert_eq!(section.deck.cells.len(), deck, "à {elapsed} s");
        assert_eq!(section.discard.label, format!("Défausse ({discard})"));
        assert_eq!(section.discard.cells.len(), discard, "à {elapsed} s");
    }
    // Issue #464 : l'infobulle ne compte que les cartes en plus déjà passées.
    let tooltip = |elapsed| {
        section_after(elapsed, true).discard.cells[0]
            .tooltip
            .clone()
    };
    assert!(!tooltip(0.5).contains("de plus"));
    assert!(tooltip(0.75).contains("1 carte(s) de plus"));
    assert_eq!(
        section_after(1.0, true),
        dummy_section(&dummy_played_first())
    );
}

// Spec #21, C10 : animations décochées, l'état final aussitôt.
#[test]
fn no_dummy_flip_when_disabled() {
    assert_eq!(
        section_after(0.0, false),
        dummy_section(&dummy_played_first())
    );
    assert!(!dummy_flip_animated(flip(), STARTED, false));
}

// Spec #21, C11 : une image suivante tant que le retournement dure, plus après.
#[test]
fn dummy_flip_requests_repaints_until_done() {
    assert!(dummy_flip_animated(flip(), STARTED + 0.1, true));
    assert!(animation_repaint(dummy_flip_animated(flip(), STARTED + 0.1, true), true).is_some());
    let done = STARTED + 5.0 * DUMMY_FLIP_SECONDS;
    assert!(!dummy_flip_animated(flip(), done, true));
    assert!(!dummy_flip_animated(None, STARTED, true));
}
