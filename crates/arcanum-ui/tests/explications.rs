//! Scénarios de la spec #157 (Explication à la première occurrence) côté session, sans fenêtre :
//! chaque situation posée par événements (bac à sable de l'arène), les explications activées
//! comme après « Terminer le tutoriel ».

use arcanum_core::{
    Action, Artifact, BasicAction, BasicColor, CardId, CardPlay, DeedCard, EnemyToken, Event,
    GameContent, Hex, Scenario, SidewaysEffect, Spell, TileId, TilePosition, TimeOfDay, Unit,
    UnitCard,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::{load, save};
use arcanum_ui::{
    Command, EXPLANATIONS, GameSession, MenuItem, Shortcut, TutorialBubble, TutorialTarget,
    repository_assets_dir,
};

mod support;
use support::prepared::check_prepared;
use support::{play, session_of};

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

use BasicAction::*;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

fn english() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("en".into()),
    )
    .expect("en.json du dépôt")
}

/// Le bac à sable de l'arène, figurine sur le portail, modifié par `change`.
fn sandbox(change: impl FnOnce(&mut Sandbox)) -> Vec<Event> {
    let mut sandbox = Sandbox {
        figure: Some(Hex::ORIGIN),
        hand: vec![card(March, 1), card(Rage, 1), card(Stamina, 1)],
        ..Sandbox::default()
    };
    change(&mut sandbox);
    sandbox.events()
}

/// La session de `events`, explications activées (aucune encore vue).
fn explained(events: Vec<Event>) -> GameSession {
    session_of(events).with_explanations()
}

/// « Compris ».
fn got_it(session: &mut GameSession) {
    session.command(Command::TutorialNext);
}

/// Les explications affichées l'une après l'autre, chacune comprise.
fn shown_in_order(session: &mut GameSession) -> Vec<&'static str> {
    let mut shown = Vec::new();
    while let Some(id) = session.explanation() {
        assert!(shown.len() < EXPLANATIONS.len(), "{shown:?}");
        shown.push(id);
        got_it(session);
    }
    shown
}

fn bubble(session: &GameSession) -> TutorialBubble {
    session.tutorial_bubble(&french()).expect("une bulle")
}

/// Les cibles de la bulle de l'explication `id`, comprises toutes celles qui la précèdent.
#[track_caller]
fn targets_of(session: &mut GameSession, id: &str) -> Vec<TutorialTarget> {
    let mut seen = Vec::new();
    while let Some(shown) = session.explanation() {
        if shown == id {
            return bubble(session).targets;
        }
        seen.push(shown);
        got_it(session);
    }
    panic!("{id} jamais affichée (vues : {seen:?})");
}

/// Le deck de départ d'Arythea entier en main : deck vide au début du tour.
fn empty_deck() -> Vec<Event> {
    sandbox(|sandbox| sandbox.hand = arythea_config().heroes[0].starting_deck())
}

/// Manche 2 de Nuit de Première reconnaissance, choix de la tactique ouvert.
fn second_round_at_night() -> Vec<Event> {
    sandbox(|sandbox| {
        sandbox.scenario = Scenario::first_reconnaissance().without_dummy();
        sandbox.time = TimeOfDay::Night;
        sandbox.tactic_pending = true;
    })
}

/// Le bac à sable avec la tuile `tile` posée en 2A (centre (6, −4)), la figurine sur `figure`.
fn with_tile(tile: TileId, figure: Hex) -> Vec<Event> {
    let mut events = sandbox(|sandbox| sandbox.figure = None);
    events.push(Event::TilePlaced {
        tile,
        position: TilePosition::from_lattice(2, 0),
    });
    events.push(Event::HeroFigurePlaced {
        player: SOLO,
        hex: figure,
    });
    events
}

const TWO_A: Hex = Hex::new(6, -4);
const TWO_A_EAST: Hex = Hex::new(7, -4);
const TWO_A_NORTH_EAST: Hex = Hex::new(7, -5);
const TWO_A_WEST: Hex = Hex::new(5, -4);
const TWO_A_SOUTH_EAST: Hex = Hex::new(6, -3);
const GLADE: Hex = Hex::new(1, -3);

fn spell() -> CardId {
    CardId::new(DeedCard::Spell(Spell::Fireball), 1)
}

fn artifact() -> CardId {
    CardId::new(DeedCard::Artifact(Artifact::RubyRing), 1)
}

/// Depuis la plaine (2, −2), des ennemis à défier : Rôdeurs (attaque 4) en (3, −3), Fouisseurs en
/// (1, −2) ; avec les Paysans, pour que la phase des dégâts attende la répartition (sans unité,
/// les dégâts vont au héros sans s'y arrêter).
fn combat_events() -> Vec<Event> {
    let mut events = sandbox(|sandbox| {
        sandbox.figure = Some(PLAIN_W);
        sandbox.hand = vec![
            card(Rage, 1),
            card(March, 1),
            card(March, 2),
            card(Stamina, 1),
            card(Promise, 1),
        ];
        sandbox.placed = vec![(prowlers(), ORCS_2), (diggers(), PLAIN_SW)];
    });
    events.extend(unit_events(&[UnitCard::new(Unit::Peasants, 1)], &[]));
    events
}

fn start_combat(session: &mut GameSession, enemy: Hex) {
    play(session, &Action::Challenge { enemy });
    if session.legal_actions().contains(&Action::StartCombat) {
        play(session, &Action::StartCombat);
    }
}

fn enemy_at(session: &GameSession, hex: Hex) -> EnemyToken {
    session
        .view()
        .combat
        .and_then(|combat| {
            combat
                .enemies
                .iter()
                .find(|enemy| enemy.hex == hex)
                .map(|e| e.token)
        })
        .unwrap_or_else(|| panic!("aucun ennemi en {hex:?}"))
}

fn sideways_block(card: CardId) -> Action {
    Action::PlayCard {
        card,
        play: CardPlay::Sideways(SidewaysEffect::Block),
    }
}

// ── Début et fin ────────────────────────────────────────────────────────────────────────────

/// C3 : sans tutoriel, aucune explication, même dans chaque situation du tableau.
#[test]
fn no_explanation_outside_the_tutorial() {
    let catalog = french();
    let mut events = sandbox(|sandbox| sandbox.hand = vec![wound(1), spell(), artifact()]);
    events.extend(progress(0, 3));
    for events in [
        empty_deck(),
        second_round_at_night(),
        events,
        with_tile(TileId::Countryside(5), TWO_A_NORTH_EAST),
    ] {
        let session = session_of(events);
        assert_eq!(session.explanations(), None);
        assert_eq!(session.explanation(), None);
        assert_eq!(session.tutorial_bubble(&catalog), None);
        assert!(!session.legal_actions().is_empty());
    }
    let mut session = session_of(combat_events());
    start_combat(&mut session, ORCS_2);
    assert_eq!(session.explanation(), None);
}

/// C4 : « Quitter le tutoriel » sur une explication : plus aucune, plus de ligne du Menu, et la
/// sauvegarde n'a plus le champ.
#[test]
fn quitting_stops_explanations() {
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session =
        explained(second_round_at_night()).with_saves_dir(Some(dir.path().to_path_buf()));
    let quit_entry = |session: &GameSession| {
        session.menu_bar(&catalog).items.into_iter().any(
            |item| matches!(item, MenuItem::Entry(entry) if entry.command == Command::QuitTutorial),
        )
    };
    assert_eq!(session.explanation(), Some("new_round"));
    assert!(quit_entry(&session), "« Quitter le tutoriel » dans le Menu");
    assert_eq!(bubble(&session).quit.command, Command::QuitTutorial);

    session.command(Command::QuitTutorial);
    assert_eq!(session.explanation(), None);
    assert_eq!(session.explanations(), None);
    assert!(!quit_entry(&session));
    assert!(!session.legal_actions().is_empty());
    session.command(Command::Save);
    let path = std::fs::read_dir(dir.path())
        .expect("dossier")
        .map(|entry| entry.expect("entrée").path())
        .find(|path| !path.ends_with("auto.json"))
        .expect("sauvegarde écrite");
    let text = std::fs::read_to_string(path).expect("lue");
    assert!(!text.contains("explained"), "{text}");
}

// ── Déroulé ─────────────────────────────────────────────────────────────────────────────────

/// C5 : chaque situation du tableau, posée, affiche son explication, avec sa cible (MKUE renvoyé
/// par ligne dans la section Règles de la spec).
#[test]
fn each_situation_shows_its_explanation() {
    use TutorialTarget::{Button, Card, Deck, Hex as At, Phase, Round, Source};

    // MKUE p. 6, 3.a : deck vide au début du tour.
    let session = explained(empty_deck());
    assert_eq!(session.explanation(), Some("round_end"));
    assert_eq!(
        bubble(&session).targets,
        [Deck, Button(Command::OpenAnnounce)]
    );

    // MKUE p. 4, 2.b à 2.g ; p. 7, 3, note.
    let mut session = explained(second_round_at_night());
    let targets = targets_of(&mut session, "new_round");
    assert!(!targets.is_empty());
    assert!(
        targets
            .iter()
            .all(|target| matches!(target, Button(Command::SelectTactic(_)))),
        "{targets:?}"
    );
    assert_eq!(targets_of(&mut session, "night"), [Round]);
    assert_eq!(targets_of(&mut session, "night_source"), [Source]);

    // MKUE p. 11, Wounds and Healing.
    let mut session = explained(sandbox(|sandbox| {
        sandbox.hand = vec![card(March, 1), wound(1)]
    }));
    assert_eq!(targets_of(&mut session, "wound"), [Card(wound(1))]);

    // MKUE p. 11, End of the Turn, 6.a.
    let mut events = sandbox(|_| {});
    events.extend(progress(0, 3));
    let mut session = explained(events);
    assert_eq!(targets_of(&mut session, "odd_level"), []);

    // MKUE p. 4, Deed Cards, 3 et 4.
    let mut session = explained(sandbox(|sandbox| sandbox.hand = vec![artifact(), spell()]));
    assert_eq!(shown_in_order(&mut session), ["spell", "artifact"]);
    let mut session = explained(sandbox(|sandbox| sandbox.hand = vec![artifact(), spell()]));
    assert_eq!(targets_of(&mut session, "spell"), [Card(spell())]);
    assert_eq!(targets_of(&mut session, "artifact"), [Card(artifact())]);

    // Cartes de site : figurine sur le site, ou à côté.
    for (tile, figure, site, expected) in [
        (
            TileId::Countryside(5),
            TWO_A_NORTH_EAST,
            TWO_A_NORTH_EAST,
            &["site_monastery"][..],
        ),
        (TileId::Countryside(4), TWO_A, TWO_A, &["site_mage_tower"]),
        (
            TileId::Countryside(3),
            TWO_A_NORTH_EAST,
            TWO_A_NORTH_EAST,
            &["site_keep"],
        ),
        // La clairière de la tuile est voisine de son donjon.
        (
            TileId::Countryside(7),
            TWO_A_SOUTH_EAST,
            TWO_A_SOUTH_EAST,
            &["site_glade", "site_dungeon"],
        ),
        // L'antre, à l'ouest, est voisin de la clairière de la tuile de campagne 2.
        (
            TileId::Countryside(6),
            TWO_A_WEST,
            TWO_A_WEST,
            &["site_glade", "site_den"],
        ),
    ] {
        let mut session = explained(with_tile(tile, figure));
        let last = expected[expected.len() - 1];
        assert_eq!(targets_of(&mut session, last), [At(site)], "{last}");
        let mut session = explained(with_tile(tile, figure));
        assert_eq!(shown_in_order(&mut session), expected, "{tile:?}");
    }
    let mut session = explained(sandbox(|sandbox| sandbox.figure = Some(GLADE)));
    assert_eq!(targets_of(&mut session, "site_glade"), [At(GLADE)]);

    // Ruines face cachée, voisines de la clairière de la tuile.
    let ruins = || {
        let mut events = with_tile(TileId::Countryside(8), TWO_A_NORTH_EAST);
        events.push(Event::RuinTokenPlaced {
            token: GameContent::embedded().ruin_tokens()[0],
            hex: TWO_A_NORTH_EAST,
            face_up: false,
        });
        events
    };
    let mut session = explained(ruins());
    assert_eq!(
        targets_of(&mut session, "site_ruins"),
        [At(TWO_A_NORTH_EAST)]
    );
    assert_eq!(
        shown_in_order(&mut explained(ruins())),
        ["site_glade", "site_ruins"]
    );

    // MKUE p. 18, First Reconnaissance, Scenario End.
    let mut events = sandbox(|_| {});
    events.push(Event::CityPlaced {
        hex: TWO_A,
        color: BasicColor::Green,
        level: 3,
    });
    let mut session = explained(events);
    assert_eq!(targets_of(&mut session, "city_revealed"), [At(TWO_A)]);

    // MKUE p. 9 et 10 : la barre des phases (C9 pour chaque phase).
    let mut session = explained(combat_events());
    start_combat(&mut session, ORCS_2);
    assert_eq!(targets_of(&mut session, "combat_ranged"), [Phase(0)]);
}

/// Interface : la bulle d'une explication a son titre, son texte, « Compris » (Entrée) et
/// « Quitter le tutoriel ».
#[test]
fn explanation_bubble_has_got_it_and_quit() {
    let mut session = explained(empty_deck());
    let bubble = bubble(&session);
    assert_eq!(bubble.progress, "Tutoriel : première fois");
    assert!(
        bubble.text.starts_with("Votre deck est vide."),
        "{}",
        bubble.text
    );
    let next = bubble.next.expect("Compris");
    assert_eq!(next.label, "Compris");
    assert_eq!(next.command, Command::TutorialNext);
    assert_eq!(next.shortcut.as_deref(), Some("Entrée"));
    assert_eq!(bubble.quit.label, "Quitter le tutoriel");

    // Raccourcis : Entrée vaut « Compris ».
    session.shortcut(Shortcut::Confirm);
    assert_eq!(session.explanation(), None);
    assert_eq!(session.explanations(), Some(&["round_end"][..]));
}

/// C6 : pendant une explication, aucune action et pas de retour en arrière ; « Compris » rend les
/// actions du moteur.
#[test]
fn explanation_blocks_actions_until_understood() {
    let catalog = french();
    let mut session = session_of(sandbox(|sandbox| sandbox.time = TimeOfDay::Night));
    play(&mut session, &basic(card(March, 1)));
    let before = session.view();
    let mut session = session.with_explanations();
    assert_eq!(session.explanation(), Some("night"));
    assert_eq!(session.legal_actions(), []);
    assert!(!session.controls(&catalog).undo.enabled);
    session.command(Command::Undo);
    assert_eq!(session.view(), before);

    got_it(&mut session);
    got_it(&mut session);
    assert_eq!(session.explanation(), None);
    assert!(!session.legal_actions().is_empty());
    session.command(Command::Undo);
    assert_ne!(session.view(), before, "retour en arrière rendu");
}

/// C6 et Interface : sous une explication, l'écran garde ses boutons (la cible est visible, comme
/// après « Compris »), mais ils n'agissent pas.
#[test]
fn explanation_keeps_the_screen_but_not_its_commands() {
    let catalog = french();
    let mut session = explained(empty_deck());
    assert_eq!(session.explanation(), Some("round_end"));
    let screen = session.screen(&catalog);
    assert!(
        screen
            .bottom_buttons
            .iter()
            .any(|button| button.command == Some(Command::OpenAnnounce)),
        "bouton d'annonce affiché"
    );
    session.command(Command::OpenAnnounce);
    assert!(session.screen(&catalog).round_end_confirm.is_none());

    let mut session = explained(second_round_at_night());
    assert_eq!(session.explanation(), Some("new_round"));
    let Some(TutorialTarget::Button(select)) = bubble(&session).targets.first().copied() else {
        panic!("une tactique surlignée");
    };
    let taken = |session: &GameSession| {
        session
            .screen(&catalog)
            .tactic_choice
            .is_some_and(|window| {
                window
                    .take
                    .as_ref()
                    .is_some_and(|take| take.command.is_some())
            })
    };
    session.command(select);
    assert!(!taken(&session), "rien d'encadré sous la bulle");
    for _ in 0..3 {
        got_it(&mut session);
    }
    session.command(select);
    assert!(taken(&session));
}

/// C7 : une explication comprise ne revient plus, même quand sa situation dure ou se représente.
#[test]
fn explanation_comes_once() {
    let mut session = explained(sandbox(|sandbox| {
        sandbox.hand = vec![card(March, 1), wound(1), card(Stamina, 1)]
    }));
    assert_eq!(session.explanation(), Some("wound"));
    got_it(&mut session);
    // Spec #221 : `rest` suit `wound` au début du tour ; on la comprend aussi.
    assert_eq!(session.explanation(), Some("rest"));
    got_it(&mut session);
    play(&mut session, &basic(card(March, 1)));
    assert_eq!(session.explanation(), None);
    assert_eq!(session.explanations(), Some(&["wound", "rest"][..]));
}

/// C8 : début de la manche 2 de Nuit : `new_round`, puis `night` et `night_source`.
#[test]
fn simultaneous_situations_follow_the_list() {
    let mut session = explained(second_round_at_night());
    assert_eq!(
        shown_in_order(&mut session),
        ["new_round", "night", "night_source"]
    );
    assert!(!session.legal_actions().is_empty());
}

/// C9 et spec #472, C18 : les explications de combat suivent la phase et la pointent dans la barre ; `combat_damage` attend un combat qui a des
/// dégâts (MKUE p. 9 et 10).
#[test]
fn combat_explanations_follow_the_phase() {
    let mut session = explained(combat_events());
    assert_eq!(session.explanation(), None);

    // Premier combat : les Rôdeurs (attaque 4) parés entièrement.
    start_combat(&mut session, ORCS_2);
    let phase = |session: &GameSession| match bubble(session).targets[..] {
        [TutorialTarget::Phase(index)] => index,
        ref other => panic!("une phase attendue : {other:?}"),
    };
    assert_eq!(phase(&session), 0);
    assert_eq!(shown_in_order(&mut session), ["combat_ranged"]);
    play(&mut session, &Action::NextCombatPhase);
    assert_eq!(phase(&session), 1);
    assert_eq!(shown_in_order(&mut session), ["combat_block"]);
    let target = enemy_at(&session, ORCS_2);
    play(&mut session, &Action::DeclareBlock { target });
    play(&mut session, &option(card(Rage, 1), 1));
    play(&mut session, &sideways_block(card(March, 1)));
    play(&mut session, &sideways_block(card(March, 2)));
    play(&mut session, &Action::ResolveBlock);
    // Tout est paré : pas de phase des dégâts à expliquer.
    play(&mut session, &Action::NextCombatPhase);
    if session.explanation() == Some("combat_attack") {
        assert_eq!(phase(&session), 3);
    }
    let mut shown = shown_in_order(&mut session);
    if session.legal_actions().contains(&Action::NextCombatPhase) {
        play(&mut session, &Action::NextCombatPhase);
        shown.extend(shown_in_order(&mut session));
    }
    assert_eq!(shown, ["combat_attack"]);

    // Combat suivant, au tour suivant : les Fouisseurs, non parés.
    play(&mut session, &Action::EndCombat);
    let end = session
        .legal_actions()
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("fin du tour légale");
    play(&mut session, &end);
    shown_in_order(&mut session);
    start_combat(&mut session, PLAIN_SW);
    assert_eq!(shown_in_order(&mut session), [""; 0], "phases déjà vues");
    play(&mut session, &Action::NextCombatPhase);
    play(&mut session, &Action::NextCombatPhase);
    assert_eq!(session.explanation(), Some("combat_damage"));
    assert_eq!(phase(&session), 2);
}

/// C10 : à côté d'un monastère comme dessus ; rien pour un monastère incendié.
#[test]
fn site_explanation_when_next_to_it() {
    let mut session = explained(with_tile(TileId::Countryside(5), TWO_A_EAST));
    assert_eq!(session.explanation(), Some("site_monastery"));
    assert_eq!(
        bubble(&session).targets,
        [TutorialTarget::Hex(TWO_A_NORTH_EAST)]
    );
    got_it(&mut session);

    let mut events = with_tile(TileId::Countryside(5), TWO_A_EAST);
    events.push(Event::MonasteryBurned {
        player: SOLO,
        hex: TWO_A_NORTH_EAST,
    });
    let session = explained(events);
    assert_eq!(session.explanation(), None);
}

/// C11 : donjon et tombeau partagent `site_dungeon`, antre et Sombre Terrier `site_den`.
#[test]
fn dungeon_and_tomb_share_an_explanation() {
    // Tuile royaume 1 : monastère au centre, tombeau au nord-est, Sombre Terrier à l'ouest. Le
    // tombeau donne la même explication que le donjon.
    let mut session = explained(with_tile(TileId::Core(1), TWO_A_NORTH_EAST));
    assert_eq!(
        shown_in_order(&mut session),
        ["site_monastery", "site_dungeon"]
    );
    // Le Sombre Terrier est aussi voisin de la clairière de la tuile de campagne 2.
    let mut session = explained(with_tile(TileId::Core(1), TWO_A_WEST));
    assert_eq!(
        shown_in_order(&mut session),
        ["site_monastery", "site_glade", "site_den"]
    );
}

// ── Sauvegarde ──────────────────────────────────────────────────────────────────────────────

/// C12 et L1 : la sauvegarde écrit les explications comprises ; la recharger les garde vues et
/// réaffiche celle qui n'était pas comprise. C13 : un identifiant inconnu est ignoré.
#[test]
fn explained_survive_save_and_load() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session =
        explained(second_round_at_night()).with_saves_dir(Some(dir.path().to_path_buf()));
    got_it(&mut session);
    assert_eq!(session.explanation(), Some("night"));
    session.command(Command::Save);
    let path = std::fs::read_dir(dir.path())
        .expect("dossier")
        .map(|entry| entry.expect("entrée").path())
        .find(|path| !path.ends_with("auto.json"))
        .expect("sauvegarde écrite");
    let mut reloaded = GameSession::from_save(&path).expect("sauvegarde lue");
    reloaded.run_frame();
    assert_eq!(reloaded.explanations(), Some(&["new_round"][..]));
    assert_eq!(reloaded.explanation(), Some("night"));

    let game = load(&path).expect("lue");
    let game = game.with_explained(Some(vec!["night".into(), "inconnue".into()]));
    let path = save(dir.path(), "inconnue", &game).expect("écrite");
    let mut reloaded = GameSession::from_save(&path).expect("sauvegarde lue");
    reloaded.run_frame();
    assert_eq!(reloaded.explanations(), Some(&["night"][..]));
    assert_eq!(reloaded.explanation(), Some("new_round"));
}

// ── Repos (spec #221) ───────────────────────────────────────────────────────────────────────

/// C4 : Blessure en main au début du tour (Repos possible) : `rest` vient après `wound`, sur le
/// bouton « Fin du tour ». MKUE p. 6, 5 et 7.
#[test]
fn rest_explained_once_when_wound_and_can_rest() {
    let mut session = explained(sandbox(|sandbox| {
        sandbox.hand = vec![card(March, 1), wound(1)]
    }));
    assert_eq!(shown_in_order(&mut session), ["wound", "rest"]);
    let mut session = explained(sandbox(|sandbox| {
        sandbox.hand = vec![card(March, 1), wound(1)]
    }));
    assert_eq!(
        targets_of(&mut session, "rest"),
        [TutorialTarget::Button(Command::OpenEndTurn)]
    );
}

/// C5 : tour entamé, le Repos n'est plus possible : pas d'explication `rest`. MKUE p. 6, 5.
#[test]
fn rest_waits_for_a_turn_start() {
    let mut session = session_of(sandbox(|sandbox| {
        sandbox.hand = vec![card(March, 1), wound(1)]
    }));
    play(&mut session, &basic(card(March, 1)));
    play(&mut session, &Action::MoveHero { to: Hex::new(1, 0) });
    let mut session = session.with_explanations();
    assert_eq!(shown_in_order(&mut session), ["wound"]);
}

/// C6 : une fois comprise, `rest` ne revient pas ; hors explications, rien.
#[test]
fn rest_not_repeated() {
    let mut session = explained(sandbox(|sandbox| {
        sandbox.hand = vec![card(March, 1), wound(1)]
    }));
    assert_eq!(shown_in_order(&mut session), ["wound", "rest"]);
    assert_eq!(session.explanation(), None);
    let session = session_of(sandbox(|sandbox| {
        sandbox.hand = vec![card(March, 1), wound(1)]
    }));
    assert_eq!(session.explanation(), None);
}

/// C7 : `wound` ne parle plus du Repos ; `rest` le fait, dans les deux langues.
#[test]
fn wound_explanation_no_longer_covers_rest() {
    for catalog in [french(), english()] {
        let wound = catalog.text("tutorial.explain.wound").to_lowercase();
        assert!(
            !wound.contains("repos") && !wound.contains("rest turn"),
            "{wound}"
        );
        assert!(catalog.keys().contains("tutorial.explain.rest"));
    }
}

// ── Libellés ────────────────────────────────────────────────────────────────────────────────

/// Libellés : chaque explication a son texte en français et en anglais.
#[test]
fn every_explanation_has_a_text_in_both_languages() {
    assert_eq!(EXPLANATIONS.len(), 22);
    for catalog in [french(), english()] {
        for key in ["tutorial.got_it", "tutorial.explanation_title"] {
            assert!(catalog.keys().contains(key), "{key}");
        }
        for explanation in &EXPLANATIONS {
            let key = format!("tutorial.explain.{}", explanation.id);
            assert!(catalog.keys().contains(&key), "{key}");
        }
    }
}

// ── Parties préparées ───────────────────────────────────────────────────────────────────────

/// Interface : `explications-combat`, combat libre engagé contre les Rôdeurs avec les Paysans :
/// `combat_ranged` à l'ouverture, puis les autres phases. Régénérer avec
/// `ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui --test explications`.
#[test]
fn combat_prepared_game_opens_on_ranged_phase() {
    let path = repository_assets_dir()
        .join("..")
        .join("scripts")
        .join("parties")
        .join("explications-combat.json");
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = explained(combat_events()).with_saves_dir(Some(dir.path().to_path_buf()));
    start_combat(&mut session, ORCS_2);
    session.command(Command::Save);
    let saved = std::fs::read_dir(dir.path())
        .expect("dossier")
        .map(|entry| entry.expect("entrée").path())
        .find(|path| !path.ends_with("auto.json"))
        .expect("sauvegarde écrite");
    check_prepared(&saved, &path);
    let mut prepared = GameSession::from_save(&path).unwrap_or_else(|error| {
        panic!(
            "{} : {error:?} (ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui --test explications)",
            path.display()
        )
    });
    // L1 : l'explication se cherche à la première image de la partie chargée.
    prepared.run_frame();
    assert_eq!(prepared.explanation(), Some("combat_ranged"));
    assert_eq!(prepared.view(), session.view(), "périmée : régénérer");
}
