//! Spec #426 : le juge entraîné de Difficile et Expert.

use arcanum_core::{
    AdvancedAction, AiLevel, Artifact, BasicColor, CardId, CityState, DeedCard, Event, GameConfig,
    GameState, Hero, Hex, OwnedSkill, OwnedUnit, PlayerId, PlayerView, Reputation, Scenario,
    Simulator, Skill, SkillState, Spell, TileDeckCounts, TimeOfDay, Unit, UnitCard, apply,
    legal_actions, new_game, pending_decision, simulate, view,
};
use arcanum_players::heuristic::AiParams;
use arcanum_players::search::{Campaign, Judge, JudgeError, SearchParams, SearchPlayer, Target};

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;

use arene::*;

/// Le début d'une partie de `scenario` à `players` joueurs.
fn opening(scenario: Scenario, players: usize) -> GameState {
    let config = GameConfig {
        heroes: [Hero::Arythea, Hero::Tovak, Hero::Goldyx][..players].to_vec(),
        player_names: vec!["A".to_string(); players],
        ..GameConfig::solo(3, scenario, Hero::Arythea)
    };
    new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply)
}

fn opening_view(scenario: Scenario, players: usize) -> PlayerView {
    view(&opening(scenario, players), PlayerId(0))
}

/// Un juge en RON, aux coefficients nuls sauf ceux de `change`, qui reçoit la liste.
fn written(predicts: Target, change: impl FnOnce(&mut Vec<(String, String, String)>)) -> String {
    let zero = |name: &str| (name.to_string(), "0.0".to_string(), "0.0".to_string());
    let mut features: Vec<_> = predicts.names().into_iter().map(zero).collect();
    change(&mut features);
    let lines = features
        .iter()
        .map(|(n, a, b)| format!("(\"{n}\", {a}, {b})"));
    let lines: Vec<String> = lines.collect();
    format!(
        "(predicts: {predicts:?}, constant: 2.0, features: [{}])",
        lines.join(", ")
    )
}

// --- Fichiers ---

// C1 — Les deux juges se lisent, et disent ce qu'ils prédisent ; le duel lit aussi les adversaires.
#[test]
fn embedded_judges_are_valid() {
    assert_eq!(Judge::solo().predicts(), Target::Score);
    assert_eq!(Judge::duel().predicts(), Target::Margin);
    for judge in [Judge::solo(), Judge::duel()] {
        assert_eq!(Judge::from_ron(&judge.to_ron()), Ok(judge));
    }
    let (score, margin) = (Target::Score.names(), Target::Margin.names());
    assert!(margin.starts_with(&score) && margin.len() > score.len());
}

// C1 — Une grandeur inconnue, absente ou en double, un coefficient non fini : refusés avec leur nom.
#[test]
fn invalid_judges_are_refused() {
    let read = |change: fn(&mut Vec<(String, String, String)>)| {
        Judge::from_ron(&written(Target::Score, change)).map(|_| ())
    };
    assert_eq!(read(|_| ()), Ok(()));
    assert_eq!(
        read(|f| f[3].0 = "unitz".into()),
        Err(JudgeError::Unknown("unitz".into()))
    );
    // Une grandeur du seul juge de duel.
    assert_eq!(
        read(|f| f.push(("rival_fame".into(), "1.0".into(), "0.0".into()))),
        Err(JudgeError::Unknown("rival_fame".into()))
    );
    assert_eq!(
        read(|f| f.retain(|(name, ..)| name != "units")),
        Err(JudgeError::Missing("units".into()))
    );
    assert_eq!(
        read(|f| f.push(f[0].clone())),
        Err(JudgeError::Twice("score".into()))
    );
    assert_eq!(
        read(|f| f[0].1 = "NaN".into()),
        Err(JudgeError::NotFinite("score".into()))
    );
    assert_eq!(
        read(|f| f[1].2 = "inf".into()),
        Err(JudgeError::NotFinite("time_left".into()))
    );
    let constant = written(Target::Score, |_| ()).replace("constant: 2.0", "constant: -inf");
    assert_eq!(
        Judge::from_ron(&constant),
        Err(JudgeError::NotFinite("constant".into()))
    );
    assert!(matches!(Judge::from_ron("("), Err(JudgeError::Ron(_))));
    let missing = std::path::Path::new("absent.ron");
    assert!(matches!(Judge::load(missing), Err(JudgeError::Read(_))));
}

// --- Prédiction ---

/// La valeur de la grandeur `name` dans `view`.
fn feature(view: &PlayerView, name: &str) -> f64 {
    let names = Target::Margin.names();
    let index = names.iter().position(|known| *known == name);
    Target::Margin.features(view)[index.expect("grandeur connue")]
}

// C2 — Une unité vaut 1 + 3 × temps restant : plus au début de la partie qu'à la fin. Le temps se compte en
// manches, celle en cours pour ce qui reste du deck et de la main, ou du deck du fantôme.
#[test]
fn a_unit_is_worth_more_early() {
    let text = written(Target::Score, |features| {
        let units = features.iter_mut().find(|(name, ..)| name == "units");
        let units = units.expect("grandeur connue");
        (units.1, units.2) = ("1.0".into(), "3.0".into());
    });
    let judge = Judge::from_ron(&text).expect("juge valide");
    let unit = arcanum_core::OwnedUnit::recruited(arcanum_core::UnitCard::new(
        arcanum_core::Unit::Peasants,
        1,
    ));
    let gain = |alone: &PlayerView| {
        let mut with = alone.clone();
        with.units.push(unit);
        judge.predict(&with) - judge.predict(alone)
    };
    let mut seen = opening_view(Scenario::solo_conquest(), 1);
    let score = seen.provisional_score.total() as f64;
    assert_eq!(judge.predict(&seen), 2.0 + score);
    // MKUE p. 19 : six manches, rien n'est encore joué.
    assert_eq!(gain(&seen), 1.0 + 3.0 * 6.0);
    seen.round = 6;
    assert_eq!(gain(&seen), 1.0 + 3.0);
    // La moitié des seize cartes défaussée.
    let all: Vec<_> = seen.hand.iter().chain(&seen.deck_cards).copied().collect();
    seen.hand.clear();
    (seen.deck_size, seen.deck_cards) = (8, all[..8].to_vec());
    seen.discard = all[8..].to_vec();
    assert_eq!(all.len(), 16);
    assert_eq!(gain(&seen), 1.0 + 3.0 * 0.5);
    // Le deck du fantôme est plus avancé.
    let dummy = seen.dummy.as_mut().expect("un fantôme");
    let cards = dummy.deck_size + dummy.discard.len();
    dummy.deck_size = cards / 4;
    dummy.discard = seen
        .discard
        .iter()
        .cycle()
        .take(cards - cards / 4)
        .copied()
        .collect();
    assert_eq!(gain(&seen), 1.0 + 3.0 * 0.25);
}

// Modèle, « Grandeurs » — Ce que le juge lit d'une vue : héros, cartes, unités, plateau.
#[test]
fn features_read_the_view() {
    let mut seen = opening_view(Scenario::solo_conquest(), 1);
    let near = seen.figure.expect("sur le portail");
    let far = arcanum_core::Hex::new(near.q + 5, near.r);
    let wounds = [wound(1), wound(2)];
    seen.hand.push(wounds[0]);
    seen.discard.push(wounds[1]);
    seen.face_down_defenders = [(near, Vec::new()), (far, Vec::new())].into();
    let mut city = arcanum_core::CityState::new(arcanum_core::BasicColor::Blue, 5);
    city.shields = vec![PlayerId(0), PlayerId(0)];
    seen.cities = [(far, city)].into();
    let read =
        |names: &[&str]| -> Vec<f64> { names.iter().map(|name| feature(&seen, name)).collect() };
    assert_eq!(
        read(&["wounds", "wounds_in_hand", "cards"]),
        [2.0, 1.0, 18.0]
    );
    assert_eq!(read(&["level", "armor", "hand_limit"]), [1.0, 2.0, 5.0]);
    assert_eq!(
        read(&["face_down_within_3", "face_down_within_6", "face_down"]),
        [1.0, 2.0, 2.0]
    );
    // MKUE p. 19 : deux cités, de niveaux 5 et 8 ; une seule est révélée.
    assert_eq!(read(&["open_cities", "taken_cities"]), [1.0, 0.0]);
    assert_eq!(read(&["city_distance", "defeated_defenders"]), [5.0, 2.0]);
    assert_eq!(
        read(&["weakest_city", "open_city_levels", "hidden_city_levels"]),
        [5.0, 5.0, 8.0]
    );
    // Quatre unités de niveau 1 : prête, épuisée, prête mais blessée, épuisée et blessée.
    let peasants = arcanum_core::UnitCard::new(arcanum_core::Unit::Peasants, 1);
    let mut troop = seen.clone();
    troop.units = [(true, 0), (false, 0), (true, 1), (false, 1)]
        .map(|(ready, wounds)| arcanum_core::OwnedUnit {
            ready,
            wounds,
            ..arcanum_core::OwnedUnit::recruited(peasants)
        })
        .to_vec();
    let names = ["units", "unit_levels", "ready_unit_levels", "wounded_units"];
    assert_eq!(
        names.map(|name| feature(&troop, name)),
        [4.0, 4.0, 1.0, 2.0]
    );
    // La fin annoncée, ou le dernier tour de la partie.
    assert_eq!(feature(&seen, "last_turn"), 0.0);
    let mut announced = seen.clone();
    announced.round_announced_by = Some(PlayerId(0));
    assert_eq!(feature(&announced, "last_turn"), 1.0);
    let mut by_dummy = seen.clone();
    by_dummy.dummy.as_mut().expect("un fantôme").announced = true;
    assert_eq!(feature(&by_dummy, "last_turn"), 1.0);
    let mut ending = seen.clone();
    ending.on_last_turn = true;
    assert_eq!(feature(&ending, "last_turn"), 1.0);
    let mut taken = seen.clone();
    for city in taken.cities.values_mut() {
        city.leader = Some(PlayerId(0));
    }
    assert_eq!(feature(&taken, "taken_cities"), 1.0);
    assert_eq!(feature(&taken, "city_distance"), 15.0);
    assert_eq!(feature(&taken, "own_cities"), 1.0);
}

// Modèle, « Grandeurs » — En duel, chaque grandeur vient de l'adversaire le plus avancé.
#[test]
fn duel_features_read_the_leading_opponent() {
    let mut seen = opening_view(Scenario::blitz_conquest(), 3);
    (seen.opponents[0].fame, seen.opponents[1].fame) = (4, 9);
    (seen.opponents[0].level, seen.opponents[1].level) = (3, 2);
    seen.opponents[1].discard = vec![wound(1)];
    let hex = arcanum_core::Hex::new(1, 0);
    seen.shields = [(hex, PlayerId(1))].into();
    let names = [
        "rival_fame",
        "last_rival_fame",
        "rival_level",
        "rival_wounds",
        "rival_shields",
    ];
    let read = names.map(|name| feature(&seen, name));
    assert_eq!(read, [9.0, 4.0, 3.0, 1.0, 1.0]);
}

/// Le début d'une partie de `scenario` après `events`, vu par le premier joueur.
fn view_after(scenario: Scenario, players: usize, events: &[Event]) -> PlayerView {
    let state = events.iter().fold(opening(scenario, players), apply);
    view(&state, PlayerId(0))
}

fn owned_skill() -> OwnedSkill {
    OwnedSkill {
        skill: Skill::DarkPaths,
        state: SkillState::Ready,
    }
}

fn crystals(player: PlayerId, count: usize) -> Vec<Event> {
    let colors = [BasicColor::Red, BasicColor::Blue, BasicColor::Green];
    let gained = |&color: &BasicColor| Event::CrystalGained { player, color };
    colors.iter().cycle().take(count).map(gained).collect()
}

// Modèle, « Grandeurs » — Chaque fait du joueur vient du sien : des valeurs toutes différentes entre voisins.
#[test]
fn each_feature_reads_its_own_fact() {
    let mut events = crystals(PlayerId(0), 5);
    events.extend(
        [Skill::DarkPaths, Skill::BurningPower].map(|skill| Event::SkillGained {
            player: PlayerId(0),
            skill,
        }),
    );
    let mut seen = view_after(Scenario::solo_conquest(), 1, &events);
    let check = |seen: &PlayerView, expected: &[(&str, f64)]| {
        for (name, value) in expected {
            assert_eq!(feature(seen, name), *value, "{name}");
        }
    };
    let near = seen.figure.expect("sur le portail");
    let away = |steps: i32| Hex::new(near.q - steps, near.r);
    seen.round = 3;
    seen.fame = 11;
    seen.next_level_fame = Some(15);
    seen.level = 4;
    seen.command_tokens = 7;
    seen.reputation = Reputation::new(-3);
    seen.tile_deck = TileDeckCounts {
        countryside: 6,
        core: 2,
    };
    // Deux sorts, trois artefacts, une action avancée ; chacun dans une autre pile.
    let spell = |copy| CardId::new(DeedCard::Spell(Spell::Fireball), copy);
    seen.hand.extend([spell(1), spell(2)]);
    let ring = |copy| CardId::new(DeedCard::Artifact(Artifact::RubyRing), copy);
    seen.discard.extend([1, 2, 3].map(ring));
    seen.discard
        .push(CardId::new(DeedCard::Advanced(AdvancedAction::IceBolt), 1));
    // Des ennemis errants à 1, 3, 6 et 7 cases.
    seen.enemy_tokens = [1, 3, 6, 7]
        .map(|steps| (away(steps), vec![prowlers()]))
        .into();
    seen.shields = [(away(1), PlayerId(0)), (away(2), PlayerId(0))].into();
    let score = seen.provisional_score.total() as f64;
    let left = (seen.deck_size + seen.hand.len()) as f64;
    check(
        &seen,
        &[
            ("score", score),
            ("round", 3.0),
            ("cards_left", left),
            ("day", 1.0),
            ("fame", 11.0),
            ("fame_to_level", 4.0),
            ("level", 4.0),
            ("command_tokens", 7.0),
            ("reputation", -3.0),
            ("skills", 2.0),
            ("advanced_actions", 1.0),
            ("spells", 2.0),
            ("artifacts", 3.0),
            ("crystals", 5.0),
            ("shields", 2.0),
            ("countryside_tiles", 6.0),
            ("core_tiles", 2.0),
            ("rampaging_within_3", 2.0),
            ("rampaging_within_6", 3.0),
            ("rampaging", 4.0),
        ],
    );
    seen.time_of_day = TimeOfDay::Night;
    seen.next_level_fame = None;
    check(&seen, &[("day", 0.0), ("fame_to_level", 0.0)]);
}

// Modèle, « Grandeurs » — De même chez les adversaires, à deux et à trois.
#[test]
fn each_duel_feature_reads_the_opponents() {
    let me = PlayerId(0);
    let rivals = [PlayerId(1), PlayerId(2)];
    let events = [crystals(rivals[0], 2), crystals(rivals[1], 3)].concat();
    let mut seen = view_after(Scenario::blitz_conquest(), 3, &events);
    let near = Hex::new(0, 0);
    seen.figure = Some(near);
    let city_hex = Hex::new(9, 0);
    let mut city = CityState::new(BasicColor::Blue, 5);
    city.shields = vec![me, rivals[0], rivals[0], me, me];
    seen.cities = [(city_hex, city)].into();
    let peasants = |count| vec![OwnedUnit::recruited(UnitCard::new(Unit::Peasants, 1)); count];
    let [one, other] = &mut seen.opponents[..] else {
        panic!("deux adversaires");
    };
    (one.figure, other.figure) = (Some(Hex::new(4, 0)), Some(Hex::new(2, 0)));
    (one.units, other.units) = (peasants(1), peasants(3));
    (one.skills, other.skills) = (vec![owned_skill(); 2], Vec::new());
    (one.deck_size, one.hand_size) = (8, 1);
    (other.deck_size, other.hand_size) = (6, 5);
    let expected = [
        ("rival_unit_levels", 3.0),
        ("rival_skills", 2.0),
        ("rival_crystals", 3.0),
        ("rival_cards_left", 11.0),
        ("rival_distance", 2.0),
        ("rival_city_distance", 5.0),
        ("own_defeated_defenders", 3.0),
        ("defeated_defenders", 5.0),
        ("own_cities", 0.0),
        ("taken_cities", 0.0),
    ];
    for (name, value) in expected {
        assert_eq!(feature(&seen, name), value, "{name}");
    }
    // Prise par un adversaire, puis par le joueur.
    for (leader, own) in [(rivals[0], 0.0), (me, 1.0)] {
        for city in seen.cities.values_mut() {
            city.leader = Some(leader);
        }
        assert_eq!(feature(&seen, "taken_cities"), 1.0);
        assert_eq!(feature(&seen, "own_cities"), own);
    }
}

// Modèle, « Ce qu'il prédit » — Le score, ou l'écart avec le meilleur adversaire.
#[test]
fn target_is_the_score_or_the_margin() {
    let scores = [40.0, 55.0, 30.0];
    assert_eq!(Target::Score.outcome(&scores, 0), 40.0);
    assert_eq!(Target::Margin.outcome(&scores, 0), -15.0);
    assert_eq!(Target::Margin.outcome(&scores, 1), 15.0);
    assert_eq!(Target::Margin.outcome(&[-8.0, -20.0], 0), 12.0);
}

// --- Où il sert ---

// C5 — Seul, le juge de solitaire pour les deux niveaux ; contre des adversaires, celui de duel pour Expert.
// Ailleurs, aucun.
#[test]
fn each_level_uses_its_judges() {
    let normal = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
    let (solo, duel) = (Some(Judge::solo()), Some(Judge::duel()));
    let cases = [
        (Scenario::solo_conquest(), 1, solo.clone(), solo),
        (Scenario::blitz_conquest(), 2, None, duel.clone()),
        (Scenario::full_conquest(), 3, None, duel),
        (Scenario::blitz_cooperation(), 2, None, None),
        (Scenario::full_cooperation(), 3, None, None),
        (Scenario::first_reconnaissance(), 1, None, None),
        (Scenario::first_reconnaissance(), 2, None, None),
        // L3.
        (Scenario::sandbox(), 1, None, None),
        // Spec #439, C24 : sans score, l'écart de score ne dit rien.
        (Scenario::one_to_return(), 2, None, None),
    ];
    for (scenario, players, hard, expert) in cases {
        for (level, expected) in [(AiLevel::Hard, hard), (AiLevel::Expert, expert)] {
            let params = SearchParams::embedded(level).expect("un niveau qui cherche");
            let player =
                SearchPlayer::new(1, normal.clone(), params, 1).with_campaign(Campaign::embedded());
            for round in 1..=u32::from(scenario.rounds()) {
                let mut seen = opening_view(scenario, players);
                seen.round = round;
                assert_eq!(
                    player.judge(&seen),
                    expected.as_ref(),
                    "{level:?}, {:?} à {players}, manche {round}",
                    scenario.id()
                );
            }
        }
    }
}

// L'entraînement et l'arène : un juge donné remplace celui du niveau qui prédit la même chose.
#[test]
fn a_given_judge_replaces_its_kind() {
    let normal = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
    let mut params = SearchParams::embedded(AiLevel::Hard).expect("Difficile");
    params.judges = Default::default();
    let other = Judge::from_ron(&written(Target::Margin, |_| ())).expect("valide");
    let player = SearchPlayer::new(1, normal, params, 1).with_judge(other.clone());
    let duel = opening_view(Scenario::blitz_conquest(), 2);
    assert_eq!(player.judge(&duel), Some(&other));
    assert_eq!(
        player.judge(&opening_view(Scenario::solo_conquest(), 1)),
        None
    );
}

// --- Information cachée ---

/// `state`, joué au premier choix jusqu'à la première décision où jouer une carte.
fn first_card(mut state: GameState) -> GameState {
    let mut rngs = arene::config(0).rngs();
    loop {
        let player = pending_decision(&state).expect("la partie continue").player;
        let legal = legal_actions(&state, player);
        let card =
            |action: &arcanum_core::Action| matches!(action, arcanum_core::Action::PlayCard { .. });
        if legal.iter().any(card) {
            return state;
        }
        state = simulate(&state, player, &legal[0], &mut rngs).expect("légale");
    }
}

// C8 — Deux états qui ne diffèrent que par ce que le joueur ne voit pas ont les mêmes grandeurs.
#[test]
fn features_ignore_hidden_information() {
    for (scenario, players) in [
        (Scenario::solo_conquest(), 1),
        (Scenario::blitz_conquest(), 2),
    ] {
        let state = first_card(opening(scenario, players));
        let simulator = Simulator::new(&state).expect("une décision");
        let root = simulator.root();
        let (one, other) = (root.determinize(1), root.determinize(2));
        assert_ne!(one, other);
        let read = |state| Target::Margin.features(&view(state, root.player()));
        assert_eq!(read(&one), read(&other));
    }
}
