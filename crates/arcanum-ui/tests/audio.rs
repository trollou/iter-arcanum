//! Spec 081 (audio), côté arcanum-ui : événements entendus, situation sonore et commandes de volume.
//! Aucune règle du livret ici : chaque test cite le cas de la spec.

mod support;

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;

use arcanum_audio::{AudioCommand, AudioDirector, Battle, Cue, Landscape, Outcome, SoundSituation};
use arcanum_core::{
    Action, CardPlay, Event, GameEndReason, PlayerEvent, PlayerId, Scenario, ScenarioId, TimeOfDay,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::{SaveGame, save_auto};
use arcanum_ui::{
    ClientSession, Command, GameSession, button_clicks, game_outcome, repository_assets_dir,
};
use arene::{
    ORCS_2, PLAIN_SW, PLAIN_W, Sandbox, Units, VILLAGE, arena_events, card, challenge, diggers,
    prowlers,
};
use support::{first_reconnaissance_config, past_tactic_choice, session_of, started_session};

fn seed() -> u64 {
    7
}

/// Une partie neuve de Première reconnaissance, lancée depuis l'écran de lancement, sans
/// tutoriel (spec #156).
fn new_game() -> ClientSession {
    let mut client = ClientSession::launch(None).with_seed_source(seed);
    client.command(Command::ChooseScenario(ScenarioId::FirstReconnaissance));
    client.command(Command::ToggleTutorial);
    client.command(Command::StartNewGame);
    client.run_frame();
    client
}

fn game(client: &ClientSession) -> &GameSession {
    client.game().expect("une partie en cours")
}

/// Joue l'action légale `wanted` par l'écran, comme un clic.
fn play_where(client: &mut ClientSession, wanted: impl Fn(&Action) -> bool) {
    let index = game(client)
        .legal_actions()
        .iter()
        .position(wanted)
        .expect("action légale");
    client.command(Command::Play(index));
    client.run_frame();
}

/// Passe le choix de la tactique (spec 060) puis joue une carte de côté.
fn play_a_card_sideways(client: &mut ClientSession) {
    if game(client)
        .legal_actions()
        .iter()
        .any(|action| matches!(action, Action::ChooseTactic { .. }))
    {
        play_where(client, |action| {
            matches!(action, Action::ChooseTactic { .. })
        });
    }
    play_where(client, |action| {
        matches!(
            action,
            Action::PlayCard {
                play: CardPlay::Sideways(_),
                ..
            }
        )
    });
}

fn played_cards(events: &[PlayerEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, PlayerEvent::CardPlayed { .. }))
        .count()
}

#[test]
fn new_game_events_are_heard_once() {
    // C6 : la mise en place est entendue, une seule fois. Le premier jour n'a pas de
    // `RoundStarted` : son coq vient de `GameStarted` (spec 081, table des effets).
    let mut client = new_game();
    let heard = client.take_heard_events();
    assert!(
        matches!(heard.first(), Some(PlayerEvent::GameStarted { .. })),
        "{heard:?}"
    );
    assert_eq!(client.take_heard_events(), vec![]);
}

#[test]
fn undo_replays_no_sound() {
    // C7 : après un coup et Revenir en arrière, rien ; le coup rejoué est entendu.
    let mut client = new_game();
    client.take_heard_events();
    play_a_card_sideways(&mut client);
    assert_eq!(played_cards(&client.take_heard_events()), 1);
    client.command(Command::Undo);
    client.run_frame();
    assert_eq!(client.take_heard_events(), vec![]);
    play_where(&mut client, |action| {
        matches!(
            action,
            Action::PlayCard {
                play: CardPlay::Sideways(_),
                ..
            }
        )
    });
    assert_eq!(played_cards(&client.take_heard_events()), 1);
}

#[test]
fn loaded_game_is_not_replayed() {
    // C8 : « Continuer », puis la fenêtre de chargement en cours de partie.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut saved = started_session(first_reconnaissance_config(3));
    past_tactic_choice(&mut saved);
    let game_save = SaveGame::from_runner(saved.runner(), "2026-11-20 20:00").expect("sauvegarde");
    save_auto(dir.path(), &game_save).expect("écriture");

    let mut client = ClientSession::launch(Some(dir.path().to_path_buf()));
    client.command(Command::ContinueGame);
    client.run_frame();
    assert!(client.game().is_some(), "partie reprise");
    assert_eq!(client.take_heard_events(), vec![]);

    // Une partie neuve entendue, puis une sauvegarde chargée par-dessus : rien de rejoué.
    let mut client = ClientSession::launch(Some(dir.path().to_path_buf())).with_seed_source(seed);
    client.command(Command::StartNewGame);
    client.run_frame();
    assert_ne!(client.take_heard_events(), vec![]);
    client.command(Command::OpenLoad);
    client.command(Command::Load(0));
    client.run_frame();
    assert_eq!(client.take_heard_events(), vec![]);
}

#[test]
fn heard_events_are_filtered_for_the_player() {
    // C9 : la pioche mélangée s'entend sans l'ordre des cartes (ADR 0002).
    let mut client = new_game();
    let heard = client.take_heard_events();
    assert_eq!(
        heard,
        game(&client).runner().log().filtered_for(PlayerId::SOLO)
    );
    assert!(
        heard
            .iter()
            .any(|event| matches!(event, PlayerEvent::DeckShuffled { player, .. } if *player == PlayerId::SOLO)),
        "{heard:?}"
    );
}

// --- Situation sonore ---

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

/// Une partie de bac à sable à ce moment de la journée, suivie de `more`.
fn sandbox_with(time: TimeOfDay, more: Vec<Event>) -> ClientSession {
    let mut events = Sandbox {
        figure: Some(PLAIN_W),
        placed: vec![(prowlers(), ORCS_2)],
        time,
        ..Sandbox::default()
    }
    .events();
    events.extend(more);
    ClientSession::launch(None).with_game(session_of(events))
}

#[test]
fn situation_follows_the_screen() {
    // C10
    let mut client = ClientSession::launch(None);
    assert_eq!(client.sound_situation(), SoundSituation::Title);
    client = new_game();
    assert_eq!(
        client.sound_situation(),
        SoundSituation::Exploration(TimeOfDay::Day, Some(Landscape::Open))
    );
    client.command(Command::OpenNewGame);
    assert_eq!(client.sound_situation(), SoundSituation::Title);
    let night = sandbox_with(TimeOfDay::Night, vec![]);
    assert_eq!(
        night.sound_situation(),
        SoundSituation::Exploration(TimeOfDay::Night, Some(Landscape::Open))
    );
}

#[test]
fn situation_in_combat_and_after_game_end() {
    // C11 : en combat, « Voir le plateau » compris ; puis la partie finie.
    let combat = Event::CombatStarted {
        player: PlayerId::SOLO,
        enemies: vec![(ORCS_2, prowlers())],
    };
    let mut client = sandbox_with(TimeOfDay::Night, vec![combat]);
    assert_eq!(
        client.sound_situation(),
        SoundSituation::Combat(TimeOfDay::Night, Some(Landscape::Open), Battle::Field)
    );
    let toggle = client
        .game()
        .and_then(|game| game.combat_screen(&french()))
        .expect("écran de combat")
        .board_toggle
        .command;
    client.command(toggle);
    assert_eq!(
        client.sound_situation(),
        SoundSituation::Combat(TimeOfDay::Night, Some(Landscape::Open), Battle::Field)
    );

    let ended = Event::GameEnded {
        reason: GameEndReason::LastRound,
    };
    let finished = sandbox_with(TimeOfDay::Day, vec![ended]);
    assert_eq!(
        finished.sound_situation(),
        SoundSituation::GameOver(TimeOfDay::Day, Outcome::Victory)
    );
}

#[test]
fn situation_returns_to_exploration_once_combat_ended() {
    // C11, issue #18 : le combat fini reste dans la vue jusqu'à la fin du tour, mais l'écran
    // est revenu au plateau : la musique de combat doit laisser place à celle du moment.
    let started = Event::CombatStarted {
        player: PlayerId::SOLO,
        enemies: vec![(ORCS_2, prowlers())],
    };
    let ended = Event::CombatEnded {
        player: PlayerId::SOLO,
    };
    let client = sandbox_with(TimeOfDay::Night, vec![started, ended]);
    assert_eq!(
        client.sound_situation(),
        SoundSituation::Exploration(TimeOfDay::Night, Some(Landscape::Open))
    );
}

#[test]
fn combat_outcome_tells_whether_every_enemy_was_defeated() {
    // Issue #209 : échec si un ennemi reste invaincu à la fin du combat ; victoire sans combat.
    let player = PlayerId::SOLO;
    let started = Event::CombatStarted {
        player,
        enemies: vec![(ORCS_2, prowlers())],
    };
    let defeated = Event::EnemiesDefeated {
        player,
        enemies: vec![prowlers()],
        fame: 2,
    };
    let ended = Event::CombatEnded { player };
    let won = sandbox_with(
        TimeOfDay::Day,
        vec![started.clone(), defeated, ended.clone()],
    );
    assert_eq!(won.combat_outcome(), Outcome::Victory);
    let lost = sandbox_with(TimeOfDay::Day, vec![started, ended]);
    assert_eq!(lost.combat_outcome(), Outcome::Defeat);
    let no_combat = sandbox_with(TimeOfDay::Day, vec![]);
    assert_eq!(no_combat.combat_outcome(), Outcome::Victory);
}

#[test]
fn game_over_tells_victory_or_defeat() {
    // C28 : une ligne par case du tableau de la spec.
    use GameEndReason::*;
    use Outcome::*;
    let cases = [
        (ScenarioId::SoloConquest, AllCitiesConquered, Victory),
        (ScenarioId::SoloConquest, LastRound, Defeat),
        (ScenarioId::FirstReconnaissance, CityRevealed, Victory),
        (ScenarioId::FirstReconnaissance, LastRound, Defeat),
        (ScenarioId::Sandbox, LastRound, Victory),
    ];
    // Spec #439 (C40) : ces scénarios ne regardent pas si un humain a gagné.
    for (scenario, reason, expected) in cases {
        for human_won in [false, true] {
            assert_eq!(
                game_outcome(Some(scenario), reason, human_won),
                expected,
                "{scenario:?}, {reason:?}"
            );
        }
    }
    // Issue #534 : à plusieurs, victoire si un humain est parmi les vainqueurs ; en coopération,
    // les vainqueurs sont toute l'équipe ou personne (MKUE p. 20, *Scoring*).
    for scenario in [
        ScenarioId::BlitzConquest,
        ScenarioId::FullConquest,
        ScenarioId::BlitzCooperation,
        ScenarioId::FullCooperation,
    ] {
        for reason in [AllCitiesConquered, LastRound] {
            assert_eq!(
                game_outcome(Some(scenario), reason, true),
                Victory,
                "{scenario:?}, {reason:?}"
            );
            assert_eq!(
                game_outcome(Some(scenario), reason, false),
                Defeat,
                "{scenario:?}, {reason:?}"
            );
        }
    }
    // La vue porte le scénario : Première reconnaissance perdue.
    let mut events = Sandbox {
        scenario: Scenario::first_reconnaissance().without_dummy(),
        figure: Some(PLAIN_W),
        ..Sandbox::default()
    }
    .events();
    events.push(Event::GameEnded { reason: LastRound });
    let client = ClientSession::launch(None).with_game(session_of(events));
    assert_eq!(
        client.sound_situation(),
        SoundSituation::GameOver(TimeOfDay::Day, Defeat)
    );
}

// --- Spec #17 : paysage et assaut d'une cité ---

/// Forêt de la tuile de départ (`docs/reference/bac-a-sable.md`).
const START_FOREST: arcanum_core::Hex = arcanum_core::Hex::new(1, -1);

#[test]
fn forest_ambience_by_day() {
    // Spec #17, C12 et C13 : le paysage de la case du héros ; une seule ambiance la nuit.
    for time in [TimeOfDay::Day, TimeOfDay::Night] {
        let events = Sandbox {
            figure: Some(START_FOREST),
            time,
            ..Sandbox::default()
        }
        .events();
        let situation = ClientSession::launch(None)
            .with_game(session_of(events))
            .sound_situation();
        assert_eq!(
            situation,
            SoundSituation::Exploration(time, Some(Landscape::Forest))
        );
        let ambience = match time {
            TimeOfDay::Day => arcanum_audio::Ambience::Forest,
            TimeOfDay::Night => arcanum_audio::Ambience::Night,
        };
        assert_eq!(situation.ambience(None), Some(ambience));
    }
}

/// Joue l'action légale égale à `wanted`.
fn play_exactly(client: &mut ClientSession, wanted: &Action) {
    play_where(client, |action| action == wanted);
}

#[test]
fn city_assault_plays_city_music() {
    // Spec #17, C16 et C17 : l'assaut d'une cité (spec 062) a sa musique ; revenir en arrière
    // avant l'assaut ramène celle de l'exploration.
    let decor = arene::City {
        figure: arene::NEAR_CITY,
        face_up: true,
        ..arene::City::default()
    };
    let mut client = ClientSession::launch(None).with_game(session_of(decor.events()));
    play_exactly(
        &mut client,
        &arene::basic(arene::card(arcanum_core::BasicAction::March, 1)),
    );
    play_exactly(&mut client, &Action::MoveHero { to: arene::CITY });
    let situation = client.sound_situation();
    assert!(
        matches!(
            situation,
            SoundSituation::Combat(TimeOfDay::Day, _, Battle::CityAssault)
        ),
        "{situation:?}"
    );
    assert_eq!(situation.music(), Some(arcanum_audio::Music::CityCombat));
    client.command(Command::Undo);
    client.run_frame();
    assert!(
        matches!(
            client.sound_situation(),
            SoundSituation::Exploration(TimeOfDay::Day, _)
        ),
        "{:?}",
        client.sound_situation()
    );
}

#[test]
fn field_combat_is_not_a_city_assault() {
    // Spec #17, C15 : un combat hors cité garde la musique de combat.
    let combat = Event::CombatStarted {
        player: PlayerId::SOLO,
        enemies: vec![(ORCS_2, prowlers())],
    };
    let situation = sandbox_with(TimeOfDay::Day, vec![combat]).sound_situation();
    assert_eq!(
        situation,
        SoundSituation::Combat(TimeOfDay::Day, Some(Landscape::Open), Battle::Field)
    );
    assert_eq!(situation.music(), Some(arcanum_audio::Music::Combat));
}

// --- Spec #17 : clics de bouton (C8, C11) ---

#[test]
fn click_sounds() {
    // Spec #17, C8 et C9 : chaque bouton cliqué de l'image est compté, rien d'autre.
    use egui::output::OutputEvent;
    use egui::{Role, WidgetInfo};
    let button = || WidgetInfo::labeled(Role::Button, true, "Fin du tour");
    let events = [
        OutputEvent::Clicked(button()),
        OutputEvent::Clicked(button()),
        OutputEvent::FocusGained(button()),
        OutputEvent::Clicked(WidgetInfo::labeled(Role::Slider, true, "Volume")),
    ];
    assert_eq!(button_clicks(&events), 2);
}

#[test]
fn keyboard_shortcut_gives_no_click() {
    // Spec #17, C11 : un raccourci clavier ne passe par aucun bouton, egui ne sort rien.
    assert_eq!(button_clicks(&[]), 0);
}

// --- Volumes ---

use arcanum_audio::SoundCategory;
use arcanum_persistance::preferences::{PREFERENCES_FILE, Preferences, load as load_preferences};
use arcanum_ui::{LanguageChoices, WindowRequest};

/// L'écran de lancement, préférences par défaut écrites dans `path`, fenêtre ouverte.
fn preferences_open(path: std::path::PathBuf) -> ClientSession {
    let mut client = ClientSession::launch(None).with_preferences(
        Preferences::default(),
        Some(path),
        LanguageChoices::default(),
    );
    client.command(Command::OpenPreferences);
    client.take_window_requests();
    client
}

#[test]
fn volume_applies_live_and_saves_on_release() {
    // C20
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(PREFERENCES_FILE);
    let mut client = preferences_open(path.clone());
    client.command(Command::SetVolume(SoundCategory::Music, 30));
    let volumes = client.preferences().volumes;
    assert_eq!(volumes.music, 30);
    assert!(
        client
            .take_window_requests()
            .contains(&WindowRequest::Volumes(volumes))
    );
    assert!(!path.exists(), "rien d'écrit pendant le glissé");
    client.command(Command::SaveVolumes);
    assert_eq!(load_preferences(&path).expect("écrit").volumes.music, 30);
}

#[test]
fn dragging_a_volume_plays_its_sample() {
    // C21 : un échantillon par glissé, arrêté au lâcher.
    for category in [
        SoundCategory::Master,
        SoundCategory::Music,
        SoundCategory::Ambience,
        SoundCategory::Effects,
    ] {
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let mut client = preferences_open(dir.path().join(PREFERENCES_FILE));
        let previews = |client: &mut ClientSession| -> Vec<WindowRequest> {
            client
                .take_window_requests()
                .into_iter()
                .filter(|request| matches!(request, WindowRequest::Preview(_)))
                .collect()
        };
        client.command(Command::SetVolume(category, 40));
        assert_eq!(
            previews(&mut client),
            vec![WindowRequest::Preview(Some(category))],
            "{category:?}"
        );
        client.command(Command::SetVolume(category, 45));
        assert_eq!(previews(&mut client), vec![], "{category:?}");
        client.command(Command::SaveVolumes);
        assert_eq!(
            previews(&mut client),
            vec![WindowRequest::Preview(None)],
            "{category:?}"
        );
    }
}

#[test]
fn unsaved_volumes_show_message() {
    // C22 : comme la spec 080 C21, le volume vaut pour la session.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let blocker = dir.path().join("fichier");
    std::fs::write(&blocker, "pas un dossier").expect("fichier");
    let mut client = preferences_open(blocker.join(PREFERENCES_FILE));
    client.command(Command::SetVolume(SoundCategory::Effects, 10));
    client.command(Command::SaveVolumes);
    assert_eq!(client.preferences().volumes.effects, 10);
    let window = client
        .preferences_window(&french())
        .expect("fenêtre ouverte");
    assert_eq!(
        window.not_saved.as_deref(),
        Some("Préférences non enregistrées (voir les logs).")
    );
}

#[test]
fn preferences_window_lists_volumes() {
    // C23 : section « Son », quatre curseurs avec leur valeur ; sans sortie audio, une ligne
    // le dit (L1).
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let client = preferences_open(dir.path().join(PREFERENCES_FILE));
    let catalog = french();
    let window = client
        .preferences_window(&catalog)
        .expect("fenêtre ouverte");
    assert_eq!(window.sound_label, "Son");
    let sliders: Vec<(SoundCategory, &str, u8)> = window
        .volumes
        .iter()
        .map(|slider| (slider.category, slider.label.as_str(), slider.value))
        .collect();
    assert_eq!(
        sliders,
        vec![
            (SoundCategory::Master, "Volume général", 80),
            (SoundCategory::Music, "Musique", 50),
            (SoundCategory::Ambience, "Ambiances", 50),
            (SoundCategory::Effects, "Effets sonores", 80),
        ]
    );
    assert_eq!(arcanum_ui::volume_value_label(80, &catalog), "80\u{a0}%");
    assert_eq!(window.no_audio, None);

    let silent = preferences_open(dir.path().join(PREFERENCES_FILE)).with_audio_output(false);
    assert_eq!(
        silent
            .preferences_window(&catalog)
            .expect("fenêtre ouverte")
            .no_audio
            .as_deref(),
        Some("Aucune sortie audio : le jeu reste muet.")
    );
}

// --- Son de coup (spec #277, C32) ---

/// Une image du son : les événements entendus et l'ennemi dont les dégâts attendent, puis le
/// nombre de sons de coup et de Blessure joués.
fn hits_and_wounds(client: &mut ClientSession, director: &mut AudioDirector) -> (usize, usize) {
    let events = client.take_heard_events();
    director.set_listener(client.screen_player());
    director.set_damage_waiting(client.damage_waiting());
    let commands = director.update(client.sound_situation(), &events);
    let count = |wanted: Cue| {
        commands
            .iter()
            .filter(|command| matches!(command, AudioCommand::Cue { cue, .. } if *cue == wanted))
            .count()
    };
    (count(Cue::Hit), count(Cue::Wound))
}

// Spec #277 C32 (décision Q4) : le coup au début de l'assignation des dégâts de chaque ennemi
// non paré ; le son des Blessures est gardé.
#[test]
fn enemy_damage_start_plays_the_hit_cue() {
    // Avec une unité : Rôdeurs (4) et Creuseurs (3) contre Arythea niveau 3 (armure 3) et les
    // Paysans (armure 3).
    let units = Units {
        owned: vec![arcanum_core::UnitCard::new(arcanum_core::Unit::Peasants, 1)],
        placed: vec![(prowlers(), ORCS_2), (diggers(), PLAIN_SW)],
        level: 3,
        ..Units::default()
    };
    let mut client = ClientSession::launch(None).with_game(session_of(units.events()));
    let mut director = AudioDirector::new(std::time::Duration::from_millis(100));
    hits_and_wounds(&mut client, &mut director);
    play_where(&mut client, |action| *action == challenge(ORCS_2));
    play_where(&mut client, |action| *action == challenge(PLAIN_SW));
    play_where(&mut client, |action| *action == Action::NextCombatPhase);
    assert_eq!(hits_and_wounds(&mut client, &mut director), (0, 0));
    // Entrée dans la phase des dégâts : le coup du premier ennemi.
    play_where(&mut client, |action| *action == Action::NextCombatPhase);
    assert_eq!(hits_and_wounds(&mut client, &mut director), (1, 0));
    // Les Rôdeurs sur le héros : ses Blessures, puis le coup du suivant.
    play_where(
        &mut client,
        |action| matches!(action, Action::AssignDamage { enemy, to: arcanum_core::DamageTarget::Hero } if *enemy == prowlers()),
    );
    assert_eq!(hits_and_wounds(&mut client, &mut director), (1, 1));
    // Les Creuseurs sur les Paysans, qui absorbent tout : plus de coup, la Blessure de l'unité.
    play_where(&mut client, |action| {
        matches!(
            action,
            Action::AssignDamage {
                to: arcanum_core::DamageTarget::Unit(_),
                ..
            }
        )
    });
    assert_eq!(hits_and_wounds(&mut client, &mut director).0, 0);

    // Sans unité, dégâts automatiques : un coup par ennemi.
    let hand = [card(arcanum_core::BasicAction::March, 1)];
    let events = arena_events(
        VILLAGE,
        &hand,
        &[(prowlers(), ORCS_2), (diggers(), PLAIN_SW)],
        &[],
    );
    let mut client = ClientSession::launch(None).with_game(session_of(events));
    let mut director = AudioDirector::new(std::time::Duration::from_millis(100));
    hits_and_wounds(&mut client, &mut director);
    play_where(&mut client, |action| *action == challenge(ORCS_2));
    play_where(&mut client, |action| *action == challenge(PLAIN_SW));
    play_where(&mut client, |action| *action == Action::NextCombatPhase);
    hits_and_wounds(&mut client, &mut director);
    play_where(&mut client, |action| *action == Action::NextCombatPhase);
    assert_eq!(hits_and_wounds(&mut client, &mut director), (2, 1));
}

/// Les délais de lecture d'un effet dans les commandes d'une image.
fn delays_of(commands: &[AudioCommand], wanted: Cue) -> Vec<std::time::Duration> {
    commands
        .iter()
        .filter_map(|command| match command {
            AudioCommand::Cue { cue, delay, .. } if *cue == wanted => Some(*delay),
            _ => None,
        })
        .collect()
}

/// Les commandes de l'image qui entre dans la phase des dégâts, dégâts automatiques (sans unité).
fn automatic_damage_commands(
    enemies: &[(arcanum_core::EnemyToken, arcanum_core::Hex)],
) -> Vec<AudioCommand> {
    let hand = [card(arcanum_core::BasicAction::March, 1)];
    let mut client = ClientSession::launch(None).with_game(session_of(arena_events(
        VILLAGE,
        &hand,
        enemies,
        &[],
    )));
    let mut director = AudioDirector::new(std::time::Duration::from_millis(100));
    hits_and_wounds(&mut client, &mut director);
    for &(_, hex) in enemies {
        play_where(&mut client, |action| *action == challenge(hex));
    }
    play_where(&mut client, |action| *action == Action::NextCombatPhase);
    hits_and_wounds(&mut client, &mut director);
    play_where(&mut client, |action| *action == Action::NextCombatPhase);
    let events = client.take_heard_events();
    director.set_listener(client.screen_player());
    director.set_damage_waiting(client.damage_waiting());
    director.update(client.sound_situation(), &events)
}

// Le coup d'abord, pendant que l'ennemi tremble, puis les Blessures quand elles arrivent en main :
// pas les deux sons ensemble, même avec un seul ennemi.
#[test]
fn wound_cue_follows_the_hit_cue() {
    let commands = automatic_damage_commands(&[(prowlers(), ORCS_2)]);
    let (hits, wounds) = (
        delays_of(&commands, Cue::Hit),
        delays_of(&commands, Cue::Wound),
    );
    assert_eq!((hits.len(), wounds.len()), (1, 1));
    assert!(
        wounds[0] > hits[0],
        "Blessures {wounds:?} après le coup {hits:?}"
    );
    assert!(wounds[0] >= hits[0] + arcanum_audio::WOUND_AFTER_HIT);

    // Deux ennemis : les Blessures après le dernier coup.
    let commands = automatic_damage_commands(&[(prowlers(), ORCS_2), (diggers(), PLAIN_SW)]);
    let (hits, wounds) = (
        delays_of(&commands, Cue::Hit),
        delays_of(&commands, Cue::Wound),
    );
    let last_hit = hits.iter().max().copied().expect("deux coups");
    assert!(wounds[0] >= last_hit + arcanum_audio::WOUND_AFTER_HIT);
}
