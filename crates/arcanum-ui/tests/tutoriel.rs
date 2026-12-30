//! Scénarios de la spec #156 (Tutoriel guidé) côté session, sans fenêtre : partie imposée,
//! filtre des actions légales, avancée des étapes, sortie et sauvegarde.

use arcanum_core::{
    Action, BasicAction, BasicColor, CardId, CardPlay, DeedCard, DummyHeroChoice, DummyRule, Enemy,
    GameConfig, Hero, Hex, ManaColor, ManaPayment, Offer, ScenarioId, Unit,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    ClientSession, Command, GameSession, MenuItem, NewGameScreen, NewGameSheet, NewGameStep,
    Shortcut, StepKind, TUTORIAL_SCRIPT, TutorialBubble, TutorialTarget, repository_assets_dir,
    tutorial_config,
};

mod support;
use support::prepared::check_prepared;

use BasicAction::*;

/// Graine de l'horloge des tests : jamais celle du tutoriel.
fn clock_seed() -> u64 {
    77
}

fn launch() -> ClientSession {
    ClientSession::launch(None).with_seed_source(clock_seed)
}

fn game(client: &ClientSession) -> &GameSession {
    client.game().expect("une partie en cours")
}

fn config(client: &ClientSession) -> GameConfig {
    game(client).config().expect("partie commencée")
}

/// Lance une partie depuis l'écran de lancement, formulaire tel quel.
fn start(client: &mut ClientSession) {
    client.command(Command::StartNewGame);
    client.run_frame();
}

// ── Nouvelle partie ─────────────────────────────────────────────────────────────────────────

/// C3 : case cochée, la partie est Première reconnaissance, Tovak, graine 4, fantôme Norowas, quels
/// que soient le héros, la graine et la case du fantôme du formulaire.
#[test]
fn tutorial_imposes_hero_seed_and_dummy() {
    let mut client = launch();
    client.command(Command::ChooseHero(Hero::Goldyx));
    client.set_seed_text("123");
    start(&mut client);
    let config = config(&client);
    assert_eq!(config.heroes, vec![Hero::Tovak]);
    assert_eq!(config.seed, 4);
    assert_eq!(config.scenario.id(), ScenarioId::FirstReconnaissance);
    assert_eq!(config.scenario.dummy(), DummyRule::Standard);
    assert_eq!(config.dummy_hero, DummyHeroChoice::Hero(Hero::Norowas));
    assert_eq!(game(&client).tutorial_step(), Some(0));
}

/// C3 : une graine saisie invalide n'empêche pas le tutoriel, qui l'ignore.
#[test]
fn tutorial_ignores_an_invalid_seed() {
    let mut client = launch();
    client.set_seed_text("abc");
    start(&mut client);
    assert_eq!(config(&client).seed, 4);
}

/// C5 : case décochée, la partie est celle du formulaire, sans tutoriel.
#[test]
fn unchecked_tutorial_is_a_normal_game() {
    let mut client = launch();
    client.command(Command::ToggleTutorial);
    client.command(Command::ChooseHero(Hero::Goldyx));
    client.set_seed_text("123");
    start(&mut client);
    let config = config(&client);
    assert_eq!(config.heroes, vec![Hero::Goldyx]);
    assert_eq!(config.seed, 123);
    assert_eq!(
        config.scenario.dummy(),
        DummyRule::Standard,
        "fantôme coché par défaut"
    );
    assert_eq!(game(&client).tutorial_step(), None);
}

/// C7 (partie moteur) : un autre scénario n'a pas de tutoriel, même case cochée.
#[test]
fn other_scenario_has_no_tutorial() {
    let mut client = launch();
    client.command(Command::ChooseScenario(ScenarioId::SoloConquest));
    client.command(Command::ChooseHero(Hero::Goldyx));
    start(&mut client);
    assert_eq!(config(&client).heroes, vec![Hero::Goldyx]);
    assert_eq!(game(&client).tutorial_step(), None);
}

/// C8 : au lancement, l'étape en cours est B1 (la première).
#[test]
fn tutorial_starts_on_welcome() {
    let mut client = launch();
    start(&mut client);
    assert_eq!(game(&client).tutorial_step(), Some(0));
}

// ── Déroulé ─────────────────────────────────────────────────────────────────────────────────

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fichier de langue du dépôt")
}

fn hex(q: i32, r: i32) -> Hex {
    Hex::new(q, r)
}

/// Une partie de tutoriel neuve, à l'étape B1.
fn tutorial_session() -> GameSession {
    let mut session = GameSession::new(tutorial_config()).with_tutorial();
    session.run_frame();
    session
}

fn step_id(session: &GameSession) -> Option<&'static str> {
    session.tutorial().map(|step| step.id)
}

fn is_card(action: &Action, card: BasicAction) -> bool {
    matches!(action, Action::PlayCard { card: id, .. } if id.card() == DeedCard::Basic(card))
}

/// Joue l'action d'index `index` des actions légales (filtrées), puis laisse la partie avancer.
fn play_index(session: &mut GameSession, index: usize) {
    session.command(Command::Play(index));
    session.run_frame();
}

/// Joue l'action légale qui satisfait `wanted`.
#[track_caller]
fn play(session: &mut GameSession, wanted: impl Fn(&Action) -> bool) {
    let legal = session.legal_actions();
    let index = legal
        .iter()
        .position(wanted)
        .unwrap_or_else(|| panic!("action attendue absente de {legal:?}"));
    play_index(session, index);
}

/// Un pas du joueur qui suit le tutoriel : « Suivant » sur une bulle, sinon une action acceptée
/// (le trajet en un clic s'il est offert, sinon la première).
fn follow(session: &mut GameSession) {
    let Some(step) = session.tutorial() else {
        panic!("hors tutoriel");
    };
    match step.kind {
        StepKind::Next | StepKind::Finish => session.command(Command::TutorialNext),
        StepKind::Action { .. } => {
            let legal = session.legal_actions();
            assert!(!legal.is_empty(), "étape {} sans action acceptée", step.id);
            let index = legal
                .iter()
                .position(|action| matches!(action, Action::FollowRoute { .. }))
                .unwrap_or(0);
            play_index(session, index);
        }
    }
}

/// Suit le tutoriel jusqu'à l'étape `id`.
#[track_caller]
fn follow_to(session: &mut GameSession, id: &str) {
    for _ in 0..200 {
        if step_id(session) == Some(id) {
            return;
        }
        follow(session);
    }
    panic!(
        "étape {id} jamais atteinte (étape en cours : {:?})",
        step_id(session)
    );
}

/// C1 : en ne jouant que les actions acceptées, on atteint E1 sur la mine, avec un cristal blanc,
/// gloire 4, niveau 2, les Paysans, au tour 4. Vérifie au passage les mesures de « Départ et
/// préconditions » (MKUE p. 18, First Reconnaissance).
#[test]
fn tutorial_walkthrough_reaches_the_end() {
    let mut session = tutorial_session();
    let view = session.view();
    let card = |card, copy| CardId::new(DeedCard::Basic(card), copy);
    assert_eq!(
        view.hand,
        [
            card(Stamina, 2),
            card(Threaten, 1),
            card(Stamina, 1),
            card(ManaDraw, 1),
            card(Tranquility, 1)
        ]
    );
    assert_eq!(
        view.source,
        [
            ManaColor::Basic(BasicColor::Blue),
            ManaColor::Gold,
            ManaColor::Basic(BasicColor::Red)
        ]
    );
    let enemy_at = |hex| view.enemy_tokens.get(&hex).map(|tokens| tokens[0].enemy());
    assert_eq!(enemy_at(hex(3, -3)), Some(Enemy::WolfRiders));
    assert_eq!(enemy_at(hex(1, -4)), Some(Enemy::Prowlers));
    let units_offer = view.offers.get(&Offer::Units).cloned().unwrap_or_default();
    assert!(
        units_offer.iter().any(
            |unit| matches!(unit, arcanum_core::CommonCard::Unit(u) if u.unit == Unit::Peasants)
        ),
        "Paysans dans l'offre : {units_offer:?}"
    );

    follow_to(&mut session, "e1");
    let view = session.view();
    assert_eq!(view.figure, Some(hex(4, -4)));
    assert_eq!(view.inventory.crystals(BasicColor::White), 1);
    assert_eq!(view.fame, 4);
    assert_eq!(view.level, 2);
    assert!(
        view.units
            .iter()
            .any(|unit| unit.card.unit == Unit::Peasants)
    );
    assert_eq!(view.turn, 4);
}

/// C9 : pendant une bulle « Suivant », aucune action n'est légale.
#[test]
fn next_bubble_blocks_every_action() {
    let mut session = tutorial_session();
    assert_eq!(step_id(&session), Some("b1"));
    assert_eq!(session.legal_actions(), []);
    follow_to(&mut session, "s1_1");
    assert_eq!(session.legal_actions(), []);
}

/// C8 : « Suivant » passe de B1 à T1.
#[test]
fn next_goes_from_welcome_to_tactic() {
    let mut session = tutorial_session();
    session.command(Command::TutorialNext);
    assert_eq!(step_id(&session), Some("t1"));
    assert_eq!(
        session.legal_actions(),
        [Action::ChooseTactic {
            tactic: arcanum_core::Tactic::EarlyBird
        }]
    );
}

/// C10 : en 1.3, une seule action : Endurance (la première) renforcée par le dé bleu.
#[test]
fn action_step_keeps_only_the_expected_action() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_3");
    let legal = session.legal_actions();
    assert_eq!(legal.len(), 1, "{legal:?}");
    assert!(matches!(
        &legal[0],
        Action::PlayCard {
            card,
            play: CardPlay::Strong {
                mana: ManaPayment::Die(0),
                ..
            },
        } if *card == CardId::new(DeedCard::Basic(Stamina), 2)
    ));
}

/// C11 : en 1.5, l'autre Endurance d'abord ; puis le trajet en un clic ou le premier pas ; après
/// le premier pas, seul le suivant.
#[test]
fn move_step_accepts_route_or_the_steps() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_5");
    let legal = session.legal_actions();
    assert!(
        legal.iter().all(|action| is_card(action, Stamina)),
        "{legal:?}"
    );
    play(&mut session, |action| is_card(action, Stamina));
    let legal = session.legal_actions();
    assert!(legal.contains(&Action::FollowRoute { to: hex(2, -3) }));
    assert!(legal.contains(&Action::MoveHero { to: hex(0, -1) }));
    assert!(
        !legal.contains(&Action::MoveHero { to: hex(1, -1) }),
        "forêt"
    );
    play(&mut session, |action| {
        *action == Action::MoveHero { to: hex(0, -1) }
    });
    assert_eq!(
        session.legal_actions(),
        [Action::MoveHero { to: hex(1, -2) }]
    );
}

/// C12 : l'étape avance seule quand sa condition devient vraie : 1.3 → 1.4.
#[test]
fn step_advances_when_its_condition_holds() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_3");
    play_index(&mut session, 0);
    assert_eq!(session.view().move_points, 4);
    assert_eq!(step_id(&session), Some("s1_4"));
}

/// Spec #472 : en 3.4, une carte par bulle (Marche, Célérité, Instinct), le déplacement une fois
/// les trois jouées.
#[test]
fn each_card_has_its_own_step() {
    let mut session = tutorial_session();
    for (step, wanted) in [("s3_4", March), ("s3_4s", Swiftness), ("s3_4i", Instinct)] {
        follow_to(&mut session, step);
        let legal = session.legal_actions();
        assert!(
            legal.iter().all(|action| is_card(action, wanted)),
            "{step} : {legal:?}"
        );
    }
    follow_to(&mut session, "s3_4b");
    assert!(
        session
            .legal_actions()
            .iter()
            .all(|action| matches!(action, Action::MoveHero { .. } | Action::FollowRoute { .. }))
    );
    follow_to(&mut session, "s3_5");
    assert_eq!(session.view().figure, Some(hex(4, -4)));
}

/// C14 : en 2.16 (compétence puis action avancée), toute compétence et toute action avancée offertes ; le tour 3 se joue
/// pareil.
#[test]
fn level_choice_is_free() {
    for choice in 0..2 {
        let mut session = tutorial_session();
        follow_to(&mut session, "s2_16");
        let legal = session.legal_actions();
        assert_eq!(legal.len(), 2, "{legal:?}");
        assert!(
            legal
                .iter()
                .all(|a| matches!(a, Action::ChooseSkill { .. }))
        );
        play_index(&mut session, choice);
        assert_eq!(step_id(&session), Some("s2_16"));
        let legal = session.legal_actions();
        assert_eq!(legal.len(), 3, "{legal:?}");
        assert!(
            legal
                .iter()
                .all(|a| matches!(a, Action::GainAdvancedAction { .. }))
        );
        play_index(&mut session, 2 - choice);
        follow_to(&mut session, "e1");
        assert_eq!(session.view().figure, Some(hex(4, -4)));
    }
}

/// C15 : en 1.10 et 2.15, la seule fin de tour légale est sans défausse.
#[test]
fn end_turn_step_discards_nothing() {
    let mut session = tutorial_session();
    for id in ["s1_10", "s2_15"] {
        follow_to(&mut session, id);
        let legal = session.legal_actions();
        assert!(
            matches!(legal.as_slice(), [Action::EndTurn { discard, .. }] if discard.is_empty()),
            "{id} : {legal:?}"
        );
    }
}

/// C16 : le retour en arrière est grisé et sans effet pendant le tutoriel.
#[test]
fn tutorial_disables_undo() {
    let catalog = french();
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_4");
    assert!(!session.controls(&catalog).undo.enabled);
    session.command(Command::Undo);
    assert_eq!(session.view().move_points, 4);
    assert_eq!(step_id(&session), Some("s1_4"));
}

/// C16 : replier le menu du village sans rien y faire ne reprend pas l'interaction.
#[test]
fn tutorial_keeps_an_untouched_interaction() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_7");
    session.command(Command::ToggleSiteMenu);
    assert!(session.view().interaction.is_some());
    assert_eq!(step_id(&session), Some("s1_7"));
}

/// C17 : les commandes qui ne changent pas la partie restent actives.
#[test]
fn tutorial_keeps_read_only_commands() {
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = tutorial_session().with_saves_dir(Some(dir.path().to_path_buf()));
    session.command(Command::OpenOffers);
    assert!(session.offers_window(&catalog).is_some());
    session.command(Command::CloseOffers);
    assert!(session.controls(&catalog).save.enabled);
    session.command(Command::Save);
    assert_eq!(std::fs::read_dir(dir.path()).expect("dossier").count(), 1);
    assert_eq!(step_id(&session), Some("b1"));
}

// ── Fin et sortie ───────────────────────────────────────────────────────────────────────────

/// C18 : « Terminer le tutoriel » sur E1 rend la partie libre, retour en arrière compris.
#[test]
fn finishing_the_tutorial_frees_the_game() {
    let catalog = french();
    let mut session = tutorial_session();
    follow_to(&mut session, "e1");
    assert_eq!(session.legal_actions(), []);
    session.command(Command::TutorialNext);
    assert_eq!(session.tutorial_step(), None);
    // Spec #157 : la première explication, `round_end`, vient aussitôt, puis la clairière voisine
    // de la mine ; « Compris » libère.
    assert_eq!(session.explanation(), Some("round_end"));
    session.command(Command::TutorialNext);
    assert_eq!(session.explanation(), Some("site_glade"));
    session.command(Command::TutorialNext);
    let legal = session.legal_actions();
    assert!(legal.iter().any(|a| is_card(a, Swiftness)), "{legal:?}");
    assert!(legal.iter().any(|a| matches!(a, Action::EndTurn { .. })));
    play(&mut session, |action| is_card(action, Swiftness));
    assert!(session.controls(&catalog).undo.enabled);
}

/// Spec #157, C1 : « Terminer le tutoriel » active les explications, aucune encore comprise.
#[test]
fn finishing_the_tutorial_starts_explanations() {
    let mut session = tutorial_session();
    follow_to(&mut session, "e1");
    assert_eq!(session.explanations(), None, "pas pendant les tours guidés");
    session.command(Command::TutorialNext);
    assert_eq!(session.explanations(), Some(&[][..]));
}

/// Spec #157, C1 : « Quitter le tutoriel » pendant les tours guidés coupe aussi les explications.
#[test]
fn quitting_the_tutorial_skips_explanations() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_3");
    session.command(Command::QuitTutorial);
    assert_eq!(session.explanations(), None);
    assert_eq!(session.explanation(), None);
}

/// Spec #157, C2 : après « Terminer le tutoriel », au début du tour 4, le deck est vide :
/// `round_end`, ciblant le deck puis le bouton d'annonce, puis `site_glade` (clairière voisine de la mine) ;
/// la fin de manche annoncée, `new_round` et `night` (MKUE p. 6, 3.a ; p. 4, 2.b à 2.g).
#[test]
fn round_end_follows_the_tutorial() {
    let mut session = tutorial_session();
    follow_to(&mut session, "e1");
    session.command(Command::TutorialNext);
    let view = session.view();
    assert_eq!((view.turn, view.round, view.deck_size), (4, 1, 0));
    assert_eq!(session.explanation(), Some("round_end"));
    assert_eq!(
        bubble(&session).targets,
        [
            TutorialTarget::Deck,
            TutorialTarget::Button(Command::OpenAnnounce)
        ]
    );
    session.command(Command::TutorialNext);
    // La mine (4, −4) est voisine de la clairière magique (4, −3).
    assert_eq!(session.explanation(), Some("site_glade"));
    session.command(Command::TutorialNext);
    assert_eq!(session.explanation(), None);
    play(&mut session, |action| *action == Action::AnnounceEndOfRound);
    assert_eq!(session.view().round, 2);
    assert_eq!(session.explanation(), Some("new_round"));
    session.command(Command::TutorialNext);
    assert_eq!(session.explanation(), Some("night"));
}

/// C19 : « Quitter le tutoriel » à n'importe quelle étape : la partie continue où elle en est.
#[test]
fn quitting_the_tutorial_keeps_the_game() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_3");
    let before = session.view();
    session.command(Command::QuitTutorial);
    assert_eq!(session.tutorial_step(), None);
    assert_eq!(session.view(), before);
    let legal = session.legal_actions();
    assert!(legal.iter().any(|a| is_card(a, Threaten)), "{legal:?}");
}

/// Spec #472 : le script compte 62 étapes, de B1 à E1.
#[test]
fn script_goes_from_welcome_to_the_end() {
    assert_eq!(TUTORIAL_SCRIPT.len(), 62);
    assert_eq!(TUTORIAL_SCRIPT[0].id, "b1");
    assert_eq!(TUTORIAL_SCRIPT[61].id, "e1");
}

// ── Sauvegarde ──────────────────────────────────────────────────────────────────────────────

/// C20 : une sauvegarde pendant le tutoriel écrit l'étape ; la recharger reprend le tutoriel à
/// cette étape, filtre compris. La sauvegarde automatique du tour 2 porte l'étape 2.1.
#[test]
fn tutorial_step_survives_save_and_load() {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = tutorial_session().with_saves_dir(Some(dir.path().to_path_buf()));
    follow_to(&mut session, "s1_5");
    session.command(Command::Save);
    let manual = std::fs::read_dir(dir.path())
        .expect("dossier")
        .map(|entry| entry.expect("entrée").path())
        .find(|path| !path.ends_with("auto.json"))
        .expect("sauvegarde écrite");
    let reloaded = GameSession::from_save(&manual).expect("sauvegarde lue");
    assert_eq!(step_id(&reloaded), Some("s1_5"));
    let legal = reloaded.legal_actions();
    assert!(
        legal.iter().all(|action| is_card(action, Stamina)),
        "{legal:?}"
    );

    follow_to(&mut session, "d3");
    let auto = GameSession::from_save(&dir.path().join("auto.json")).expect("auto lue");
    assert_eq!(step_id(&auto), Some("d3"));
    assert_eq!(auto.view().turn, 2);
}

/// C20 et L2 : « Charger… » pendant le tutoriel reprend l'étape de la sauvegarde, ou aucune pour
/// une partie sans tutoriel.
#[test]
fn loading_a_save_takes_its_tutorial_step() {
    let manual = |dir: &std::path::Path| {
        arcanum_persistance::list(dir)
            .iter()
            .position(|entry| !entry.is_auto())
            .expect("sauvegarde listée")
    };
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = tutorial_session().with_saves_dir(Some(dir.path().to_path_buf()));
    follow_to(&mut session, "s1_3");
    session.command(Command::Save);
    follow_to(&mut session, "s1_5");
    session.command(Command::OpenLoad);
    session.command(Command::Load(manual(dir.path())));
    assert_eq!(step_id(&session), Some("s1_3"));

    let normal = tempfile::tempdir().expect("dossier temporaire");
    let mut free =
        GameSession::new(tutorial_config()).with_saves_dir(Some(normal.path().to_path_buf()));
    free.run_frame();
    free.command(Command::Save);
    let mut session = tutorial_session().with_saves_dir(Some(normal.path().to_path_buf()));
    session.command(Command::OpenLoad);
    session.command(Command::Load(manual(normal.path())));
    assert_eq!(session.tutorial_step(), None);
}

/// Spec #472 : une sauvegarde de la v0.6.0 faite pendant le tutoriel n'a que la place de l'étape
/// dans l'ancien script : la partie continue librement, avec les explications.
#[test]
fn old_tutorial_save_resumes_as_an_explained_free_game() {
    let old = repository_assets_dir()
        .join("../crates/arcanum-persistance/tests/temoins/v0.6.0/tutoriel-tour-3.json");
    let session = GameSession::from_save(&old).expect("témoin lu");
    assert_eq!(session.tutorial_step(), None);
    assert!(session.explanations().is_some());
    assert_eq!(session.view().turn, 3);
}

// ── Écran de nouvelle partie ────────────────────────────────────────────────────────────────

fn form_screen(client: &ClientSession) -> NewGameScreen {
    client
        .new_game_screen(&french())
        .expect("écran de nouvelle partie")
}

/// C2 : l'étape Scénario a une case « Tutoriel », cochée par défaut, avec son aide.
#[test]
fn tutorial_checked_by_default() {
    let screen = form_screen(&launch());
    let tutorial = screen.tutorial.expect("case Tutoriel");
    assert_eq!(tutorial.label, "Tutoriel");
    assert!(tutorial.checked);
    assert_eq!(tutorial.command, Command::ToggleTutorial);
    assert_eq!(
        tutorial.help,
        "Une partie guidée pour apprendre le jeu, pendant les trois premiers tours."
    );
}

/// C4 : case cochée, Tovak choisi et les autres héros grisés, la graine et le fantôme figés.
#[test]
fn tutorial_locks_other_choices() {
    let mut client = launch();
    client.command(Command::ChooseStep(NewGameStep::Hero));
    let screen = form_screen(&client);
    let heroes: Vec<(Hero, bool, bool)> = screen
        .heroes
        .iter()
        .map(|hero| (hero.hero, hero.selected, hero.enabled))
        .collect();
    assert!(heroes.contains(&(Hero::Tovak, true, true)), "{heroes:?}");
    assert!(
        heroes
            .iter()
            .filter(|(hero, ..)| *hero != Hero::Tovak)
            .all(|(_, selected, enabled)| !selected && !enabled),
        "{heroes:?}"
    );
    assert_eq!(
        screen.hero_locked.as_deref(),
        Some("Le tutoriel se joue avec Tovak.")
    );
    assert_eq!(
        screen.seed_locked.as_deref(),
        Some("Imposé par le tutoriel.")
    );

    client.command(Command::ChooseStep(NewGameStep::Options));
    let screen = form_screen(&client);
    let NewGameSheet::Options(options) = screen.sheet else {
        panic!("étape Options");
    };
    let dummy = options.dummy.expect("case du fantôme");
    assert!(!dummy.checked, "sans joueur fantôme");
    assert!(!dummy.hero_enabled);
    assert_eq!(dummy.locked.as_deref(), Some("Imposé par le tutoriel."));
}

/// C5 : case décochée, rien n'est figé.
#[test]
fn unchecked_tutorial_locks_nothing() {
    let mut client = launch();
    client.command(Command::ToggleTutorial);
    let screen = form_screen(&client);
    assert!(!screen.tutorial.expect("case").checked);
    assert!(screen.heroes.iter().all(|hero| hero.enabled));
    assert_eq!(screen.hero_locked, None);
    assert_eq!(screen.seed_locked, None);
}

/// C6 : le récapitulatif nomme le tutoriel à la place du héros et du fantôme.
#[test]
fn recap_names_the_tutorial() {
    let mut client = launch();
    client.command(Command::ChooseHero(Hero::Goldyx));
    assert_eq!(
        form_screen(&client).recap,
        "Première reconnaissance · Tovak · tutoriel"
    );
}

/// C7 : la case n'existe que pour Première reconnaissance, et revient cochée.
#[test]
fn only_first_reconnaissance_has_a_tutorial() {
    let mut client = launch();
    client.command(Command::ChooseScenario(ScenarioId::SoloConquest));
    let screen = form_screen(&client);
    assert_eq!(screen.tutorial, None);
    assert!(screen.heroes.iter().all(|hero| hero.enabled));
    client.command(Command::ChooseScenario(ScenarioId::FirstReconnaissance));
    assert!(form_screen(&client).tutorial.expect("case").checked);
}

// ── Bulle, surlignage, Menu, Entrée ─────────────────────────────────────────────────────────

fn english() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("en".into()),
    )
    .expect("fichier de langue du dépôt")
}

fn bubble(session: &GameSession) -> TutorialBubble {
    session.tutorial_bubble(&french()).expect("une bulle")
}

fn stamina(copy: u16) -> CardId {
    CardId::new(DeedCard::Basic(Stamina), copy)
}

/// Interface : la bulle de B1 a l'avancement, le texte, « Suivant » (Entrée) et « Quitter le
/// tutoriel », et aucune cible (bulle au centre).
#[test]
fn welcome_bubble_has_next_and_quit() {
    let bubble = bubble(&tutorial_session());
    assert_eq!(bubble.progress, "Tutoriel : 1/67");
    assert!(
        bubble.text.starts_with("Vous êtes un Mage Knight"),
        "{}",
        bubble.text
    );
    let next = bubble.next.expect("Suivant");
    assert_eq!(next.label, "Suivant");
    assert_eq!(next.command, Command::TutorialNext);
    assert_eq!(next.shortcut.as_deref(), Some("Entrée"));
    assert_eq!(bubble.quit.label, "Quitter le tutoriel");
    assert_eq!(bubble.quit.command, Command::QuitTutorial);
    assert_eq!(bubble.targets, []);
}

/// C18 : la dernière bulle a « Terminer le tutoriel ».
#[test]
fn last_bubble_finishes_the_tutorial() {
    let mut session = tutorial_session();
    follow_to(&mut session, "e1");
    let bubble = bubble(&session);
    assert_eq!(bubble.progress, "Tutoriel : 67/67");
    assert_eq!(
        bubble.next.map(|next| next.label).as_deref(),
        Some("Compris")
    );
    assert_eq!(bubble.targets, []);
}

/// Interface : une étape d'action n'a pas de « Suivant » ; en 1.3 la cible est la première
/// Endurance, puis, la fenêtre du mana ouverte, le dé bleu (la seule action acceptée).
#[test]
fn mana_step_target_follows_the_window() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_3");
    let first = bubble(&session);
    assert_eq!(first.next, None);
    // Le bouton d'effet, pointé, puis la carte, surlignée.
    assert_eq!(
        first.targets,
        [
            TutorialTarget::Button(Command::Play(0)),
            TutorialTarget::Card(stamina(2))
        ]
    );
    session.command(Command::ChooseMana {
        card: stamina(2),
        option: 0,
        discard: None,
    });
    assert_eq!(
        bubble(&session).targets,
        [TutorialTarget::Button(Command::Play(0))]
    );
}

/// Interface : en 1.5, l'autre Endurance, puis le village.
#[test]
fn move_step_target_goes_from_card_to_village() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_5");
    assert_eq!(
        bubble(&session).targets,
        [
            TutorialTarget::Button(Command::Play(0)),
            TutorialTarget::Card(stamina(1)),
            TutorialTarget::Move
        ]
    );
    play(&mut session, |action| is_card(action, Stamina));
    assert_eq!(bubble(&session).targets, [TutorialTarget::Hex(hex(2, -3))]);
}

/// Interface : en fin de tour, « Finir le tour… », puis « Finir le tour » dans la fenêtre (en
/// 2.15 : en 1.10, la main est vide et le premier bouton finit le tour).
#[test]
fn end_turn_target_follows_the_window() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s2_15");
    assert_eq!(
        bubble(&session).targets,
        [TutorialTarget::Button(Command::OpenEndTurn)]
    );
    session.command(Command::OpenEndTurn);
    assert_eq!(
        bubble(&session).targets,
        [TutorialTarget::Button(Command::ConfirmEndTurn)]
    );
}

/// Interface, 2.16 : la compétence encadrée, la cible passe à l'offre ; spec #369, C24 (test
/// modifié) : une carte encadrée aussi, à « Valider ».
#[test]
fn level_skill_target_moves_to_the_offer_once_framed() {
    let mut session = tutorial_session();
    follow_to(&mut session, "s2_16");
    assert_eq!(bubble(&session).targets, [TutorialTarget::LevelSkills]);
    let skill = session
        .legal_actions()
        .iter()
        .find_map(|action| match action {
            Action::ChooseSkill { skill } => Some(*skill),
            _ => None,
        })
        .expect("une compétence offerte");
    session.command(Command::SelectSkill(skill));
    assert_eq!(bubble(&session).targets, [TutorialTarget::LevelOffer]);
    let window = |session: &GameSession| {
        session
            .screen(&french())
            .level_choice
            .expect("la fenêtre du niveau pair")
    };
    let card = window(&session)
        .advanced_actions
        .iter()
        .find_map(|shown| shown.select)
        .expect("une carte à encadrer");
    session.command(card);
    let validate = window(&session)
        .validate
        .and_then(|button| button.command)
        .expect("« Valider » actif");
    assert_eq!(bubble(&session).targets, [TutorialTarget::Button(validate)]);
}

/// Interface : chaque étape a une cible, sauf B1 et E1 (bulles au centre).
#[test]
fn every_step_but_welcome_and_end_has_a_target() {
    let mut session = tutorial_session();
    while let Some(step) = session.tutorial() {
        let targets = bubble(&session).targets;
        assert_eq!(
            targets.is_empty(),
            ["b1", "e1"].contains(&step.id),
            "{} : {targets:?}",
            step.id
        );
        if step.id == "e1" {
            break;
        }
        follow(&mut session);
    }
}

/// Libellés : chaque étape a son texte en français et en anglais.
#[test]
fn every_step_has_a_text_in_both_languages() {
    for catalog in [french(), english()] {
        for step in &TUTORIAL_SCRIPT {
            let key = format!("tutorial.step.{}", step.id);
            assert!(catalog.keys().contains(&key), "{key}");
        }
    }
}

/// Raccourcis : Entrée vaut « Suivant », puis « Terminer le tutoriel ».
#[test]
fn enter_follows_the_bubble() {
    let mut session = tutorial_session();
    session.shortcut(Shortcut::Confirm);
    assert_eq!(step_id(&session), Some("t1"));
    follow_to(&mut session, "e1");
    session.shortcut(Shortcut::Confirm);
    assert_eq!(session.tutorial_step(), None);
}

/// C19 : le Menu a « Quitter le tutoriel » pendant le tutoriel, et plus après.
#[test]
fn menu_quits_the_tutorial() {
    let catalog = french();
    let mut session = tutorial_session();
    let quit = |session: &GameSession| {
        session
            .menu_bar(&catalog)
            .items
            .into_iter()
            .find_map(|item| match item {
                MenuItem::Entry(entry) if entry.command == Command::QuitTutorial => Some(entry),
                _ => None,
            })
    };
    let entry = quit(&session).expect("ligne du Menu");
    assert_eq!(entry.label, "Quitter le tutoriel");
    assert!(entry.enabled);
    session.command(entry.command);
    assert_eq!(quit(&session), None);
    assert_eq!(session.tutorial_bubble(&catalog), None);
}

// ── Parties préparées ───────────────────────────────────────────────────────────────────────

/// Interface : `tutoriel-tour-2` (étape d3) et `tutoriel-tour-3` (étape map), les sauvegardes
/// automatiques du début des tours 2 et 3, pour vérifier à l'œil sans rejouer le début. Régénérer
/// avec `ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui --test tutoriel`.
#[test]
fn tutorial_prepared_games_start_their_turn() {
    let parties = repository_assets_dir()
        .join("..")
        .join("scripts")
        .join("parties");
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = tutorial_session().with_saves_dir(Some(dir.path().to_path_buf()));
    for (name, step, turn) in [("tutoriel-tour-2", "d3", 2), ("tutoriel-tour-3", "map", 3)] {
        follow_to(&mut session, step);
        let auto = dir.path().join("auto.json");
        let path = parties.join(format!("{name}.json"));
        check_prepared(&auto, &path);
        let prepared = GameSession::from_save(&path).unwrap_or_else(|error| {
            panic!(
                "{} : {error:?} (ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui --test tutoriel)",
                path.display()
            )
        });
        assert_eq!(step_id(&prepared), Some(step), "{name}");
        assert_eq!(prepared.view().turn, turn, "{name}");
        assert_eq!(
            prepared.view(),
            session.view(),
            "{name} périmée : régénérer"
        );
    }
}

/// Issue #379 : une partie préparée ne garde rien de l'heure de sa génération, ni la date, ni
/// l'identifiant de partie, ni le temps de jeu (non nul sur une machine lente).
#[test]
fn prepared_game_keeps_nothing_of_its_generation_time() {
    let path = repository_assets_dir()
        .join("..")
        .join("scripts")
        .join("parties")
        .join("tutoriel-tour-2.json");
    let mut later = arcanum_persistance::load(&path).expect("partie préparée");
    later.summary.saved_at = "2030-05-06T07:08:09+00:00".to_string();
    later.game_id = Some(arcanum_persistance::GameId(
        "tirée de l'horloge".to_string(),
    ));
    later.played_seconds = 42;
    let dir = tempfile::tempdir().expect("dossier temporaire");
    // Une copie : un autre test écrit la partie du dépôt pendant la régénération.
    let copy = dir.path().join("copie.json");
    std::fs::copy(&path, &copy).expect("copie");
    let saved = arcanum_persistance::save(dir.path(), "later", &later).expect("sauvegarde");
    check_prepared(&saved, &copy);
}

/// Issue #378 : `tutoriel-niveau-2`, le tutoriel suivi jusqu'au choix du niveau 2 (étape 2.16)
/// puis enregistré. Régénérer avec `ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui --test
/// tutoriel`.
#[test]
fn tutorial_prepared_game_offers_the_level_choice() {
    let path = repository_assets_dir()
        .join("..")
        .join("scripts")
        .join("parties")
        .join("tutoriel-niveau-2.json");
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = tutorial_session().with_saves_dir(Some(dir.path().to_path_buf()));
    follow_to(&mut session, "s2_16");
    check_saved(&mut session, dir.path(), &path);
    let prepared = GameSession::from_save(&path).unwrap_or_else(|error| {
        panic!(
            "{} : {error:?} (ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui --test tutoriel)",
            path.display()
        )
    });
    assert_eq!(step_id(&prepared), Some("s2_16"));
    assert!(
        prepared
            .legal_actions()
            .iter()
            .all(|action| matches!(action, Action::ChooseSkill { .. }))
    );
    assert_eq!(prepared.view(), session.view(), "périmée : régénérer");
}

/// Enregistre la partie par la commande « Enregistrer » et la compare à celle de `path`.
fn check_saved(session: &mut GameSession, saves: &std::path::Path, path: &std::path::Path) {
    session.command(Command::Save);
    let saved = std::fs::read_dir(saves)
        .expect("dossier")
        .map(|entry| entry.expect("entrée").path())
        .find(|path| !path.ends_with("auto.json"))
        .expect("sauvegarde écrite");
    check_prepared(&saved, path);
}

/// C10 : l'écran se construit sur les actions filtrées : en 1.3, la fenêtre du mana n'offre que le
/// dé bleu, et son bouton joue l'action acceptée.
#[test]
fn screen_offers_only_the_expected_payment() {
    let catalog = french();
    let mut session = tutorial_session();
    follow_to(&mut session, "s1_3");
    session.command(Command::ChooseMana {
        card: stamina(2),
        option: 0,
        discard: None,
    });
    let prompt = session
        .screen(&catalog)
        .mana_prompt
        .expect("fenêtre du mana");
    let payments: Vec<Command> = prompt
        .payments
        .iter()
        .map(|button| button.command)
        .collect();
    assert_eq!(payments, [Command::Play(0)], "{:?}", prompt.payments);
    session.command(Command::Play(0));
    session.run_frame();
    assert_eq!(step_id(&session), Some("s1_4"));
}

/// Spec #157, Interface : `explications-fin-de-manche` (tutoriel fini, début du tour 4 :
/// `round_end`) et `explications-nuit` (manche 2 de Nuit, choix de la tactique : `new_round` puis
/// `night`), sauvegardées depuis la suite du tutoriel. Régénérer avec
/// `ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui --test tutoriel`.
#[test]
fn explanation_prepared_games_follow_the_tutorial() {
    let parties = repository_assets_dir()
        .join("..")
        .join("scripts")
        .join("parties");
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = tutorial_session().with_saves_dir(Some(dir.path().to_path_buf()));
    follow_to(&mut session, "e1");
    session.command(Command::TutorialNext);
    let check = |session: &mut GameSession, name: &str, shown: &str| {
        let path = parties.join(format!("{name}.json"));
        check_saved(session, dir.path(), &path);
        let mut prepared = GameSession::from_save(&path).unwrap_or_else(|error| {
            panic!(
                "{} : {error:?} (ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui --test tutoriel)",
                path.display()
            )
        });
        prepared.run_frame();
        assert_eq!(prepared.explanation(), Some(shown), "{name}");
        assert_eq!(
            prepared.view(),
            session.view(),
            "{name} périmée : régénérer"
        );
    };
    check(&mut session, "explications-fin-de-manche", "round_end");
    session.command(Command::TutorialNext);
    session.command(Command::TutorialNext);
    play(&mut session, |action| *action == Action::AnnounceEndOfRound);
    check(&mut session, "explications-nuit", "new_round");
}
