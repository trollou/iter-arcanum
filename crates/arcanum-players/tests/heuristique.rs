//! Spec #201 : le joueur heuristique des niveaux Facile et Normal (paramètres, niveaux, note,
//! planificateur, règles).

use arcanum_core::{
    Action, AdvancedAction, AiLevel, AiSeat, BasicAction, BasicColor, CardId, CardPlay, DeedCard,
    Event, EventLog, FrontierReason, GameConfig, GameRngs, GameRunner, GameState, Hero, Hex,
    Interrupt, ManaColor, Offer, OwnedUnit, Player, PlayerId, PlayerView, Reputation, Scenario,
    ScenarioId, Seat, SimStep, Simulator, Skill, SkillState, SkillView, StepOutcome, Tactic,
    TileId, TilePosition, TimeOfDay, Unit, UnitCard, WoundPile, apply, decide, legal_actions,
    new_game, pending_decision, view,
};
use arcanum_players::ai_player;
use arcanum_players::grouping::group_actions;
use arcanum_players::heuristic::{
    AiParams, AiParamsError, FightRules, Foe, HeuristicPlayer, Outlook, Resources, Ruling, Stakes,
    frontier_value, note, outlook, own_share_outcome, plan, prospect, rule, turn_end_note,
};
use arcanum_players::search::{SearchParams, SearchPlayer, policy_moves};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

// Décors partagés avec les tests d'arcanum-core (bac à sable, assaut coopératif).
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
#[path = "../../arcanum-core/tests/cooperatif/mod.rs"]
mod cooperatif;

use arene::*;

fn normal() -> AiParams {
    AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal")
}

// C11 — Les paramètres embarqués se lisent et passent la validation.
#[test]
fn embedded_params_are_valid() {
    let easy = AiParams::embedded(AiLevel::Easy).expect("paramètres de Facile");
    assert_eq!(easy.planner.horizon, None);
    assert!(easy.planner.beam_width >= 2);
    assert!(easy.planner.noise > 0.0);
    let normal = normal();
    assert!(easy.planner.max_nodes < normal.planner.max_nodes);
    assert_eq!(normal.planner.horizon, None);
    assert!(normal.planner.beam_width >= 2);
    assert_eq!(normal.planner.noise, 0.0);
    assert_eq!(easy.validate(), Ok(()));
    assert_eq!(normal.validate(), Ok(()));
    // Avenant 3 : un but de cité ou de combat ne vaut jamais plus que sa réalisation.
    for params in [&easy, &normal] {
        assert!(params.goals.city_reward > 0.0);
        assert!(params.goals.cities > 0.0 && params.goals.cities <= 1.0);
        assert!(params.goals.combat > 0.0 && params.goals.combat <= 1.0);
        assert!(params.goals.rally.beside > params.goals.rally.far);
    }
    assert!(AiParams::embedded(AiLevel::Random).is_none());
}

// C12 — Chaque règle de cohérence refuse sa valeur fautive.
#[test]
fn invalid_params_are_refused() {
    let refused = |change: fn(&mut AiParams)| {
        let mut params = normal();
        change(&mut params);
        params.validate()
    };
    assert_eq!(
        refused(|p| p.planner.beam_width = 0),
        Err(AiParamsError::BeamWidth)
    );
    assert_eq!(
        refused(|p| p.planner.max_nodes = 0),
        Err(AiParamsError::MaxNodes)
    );
    assert_eq!(
        refused(|p| p.planner.horizon = Some(0)),
        Err(AiParamsError::Horizon)
    );
    assert_eq!(
        refused(|p| p.planner.noise = -1.0),
        Err(AiParamsError::Noise(-1.0))
    );
    assert!(matches!(
        refused(|p| p.goals.cities = f64::NAN),
        Err(AiParamsError::NotFinite(field)) if field.contains("cities")
    ));
    // Fil 3 : la portée de la proximité, les Blessures attendues, une frontière en combat.
    for (name, change) in [
        (
            "reach",
            (|p: &mut AiParams| p.goals.reach = f64::NAN) as fn(&mut AiParams),
        ),
        ("expected_wound", |p: &mut AiParams| {
            p.note.expected_wound = f64::NAN
        }),
        ("combat", |p: &mut AiParams| {
            p.frontier.combat = f64::INFINITY
        }),
    ] {
        assert!(matches!(
            refused(change),
            Err(AiParamsError::NotFinite(field)) if field.contains(name)
        ));
    }
    assert!(matches!(
        refused(|p| {
            p.frontier.enemies.insert(
                arcanum_core::EnemyColor::Red,
                arcanum_players::heuristic::EnemyValue {
                    base: f64::INFINITY,
                    per_level: 0.0,
                },
            );
        }),
        Err(AiParamsError::NotFinite(_))
    ));
    // Avenant 1 : la section `goals`, ses poids finis, `runner_up` et `deck_share` dans [0, 1].
    for (name, change) in [
        (
            "combat",
            (|p: &mut AiParams| p.goals.combat = f64::NAN) as fn(&mut AiParams),
        ),
        ("recruitment", |p: &mut AiParams| {
            p.goals.recruitment = f64::INFINITY
        }),
        ("city_reward", |p: &mut AiParams| {
            p.goals.city_reward = f64::NAN
        }),
        ("rally", |p: &mut AiParams| p.goals.rally.beside = f64::NAN),
        ("site_rewards", |p: &mut AiParams| {
            p.goals
                .site_rewards
                .insert(arcanum_core::Site::Keep, f64::NAN);
        }),
    ] {
        assert!(matches!(
            refused(change),
            Err(AiParamsError::NotFinite(field)) if field.contains(name)
        ));
    }
    for (name, change) in [
        (
            "runner_up",
            (|p: &mut AiParams| p.goals.runner_up = 1.5) as fn(&mut AiParams),
        ),
        ("runner_up", |p: &mut AiParams| p.goals.runner_up = -0.1),
        ("deck_share", |p: &mut AiParams| p.goals.deck_share = 2.0),
    ] {
        assert!(matches!(
            refused(change),
            Err(AiParamsError::OutOfRange(field, _)) if field.contains(name)
        ));
    }
    // Le texte : RON mal formé, puis fichier illisible.
    assert!(matches!(
        AiParams::from_ron("(planner: ("),
        Err(AiParamsError::Ron(_))
    ));
    assert!(matches!(
        AiParams::load(std::path::Path::new("/nulle/part/parametres.ron")),
        Err(AiParamsError::Read(_))
    ));
    // La validation passe aussi par la lecture.
    let text = ron::to_string(&{
        let mut params = normal();
        params.planner.beam_width = 0;
        params
    })
    .expect("écriture RON");
    assert_eq!(AiParams::from_ron(&text), Err(AiParamsError::BeamWidth));
}

// --- Niveaux ---

fn seat(level: AiLevel, seed: u64) -> AiSeat {
    AiSeat { level, seed }
}

fn reconnaissance(level: AiLevel) -> GameConfig {
    GameConfig {
        seats: vec![Seat::Ai(seat(level, 5))],
        ..GameConfig::solo(9, Scenario::first_reconnaissance(), Hero::Goldyx)
    }
}

/// Joue au plus `decisions` décisions de la partie : le journal.
fn played(runner: &mut GameRunner, decisions: usize) -> EventLog {
    for _ in 0..decisions {
        match runner.step().expect("aucune erreur du moteur") {
            StepOutcome::Advanced => {}
            StepOutcome::Finished => break,
            StepOutcome::Waiting { player } => panic!("{player:?} n'a pas répondu"),
        }
    }
    runner.log().clone()
}

fn runner_for(config: &GameConfig, resume_point: u64) -> GameRunner {
    let Seat::Ai(ai) = config.seats[0] else {
        panic!("siège automatique");
    };
    GameRunner::new(
        config.clone(),
        vec![ai_player(&ai, resume_point) as Box<dyn Player>],
    )
}

// C13 — Spec #200, C5 : Facile et Normal sont joués par un joueur qui simule, toujours le même
// pour le même siège.
#[test]
fn heuristic_player_is_deterministic() {
    assert!(ai_player(&seat(AiLevel::Easy, 1), 0).simulates());
    assert!(ai_player(&seat(AiLevel::Normal, 1), 0).simulates());
    assert!(!ai_player(&seat(AiLevel::Random, 1), 0).simulates());
    for level in [AiLevel::Easy, AiLevel::Normal] {
        let config = reconnaissance(level);
        let first = played(&mut runner_for(&config, 0), 60);
        let second = played(&mut runner_for(&config, 0), 60);
        assert_eq!(first, second, "{level:?}");
    }
}

// C13 — Spec #200, C6 : rechargée à mi-chemin, la partie rejoue la même suite.
#[test]
fn reload_replays_same_moves() {
    let config = reconnaissance(AiLevel::Normal);
    let mut runner = runner_for(&config, 0);
    let halfway = played(&mut runner, 30);
    let resume_point = halfway.len() as u64;
    let suites: Vec<EventLog> = (0..2)
        .map(|_| {
            let Seat::Ai(ai) = config.seats[0] else {
                panic!("siège automatique");
            };
            let mut resumed = GameRunner::resume(
                halfway.clone(),
                runner.rng_positions(),
                vec![ai_player(&ai, resume_point) as Box<dyn Player>],
            )
            .expect("reprise");
            assert!(ai_player(&ai, resume_point).simulates());
            played(&mut resumed, 30)
        })
        .collect();
    assert!(suites[0].len() > halfway.len(), "la partie a continué");
    assert_eq!(suites[0], suites[1]);
}

// --- Note de situation ---

/// La vue du premier joueur au début d'une partie réelle de `scenario` à `players` joueurs.
fn real_view(scenario: Scenario, players: usize) -> PlayerView {
    let config = GameConfig {
        heroes: [Hero::Arythea, Hero::Tovak, Hero::Goldyx][..players].to_vec(),
        player_names: vec!["A".to_string(); players],
        ..GameConfig::solo(3, scenario, Hero::Arythea)
    };
    let state = new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    view(&state, PlayerId(0))
}

fn n(view: &PlayerView) -> f64 {
    note(view, &normal())
}

/// Vrai si changer la vue de base par `change` monte la note.
fn raises(base: &PlayerView, change: impl Fn(&mut PlayerView)) -> bool {
    let mut changed = base.clone();
    change(&mut changed);
    n(&changed) > n(base)
}

// C14 — Chaque terme a son sens, toutes choses égales.
#[test]
fn note_terms_have_their_sign() {
    let base = real_view(Scenario::solo_conquest(), 1);
    assert!(raises(&base, |v| {
        v.provisional_score.fame += 5;
        v.fame += 5;
    }));
    // Un cristal : la vue d'après l'événement (inventaire sans écriture directe).
    let config = GameConfig::solo(3, Scenario::solo_conquest(), Hero::Arythea);
    let state = new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    let with_crystal = apply(
        state.clone(),
        &Event::CrystalGained {
            player: PlayerId(0),
            color: arcanum_core::BasicColor::Red,
        },
    );
    assert!(n(&view(&with_crystal, PlayerId(0))) > n(&view(&state, PlayerId(0))));
    assert!(raises(&base, |v| v
        .units
        .push(OwnedUnit::recruited(UnitCard::new(Unit::Peasants, 1)))));
    assert!(raises(&base, |v| v.skills.push(SkillView {
        skill: Skill::IFeelNoPain,
        state: SkillState::Ready,
        usable: Vec::new(),
        unsupported: false,
        motivation_blocked: false,
        cards: Vec::new(),
        units: Vec::new(),
        targets: Vec::new(),
    })));
    assert!(raises(&base, |v| v.deck_cards.push(CardId::new(
        DeedCard::Advanced(AdvancedAction::Intimidate),
        1
    ))));
    assert!(raises(&base, |v| v.reputation =
        Reputation::new(v.reputation.value() + 2)));
    assert!(raises(&base, |v| v
        .deck_cards
        .push(card(BasicAction::March, 9))));
    assert!(!raises(&base, |v| v.hand.push(wound(1))));
    // Une cité non conquise : plus proche, mieux. Avenant 3 : elle vaut par son assaut, donc par ses
    // défenseurs, et la manche n'y change plus rien (`urgency`).
    let mut city = base.clone();
    city.tile_deck = Default::default();
    city.figure = Some(Hex::new(0, 0));
    city.cities.insert(
        Hex::new(3, 0),
        arcanum_core::CityState::new(arcanum_core::BasicColor::Blue, 5),
    );
    city.enemy_tokens.insert(Hex::new(3, 0), vec![prowlers()]);
    let near = |round: u32, hex: Hex| {
        let mut v = city.clone();
        v.round = round;
        v.figure = Some(hex);
        n(&v)
    };
    assert!(near(1, Hex::new(2, 0)) > near(1, Hex::new(0, 0)));
    let gain = |round| near(round, Hex::new(2, 0)) - near(round, Hex::new(0, 0));
    assert!((gain(5) - gain(1)).abs() < 1e-9);
}

// C15 — MKUE p. 11, *End of the Turn* : les points du tour comptent en cours de tour, pas à sa fin.
#[test]
fn turn_resources_vanish_at_turn_end() {
    let base = real_view(Scenario::solo_conquest(), 1);
    let mut moved = base.clone();
    moved.move_points += 3;
    assert!(n(&moved) > n(&base));
    let params = normal();
    assert_eq!(
        turn_end_note(&moved, &params),
        turn_end_note(&base, &params)
    );
}

// C16 — Adversaires en Conquête éclair, coéquipiers en Coopération totale.
#[test]
fn note_reads_opponents_and_team() {
    let blitz = real_view(Scenario::blitz_conquest(), 2);
    assert!(!raises(&blitz, |v| v.opponents[0].fame += 10));
    let cooperation = real_view(Scenario::full_cooperation(), 2);
    assert!(raises(&cooperation, |v| v.opponents[0].fame += 10));
    // Une cité conquise par un coéquipier ne compte plus.
    let mut open = cooperation.clone();
    open.figure = Some(Hex::new(0, 0));
    // Avenant 1 : la cité seul but (le deuxième ne compte que pour `runner_up`).
    open.tile_deck = Default::default();
    open.enemy_tokens.clear();
    open.offers.remove(&Offer::Units);
    open.cities.insert(
        Hex::new(2, 0),
        arcanum_core::CityState::new(arcanum_core::BasicColor::Blue, 5),
    );
    // Avenant 3 : une cité vaut par ses défenseurs.
    open.enemy_tokens.insert(Hex::new(2, 0), vec![prowlers()]);
    let mut conquered = open.clone();
    let teammate = open.opponents[0].player;
    conquered
        .cities
        .values_mut()
        .for_each(|city| city.leader = Some(teammate));
    assert!(n(&open) > n(&conquered));
}

// C17 — MKUE p. 13, *Outcome* 1.a à 1.c : un adversaire proche à attaquer, selon sa Gloire d'issue.
#[test]
fn duel_opportunity_follows_outcome_fame() {
    let mut base = real_view(Scenario::blitz_conquest(), 2);
    base.figure = Some(Hex::new(0, 0));
    base.fame = 10;
    let with = |level: u8, fame: u32, hand: usize, hex: Hex| {
        let mut v = base.clone();
        let opponent = &mut v.opponents[0];
        opponent.level = level;
        opponent.fame = fame;
        opponent.hand_size = hand;
        opponent.figure = Some(hex);
        n(&v)
    };
    let level = base.level;
    let next = Hex::new(1, 0);
    let far = Hex::new(6, 0);
    assert!(with(level + 1, 10, 1, next) > with(level + 1, 10, 5, next));
    assert!(with(level + 1, 10, 1, next) > with(level + 1, 10, 1, far));
    assert_eq!(with(level, 2, 1, next), with(level, 2, 1, far));
}

// --- Issue d'un combat (avenant 2) ---

/// La vue d'un héros d'armure 2, main `hand`, sans mana ce tour ni compétence.
fn fighter(hand: &[CardId]) -> PlayerView {
    let mut view = view(&arena(PLAIN_W, hand, &[]), SOLO);
    view.source_dice_forbidden = true;
    view
}

/// Le même, avec un dé de la Source à prendre.
fn powered(hand: &[CardId]) -> PlayerView {
    let mut view = fighter(hand);
    view.source_dice_forbidden = false;
    view
}

/// Un ennemi physique sans capacité, de Gloire 4.
fn plain_foe(armor: f64, attack: f64) -> Foe {
    Foe {
        armor,
        attack,
        element: arcanum_core::Element::Physical,
        abilities: Vec::new(),
        resistances: Vec::new(),
        fame: 4.0,
    }
}

fn able_foe(armor: f64, attack: f64, ability: arcanum_core::EnemyAbility) -> Foe {
    Foe {
        abilities: vec![ability],
        ..plain_foe(armor, attack)
    }
}

/// Blessures à 1 : une victoire blessée vaut mieux que de tout parer.
const STAKES: Stakes = Stakes {
    reward: 0.0,
    wound: 1.0,
    armor: 2.0,
    knockout: f64::INFINITY,
};

/// L'issue contre cet ennemi, sur la case du site `site`.
fn against_at(view: &PlayerView, foe: Foe, site: Option<arcanum_core::Site>) -> Outlook {
    let rules = FightRules::at(site, view.time_of_day);
    outlook(&Resources::real(view), &[(1.0, vec![foe])], rules, &STAKES)
}

fn against(view: &PlayerView, foe: Foe) -> Outlook {
    against_at(view, foe, None)
}

fn rages(count: u16) -> Vec<CardId> {
    (1..=count)
        .map(|copy| card(BasicAction::Rage, copy))
        .collect()
}

// C50 — MKUE p. 4 : une carte se joue une fois, en attaque ou en parade. Rage (Attaque 2 ou
// Parade 2) contre armure 4 et attaque 4.
#[test]
fn a_card_attacks_or_blocks() {
    let two = against(&fighter(&rages(2)), plain_foe(4.0, 4.0));
    assert_eq!((two.victory, two.wounds, two.value), (1.0, 2.0, 2.0));
    let four = against(&fighter(&rages(4)), plain_foe(4.0, 4.0));
    assert_eq!((four.victory, four.wounds, four.value), (1.0, 0.0, 4.0));
}

// C51 — MKUE p. 9, *Ranged and Siege Attack Phase* 4.a : quatre Marches de côté contre la
// Résistance physique ne font que 2 ; l'Attaque de feu 3 de Polyvalence au combat passe.
#[test]
fn resistance_halves_attacks() {
    let resistant = || Foe {
        resistances: vec![arcanum_core::Resistance::Physical],
        ..plain_foe(3.0, 2.0)
    };
    let marches: Vec<CardId> = (1..=4).map(|copy| card(BasicAction::March, copy)).collect();
    assert_eq!(against(&fighter(&marches), resistant()).victory, 0.0);
    assert_eq!(
        against(&fighter(&marches), plain_foe(3.0, 2.0)).victory,
        1.0
    );
    let fire = powered(&[card(BasicAction::BattleVersatility, 1)]);
    assert_eq!(against(&fire, resistant()).victory, 1.0);
}

// C52 — MKUE p. 9 et p. 24 : Vif double la parade nécessaire, Brutal les dégâts, Toxique le coût
// des Blessures ; Paralysant ne laisse que la phase d'attaque à distance à qui ne pare pas.
#[test]
fn enemy_abilities_change_the_outcome() {
    use arcanum_core::EnemyAbility::{Brutal, Paralyze, Poison, Swift};
    let two = fighter(&rages(2));
    assert_eq!(against(&two, plain_foe(2.0, 2.0)).wounds, 0.0);
    let swift = against(&two, able_foe(2.0, 2.0, Swift));
    assert_eq!((swift.victory, swift.wounds), (1.0, 1.0));

    let one = fighter(&rages(1));
    assert_eq!(against(&one, plain_foe(2.0, 2.0)).wounds, 1.0);
    assert_eq!(against(&one, able_foe(2.0, 2.0, Brutal)).wounds, 2.0);
    assert_eq!(against(&one, able_foe(2.0, 2.0, Poison)).wounds, 2.0);

    assert_eq!(against(&one, able_foe(2.0, 2.0, Paralyze)).victory, 0.0);
    let ranged = powered(&[card(BasicAction::Swiftness, 1)]);
    let shot = against(&ranged, able_foe(3.0, 2.0, Paralyze));
    assert_eq!((shot.victory, shot.wounds), (1.0, 0.0));
}

// C53 — MKUE p. 9, 3.a et p. 10, *Attack Phase* 1.a (D11) : un site fortifié ne limite que la phase
// d'attaque à distance.
#[test]
fn fortified_limits_the_ranged_phase() {
    use arcanum_core::{EnemyAbility::Fortified, Site};
    let keep = Some(Site::Keep);
    // Rapidité renforcée : Attaque à distance 3.
    let ranged = powered(&[card(BasicAction::Swiftness, 1)]);
    assert_eq!(against(&ranged, plain_foe(3.0, 2.0)).wounds, 0.0);
    assert_eq!(against_at(&ranged, plain_foe(3.0, 2.0), keep).wounds, 1.0);
    // Polyvalence au combat renforcée : Attaque de siège 2.
    let siege = powered(&[card(BasicAction::BattleVersatility, 1)]);
    let shot = against_at(&siege, plain_foe(2.0, 2.0), keep);
    assert_eq!((shot.victory, shot.wounds), (1.0, 0.0));
    // Sans siège : une Rage pare, l'autre attaque.
    let melee = against_at(&fighter(&rages(2)), plain_foe(2.0, 2.0), keep);
    assert_eq!((melee.victory, melee.wounds), (1.0, 0.0));
    // Doublement fortifié : le siège ne dispense plus de parer.
    let twice = against_at(&siege, able_foe(2.0, 2.0, Fortified), keep);
    assert_eq!((twice.victory, twice.wounds), (1.0, 1.0));
}

// C54 — Cartes de site, donjon et tombeau : pas d'unités ; dans un antre, elles comptent.
#[test]
fn dungeon_rules_leave_units_out() {
    use arcanum_core::Site;
    let mut view = fighter(&[]);
    view.units = vec![OwnedUnit::recruited(UnitCard::new(Unit::Peasants, 1))];
    let victory = |site: Site| against_at(&view, plain_foe(2.0, 2.0), Some(site)).victory;
    assert_eq!(victory(Site::MonsterDen), 1.0);
    assert_eq!(victory(Site::Dungeon), 0.0);
    assert_eq!(victory(Site::Tomb), 0.0);
}

// C55 — La moyenne des issues des tirages, pas l'issue de l'ennemi moyen (armure 5) : Attaque 5
// contre armure 2 ou 8.
#[test]
fn outlook_averages_the_draws() {
    let mut hand = rages(2);
    hand.push(card(BasicAction::March, 1));
    let view = fighter(&hand);
    assert_eq!(against(&view, plain_foe(5.0, 0.0)).victory, 1.0);
    let draws = [
        (1.0, vec![plain_foe(2.0, 0.0)]),
        (1.0, vec![plain_foe(8.0, 0.0)]),
    ];
    let rules = FightRules::at(None, view.time_of_day);
    let outcome = outlook(&Resources::real(&view), &draws, rules, &STAKES);
    assert_eq!((outcome.victory, outcome.value), (0.5, 2.0));
}

// C56 — MKUE p. 5 : un effet renforcé demande un mana ; le dé de la Source n'en renforce qu'un
// (Rages : 4 + 2), un jeton de plus un deuxième.
#[test]
fn strong_effects_need_mana() {
    let mut view = powered(&rages(2));
    assert_eq!(against(&view, plain_foe(6.0, 0.0)).victory, 1.0);
    assert_eq!(against(&view, plain_foe(8.0, 0.0)).victory, 0.0);
    view.mana_tokens.push(ManaColor::Gold);
    assert_eq!(against(&view, plain_foe(8.0, 0.0)).victory, 1.0);
}

// C63 — MKUE p. 5 : un effet renforcé demande un mana de la couleur de la carte (Rage : rouge), ou
// de l'or le jour. Un dé, un jeton ou un cristal d'une autre couleur n'en renforcent aucun.
#[test]
fn strong_effects_need_their_color() {
    use arcanum_core::BasicColor::{Blue, Red};
    let wins = |view: &PlayerView| against(view, plain_foe(6.0, 0.0)).victory == 1.0;
    let mut view = powered(&rages(2));
    view.source = vec![ManaColor::Basic(Blue)];
    view.mana_tokens = vec![ManaColor::Basic(Blue)];
    assert!(!wins(&view));
    view.source = vec![ManaColor::Basic(Red)];
    assert!(wins(&view));
    // Un dé déjà pris n'est plus à prendre.
    view.dice_limit = 2;
    view.dice_taken = vec![0];
    assert!(!wins(&view));
    view.mana_tokens = vec![ManaColor::Gold];
    assert!(wins(&view));
    view.time_of_day = TimeOfDay::Night;
    assert!(!wins(&view));
}

// --- Terme « buts » (avenant 1) ---

/// La vue du bac à sable, figurine sur `figure`, sans tuile à explorer : aucun but de départ.
fn goal_view(figure: Hex, placed: &[(arcanum_core::EnemyToken, Hex)]) -> PlayerView {
    let mut view = view(&arena(figure, &[], placed), SOLO);
    view.tile_deck = Default::default();
    view
}

/// La part de la note due aux buts : la note moins celle de la même vue sans buts.
fn goal_part(view: &PlayerView, params: &AiParams) -> f64 {
    let mut none = params.clone();
    let goals = &mut none.goals;
    goals.cities = 0.0;
    goals.exploration = 0.0;
    goals.combat = 0.0;
    goals.recruitment = 0.0;
    note(view, params) - note(view, &none)
}

// C38 — Deux buts de valeurs a > b : le terme vaut `a + runner_up × b`, pas `a + b` (D8).
#[test]
fn goals_keep_the_best_one() {
    let mut params = normal();
    params.goals.runner_up = 0.25;
    // Deux cités à des distances différentes, un défenseur chacune (avenant 3 : une cité vaut par son
    // assaut) : la bleue près du village, la rouge en 2A.
    let far = TilePosition::from_lattice(2, 0);
    let mut events = City {
        defenders: vec![prowlers()],
        ..City::default()
    }
    .events();
    events.extend([
        Event::TileRevealed {
            tile: TileId::Core(8),
            position: far,
        },
        Event::CityPlaced {
            hex: far.center(),
            color: arcanum_core::BasicColor::Red,
            level: 5,
        },
    ]);
    let mut base = view(&state_of(&events), SOLO);
    base.tile_deck = Default::default();
    base.enemy_tokens.clear();
    let hidden = vec![arcanum_core::EnemyColor::Green];
    base.face_down_defenders.insert(far.center(), hidden);
    let with = |hexes: &[Hex]| {
        let mut view = base.clone();
        view.cities.retain(|hex, _| hexes.contains(hex));
        goal_part_with(&view, &rages(5), &params)
    };
    let (near, far) = (CITY, far.center());
    let (a, b) = (with(&[near]), with(&[far]));
    assert!(a > b && b > 0.0, "a = {a}, b = {b}");
    let both = with(&[near, far]);
    assert!(
        (both - (a + 0.25 * b)).abs() < 1e-9,
        "{both} ≠ {a} + 0,25 × {b}"
    );
}

/// La part des buts dans la vue `view`, main remplacée par `hand` et pioche vide.
fn goal_part_with(view: &PlayerView, hand: &[CardId], params: &AiParams) -> f64 {
    let mut view = view.clone();
    view.hand = hand.to_vec();
    view.deck_cards.clear();
    goal_part(&view, params)
}

// C39 — MKUE p. 7, 4.c : un ennemi errant que la main peut vaincre attire ; un ennemi qu'elle ne
// peut pas vaincre, non.
#[test]
fn winnable_enemy_attracts() {
    let params = normal();
    // Avenant 2 : cinq cartes, deux parent l'attaque 4 et trois attaquent.
    let strong = [
        card(BasicAction::Rage, 1),
        card(BasicAction::Rage, 2),
        card(BasicAction::Rage, 3),
        card(BasicAction::Determination, 1),
        card(BasicAction::Determination, 2),
    ];
    let weak = [card(BasicAction::March, 1)];
    // La forêt (1, −1) est à deux pas de la colline des orques, la case de départ à trois.
    let (near, far) = (Hex::new(1, -1), Hex::new(0, 0));
    let part = |figure: Hex, enemy: arcanum_core::Enemy, hand: &[CardId]| {
        goal_part_with(
            &goal_view(figure, &[(token(enemy, 1), ORCS_2)]),
            hand,
            &params,
        )
    };
    use arcanum_core::Enemy::{FireDragon, Prowlers};
    let (closer, farther) = (part(near, Prowlers, &strong), part(far, Prowlers, &strong));
    assert!(closer > farther && farther > 0.0, "{closer} ≤ {farther}");
    // Le Dragon de feu (armure 7, attaque 9) contre une Marche : Blessures lourdes, rien.
    assert_eq!(part(near, FireDragon, &weak), 0.0);
    assert_eq!(part(far, FireDragon, &weak), 0.0);
}

/// La Gloire d'un tour joué au pied des Rôdeurs (attaque 4, armure 3) avec une main qui les vainc
/// sans Blessure : Rage et Détermination parent, Détermination et une Marche de côté attaquent.
fn fame_beside_prowlers(params: &AiParams) -> u32 {
    let hand = [
        card(BasicAction::Rage, 1),
        card(BasicAction::Determination, 1),
        card(BasicAction::Determination, 2),
        card(BasicAction::March, 1),
        card(BasicAction::March, 2),
    ];
    fame_of_the_turn(arena(PLAIN_W, &hand, &[(prowlers(), ORCS_2)]), params)
}

/// La Gloire à la fin du tour, joué par le planificateur.
fn fame_of_the_turn(mut state: GameState, params: &AiParams) -> u32 {
    let turn = view(&state, SOLO).turn;
    for _ in 0..40 {
        if view(&state, SOLO).turn != turn || pending_decision(&state).is_none() {
            break;
        }
        let action = planned(&state, params, 1);
        state = played_by_engine(&state, &action).1;
    }
    view(&state, SOLO).fame
}

// C40 — Au pied d'un ennemi errant que la main peut vaincre sans Blessure, Normal le combat plutôt que
// de finir le tour à côté.
#[test]
fn adjacent_winnable_enemy_is_fought() {
    assert!(
        fame_beside_prowlers(&normal()) >= 2,
        "Rôdeurs non combattus"
    );
}

// C64 — D13 : Facile, bruit coupé, voit lui aussi que ce combat se gagne en plusieurs coups.
#[test]
fn easy_wins_an_easy_fight() {
    let mut params = AiParams::embedded(AiLevel::Easy).expect("paramètres de Facile");
    params.planner.noise = 0.0;
    assert!(fame_beside_prowlers(&params) >= 2, "Rôdeurs non combattus");
}

/// La vue de la forteresse, défendue par ces Golems visibles (armure 5, attaque 2, Résistance
/// physique, Gloire 4), sans tuile à explorer.
fn golem_keep() -> PlayerView {
    let state = Fortified {
        keep: Some((token(arcanum_core::Enemy::Golems, 1), true)),
        tower: None,
        ..Fortified::default()
    }
    .state();
    let mut view = view(&state, SOLO);
    view.tile_deck = Default::default();
    view
}

// C41 — D11 (MKUE p. 9, 3.a ; p. 10, *Attack Phase* 1.a) : sans siège, l'attraction d'une forteresse
// suit l'issue de parer puis attaquer (cinq Rages : 12 d'attaque, divisée par deux, et une
// Blessure) ; un siège qui suffit (Catapultes) l'augmente.
#[test]
fn fortified_site_without_siege() {
    let params = normal();
    let mut keep = golem_keep();
    assert_eq!(
        goal_part_with(&keep, &[card(BasicAction::March, 1)], &params),
        0.0
    );
    let melee = goal_part_with(&keep, &rages(5), &params);
    assert!(melee > 0.0);
    keep.units = vec![OwnedUnit::recruited(UnitCard::new(Unit::Catapults, 1))];
    let siege = goal_part_with(&keep, &rages(5), &params);
    assert!(siege > melee, "{siege} ≤ {melee}");
}

// C42 — D7 : un site d'aventure non conquis vaut d'après les jetons encore inconnus de ses
// couleurs (définitions − défausses − jetons visibles) : défausser les moins dangereux des marron
// (Gargouilles et Minotaures) fait baisser la valeur du donjon.
#[test]
fn hidden_defenders_use_unknown_tokens() {
    let params = normal();
    let mut site = view(&Adventure::default().state(), SOLO);
    site.tile_deck = Default::default();
    // Avenant 2 : une main type de huit Rages vainc tous les marron, sauf les Loups-garous (Vif).
    site.hand_limit = 8;
    let hand = rages(8);
    let before = goal_part_with(&site, &hand, &params);
    let weakest = [
        token(arcanum_core::Enemy::Gargoyle, 1),
        token(arcanum_core::Enemy::Gargoyle, 2),
        token(arcanum_core::Enemy::Minotaur, 1),
        token(arcanum_core::Enemy::Minotaur, 2),
    ];
    site.enemy_discards
        .entry(arcanum_core::EnemyColor::Brown)
        .or_default()
        .extend(weakest);
    let after = goal_part_with(&site, &hand, &params);
    assert!(before > after && before > 0.0, "{before} ≤ {after}");
}

// C57 — Un but se combat avec une main : deux Rages et huit Blessures n'atteignent pas l'armure 6 des
// Mages de glace, que la main plus la moitié de la pioche atteignait.
#[test]
fn goals_use_a_typical_hand() {
    let params = normal();
    let ice_mages = token(arcanum_core::Enemy::IceMages, 1);
    let mut near = goal_view(Hex::new(1, -1), &[(ice_mages, ORCS_2)]);
    near.hand_limit = 8;
    near.hand = rages(2);
    near.deck_cards = (1..=8).map(wound).collect();
    assert_eq!(goal_part(&near, &params), 0.0);
    // Une pioche de Rages, elle, pare l'attaque de glace (10) et atteint l'armure.
    near.deck_cards = (3..=10).map(|copy| card(BasicAction::Rage, copy)).collect();
    assert!(goal_part(&near, &params) > 0.0);
}

// C58 — Un donjon que la main type ne gagne pas ne retient pas le héros : finir son tour plus près
// d'une cité à conquérir vaut mieux.
#[test]
fn unwinnable_site_does_not_hold_the_hero() {
    let params = normal();
    let mut site = view(&Adventure::default().state(), SOLO);
    site.tile_deck = Default::default();
    site.scenario = Some(Scenario::solo_conquest());
    let city = arcanum_core::CityState::new(arcanum_core::BasicColor::Blue, 5);
    site.cities.insert(Hex::new(1, -2), city);
    // Avenant 3 : une cité vaut par ses défenseurs.
    site.enemy_tokens.insert(Hex::new(1, -2), vec![prowlers()]);
    let on = turn_end_note(&site, &params);
    let mut away = site.clone();
    let better = DUNGEON
        .neighbors()
        .into_iter()
        .filter(|&hex| site.map.space(hex).is_some())
        .map(|hex| {
            away.figure = Some(hex);
            turn_end_note(&away, &params)
        })
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(better > on, "{better} ≤ {on}");
}

/// Normal entre-t-il dans le donjon pendant ce tour, avec cette main ?
fn enters_dungeon(hand: Vec<CardId>) -> bool {
    let mut state = Adventure {
        hand,
        ..Adventure::default()
    }
    .state();
    let turn = view(&state, SOLO).turn;
    for _ in 0..40 {
        if view(&state, SOLO).turn != turn || pending_decision(&state).is_none() {
            break;
        }
        let action = planned(&state, &normal(), 1);
        if action == Action::EnterAdventureSite {
            return true;
        }
        state = played_by_engine(&state, &action).1;
    }
    false
}

// C59 — Sur un donjon, Normal entre avec une main qui vainc presque tous les marron inconnus (huit
// Rages), et finit son tour dehors avec une main qui n'en vainc aucun (deux Marches).
#[test]
fn hero_enters_a_site_his_hand_wins() {
    assert!(enters_dungeon(rages(8)));
    assert!(!enters_dungeon(vec![
        card(BasicAction::March, 1),
        card(BasicAction::March, 2)
    ]));
}

// C60 — L'entrée remplace le but du site : elle vaut la note sans ce but plus l'issue de la main
// réelle, récompense comprise.
#[test]
fn entering_replaces_the_site_goal() {
    use arcanum_core::{EnemyColor, Site};
    let mut params = normal();
    // Le compte ci-dessous vaut pour une Blessure à 2, quel que soit le réglage.
    params.note.expected_wound = -2.0;
    params.goals.site_rewards.insert(Site::Dungeon, 3.0);
    let state = Adventure {
        hand: rages(8),
        ..Adventure::default()
    }
    .state();
    let mut site = view(&state, SOLO);
    // La main type gagne aussi : le but du site compte dans la note.
    site.hand_limit = 8;
    site.deck_cards.clear();
    let mut conquered = site.clone();
    conquered.shields.insert(DUNGEON, SOLO);
    let without = note(&conquered, &params);
    assert!(note(&site, &params) > without);

    let reasons = [FrontierReason::Enemies {
        colors: vec![EnemyColor::Brown],
    }];
    let entry = frontier_value(&site, &reasons, &Action::EnterAdventureSite, &params);
    // Huit Rages, dont une renforcée par le dé : tous les marron sont vaincus sans Blessure, sauf
    // les Loups-garous (1 sur 5), parés sans victoire. Gloires 4, 4, 5 et 5, et la récompense.
    let outcome = (18.0 + 4.0 * 3.0) / 5.0;
    assert!(
        (entry - without - outcome).abs() < 1e-9,
        "{entry} ≠ {without} + {outcome}"
    );
}

/// Normal défie-t-il les Rôdeurs voisins pendant ce tour, avec cette main et 60 coups simulés par
/// décision, trop peu pour finir le combat ?
fn challenges_prowlers(hand: &[CardId]) -> bool {
    let mut params = normal();
    params.planner.max_nodes = 60;
    let mut state = arena(PLAIN_W, hand, &[(prowlers(), ORCS_2)]);
    let turn = view(&state, SOLO).turn;
    for _ in 0..40 {
        if view(&state, SOLO).turn != turn || pending_decision(&state).is_none() {
            break;
        }
        let action = planned(&state, &params, 1);
        if action == (Action::Challenge { enemy: ORCS_2 }) {
            return true;
        }
        state = played_by_engine(&state, &action).1;
    }
    false
}

// C61 — Au pied d'un ennemi errant (MKUE p. 7, 4.c), le défi vaut l'issue estimée du combat avec la
// main réelle, même si la recherche ne peut pas le finir (D12) : la main de C40 gagne, deux
// Marches non.
#[test]
fn threshold_values_a_known_fight() {
    assert!(challenges_prowlers(&[
        card(BasicAction::Rage, 1),
        card(BasicAction::Determination, 1),
        card(BasicAction::Determination, 2),
        card(BasicAction::March, 1),
        card(BasicAction::March, 2),
    ]));
    assert!(!challenges_prowlers(&[
        card(BasicAction::March, 1),
        card(BasicAction::March, 2)
    ]));
}

// C61 — Deux Rages parent les Orques cuirassés (attaque 4) sans les vaincre (armure 3, Résistance
// physique) : l'issue est nulle. Un tel défi éviterait la défausse d'un tour sans carte jouée ; il
// n'est pas une raison de combattre.
#[test]
fn harmless_draw_is_not_worth_a_challenge() {
    let ironclads = token(arcanum_core::Enemy::Ironclads, 1);
    let state = arena(PLAIN_W, &rages(2), &[(ironclads, ORCS_2)]);
    let mut params = normal();
    params.planner.max_nodes = 60;
    let action = planned(&state, &params, 1);
    assert_ne!(action, Action::Challenge { enemy: ORCS_2 });
}

// --- Assaut de nuit d'un défenseur face cachée (spec #358, C9, C10, C13) ---

/// Au pied d'une forteresse, la nuit, son défenseur face cachée (MKUE p. 8, 1).
fn night_keep(hand: Vec<CardId>) -> Fortified {
    Fortified {
        figure: NEAR_KEEP,
        time: TimeOfDay::Night,
        hand,
        tower: None,
        ..Fortified::default()
    }
}

/// Normal assaille-t-il la forteresse pendant ce tour ?
fn assaults_the_keep_by_night(hand: Vec<CardId>) -> bool {
    let mut state = night_keep(hand).state();
    let turn = view(&state, SOLO).turn;
    for _ in 0..40 {
        if view(&state, SOLO).turn != turn || pending_decision(&state).is_none() {
            break;
        }
        let action = planned(&state, &normal(), 1);
        if action == (Action::MoveHero { to: KEEP }) {
            return true;
        }
        state = played_by_engine(&state, &action).1;
    }
    false
}

// C9 — La nuit, Normal assaille une forteresse dont sa main vainc les défenseurs possibles (huit
// Rages), pas celle qu'aucun ne craint (deux Marches de plus).
#[test]
fn hero_assaults_a_hidden_keep_his_hand_wins() {
    let mut strong = vec![
        card(BasicAction::March, 1),
        card(BasicAction::March, 2),
        card(BasicAction::Stamina, 1),
    ];
    strong.extend(rages(8));
    assert!(assaults_the_keep_by_night(strong));
    assert!(!assaults_the_keep_by_night(vec![
        card(BasicAction::March, 1),
        card(BasicAction::March, 2),
        card(BasicAction::March, 3),
        card(BasicAction::Stamina, 1),
    ]));
}

/// La vue du héros entré dans la forteresse, avant `StartCombat` : huit Rages, pioche vide, aucune
/// tuile à explorer, la forteresse seul but.
fn before_the_night_assault() -> PlayerView {
    let decor = night_keep(rages(8));
    let state = decor.state();
    let mut view = view(&state, SOLO);
    view.figure = Some(KEEP);
    view.enemies_to_fight = vec![KEEP];
    view.hand_limit = 8;
    view.deck_cards.clear();
    view.tile_deck = Default::default();
    view
}

fn night_assault_worth(view: &PlayerView, params: &AiParams) -> f64 {
    let reasons = [FrontierReason::Enemies {
        colors: vec![arcanum_core::EnemyColor::Grey],
    }];
    frontier_value(view, &reasons, &Action::StartCombat, params)
}

// C10 — L'issue estimée remplace la valeur de la couleur du jeton et le but de la forteresse : ni
// l'une ni l'autre ne pèsent plus.
#[test]
fn night_assault_replaces_the_color_and_the_goal() {
    let view = before_the_night_assault();
    let params = normal();
    let worth = night_assault_worth(&view, &params);

    let mut feared = params.clone();
    for value in feared.frontier.enemies.values_mut() {
        value.base -= 100.0;
    }
    assert_eq!(night_assault_worth(&view, &feared), worth);

    let mut coveted = params.clone();
    coveted.goals.combat = params.goals.combat / 2.0;
    let other = night_assault_worth(&view, &coveted);
    assert!((other - worth).abs() < 1e-9, "{other} ≠ {worth}");
    // L'issue est bien comptée : sans les Rages, l'assaut vaut moins.
    let mut unarmed = view.clone();
    unarmed.hand = vec![card(BasicAction::March, 1)];
    assert!(night_assault_worth(&unarmed, &params) < worth);
}

// C13 — MKUE p. 7, 4.c : un ennemi errant provoqué par l'assaut est combattu avec les défenseurs,
// et compte dans l'issue.
#[test]
fn night_assault_counts_the_provoked_enemy() {
    let view = before_the_night_assault();
    let mut provoked = view.clone();
    let hex = Hex::new(8, -4);
    provoked.enemy_tokens.insert(hex, vec![prowlers()]);
    provoked.enemies_to_fight.insert(0, hex);
    let params = normal();
    let alone = night_assault_worth(&view, &params);
    let both = night_assault_worth(&provoked, &params);
    // Borné des deux côtés : sans lui l'issue est la même, et son but non retiré la doublerait.
    assert!(
        both > alone + 0.25 && both < alone + 1.0,
        "{both} loin de {alone} + 0,5"
    );
}

// --- Cités (avenant 3) ---

/// La valeur d'`action` depuis `state`, qui doit atteindre une frontière.
fn frontier_worth(state: &GameState, action: &Action, params: &AiParams) -> f64 {
    let simulator = Simulator::new(state).expect("une décision attend");
    match simulator.root().play(action) {
        Ok(SimStep::Frontier(reasons)) => {
            frontier_value(&view(state, SOLO), &reasons, action, params)
        }
        other => panic!("{action:?} devait rendre une frontière : {other:?}"),
    }
}

// C65 — Information cachée : la tuile du dessus, une campagne, un royaume sans cité ou une cité, ne
// change ni la valeur d'explorer ni le choix de Normal.
#[test]
fn exploration_ignores_the_hidden_tile() {
    let mut params = normal();
    params.planner.max_nodes = 400;
    let explored = |tile: TileId| {
        let hand = [card(BasicAction::March, 1), card(BasicAction::Rage, 1)];
        let events = arena_events(VILLAGE, &hand, &[], &[tile]);
        let state = done(&state_of(&events), basic(card(BasicAction::March, 1)));
        let explore = Action::Explore {
            position: CITY_POSITION,
        };
        let worth = frontier_worth(&state, &explore, &params);
        (worth, planned(&state, &params, 1))
    };
    let countryside = explored(TileId::Countryside(3));
    assert_eq!(explored(TileId::Core(1)), countryside);
    assert_eq!(explored(TileId::Core(6)), countryside);
}

// Spec #438, C23 — MKUE p. 16, *Random Cities* : la couleur d'une cité aléatoire dépend de la graine de
// la partie, que l'ordinateur ne lit pas ; ni la valeur d'explorer ni son choix n'en dépendent.
#[test]
fn exploration_ignores_the_random_city() {
    let mut params = normal();
    params.planner.max_nodes = 400;
    let explored = |seed: u64| {
        let hand = [card(BasicAction::March, 1), card(BasicAction::Rage, 1)];
        let mut events = arena_events(VILLAGE, &hand, &[], &[TileId::Core(6)]);
        for event in &mut events {
            if let Event::GameStarted { config } = event {
                config.seed = seed;
                config.scenario = config.scenario.with_random_cities();
            }
        }
        let state = done(&state_of(&events), basic(card(BasicAction::March, 1)));
        let explore = Action::Explore {
            position: CITY_POSITION,
        };
        let drawn = decide(&state, SOLO, &explore, &mut GameRngs::new(seed))
            .expect("exploration légale")
            .into_iter()
            .find_map(|event| match event {
                Event::CityPlaced { color, .. } => Some(color),
                _ => None,
            })
            .expect("cité révélée");
        let worth = frontier_worth(&state, &explore, &params);
        (drawn, (worth, planned(&state, &params, 1)))
    };
    let (colors, choices): (Vec<_>, Vec<_>) = (0..6).map(explored).unzip();
    assert!(colors.iter().any(|color| *color != colors[0]), "{colors:?}");
    assert!(choices.iter().all(|choice| *choice == choices[0]));
}

// Spec #502, C38 — MKUE p. 18, *Megapolis* : la couleur de la moitié droite, tirée à la révélation, ne
// change ni la valeur d'explorer ni le choix de Normal.
#[test]
fn exploration_ignores_the_megapolis_color() {
    let mut params = normal();
    params.planner.max_nodes = 400;
    let scenario = Scenario::sandbox().with_megapolis(9).expect("une cité");
    let explored = |seed: u64| {
        let hand = [card(BasicAction::March, 1), card(BasicAction::Rage, 1)];
        let mut events = arena_events(VILLAGE, &hand, &[], &[TileId::Core(6)]);
        for event in &mut events {
            if let Event::GameStarted { config } = event {
                config.seed = seed;
                config.scenario = scenario;
            }
        }
        let state = done(&state_of(&events), basic(card(BasicAction::March, 1)));
        let explore = Action::Explore {
            position: CITY_POSITION,
        };
        let drawn = decide(&state, SOLO, &explore, &mut GameRngs::new(seed))
            .expect("exploration légale")
            .into_iter()
            .find_map(|event| match event {
                Event::MegapolisPlaced { color, .. } => Some(color),
                _ => None,
            })
            .expect("Mégapole révélée");
        let worth = frontier_worth(&state, &explore, &params);
        (drawn, (worth, planned(&state, &params, 1)))
    };
    let (colors, choices): (Vec<_>, Vec<_>) = (0..6).map(explored).unzip();
    assert!(colors.iter().any(|color| *color != colors[0]), "{colors:?}");
    assert!(choices.iter().all(|choice| *choice == choices[0]));
}

/// La part du but « explorer » seul, figurine sur `figure`, `next` dans la pioche ; `revealed` : les
/// tuiles du dessus déjà posées.
fn exploration_part(
    scenario: Scenario,
    figure: Hex,
    revealed: &[(TileId, TilePosition)],
    next: TileId,
) -> f64 {
    let mut params = normal();
    params.goals.cities = 0.0;
    params.goals.combat = 0.0;
    params.goals.recruitment = 0.0;
    let mut deck: Vec<TileId> = revealed.iter().map(|&(tile, _)| tile).collect();
    deck.push(next);
    let mut events = arena_events(figure, &[], &[], &deck);
    events.extend(
        revealed
            .iter()
            .map(|&(tile, position)| Event::TileRevealed { tile, position }),
    );
    let mut view = view(&state_of(&events), SOLO);
    view.scenario = Some(scenario);
    goal_part(&view, &params)
}

// Issue #412 — MKUE p. 7, 5.e : au bord de la tuile A, l'emplacement voisin ne touche qu'une tuile. Une
// tuile de campagne s'y pose, une tuile royaume non : le but est alors un pas plus loin, à la
// clairière, au bord d'un emplacement qui en touche deux.
#[test]
fn exploration_goal_needs_enough_neighbor_tiles() {
    let (edge, glade) = (Hex::new(4, -2), Hex::new(4, -3));
    let part = |figure: Hex, next: TileId| {
        exploration_part(Scenario::first_reconnaissance(), figure, &[], next)
    };
    let (countryside, core) = (TileId::Countryside(3), TileId::Core(1));
    let here = part(edge, countryside);
    assert!(here > 0.0);
    assert_eq!(part(glade, core), here);
    let waiting = part(edge, core);
    assert!(0.0 < waiting && waiting < here, "{waiting} ≥ {here}");
}

// Issue #412 — MKUE p. 14, *Wedge Map* : le seul emplacement qui touche deux tuiles est sur la côte ;
// en pyramide standard, une tuile royaume ne s'y pose pas et explorer n'attire plus.
#[test]
fn exploration_goal_skips_the_coastline_for_a_core_tile() {
    let edge = Hex::new(4, -2);
    let revealed = [(TileId::Countryside(3), TilePosition::from_lattice(1, 1))];
    let part = |scenario: Scenario, next: TileId| exploration_part(scenario, edge, &revealed, next);
    let conquest = Scenario::solo_conquest;
    assert!(part(conquest(), TileId::Countryside(4)) > 0.0);
    assert!(part(Scenario::first_reconnaissance(), TileId::Core(1)) > 0.0);
    assert_eq!(part(conquest(), TileId::Core(1)), 0.0);
}

// C66 — MKUE p. 7, 5.g : au village, à deux cases d'une cité que la main type entame, Normal fait le
// pas qui révèle les défenseurs ; ce pas vaut la note de la case d'arrivée.
#[test]
fn approaching_a_city_is_not_a_threat() {
    let params = normal();
    // La colline coûte 3 : deux Marches.
    let marches = [card(BasicAction::March, 1), card(BasicAction::March, 2)];
    let hand = [marches.to_vec(), rages(5)].concat();
    let mut state = City {
        hand,
        defenders: vec![token(arcanum_core::Enemy::Monks, 1)],
        ..City::default()
    }
    .state();
    let ready = marches
        .iter()
        .fold(state.clone(), |state, &march| done(&state, basic(march)));
    let step = Action::MoveHero { to: NEAR_CITY };
    let mut arrived = view(&ready, SOLO);
    arrived.figure = Some(NEAR_CITY);
    let worth = frontier_worth(&ready, &step, &params);
    let expected = note(&arrived, &params);
    assert!((worth - expected).abs() < 1e-9, "{worth} ≠ {expected}");

    let turn = view(&state, SOLO).turn;
    for _ in 0..20 {
        let now = view(&state, SOLO);
        if now.figure.is_some_and(|hex| hex.is_adjacent(CITY)) {
            return;
        }
        assert_eq!(now.turn, turn, "le tour a fini loin de la cité");
        let action = planned(&state, &params, 1);
        state = played_by_engine(&state, &action).1;
    }
    panic!("la cité n'est pas approchée");
}

// C67 — MKUE p. 10, *City Assaults* 1 : le bonus de chaque cité. Quatre Rages (Attaque 2 ou Parade
// 2) contre un défenseur de Gloire 4, une Blessure coûte 1.
#[test]
fn city_color_changes_the_outcome() {
    use arcanum_core::BasicColor::{Blue, Green, Red, White};
    use arcanum_core::{Element, Site};
    let view = fighter(&rages(4));
    let value = |foe: &Foe, color| against_at(&view, foe.clone(), Some(Site::City(color))).value;
    let of = |armor, attack, element| Foe {
        element,
        ..plain_foe(armor, attack)
    };
    // Blanche : armure 4, deux Rages parent et deux attaquent ; à 5, il faut prendre deux Blessures.
    let plain = plain_foe(4.0, 4.0);
    assert_eq!(value(&plain, Blue), 4.0);
    assert_eq!(value(&plain, White), 2.0);
    // Bleue : +2 contre une attaque de glace ou de feu, +1 de feu glacé (la parade physique y est
    // divisée par deux).
    for (element, attack) in [
        (Element::Ice, 2.0),
        (Element::Fire, 2.0),
        (Element::ColdFire, 2.0),
    ] {
        let foe = of(4.0, attack, element);
        assert_eq!(value(&foe, Red), 4.0, "{element:?}");
        assert_eq!(value(&foe, Blue), 2.0, "{element:?}");
    }
    // Rouge et verte : Brutal et Toxique pour une attaque physique seulement ; les quatre Rages
    // attaquent l'armure 8, et l'attaque 2 n'est pas parée.
    let physical = of(8.0, 2.0, Element::Physical);
    let ice = of(8.0, 2.0, Element::Ice);
    assert_eq!(value(&physical, Blue), 3.0);
    for color in [Red, Green] {
        assert_eq!(value(&physical, color), 2.0, "{color:?}");
        assert_eq!(value(&ice, color), 3.0, "{color:?}");
    }
}

// C68 — MKUE p. 10, *Combat Outcomes* 1.a et 3.d : un défenseur vaincu le reste d'un assaut à
// l'autre. Quatre Rages parent deux ennemis et en vainquent un : sa Gloire et la moitié de la
// récompense ; hors d'une cité, rien.
#[test]
fn city_defenders_fall_one_by_one() {
    use arcanum_core::{BasicColor, Resistance, Site};
    let stakes = Stakes {
        reward: 10.0,
        ..STAKES
    };
    let assault = |view: &PlayerView, foes: [Foe; 2], site| {
        let rules = FightRules::at(site, view.time_of_day);
        let foes = [(1.0, foes.to_vec())];
        outlook(&Resources::real(view), &foes, rules, &stakes)
    };
    let city = Some(Site::City(BasicColor::Blue));
    let one = Outlook {
        victory: 0.0,
        wounds: 0.0,
        value: 9.0,
    };
    let hand = fighter(&rages(4));
    let foes = [plain_foe(4.0, 2.0), plain_foe(5.0, 2.0)];
    assert_eq!(assault(&hand, foes.clone(), city), one);
    assert_eq!(assault(&hand, foes, None), Outlook::default());
    // La résistance d'un défenseur laissé ne protège pas celui qu'on attaque.
    let warded = Foe {
        resistances: vec![Resistance::Physical],
        ..plain_foe(5.0, 2.0)
    };
    assert_eq!(assault(&hand, [plain_foe(4.0, 2.0), warded], city), one);
    // Vaincu au siège (Catapultes, Attaque de siège 3), un défenseur n'attaque pas.
    let mut siege = fighter(&rages(1));
    siege.units = vec![OwnedUnit::recruited(UnitCard::new(Unit::Catapults, 1))];
    let foes = [plain_foe(3.0, 6.0), plain_foe(9.0, 2.0)];
    assert_eq!(assault(&siege, foes, city), one);
    // Les deux vaincus : une victoire, toute la récompense.
    let foes = [plain_foe(2.0, 2.0), plain_foe(2.0, 2.0)];
    let won = assault(&hand, foes, city);
    assert_eq!((won.victory, won.value), (1.0, 18.0));
}

/// Normal assaille-t-il la cité voisine (Épéistes et Gardes) pendant ce tour, avec cette main et 60
/// coups simulés par décision, trop peu pour finir le combat ?
fn assaults_the_city(hand: Vec<CardId>) -> bool {
    use arcanum_core::Enemy::{Guardsmen, Swordsmen};
    let mut params = normal();
    params.planner.max_nodes = 60;
    let mut state = City {
        figure: NEAR_CITY,
        hand,
        defenders: vec![token(Swordsmen, 1), token(Guardsmen, 1)],
        face_up: true,
        ..City::default()
    }
    .state();
    let turn = view(&state, SOLO).turn;
    for _ in 0..40 {
        if view(&state, SOLO).turn != turn || pending_decision(&state).is_none() {
            break;
        }
        let action = planned(&state, &params, 1);
        if action == (Action::MoveHero { to: CITY }) {
            return true;
        }
        state = played_by_engine(&state, &action).1;
    }
    false
}

// C69 — Au pied d'une cité, l'assaut vaut l'issue estimée avec la main réelle, même si la recherche
// ne peut pas finir le combat : six Rages vainquent les Épéistes, deux Marches de plus personne.
#[test]
fn threshold_values_a_city_assault() {
    let mut hand = vec![card(BasicAction::March, 1)];
    hand.extend(rages(6));
    assert!(assaults_the_city(hand));
    assert!(!assaults_the_city(vec![
        card(BasicAction::March, 1),
        card(BasicAction::March, 2),
        card(BasicAction::March, 3),
    ]));
}

// C70 — Une cité qu'aucune main type n'entame n'attire pas ; la même, avec cinq Rages, si.
#[test]
fn unwinnable_city_does_not_attract() {
    let params = normal();
    let mut city = view(&City::default().state(), SOLO);
    city.tile_deck = Default::default();
    city.enemy_tokens.clear();
    assert_eq!(
        goal_part_with(&city, &[card(BasicAction::March, 1)], &params),
        0.0
    );
    let mut single = city.clone();
    single
        .face_down_defenders
        .insert(CITY, vec![arcanum_core::EnemyColor::Violet]);
    assert!(goal_part_with(&single, &rages(5), &params) > 0.0);
}

// C71 — À la dernière manche, au pied d'un ennemi que sa main vainc sans Blessure (deux Rages parent,
// deux attaquent), Normal finit le combat au lieu de garder le but. Niveau 4 et 16 de Gloire : loin
// du niveau suivant, qui ferait à lui seul pencher la balance.
#[test]
fn hero_takes_what_he_covets() {
    let params = normal();
    let mut state = arena_at(PLAIN_W, &rages(5), &[(prowlers(), ORCS_2)], 16, 4);
    state = apply(
        state,
        &Event::RoundStarted {
            round: u32::from(Scenario::sandbox().rounds()),
            time_of_day: TimeOfDay::Day,
        },
    );
    let fame = fame_of_the_turn(state, &params);
    assert!(fame >= 18, "but gardé, combat refusé : {fame}");
}

// --- Suite d'un combat engagé (avenant 3) ---

/// La vue d'un combat contre les Rôdeurs (attaque 4, armure 3, Gloire 2), en phase `phase`, avec
/// `hand` en main, sans mana, ses ennemis changés par `change`.
fn in_combat(
    phase: arcanum_core::CombatPhase,
    hand: &[CardId],
    change: impl Fn(&mut arcanum_core::Combat),
) -> PlayerView {
    let mut view = view(&fight(HILL, hand, &[(prowlers(), ORCS_2)], &[ORCS_2]), SOLO);
    view.source_dice_forbidden = true;
    let combat = view.combat.as_mut().expect("combat engagé");
    combat.phase = phase;
    change(combat);
    view
}

// C73 — MKUE p. 9, *Block Phase* 7 et *Attack Phase* : l'issue de la suite compte les points déjà
// joués et ignore l'attaque d'un ennemi paré, ou dont les dégâts sont faits. Une Rage vaut Attaque 2
// ou Parade 2, une Blessure coûte 2.
#[test]
fn prospect_reads_the_fight_so_far() {
    use arcanum_core::CombatPhase::{AssignDamage, Attack, Block};
    use arcanum_core::InProgress;
    let mut params = normal();
    params.note.expected_wound = -2.0;
    let worth = |phase, count, change: &dyn Fn(&mut arcanum_core::Combat)| {
        prospect(&in_combat(phase, &rages(count), change), &params)
    };
    // Deux Rages parent, sans rien vaincre ; l'ennemi déjà paré, elles le vainquent.
    assert_eq!(worth(Block, 2, &|_| {}), Some(0.0));
    assert_eq!(worth(Block, 2, &|c| c.enemies[0].blocked = true), Some(2.0));
    // Trois Rages ne parent et ne vainquent pas ; avec 2 points de Parade déjà joués, si.
    let blocking = |c: &mut arcanum_core::Combat| {
        c.in_progress = Some(InProgress::Block {
            target: prowlers(),
            points: physical(2),
        });
    };
    assert_eq!(worth(Block, 3, &|_| {}), Some(0.0));
    assert_eq!(worth(Block, 3, &blocking), Some(2.0));
    // Une parade incomplète ne diminue pas les dégâts : sans carte de plus, deux Blessures.
    assert_eq!(worth(Block, 0, &blocking), Some(-4.0));
    // Dégâts : les deux Blessures avant l'assignation, plus après.
    assert_eq!(worth(AssignDamage, 2, &|_| {}), Some(-2.0));
    let hurt = |c: &mut arcanum_core::Combat| c.enemies[0].damage_assigned = true;
    assert_eq!(worth(AssignDamage, 2, &hurt), Some(2.0));
    assert_eq!(worth(Attack, 2, &|_| {}), Some(2.0));
    // Une Rage n'atteint pas l'armure ; avec 2 points d'Attaque déjà joués, si.
    let attacking = |c: &mut arcanum_core::Combat| {
        c.in_progress = Some(InProgress::Attack {
            targets: vec![prowlers()],
            points: physical(2),
        });
    };
    assert_eq!(worth(Attack, 1, &|_| {}), Some(0.0));
    assert_eq!(worth(Attack, 1, &attacking), Some(2.0));
    // Un combat fini, ou pas de combat : pas de suite.
    assert_eq!(worth(Attack, 2, &|c| c.ended = true), None);
    assert_eq!(prospect(&fighter(&rages(2)), &params), None);
}

// C72 — MKUE p. 9 et p. 10, *Combat Outcomes* 1.a : en phase de parade contre deux défenseurs, quatre
// Rages parent les deux sans rien vaincre, ou en parent un et le vainquent. Avec un budget trop petit
// pour voir la fin du combat, Normal garde de quoi attaquer.
#[test]
fn blocks_leave_cards_to_attack() {
    let mut params = normal();
    params.planner.max_nodes = 25;
    let hand = [vec![card(BasicAction::March, 1)], rages(4)].concat();
    let state = City {
        figure: NEAR_CITY,
        hand,
        defenders: vec![
            token(arcanum_core::Enemy::Prowlers, 1),
            token(arcanum_core::Enemy::Prowlers, 2),
        ],
        face_up: true,
        ..City::default()
    }
    .state();
    let state = done(&state, basic(card(BasicAction::March, 1)));
    let state = done(&state, Action::MoveHero { to: CITY });
    let state = done(&state, Action::StartCombat);
    let mut state = to_block_phase(&state);
    for _ in 0..30 {
        if state.combat(SOLO).is_none_or(|combat| combat.ended) {
            break;
        }
        let action = planned(&state, &params, 1);
        state = played_by_engine(&state, &action).1;
    }
    let end = view(&state, SOLO);
    assert!(end.fame >= 2, "aucun défenseur vaincu : {:?}", end.combat);
}

/// Le bac à sable, figurine sur `figure`, l'offre d'unités `offer`, les unités `owned`, sans
/// défenseur ni tuile à explorer.
fn recruit_state(figure: Hex, hand: &[CardId], offer: &[Unit], owned: &[Unit]) -> GameState {
    let cards = |units: &[Unit]| -> Vec<UnitCard> {
        units.iter().map(|&unit| UnitCard::new(unit, 1)).collect()
    };
    Fortified {
        figure,
        hand: hand.to_vec(),
        keep: None,
        tower: None,
        offer: cards(offer),
        owned: cards(owned),
        ..Fortified::default()
    }
    .state()
}

fn recruit_view(offer: &[Unit], owned: &[Unit]) -> PlayerView {
    let mut view = view(&recruit_state(PLAIN_SW, &[], offer, owned), SOLO);
    view.tile_deck = Default::default();
    view
}

/// La même vue sans unité, figurine sur `figure`.
fn recruit_view_at(figure: Hex, offer: &[Unit]) -> PlayerView {
    let mut view = view(&recruit_state(figure, &[], offer, &[]), SOLO);
    view.tile_deck = Default::default();
    view
}

fn influence_hand() -> [CardId; 3] {
    [
        card(BasicAction::Promise, 1),
        card(BasicAction::Promise, 2),
        card(BasicAction::Threaten, 1),
    ]
}

// C43 — MKUE p. 8, 4.a : un village dont l'offre a une unité qui s'y recrute attire un héros qui a
// l'Influence de la manche et un jeton libre ; pas sans l'Influence, ni si l'unité ne se recrute
// pas au village.
#[test]
fn recruit_site_attracts() {
    let params = normal();
    let guardsmen = recruit_view(&[Unit::UtemGuardsmen], &[]);
    assert!(goal_part_with(&guardsmen, &influence_hand(), &params) > 0.0);
    assert_eq!(goal_part_with(&guardsmen, &[wound(1)], &params), 0.0);
    let swordsmen = recruit_view(&[Unit::UtemSwordsmen], &[]);
    assert_eq!(goal_part_with(&swordsmen, &influence_hand(), &params), 0.0);
}

/// La part du seul recrutement dans la note de `view` : les autres buts, qui le masqueraient, à 0.
fn recruit_part(view: &PlayerView, params: &AiParams) -> f64 {
    let mut only = params.clone();
    only.goals.cities = 0.0;
    only.goals.exploration = 0.0;
    only.goals.combat = 0.0;
    goal_part_with(view, &influence_hand(), &only)
}

// Issues #363 et #388 — MKUE p. 8, 1 : une tour de mage conquise par un autre joueur attire aussi.
#[test]
fn conquered_mage_tower_of_another_player_attracts() {
    let params = normal();
    let mut view = recruit_view_at(NEAR_TOWER, &[Unit::Illusionists]);
    // Le monastère, où se recrutent aussi les Illusionnistes, est incendié.
    view.burned_monasteries.push(MONASTERY);
    assert_eq!(recruit_part(&view, &params), 0.0);
    view.shields.insert(MAGE_TOWER, PlayerId(1));
    assert!(recruit_part(&view, &params) > 0.0);
    // Il y est encore : seule une forteresse se ferme ainsi.
    let mut owner = self::view(&cooperatif::two(), SOLO).opponents[0].clone();
    owner.player = PlayerId(1);
    owner.figure = Some(MAGE_TOWER);
    view.opponents = vec![owner];
    assert!(recruit_part(&view, &params) > 0.0);
}

// Issue #363 — Compendium, *Scenarios* S9 (spec #198) : la forteresse d'un allié attire, celle
// d'un adversaire non.
#[test]
fn allied_keep_attracts_but_not_an_opponents() {
    let params = normal();
    let mut view = recruit_view_at(NEAR_KEEP, &[Unit::UtemSwordsmen]);
    view.shields.insert(KEEP, PlayerId(1));
    view.scenario = Some(Scenario::blitz_conquest());
    assert_eq!(recruit_part(&view, &params), 0.0);
    view.scenario = Some(Scenario::blitz_cooperation());
    assert!(recruit_part(&view, &params) > 0.0);
}

// Issue #388 — spec #198, C19 : en équipe, tant que son propriétaire s'y trouve, on n'entre pas
// dans la forteresse d'un allié : elle n'attire pas.
#[test]
fn allied_keep_with_its_owner_inside_does_not_attract() {
    let params = normal();
    let mut seen = recruit_view_at(NEAR_KEEP, &[Unit::UtemSwordsmen]);
    seen.shields.insert(KEEP, PlayerId(1));
    seen.scenario = Some(Scenario::blitz_cooperation());
    let mut ally = view(&cooperatif::two(), SOLO).opponents[0].clone();
    ally.player = PlayerId(1);
    ally.figure = Some(KEEP);
    seen.opponents = vec![ally.clone()];
    assert_eq!(recruit_part(&seen, &params), 0.0);
    ally.figure = Some(NEAR_TOWER);
    seen.opponents = vec![ally.clone()];
    assert!(recruit_part(&seen, &params) > 0.0);
    // Ma forteresse, lui dedans : j'y entre.
    ally.figure = Some(KEEP);
    seen.opponents = vec![ally];
    seen.shields.insert(KEEP, SOLO);
    assert!(recruit_part(&seen, &params) > 0.0);
}

// Issue #363 — Compendium, *Cities* S19 (spec 062) : une cité conquise attire, quel que soit son
// Seigneur.
#[test]
fn conquered_city_of_another_leader_attracts() {
    let params = normal();
    let city = City {
        figure: NEAR_CITY,
        ..City::default()
    };
    let mut view = view(&city.state(), SOLO);
    view.tile_deck = Default::default();
    view.offers = recruit_view(&[Unit::AltemMages], &[]).offers;
    assert_eq!(recruit_part(&view, &params), 0.0);
    view.cities
        .values_mut()
        .for_each(|city| city.leader = Some(PlayerId(1)));
    assert!(recruit_part(&view, &params) > 0.0);
}

/// La colline de la cité (côté S-O), voisine de la cité.
const NEAR_CITY: Hex = Hex::new(3, -4);

/// La part du combat contre un ennemi errant que seule la case (7, −4) touche, la nuit, figurine
/// à côté de la forteresse : 6 points en passant par elle, 8 par la forêt. Le jeton est posé hors
/// du plateau pour n'avoir qu'une case voisine.
fn behind_keep_part(shield: Option<PlayerId>, scenario: Scenario) -> f64 {
    let night = Fortified {
        figure: NEAR_KEEP,
        time: TimeOfDay::Night,
        keep: None,
        tower: None,
        ..Fortified::default()
    };
    let mut view = view(&night.state(), SOLO);
    view.tile_deck = Default::default();
    view.scenario = Some(scenario);
    view.enemy_tokens.insert(
        Hex::new(8, -4),
        vec![token(arcanum_core::Enemy::Prowlers, 1)],
    );
    if let Some(owner) = shield {
        view.shields.insert(KEEP, owner);
    }
    let mut only = normal();
    only.goals.cities = 0.0;
    only.goals.exploration = 0.0;
    only.goals.recruitment = 0.0;
    goal_part_with(&view, &rages(5), &only)
}

// Issue #388 — MKUE p. 7, 4.a : une forteresse conquise est une case ordinaire de son terrain, les
// trajets la traversent ; celle d'un adversaire est un assaut, ils ne la traversent pas
// (spec #191) ; celle d'un allié, si (Compendium, *Scenarios* S9).
#[test]
fn travel_crosses_a_conquered_keep_but_not_an_opponents() {
    let conquest = Scenario::blitz_conquest();
    let closed = behind_keep_part(None, conquest);
    assert!(closed > 0.0);
    assert!(behind_keep_part(Some(SOLO), conquest) > closed);
    assert_eq!(behind_keep_part(Some(PlayerId(1)), conquest), closed);
    assert!(behind_keep_part(Some(PlayerId(1)), Scenario::blitz_cooperation()) > closed);
}

// Issue #388 — MKUE p. 7, 3.a (spec 062) : une cité conquise se traverse, une autre non.
#[test]
fn travel_crosses_a_conquered_city_only() {
    let city = City {
        figure: NEAR_CITY,
        ..City::default()
    };
    let mut view = view(&city.state(), SOLO);
    view.tile_deck = Default::default();
    view.offers = recruit_view(&[Unit::SavageMonks], &[]).offers;
    // Le monastère, de l'autre côté de la cité.
    let closed = recruit_part(&view, &normal());
    view.cities
        .values_mut()
        .for_each(|city| city.leader = Some(SOLO));
    assert!(recruit_part(&view, &normal()) > closed);
}

// C44 — MKUE p. 5, 4.a : sans jeton libre, la valeur est celle de la nouvelle unité moins celle de
// l'unité renvoyée ; au village, avec l'Influence, Normal recrute plutôt que de finir le tour.
#[test]
fn recruit_counts_disbanded_unit() {
    let params = normal();
    let same_level = recruit_view(&[Unit::Herbalists], &[Unit::Peasants]);
    assert_eq!(goal_part_with(&same_level, &influence_hand(), &params), 0.0);
    let better = recruit_view(&[Unit::UtemGuardsmen], &[Unit::Peasants]);
    assert!(goal_part_with(&better, &influence_hand(), &params) > 0.0);

    let mut hand = influence_hand().to_vec();
    hand.extend([card(BasicAction::March, 1), card(BasicAction::Rage, 1)]);
    let mut state = recruit_state(VILLAGE, &hand, &[Unit::UtemGuardsmen], &[Unit::Peasants]);
    let turn = view(&state, SOLO).turn;
    for _ in 0..40 {
        if view(&state, SOLO).turn != turn || pending_decision(&state).is_none() {
            break;
        }
        let action = planned(&state, &params, 1);
        state = played_by_engine(&state, &action).1;
    }
    let units: Vec<Unit> = view(&state, SOLO)
        .units
        .iter()
        .map(|owned| owned.card.unit)
        .collect();
    assert_eq!(units, [Unit::UtemGuardsmen]);
}

// C45 — La même unité attire moins à la dernière manche qu'à la première.
#[test]
fn recruit_value_fades_with_rounds() {
    let params = normal();
    let mut first = recruit_view(&[Unit::UtemGuardsmen], &[]);
    first.scenario = Some(Scenario::solo_conquest());
    first.round = 1;
    let mut last = first.clone();
    last.round = u32::from(Scenario::solo_conquest().rounds());
    let (early, late) = (
        goal_part_with(&first, &influence_hand(), &params),
        goal_part_with(&last, &influence_hand(), &params),
    );
    assert!(early > late && late >= 0.0, "{early} ≤ {late}");
}

// --- Planificateur ---

/// Des paramètres dont tous les poids valent 0 (tests du planificateur).
fn zero_params() -> AiParams {
    let mut params = normal();
    let note = &mut params.note;
    for weight in [
        &mut note.score,
        &mut note.level_progress,
        &mut note.skill,
        &mut note.cards,
        &mut note.wound_in_hand,
        &mut note.units,
        &mut note.crystals,
        &mut note.reputation,
        &mut note.round_reserve,
        &mut note.opponents,
        &mut note.team,
        &mut note.duel_opportunity,
        &mut note.turn,
        &mut params.goals.cities,
        &mut params.goals.exploration,
        &mut params.goals.combat,
        &mut params.goals.recruitment,
        &mut params.goals.urgency,
    ] {
        *weight = 0.0;
    }
    let frontier = &mut params.frontier;
    frontier.tile = 0.0;
    frontier.cards = 0.0;
    frontier.random = 0.0;
    frontier.other_player = 0.0;
    frontier.enemies.clear();
    params.planner.max_nodes = 500;
    params
}

fn rng(seed: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(seed)
}

/// L'action que choisit le planificateur dans `state`, pour le joueur de la décision.
fn planned(state: &GameState, params: &AiParams, seed: u64) -> Action {
    let simulator = Simulator::new(state).expect("une décision attend");
    let choice = plan(simulator.root(), params, &mut rng(seed), &[]).choice;
    simulator.root().legal_actions()[choice].clone()
}

/// Joue l'action par le moteur, avec un générateur fixe.
fn played_by_engine(state: &GameState, action: &Action) -> (Vec<Event>, GameState) {
    let player = pending_decision(state).expect("une décision").player;
    let events = decide(state, player, action, &mut arene::config(0).rngs()).expect("légale");
    let after = events.iter().fold(state.clone(), apply);
    (events, after)
}

fn plays(action: &Action, card: CardId) -> bool {
    matches!(action, Action::PlayCard { card: played, .. } if *played == card)
}

fn combat_params() -> AiParams {
    let mut params = zero_params();
    params.note.score = 1.0;
    params.note.round_reserve = 0.05;
    params.planner.horizon = None;
    params.planner.beam_width = 4;
    params.planner.noise = 0.0;
    params
}

/// Combat contre les Rôdeurs, en phase d'attaque, main Détermination et deux Marche.
fn prowlers_attack_phase() -> GameState {
    let hand = [
        card(BasicAction::Determination, 1),
        card(BasicAction::March, 1),
        card(BasicAction::March, 2),
    ];
    let state = fight(HILL, &hand, &[(prowlers(), ORCS_2)], &[ORCS_2]);
    skip_to_attack_phase(&state)
}

// C18 — MKUE p. 9 : Normal voit le combat entier (Détermination puis une Marche de côté, Rôdeurs
// vaincus, +2 Gloire) ; Facile, à une décision, ne voit que la réserve baisser.
#[test]
fn normal_sees_whole_combat_easy_does_not() {
    let determination = card(BasicAction::Determination, 1);
    let state = prowlers_attack_phase();
    let params = combat_params();
    // La suite jouée par Normal jusqu'à la fin du combat. L'attaque se déclare avant ses cartes
    // (moteur, spec 031) : Détermination est la première carte jouée, puis une seule Marche de
    // côté.
    let mut state = state;
    let mut suite = Vec::new();
    for _ in 0..12 {
        if state.combat(SOLO).is_none() {
            break;
        }
        let action = planned(&state, &params, 1);
        state = played_by_engine(&state, &action).1;
        suite.push(action);
    }
    let cards: Vec<&Action> = suite
        .iter()
        .filter(|action| matches!(action, Action::PlayCard { .. }))
        .collect();
    assert!(
        matches!(cards.as_slice(), [Action::PlayCard { card, play }, Action::PlayCard { play: CardPlay::Sideways(_), .. }]
            if *card == determination && !matches!(play, CardPlay::Sideways(_))),
        "{suite:?}"
    );
    assert_eq!(view(&state, SOLO).fame, 2);

    let mut easy = combat_params();
    easy.planner.horizon = Some(1);
    easy.planner.beam_width = 1;
    let action = planned(&prowlers_attack_phase(), &easy, 1);
    let hand = [
        determination,
        card(BasicAction::March, 1),
        card(BasicAction::March, 2),
    ];
    assert!(!hand.iter().any(|&card| plays(&action, card)), "{action:?}");
}

/// Depuis le village, Marche jouée : l'exploration est possible.
fn ready_to_explore() -> GameState {
    let events = arena_events(
        VILLAGE,
        &[card(BasicAction::March, 1)],
        &[],
        &[TileId::Countryside(3)],
    );
    let state = events.iter().fold(GameState::default(), apply);
    let state = done(&state, basic(card(BasicAction::March, 1)));
    assert!(
        legal_actions(&state, SOLO)
            .iter()
            .any(|action| matches!(action, Action::Explore { .. }))
    );
    state
}

// C19 — La valeur espérée d'une tuile décide de l'exploration.
#[test]
fn frontier_value_decides_exploration() {
    let state = ready_to_explore();
    let mut params = zero_params();
    params.frontier.tile = 5.0;
    assert!(matches!(
        planned(&state, &params, 1),
        Action::Explore { .. }
    ));
    params.frontier.tile = -5.0;
    let action = planned(&state, &params, 1);
    assert!(!matches!(action, Action::Explore { .. }), "{action:?}");
}

/// Bac à sable (Tovak) au choix de l'action avancée du niveau 2 (spec 035) ; l'offre.
fn advanced_action_choice() -> (GameState, Vec<CardId>) {
    let config = arene::config(4);
    let state = new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    let state = apply(
        state,
        &Event::EnemiesDefeated {
            player: SOLO,
            enemies: Vec::new(),
            fame: 3,
        },
    );
    let first = state.hand(SOLO)[0];
    let state = done(&state, sideways(first));
    let end = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { discard, .. } if discard.is_empty()))
        .expect("fin du tour sans défausse");
    let mut state = done(&state, end);
    // Niveau pair : la compétence d'abord, s'il y a un choix.
    if let Some(skill) = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::ChooseSkill { .. }))
    {
        state = done(&state, skill);
    }
    let offer: Vec<CardId> = view(&state, SOLO).offers[&Offer::AdvancedActions]
        .iter()
        .filter_map(|card| card.deed())
        .collect();
    assert!(offer.len() >= 2);
    assert!(
        legal_actions(&state, SOLO)
            .iter()
            .all(|action| matches!(action, Action::GainAdvancedAction { .. }))
    );
    (state, offer)
}

// C20 — Le gain connu (surcharges de `note.cards`) classe les actions avancées de l'offre.
#[test]
fn known_gain_ranks_rewards() {
    let (state, offer) = advanced_action_choice();
    for wanted in [offer[offer.len() - 1], offer[0]] {
        let mut params = zero_params();
        params.note.cards = 1.0;
        params
            .note
            .card_values
            .overrides
            .insert(wanted.card(), 10.0);
        assert_eq!(
            planned(&state, &params, 1),
            Action::GainAdvancedAction { card: wanted }
        );
    }
}

// C21 — Le budget de coups simulés est tenu, et l'action rendue est légale.
#[test]
fn planner_respects_node_budget() {
    let state = prowlers_attack_phase();
    let mut params = combat_params();
    params.planner.max_nodes = 10;
    let simulator = Simulator::new(&state).expect("décision");
    let result = plan(simulator.root(), &params, &mut rng(1), &[]);
    assert!(result.nodes <= 10, "{}", result.nodes);
    assert!(result.nodes > 0);
    assert!(result.choice < simulator.root().legal_actions().len());
}

// C36 — Avenant 1 : deux cartes jouées dans les deux ordres mènent au même état ; le planificateur
// écarte le doublon, et choisit comme un faisceau assez large pour tout garder.
#[test]
fn planner_drops_repeated_states() {
    let (march, promise) = (card(BasicAction::March, 1), card(BasicAction::Promise, 1));
    let state = arena(VILLAGE, &[march, promise], &[]);
    let simulator = Simulator::new(&state).expect("décision");
    let narrow = plan(simulator.root(), &normal(), &mut rng(1), &[]);
    assert!(narrow.duplicates >= 1, "{narrow:?}");
    let mut wide = normal();
    wide.planner.beam_width = 10_000;
    wide.planner.max_nodes = 1_000_000;
    let all = plan(simulator.root(), &wide, &mut rng(1), &[]);
    assert_eq!(narrow.choice, all.choice);
}

// C47 — Spec #201 (D9) : à 20 pas du tour, aucun déplacement en premier coup ; à 19, rien d'écarté.
#[test]
fn moves_capped_per_turn() {
    let state = done(
        &arena(VILLAGE, &[card(BasicAction::March, 1)], &[]),
        basic(card(BasicAction::March, 1)),
    );
    let legal = legal_actions(&state, SOLO);
    let moves: Vec<usize> = legal
        .iter()
        .enumerate()
        .filter(|(_, action)| {
            matches!(action, Action::MoveHero { .. } | Action::FollowRoute { .. })
        })
        .map(|(index, _)| index)
        .collect();
    assert!(!moves.is_empty());
    let mut tired = view(&state, SOLO);
    tired.turn_steps = 20;
    match rule(&tired, &legal, &normal()) {
        Ruling::Plan { forbidden } => {
            assert!(
                moves.iter().all(|index| forbidden.contains(index)),
                "{forbidden:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    tired.turn_steps = 19;
    match rule(&tired, &legal, &normal()) {
        Ruling::Plan { forbidden } => {
            assert!(
                !moves.iter().any(|index| forbidden.contains(index)),
                "{forbidden:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

// C47, complété (avenant 3, A6) — La limite de pas vaut aussi dans les suites que le planificateur
// essaie : avec Chant du vent, des plaines gratuites, il y marchait 400 pas (4,7 s pour un choix).
#[test]
fn planned_walks_are_capped() {
    let song = CardId::new(DeedCard::Advanced(AdvancedAction::SongOfWind), 1);
    let state = [BasicColor::White, BasicColor::Blue]
        .into_iter()
        .map(|color| Event::ManaTokenGained {
            player: SOLO,
            color: ManaColor::Basic(color),
        })
        .fold(arena(PLAIN_W, &[song], &[]), |state, event| {
            apply(state, &event)
        });
    let cast = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| {
            matches!(action, Action::PlayCard { card, play: CardPlay::Strong { .. } } if *card == song)
        })
        .expect("Chant du vent renforcé se joue");
    let state = done(&state, cast);
    let free = done(&state, Action::MoveHero { to: PLAIN_SW });
    let free = done(&free, Action::MoveHero { to: PLAIN_W });
    let simulator = Simulator::new(&free).expect("décision");
    let mut params = normal();
    params.planner.max_nodes = 100_000;
    let result = plan(simulator.root(), &params, &mut rng(1), &[]);
    assert!(result.nodes < 4_000, "{}", result.nodes);
}

/// L'action que joue Normal.
fn decided(state: &GameState, player: PlayerId) -> Action {
    decided_by(&mut HeuristicPlayer::new(1, normal()), state, player)
}

fn decided_by(by: &mut dyn Player, state: &GameState, player: PlayerId) -> Action {
    let legal = legal_actions(state, player);
    let simulator = Simulator::new(state).expect("une décision attend");
    by.request_with_simulator(&view(state, player), &legal, simulator);
    legal[by.poll().expect("réponse immédiate")].clone()
}

/// Deux Herboristes, le premier épuisé à gagner un jeton vert.
fn tired_herbalist() -> GameState {
    beside_a_herbalist(Unit::Herbalists, 2)
}

/// Une unité épuisée par sa capacité `ability`, à côté d'un Herboriste prêt.
fn beside_a_herbalist(tired: Unit, ability: u8) -> GameState {
    let tired = UnitCard::new(tired, 1);
    let state = Fortified {
        figure: PLAIN_SW,
        hand: vec![
            card(BasicAction::Improvisation, 1),
            card(BasicAction::Rage, 1),
            card(BasicAction::Swiftness, 1),
            card(BasicAction::Stamina, 1),
            card(BasicAction::March, 1),
        ],
        keep: None,
        tower: None,
        owned: vec![tired, UnitCard::new(Unit::Herbalists, 2)],
        ..Fortified::default()
    }
    .state();
    let activation = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateUnit { unit, ability: used, .. } if *unit == tired && *used == ability)
        })
        .expect("unité prête");
    played_by_engine(&state, &activation).1
}

fn readies(action: &Action) -> bool {
    matches!(
        action,
        Action::ActivateUnit {
            target: Some(_),
            ..
        }
    )
}

// C48 — Spec #201 (D10, issue #328) : deux Herboristes ne se redressent pas sans fin l'un l'autre,
// le tour finit.
#[test]
fn twin_units_do_not_ready_each_other_forever() {
    let mut state = tired_herbalist();
    let turn = view(&state, SOLO).turn;
    let mut readied = 0;
    for _ in 0..40 {
        if view(&state, SOLO).turn != turn || pending_decision(&state).is_none() {
            break;
        }
        let action = decided(&state, SOLO);
        readied += usize::from(readies(&action));
        state = played_by_engine(&state, &action).1;
    }
    assert_eq!(readied, 0);
    assert_ne!(view(&state, SOLO).turn, turn);
}

/// L'état des deux Herboristes, l'indice du redressement, et si la règle l'écarte une fois la vue
/// changée ; l'unité active est `units[1]`, sa cible `units[0]`.
fn readying_is_forbidden(adjust: impl Fn(&mut PlayerView)) -> bool {
    readying_is_forbidden_in(&tired_herbalist(), adjust)
}

fn readying_is_forbidden_in(state: &GameState, adjust: impl Fn(&mut PlayerView)) -> bool {
    let legal = legal_actions(state, SOLO);
    let ready = legal.iter().position(readies).expect("redressement légal");
    let mut view = view(state, SOLO);
    adjust(&mut view);
    match rule(&view, &legal, &normal()) {
        Ruling::Plan { forbidden } => forbidden.contains(&ready),
        other => panic!("{other:?}"),
    }
}

// C49 — Spec #201 (D10) : la règle écarte le redressement d'une unité par sa jumelle dans le même
// état, pas si la cible est blessée : elle ne pourra pas rendre la pareille.
#[test]
fn readying_an_identical_unit_is_forbidden() {
    assert!(readying_is_forbidden(|_| {}));
    assert!(!readying_is_forbidden(|view| view.units[0].wounds = 1));
}

// C49 — Spec #201 (D10) : une unité d'un autre type n'est pas une jumelle, un Herboriste peut la redresser.
#[test]
fn readying_another_kind_of_unit_is_allowed() {
    assert!(!readying_is_forbidden_in(
        &beside_a_herbalist(Unit::Peasants, 1),
        |_| {}
    ));
}

// C62 — Spec #201 (D10, complété) : une bannière ou Loyauté sans faille distinguent les jumelles, mais
// un seul sens est permis, vers l'unité qui la porte ; les deux permis, elles se redressaient
// encore sans fin (Conquête en solitaire, graine 5).
#[test]
fn twins_that_differ_are_readied_one_way_only() {
    for (active, target) in [(1, 0), (0, 1)] {
        let toward = active == 1;
        let bonded = readying_is_forbidden(|view| {
            view.bonds_unit = Some(view.units[target].card);
        });
        assert_eq!(bonded, !toward, "liée : units[{target}]");
        let banner = readying_is_forbidden(|view| {
            view.units[target].banner = Some(card(BasicAction::March, 2));
        });
        assert_eq!(banner, !toward, "bannière : units[{target}]");
    }
    // Des dégâts reçus sans Blessure ne distinguent rien d'utile.
    assert!(readying_is_forbidden(|view| view.units[0].damaged = true));
}

// L1 — Une seule action (choix regroupés) : jouée sans simulation.
#[test]
fn single_choice_is_played_without_simulation() {
    let config = GameConfig::solo(2, Scenario::first_reconnaissance(), Hero::Tovak);
    let mut rngs = config.rngs();
    let mut state = new_game(&config, &mut rngs)
        .iter()
        .fold(GameState::default(), apply);
    let mut found = false;
    for _ in 0..400 {
        let Some(decision) = pending_decision(&state) else {
            break;
        };
        let legal = legal_actions(&state, decision.player);
        let groups = group_actions(&view(&state, decision.player), &legal);
        if groups.len() == 1 {
            let simulator = Simulator::new(&state).expect("décision");
            let result = plan(simulator.root(), &normal(), &mut rng(1), &[]);
            assert_eq!(result.nodes, 0);
            assert_eq!(result.choice, groups[0].representative);
            found = true;
            break;
        }
        let action = legal[groups[groups.len() / 2].representative].clone();
        let events = decide(&state, decision.player, &action, &mut rngs).expect("légale");
        state = events.iter().fold(state, apply);
    }
    assert!(found, "une décision à un seul choix");
}

// C22 — Le bruit de Facile varie le choix entre des choix de même note ; sans bruit, jamais.
#[test]
fn easy_noise_varies_choice() {
    let state = ready_to_explore();
    let mut params = zero_params();
    params.planner.horizon = Some(1);
    params.planner.beam_width = 1;
    params.planner.noise = 2.0;
    let noisy: std::collections::BTreeSet<String> = (0..50)
        .map(|seed| format!("{:?}", planned(&state, &params, seed)))
        .collect();
    assert!(noisy.len() > 1);
    params.planner.noise = 0.0;
    let quiet: std::collections::BTreeSet<String> = (0..50)
        .map(|seed| format!("{:?}", planned(&state, &params, seed)))
        .collect();
    assert_eq!(quiet.len(), 1);
}

/// Les coups de Normal dans `events` (journal), jusqu'au premier point de non-retour compris.
fn normal_turn(events: Vec<Event>) -> Vec<Action> {
    let mut state = events.iter().fold(GameState::default(), apply);
    let mut params = normal();
    params.planner.max_nodes = 400;
    let mut moves = Vec::new();
    for _ in 0..30 {
        let Some(decision) = pending_decision(&state) else {
            break;
        };
        assert_eq!(decision.player, SOLO);
        let action = planned(&state, &params, 1);
        let (events, after) = played_by_engine(&state, &action);
        moves.push(action);
        if events.iter().any(Event::blocks_undo) {
            break;
        }
        state = after;
    }
    moves
}

// C23 — Sans triche : l'ordre de la pioche et des tuiles ne change rien aux coups de Normal.
#[test]
fn heuristic_ignores_hidden_information() {
    let sandbox = Sandbox::moving(Some(PLAIN_W));
    let twin_events = |reverse: bool| {
        let next = if reverse {
            vec![TileId::Countryside(4), TileId::Countryside(3)]
        } else {
            vec![TileId::Countryside(3), TileId::Countryside(4)]
        };
        let mut events = Sandbox {
            next,
            ..sandbox.clone()
        }
        .events();
        if reverse {
            for event in &mut events {
                if let Event::DeckShuffled { order, .. } = event {
                    order[sandbox.hand.len()..].reverse();
                }
            }
        }
        events
    };
    let first = normal_turn(twin_events(false));
    let second = normal_turn(twin_events(true));
    assert!(first.len() > 1, "{first:?}");
    assert_eq!(first, second);
}

// --- Décisions réglées par une règle ---

/// Le décor des tactiques de la spec 060 : Première reconnaissance sans fantôme, Tovak sur une
/// plaine, `hand` en main et, si donné, `deck` derrière ; le choix de la tactique attend.
fn tactic_decor(time: TimeOfDay, hand: &[CardId], deck: Option<&[CardId]>) -> GameState {
    let mut events = Sandbox {
        scenario: Scenario::first_reconnaissance().without_dummy(),
        hero: Hero::Tovak,
        figure: Some(PLAIN_W),
        hand: hand.to_vec(),
        time,
        tactic_pending: true,
        ..Sandbox::default()
    }
    .events();
    if let Some(deck) = deck {
        let mut order = hand.to_vec();
        order.extend_from_slice(deck);
        events.push(Event::DeckShuffled {
            player: SOLO,
            order,
        });
        events.extend(
            hand.iter()
                .map(|&card| Event::CardDrawn { player: SOLO, card }),
        );
    }
    events.iter().fold(GameState::default(), apply)
}

fn tactic_hand() -> Vec<CardId> {
    use BasicAction::*;
    vec![
        card(March, 1),
        card(March, 2),
        card(Stamina, 1),
        card(Rage, 1),
        card(Promise, 1),
    ]
}

/// La règle de la décision en attente, sur la vue `adjust`ée.
fn ruling(state: &GameState, adjust: impl Fn(&mut PlayerView)) -> (Ruling, Vec<Action>) {
    let player = pending_decision(state).expect("décision").player;
    let legal = legal_actions(state, player);
    let mut seen = view(state, player);
    adjust(&mut seen);
    (rule(&seen, &legal, &normal()), legal)
}

fn ruled_action(state: &GameState, adjust: impl Fn(&mut PlayerView)) -> Action {
    match ruling(state, adjust) {
        (Ruling::Play(index), legal) => legal[index].clone(),
        (other, _) => panic!("aucune règle : {other:?}"),
    }
}

fn choose(tactic: Tactic) -> Action {
    Action::ChooseTactic { tactic }
}

// C24 — Spec 060, `cartes/tactiques.md` : les règles des tactiques.
#[test]
fn tactic_rules() {
    use BasicAction::*;
    // Le choix de Jour : la plus grande valeur de `rules.tactics` (Départ flamboyant dans Normal).
    let day = tactic_decor(TimeOfDay::Day, &tactic_hand(), None);
    assert_eq!(ruled_action(&day, |_| {}), choose(Tactic::GreatStart));
    // Faux départ : les deux Blessures, rien d'autre.
    let hand = [wound(1), wound(2), card(March, 1), card(Determination, 1)];
    let rethink = done(
        &tactic_decor(TimeOfDay::Day, &hand, None),
        choose(Tactic::Rethink),
    );
    assert!(matches!(
        ruled_action(&rethink, |_| {}),
        Action::RethinkDiscard { cards } if cards.len() == 2 && cards.contains(&wound(1)) && cards.contains(&wound(2))
    ));
    // Préparation : la carte de plus grande valeur (surcharge de Tranquillité).
    let deck = [
        card(Swiftness, 1),
        card(Swiftness, 2),
        wound(1),
        card(Tranquility, 1),
    ];
    let preparation = done(
        &tactic_decor(TimeOfDay::Night, &tactic_hand(), Some(&deck)),
        choose(Tactic::Preparation),
    );
    let legal = legal_actions(&preparation, SOLO);
    let mut params = normal();
    params
        .note
        .card_values
        .overrides
        .insert(DeedCard::Basic(Tranquility), 5.0);
    let Ruling::Play(index) = rule(&view(&preparation, SOLO), &legal, &params) else {
        panic!("une règle");
    };
    assert_eq!(
        legal[index],
        Action::PrepareCard {
            card: card(Tranquility, 1)
        }
    );
    // Appel du mana (tactique de Nuit) : le dé or, inutilisable de Nuit, est relancé.
    let search = done(
        &apply(
            tactic_decor(TimeOfDay::Night, &tactic_hand(), None),
            &Event::SourceRolled {
                dice: vec![
                    ManaColor::Gold,
                    ManaColor::Basic(arcanum_core::BasicColor::Green),
                ],
            },
        ),
        choose(Tactic::ManaSearch),
    );
    assert_eq!(
        ruled_action(&search, |_| {}),
        Action::ManaSearch { dice: vec![0] }
    );
    // Longue Nuit : utilisée avec une Marche dans la défausse, refusée avec des Blessures seules.
    let paused = long_night_paused();
    assert_eq!(
        ruled_action(&paused, |v| v.discard = vec![card(March, 3)]),
        Action::UseLongNight
    );
    assert_eq!(
        ruled_action(&paused, |v| v.discard = vec![wound(1), wound(2)]),
        Action::DeclineLongNight
    );
}

/// L'action que la règle joue parmi `legal`, sur cette vue.
fn ruled_among(view: &PlayerView, legal: &[Action]) -> Action {
    match rule(view, legal, &normal()) {
        Ruling::Play(index) => legal[index].clone(),
        other => panic!("aucune règle : {other:?}"),
    }
}

// C24, complété à la relecture — Spec 060, `cartes/tactiques.md` : Vol de mana, Méditation nocturne,
// Provisions, et le retrait d'une tactique en coopération.
#[test]
fn tactic_effect_rules() {
    use BasicAction::*;
    let mut seen = fighter(&[card(Rage, 1), card(Rage, 2), card(March, 1)]);
    // Vol de mana : le dé de la couleur la plus demandée (Rage : rouge) ; à égalité, le premier.
    let dice: Vec<Action> = (0..3).map(|die| Action::StealDie { die }).collect();
    seen.source = [BasicColor::White, BasicColor::Green, BasicColor::Red]
        .map(ManaColor::Basic)
        .to_vec();
    assert_eq!(ruled_among(&seen, &dice), Action::StealDie { die: 2 });
    seen.source = vec![ManaColor::Basic(BasicColor::White); 3];
    assert_eq!(ruled_among(&seen, &dice), Action::StealDie { die: 0 });

    // Méditation nocturne : les Blessures de la main ; sans Blessure, la carte la moins utile.
    let song = CardId::new(DeedCard::Advanced(AdvancedAction::SongOfWind), 1);
    let meditate = |cards: &[CardId]| Action::MidnightMeditation {
        cards: cards.to_vec(),
    };
    seen.hand = vec![song, wound(1), card(March, 1), wound(2)];
    let wounds = meditate(&[wound(1), wound(2)]);
    let legal = [
        meditate(&[wound(1)]),
        meditate(&[song]),
        meditate(&[card(March, 1)]),
        wounds.clone(),
    ];
    assert_eq!(ruled_among(&seen, &legal), wounds);
    seen.hand = vec![song, card(March, 1)];
    assert_eq!(ruled_among(&seen, &legal), meditate(&[card(March, 1)]));

    // Provisions : poser tant que la pioche a des cartes et que la fin de manche n'est pas annoncée.
    let legal = [true, false].map(|take| Action::SparingPower { take });
    assert!(!seen.deck_cards.is_empty());
    assert_eq!(
        ruled_among(&seen, &legal),
        Action::SparingPower { take: false }
    );
    let mut announced = seen.clone();
    announced.round_announced_by = Some(SOLO);
    let mut empty = seen.clone();
    empty.deck_cards.clear();
    // Spec #302 (C8) : les cartes sous Provisions sont dans `deck_cards`, pas dans `deck_size`.
    empty.deck_size = 0;
    for view in [&announced, &empty] {
        assert_eq!(
            ruled_among(view, &legal),
            Action::SparingPower { take: true }
        );
    }

    // Retrait d'une tactique : celle de plus faible valeur (`rules.tactics`).
    let legal = [Tactic::GreatStart, Tactic::EarlyBird, Tactic::Planning]
        .map(|tactic| Action::RemoveTactic { tactic });
    assert_eq!(ruled_among(&seen, &legal), legal[1]);
}

// C25, complété à la relecture — MKUE p. 12 : défense complète avec peu de cartes (`full_defense_hand`,
// 2 pour Normal), partielle au-delà ; une Blessure ne compte pas.
#[test]
fn duel_defense_follows_the_hand() {
    let legal = [false, true].map(|full| Action::AttendDuel { full });
    let weak = fighter(&[rages(2), vec![wound(1)]].concat());
    assert_eq!(ruled_among(&weak, &legal), legal[1]);
    assert_eq!(ruled_among(&fighter(&rages(3)), &legal), legal[0]);
}

/// Longue Nuit prise, la pioche de fin de tour arrêtée : l'utiliser ou non (spec 060, Q5).
fn long_night_paused() -> GameState {
    use BasicAction::*;
    let deck = [card(Swiftness, 1), card(Swiftness, 2)];
    let mut drawn = tactic_hand();
    drawn.push(card(Threaten, 1));
    let state = tactic_decor(TimeOfDay::Night, &drawn, Some(&deck));
    let state = apply(
        state,
        &Event::CardDiscarded {
            player: SOLO,
            card: card(Threaten, 1),
        },
    );
    let state = done(&state, choose(Tactic::LongNight));
    let state = done(&state, sideways(card(March, 1)));
    let discard = [card(March, 2), card(Stamina, 1), card(Rage, 1)];
    let end = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { discard: d, .. } if *d == discard))
        .expect("fin du tour en défaussant trois cartes");
    let state = done(&state, end);
    assert_eq!(
        legal_actions(&state, SOLO),
        vec![Action::UseLongNight, Action::DeclineLongNight]
    );
    state
}

/// `hand` en main de `player` à la place de la sienne, `deck` dans sa pioche.
fn dealt(state: GameState, player: PlayerId, hand: &[CardId], deck: &[CardId]) -> GameState {
    let mut events: Vec<Event> = state
        .hand(player)
        .iter()
        .map(|&card| Event::CardDiscarded { player, card })
        .collect();
    events.push(Event::DeckShuffled {
        player,
        order: [hand, deck].concat(),
    });
    events.extend(hand.iter().map(|&card| Event::CardDrawn { player, card }));
    events.iter().fold(state, apply)
}

/// `player` au niveau 7 : armure 4.
fn veteran(state: GameState, player: PlayerId) -> GameState {
    (2..=7).fold(state, |state, level| {
        apply(state, &Event::LevelGained { player, level })
    })
}

// C25 — MKUE p. 13 (spec #197) : répondre, renoncer et proposer un assaut coopératif.
#[test]
fn cooperative_assault_rules() {
    use cooperatif::*;
    // L'invité : accepte une part gagnable, refuse une part perdue (spec #402, C4 et C5).
    let invited = veteran(act(&two(), propose(&[(LEA, 2), (SAM, 1)])), SAM);
    assert_eq!(picker(&invited), SAM);
    let winning = |v: &mut PlayerView| v.hand = [rages(4), marches(1)].concat();
    assert_eq!(ruled_action(&invited, winning), ACCEPT);
    assert_eq!(ruled_action(&invited, |v| v.hand = marches(5)), REFUSE);
    // Il ne renonce pas à une part gagnable (spec #402, C8).
    let hand = [rages(3), marches(1)].concat();
    let accepted = dealt(veteran(one_each(), LEA), LEA, &hand, &rages(5));
    let (ruling_now, legal) = ruling(&accepted, |_| {});
    if let Some(give_up) = legal
        .iter()
        .position(|action| *action == Action::GiveUpCooperativeAssault)
    {
        assert!(
            matches!(&ruling_now, Ruling::Plan { forbidden } if forbidden.contains(&give_up)),
            "{ruling_now:?}"
        );
    } else {
        panic!("renoncer est légal : {legal:?}");
    }
    // C74 — Proposer : quand sa part se gagne avec la main réelle, même si le niveau du héros
    // dépasse celui de la cité (5) ; pas avec une main de Blessures.
    let strong = veteran(two(), LEA);
    assert!(matches!(
        ruled_action(&strong, |v| v.hand = rages(5)),
        Action::ProposeCooperativeAssault { .. }
    ));
    let (ruling_weak, legal) = ruling(&two(), |v| v.hand = (1..=5).map(wound).collect());
    let proposals: Vec<usize> = (0..legal.len())
        .filter(|&i| matches!(legal[i], Action::ProposeCooperativeAssault { .. }))
        .collect();
    assert!(!proposals.is_empty());
    assert!(
        matches!(&ruling_weak, Ruling::Plan { forbidden } if proposals.iter().all(|i| forbidden.contains(i))),
        "{ruling_weak:?}"
    );
    // À trois, trois défenseurs : un chacun plutôt qu'un partage inégal à deux.
    assert_eq!(
        ruled_action(&veteran(three(), MAX), |v| v.hand = rages(8)),
        propose(&[(MAX, 1), (SAM, 1), (LEA, 1)])
    );
}

/// Coopération éclair à deux : Sam au pied d'une cité à `defenders` défenseurs, Léa au village, à deux cases d'elle, avec
/// `hand` en main et le deck `deck` ; au tour de Léa.
fn teammate_at_the_city(hand: &[CardId], deck: &[CardId], defenders: usize) -> GameState {
    use arcanum_core::EnemyColor;
    use cooperatif::*;
    let state = apply(
        start(Scenario::blitz_cooperation(), 2),
        &Event::DummyTacticDrawn {
            tactic: Tactic::Planning,
        },
    );
    let state = take(&state, SAM, Tactic::GreatStart);
    let state = take(&state, LEA, Tactic::EarlyBird);
    let state = with_city(state, &vec![EnemyColor::Violet; defenders]);
    let state = placed(&placed(&state, LEA, VILLAGE), SAM, SAM_HEX);
    veteran(dealt(state, LEA, hand, deck), LEA)
}

// C75 — MKUE p. 13, 2.d : un équipier est au pied d'une cité et la part de Léa se gagne avec la main
// type (des Rages, armure 4), pas avec la main réelle (des Marches). Elle finit son tour au pied de la même
// cité, et y est encore au tour suivant.
#[test]
fn hero_joins_a_teammate_at_a_city() {
    use cooperatif::*;
    let marches: Vec<CardId> = (1..=4).map(|copy| card(BasicAction::March, copy)).collect();
    let mut state = teammate_at_the_city(&marches, &rages(10), 2);
    let beside = |state: &GameState| {
        state
            .figure(LEA)
            .is_some_and(|figure| figure.is_adjacent(CITY))
    };
    assert!(!beside(&state));
    // Plus l'équipier est près de la cité, plus sa part attire, quand la garnison entière est trop
    // forte pour elle seule.
    let guarded = teammate_at_the_city(&marches, &rages(10), 4);
    let pull = |mate| goal_part(&view(&placed(&guarded, SAM, mate), LEA), &normal());
    let near = pull(SAM_HEX);
    assert!(near > pull(FAR), "{near} <= {}", pull(FAR));
    let mut turns = 0;
    for _ in 0..60 {
        if picker(&state) == SAM {
            assert!(beside(&state), "tour {turns} fini loin de la cité");
            if turns == 2 {
                return;
            }
            state = end_turn(&state);
            turns += 1;
            continue;
        }
        turns = turns.max(1);
        let action = decided(&state, LEA);
        if matches!(action, Action::ProposeCooperativeAssault { .. }) {
            assert!(beside(&state));
            return;
        }
        state = act(&state, action);
    }
    panic!("le tour de Léa ne finit pas");
}

// C76 — MKUE p. 13, 3.c : une proposition refusée n'est pas refaite pendant le tour ; deux ordinateurs
// se la renvoyaient sans fin (Coopération éclair, graine 12).
#[test]
fn refused_assault_is_not_proposed_again() {
    use cooperatif::*;
    let state = veteran(two(), LEA);
    let (ruling, legal) = ruling(&state, |v| {
        v.hand = rages(5);
        v.cooperative_refusal = Some(SAM);
    });
    let proposals: Vec<usize> = (0..legal.len())
        .filter(|&i| matches!(legal[i], Action::ProposeCooperativeAssault { .. }))
        .collect();
    assert!(!proposals.is_empty());
    assert!(
        matches!(&ruling, Ruling::Plan { forbidden } if proposals.iter().all(|i| forbidden.contains(i))),
        "{ruling:?}"
    );
}

// --- Assauts perdus d'avance (spec #402) ---

fn marches(count: u16) -> Vec<CardId> {
    (1..=count)
        .map(|copy| card(BasicAction::March, copy))
        .collect()
}

/// Deux défenseurs, un pour Léa (les Mages de feu) et un pour Sam ; l'assaut est accepté, à Léa d'entrer.
fn one_each() -> GameState {
    use arcanum_core::EnemyColor::Violet;
    use cooperatif::*;
    let state = act(&two_with(&[Violet; 2]), propose(&[(LEA, 1), (SAM, 1)]));
    let state = act(&state, ACCEPT);
    assert_eq!(names(&state, LEA), [arcanum_core::Enemy::FireMages]);
    state
}

fn names(state: &GameState, player: PlayerId) -> Vec<arcanum_core::Enemy> {
    let share = cooperatif::share_of(state, player);
    share.iter().map(|token| token.enemy()).collect()
}

/// Léa au niveau 7, dans la cité contre les Mages de feu, en phase d'attaque avec `count` Rages.
fn fire_mages_attack_phase(count: u16) -> GameState {
    use cooperatif::*;
    let hand = [marches(2), rages(count)].concat();
    let state = dealt(veteran(one_each(), LEA), LEA, &hand, &rages(5));
    let state = act(&enter(&state), Action::StartCombat);
    let phase = arcanum_core::CombatPhase::Attack;
    apply(state, &Event::CombatPhaseStarted { player: LEA, phase })
}

/// Joue les décisions de Normal jusqu'à ce que `done` soit vrai ; le tour ne doit pas passer avant.
fn played_until(mut state: GameState, player: PlayerId, done: impl Fn(&GameState) -> bool) {
    for _ in 0..30 {
        if done(&state) {
            return;
        }
        assert_eq!(cooperatif::picker(&state), player, "il a fini trop tôt");
        state = cooperatif::act(&state, decided(&state, player));
    }
    panic!("jamais atteint");
}

// C1 (spec #402) — MKUE p. 10, *Attack Phase* : sa part à portée de main, il attaque au lieu de finir le
// combat, qui est une frontière dans un assaut à deux.
#[test]
fn cooperative_fight_is_fought_to_the_end() {
    use cooperatif::LEA;
    let state = fire_mages_attack_phase(3);
    let fame = state.fame(LEA);
    assert_ne!(decided(&state, LEA), Action::EndCombat);
    played_until(state, LEA, |state| state.fame(LEA) > fame);
}

// C2 (spec #402) — Avec deux Rages, les Mages de feu sont hors de portée : il finit le combat.
#[test]
fn hopeless_cooperative_fight_ends() {
    let state = fire_mages_attack_phase(2);
    assert_eq!(decided(&state, cooperatif::LEA), Action::EndCombat);
}

// C3 (spec #402) — Finir le combat abandonne la suite : la frontière perd exactement son issue ; rien
// quand tous les ennemis sont vaincus. Les autres frontières la gardent.
#[test]
fn ending_a_fight_drops_its_prospect() {
    use arcanum_core::CombatPhase::Attack;
    let params = normal();
    let reasons = [FrontierReason::OtherPlayer];
    let drop = |view: &PlayerView| {
        let worth = |action| frontier_value(view, &reasons, &action, &params);
        worth(Action::NextCombatPhase) - worth(Action::EndCombat)
    };
    let standing = in_combat(Attack, &rages(2), |_| {});
    let ahead = prospect(&standing, &params).expect("un combat en cours");
    assert!(ahead > 0.0);
    assert!((drop(&standing) - ahead).abs() < 1e-9, "{ahead}");
    let beaten = in_combat(Attack, &rages(2), |c| c.enemies[0].defeated = true);
    assert_eq!(drop(&beaten), 0.0);
}

// C4 (spec #402) — MKUE p. 13, 3.c : un défenseur sur trois, cinq Marches : la part est perdue, il refuse.
#[test]
fn invitee_refuses_a_lost_share() {
    use cooperatif::*;
    let invited = act(&two(), propose(&[(LEA, 2), (SAM, 1)]));
    assert_eq!(picker(&invited), SAM);
    assert_eq!(ruled_action(&invited, |v| v.hand = marches(5)), REFUSE);
    // L1 — Sans carte pour payer l'entrée non plus.
    let wounds = |v: &mut PlayerView| v.hand = (1..=5).map(wound).collect();
    assert_eq!(ruled_action(&invited, wounds), REFUSE);
}

/// La main de C5 : elle gagne une part inconnue d'un défenseur, au niveau 7.
fn accepts_one_of_three(hand: &[CardId]) -> bool {
    use cooperatif::*;
    let invited = veteran(act(&two(), propose(&[(LEA, 2), (SAM, 1)])), SAM);
    ruled_action(&invited, |v| v.hand = hand.to_vec()) == ACCEPT
}

// C5 (spec #402) — Même invitation, au niveau 7 avec quatre Rages et une Marche : il accepte.
#[test]
fn invitee_accepts_a_winnable_share() {
    assert!(accepts_one_of_three(&[rages(4), marches(1)].concat()));
}

// C6 (spec #402, D2) — Deux défenseurs et cinq Marches : il renonce sans jouer de carte, au lieu d'entrer.
#[test]
fn lost_share_is_given_up() {
    use cooperatif::*;
    let state = dealt(accepted_two(), LEA, &marches(5), &rages(5));
    assert_eq!(decided(&state, LEA), Action::GiveUpCooperativeAssault);
    // L1 — Sans carte pour payer l'entrée non plus.
    let wounded = wounds_only(&state, LEA);
    assert_eq!(decided(&wounded, LEA), Action::GiveUpCooperativeAssault);
}

// C7 (spec #402) — Les défenseurs tirés comptent, pas leur moyenne : devant les Glaceurs et les Mages de
// glace, la main qui accepterait une part inconnue renonce.
#[test]
fn drawn_share_replaces_the_average() {
    use arcanum_core::Enemy::{Freezers, IceMages};
    use cooperatif::*;
    let hand = [rages(5), marches(1)].concat();
    assert!(accepts_one_of_three(&hand));
    let state = dealt(veteran(accepted_two(), LEA), LEA, &hand, &rages(5));
    assert_eq!(names(&state, LEA), [Freezers, IceMages]);
    assert_eq!(decided(&state, LEA), Action::GiveUpCooperativeAssault);
    // Sept Rages gagnent en moyenne une part de deux défenseurs, pas celle-ci.
    let hand = [rages(7), marches(1)].concat();
    let mut seen = view(&dealt(state, LEA, &hand, &rages(5)), LEA);
    let drawn = own_share_outcome(&seen, &normal()).expect("l'entrée est payée");
    let assault = seen.cooperative_assault.as_mut().expect("assaut accepté");
    assault.shares.iter_mut().for_each(|s| s.enemies.clear());
    let average = own_share_outcome(&seen, &normal()).expect("l'entrée est payée");
    assert!(drawn < 0.0 && average > 0.0, "{drawn} {average}");
}

// C8 (spec #402) — Sa part est gagnable : renoncer est écarté, il entre et vainc les Mages de feu.
#[test]
fn winnable_share_is_carried_out() {
    use cooperatif::*;
    let hand = [rages(3), marches(1)].concat();
    let state = dealt(veteran(one_each(), LEA), LEA, &hand, &rages(5));
    let fame = state.fame(LEA);
    played_until(state, LEA, |state| {
        state.fame(LEA) > fame && state.figure(LEA) == Some(CITY)
    });
}

// C8 (spec #402) — Une part gagnable le reste jusqu'à l'entrée : il ne dépense pas avant d'entrer les cartes
// qui la gagnent, pour renoncer ensuite ; Difficile non plus.
#[test]
fn winnable_share_is_not_spent_before_entering() {
    use cooperatif::*;
    let hand = [
        BasicAction::ManaDraw,
        BasicAction::Swiftness,
        BasicAction::Stamina,
        BasicAction::Determination,
        BasicAction::Tranquility,
        BasicAction::Promise,
    ]
    .map(|action| card(action, 1));
    let start = dealt(veteran(one_each(), LEA), LEA, &hand, &rages(5));
    let mut hard = SearchParams::embedded(AiLevel::Hard).expect("paramètres de Difficile");
    hard.rollouts = 0;
    hard.rollouts_per_turn = 0;
    let players: [Box<dyn Player>; 2] = [
        Box::new(HeuristicPlayer::new(1, normal())),
        Box::new(SearchPlayer::new(1, normal(), hard, 1)),
    ];
    for mut player in players {
        let mut state = start.clone();
        for _ in 0..20 {
            if state.figure(LEA) == Some(CITY) {
                break;
            }
            let action = decided_by(player.as_mut(), &state, LEA);
            assert_ne!(action, Action::GiveUpCooperativeAssault);
            state = act(&state, action);
        }
        assert_eq!(state.figure(LEA), Some(CITY));
    }
}

// --- Unités et compétences pour payer l'entrée (issue #408) ---

/// La part de Léa (les Mages de feu), au niveau 7 avec `hand`, `change` appliqué à sa vue.
fn share_with(hand: &[CardId], change: impl FnOnce(&mut PlayerView)) -> f64 {
    use cooperatif::*;
    let state = dealt(veteran(one_each(), LEA), LEA, hand, &rages(5));
    let mut seen = view(&state, LEA);
    change(&mut seen);
    own_share_outcome(&seen, &normal()).expect("l'entrée est payée")
}

/// La part avec `hand`, l'entrée déjà payée.
fn paid_share(hand: &[CardId]) -> f64 {
    share_with(hand, |v| v.move_points = 2)
}

fn unit(card: Unit) -> OwnedUnit {
    OwnedUnit::recruited(UnitCard::new(card, 1))
}

fn ready_skill(skill: Skill) -> SkillView {
    SkillView {
        skill,
        state: SkillState::Ready,
        usable: Vec::new(),
        unsupported: false,
        motivation_blocked: false,
        cards: Vec::new(),
        units: Vec::new(),
        targets: Vec::new(),
    }
}

// MKUE p. 7, 3.a — Une unité de Mouvement 2 paie l'entrée : la main reste entière pour le combat.
#[test]
fn a_unit_pays_the_entry() {
    let hand = rages(3);
    assert!(share_with(&hand, |_| {}) <= 0.0);
    assert!(paid_share(&hand) > 0.0);
    for card in [Unit::Peasants, Unit::Foresters] {
        let share = share_with(&hand, |v| v.units = vec![unit(card)]);
        assert_eq!(share, paid_share(&hand), "{card:?}");
    }
}

// MKUE p. 5, *Activating Units* — L'unité qui paie l'entrée ne combat plus.
#[test]
fn a_unit_paying_the_entry_does_not_fight() {
    let hand = rages(2);
    let peasants = |v: &mut PlayerView| v.units = vec![unit(Unit::Peasants)];
    let fighting = share_with(&hand, |v| {
        v.move_points = 2;
        peasants(v);
    });
    let share = share_with(&hand, peasants);
    assert_eq!(share, paid_share(&hand));
    assert!(share <= 0.0 && fighting > 0.0, "{share} {fighting}");
    // Aussi quand une unité épuisée la précède.
    let second = share_with(&hand, |v| {
        v.units = vec![unit(Unit::Catapults), unit(Unit::Peasants)];
        v.units[0].ready = false;
    });
    assert_eq!(second, paid_share(&hand));
}

// MKUE p. 7, 2.c — Une Blessure ne se joue pas de côté : il faut deux cartes pour entrer.
#[test]
fn a_wound_pays_nothing() {
    let hand = [rages(4), vec![wound(1)]].concat();
    assert_eq!(share_with(&hand, |_| {}), paid_share(&rages(2)));
}

// MKUE p. 5, *Activating Units* et *Using Skills* — Déjà utilisée, ou l'unité blessée : rien à payer.
#[test]
fn a_spent_source_pays_nothing() {
    let hand = rages(3);
    let spent = share_with(&hand, |v| {
        v.units = vec![unit(Unit::Peasants)];
        v.units[0].ready = false;
        let mut skill = ready_skill(Skill::DoubleTime);
        skill.state = SkillState::UsedThisTurn;
        v.skills = vec![skill];
    });
    assert_eq!(spent, share_with(&hand, |_| {}));
    let wounded = share_with(&hand, |v| {
        v.units = vec![unit(Unit::Peasants)];
        v.units[0].wounds = 1;
    });
    assert_eq!(wounded, share_with(&hand, |_| {}));
}

// Cartes de compétence — Mouvement 2 le jour (Au pas de course) ou la nuit (Sentiers obscurs).
#[test]
fn a_move_skill_pays_the_entry() {
    use arcanum_core::TimeOfDay;
    let hand = rages(3);
    for (skill, time) in [
        (Skill::DoubleTime, TimeOfDay::Day),
        (Skill::DarkPaths, TimeOfDay::Night),
    ] {
        let share = share_with(&hand, |v| {
            v.time_of_day = time;
            v.skills = vec![ready_skill(skill)];
        });
        let paid = share_with(&hand, |v| {
            v.time_of_day = time;
            v.move_points = 2;
        });
        assert_eq!(share, paid, "{skill:?}");
    }
}

// Cartes de compétence — Mouvement 1 la nuit (Au pas de course) ou le jour (Sentiers obscurs) : il
// reste une carte à dépenser.
#[test]
fn a_move_skill_of_one_point_needs_a_card() {
    use arcanum_core::TimeOfDay;
    for (skill, time) in [
        (Skill::DoubleTime, TimeOfDay::Night),
        (Skill::DarkPaths, TimeOfDay::Day),
    ] {
        let share = share_with(&rages(4), |v| {
            v.time_of_day = time;
            v.skills = vec![ready_skill(skill)];
        });
        let paid = share_with(&rages(3), |v| {
            v.time_of_day = time;
            v.move_points = 2;
        });
        assert_eq!(share, paid, "{skill:?}");
    }
}

// Carte de compétence *Forward March* — 1 point par unité disponible, qui reste disponible.
#[test]
fn forward_march_pays_without_spending_the_units() {
    let hand = rages(3);
    let two = || vec![unit(Unit::Herbalists), unit(Unit::Herbalists)];
    let share = share_with(&hand, |v| {
        v.units = two();
        v.skills = vec![ready_skill(Skill::ForwardMarch)];
    });
    let paid = share_with(&hand, |v| {
        v.units = two();
        v.move_points = 2;
    });
    assert_eq!(share, paid);
    // Sans unité disponible, rien.
    let alone = share_with(&hand, |v| v.skills = vec![ready_skill(Skill::ForwardMarch)]);
    assert_eq!(alone, share_with(&hand, |_| {}));
}

// Cartes de compétence — Une carte jouée de côté vaut 2 : une seule paie l'entrée.
#[test]
fn a_sideways_skill_pays_with_one_card() {
    for skill in [Skill::IDontGiveADamn, Skill::WhoNeedsMagic] {
        let share = share_with(&rages(3), |v| v.skills = vec![ready_skill(skill)]);
        assert_eq!(share, paid_share(&rages(2)), "{skill:?}");
    }
    // Rituel de guérison : sa Blessure de côté ne vaut 3 qu'une fois la compétence posée au centre (spec 058, G),
    // ce que l'estimation ne compte pas.
    let hand = [rages(3), vec![wound(1)]].concat();
    let ritual = share_with(&hand, |v| v.skills = vec![ready_skill(Skill::RitualOfPain)]);
    assert_eq!(ritual, share_with(&hand, |_| {}));
    // Souffrance sublimée : la Blessure paie.
    let hand = [rages(3), vec![wound(1)]].concat();
    let share = share_with(&hand, |v| v.skills = vec![ready_skill(Skill::PowerOfPain)]);
    assert_eq!(share, paid_share(&rages(3)));
}

// Carte Marche revigorante — Son Mouvement 2 paie seul l'entrée, sans mana.
#[test]
fn refreshing_walk_pays_alone() {
    let walk = CardId::new(DeedCard::Advanced(AdvancedAction::RefreshingWalk), 1);
    let hand = [rages(3), vec![walk]].concat();
    assert_eq!(share_with(&hand, |_| {}), paid_share(&rages(3)));
}

// Carte Improvisation — Elle demande une autre carte non-Blessure à défausser : seule, elle ne paie pas
// l'entrée.
#[test]
fn improvisation_alone_does_not_pay_the_entry() {
    use cooperatif::*;
    let hand = [card(BasicAction::Improvisation, 1), wound(1)];
    let state = dealt(veteran(one_each(), LEA), LEA, &hand, &rages(5));
    assert_eq!(own_share_outcome(&view(&state, LEA), &normal()), None);
}

// MKUE p. 7, 3.a — Avec ses Paysans pour entrer, Normal entre dans la cité et vainc les Mages de feu.
#[test]
fn entry_paid_by_a_unit_is_carried_out() {
    use cooperatif::*;
    let state = dealt(veteran(one_each(), LEA), LEA, &rages(3), &rages(5));
    let peasants = UnitCard::new(Unit::Peasants, 1);
    let state = [
        Event::CommonDeckShuffled {
            deck: arcanum_core::CommonDeck::RegularUnits,
            order: vec![arcanum_core::CommonCard::Unit(peasants)],
        },
        Event::OfferCardDealt {
            offer: Offer::Units,
            card: arcanum_core::CommonCard::Unit(peasants),
        },
        Event::UnitRecruited {
            player: LEA,
            unit: peasants,
            cost: 0,
        },
    ]
    .iter()
    .fold(state, apply);
    assert_eq!(view(&state, LEA).units, [unit(Unit::Peasants)]);
    let fame = state.fame(LEA);
    played_until(state, LEA, |state| {
        state.fame(LEA) > fame && state.figure(LEA) == Some(CITY)
    });
}

// Modèle, « Une seule estimation » (spec #402) — Une part qui vaut juste 0 est refusée, et on y renonce.
#[test]
fn worthless_share_is_lost() {
    use cooperatif::*;
    // Des Blessures gratuites : une part qu'on ne vainc pas vaut 0.
    let mut params = normal();
    params.note.expected_wound = 0.0;
    let ruled = |state: &GameState, player| {
        let mut seen = view(state, player);
        seen.hand = marches(5);
        assert_eq!(own_share_outcome(&seen, &params), Some(0.0));
        let legal = legal_actions(state, player);
        match rule(&seen, &legal, &params) {
            Ruling::Play(index) => legal[index].clone(),
            other => panic!("aucune règle : {other:?}"),
        }
    };
    let invited = act(&two(), propose(&[(LEA, 2), (SAM, 1)]));
    assert_eq!(ruled(&invited, SAM), REFUSE);
    let accepted = accepted_two();
    assert_eq!(ruled(&accepted, LEA), Action::GiveUpCooperativeAssault);
}

/// Une case voisine de Léa, de Sam et de la cité.
const BETWEEN: Hex = Hex::new(3, -5);

/// `enemy` errant sur `BETWEEN`.
fn roaming(state: GameState, enemy: arcanum_core::Enemy) -> GameState {
    // Une pile se prend par le dessus : les jetons qui le précèdent vont au loin.
    let mut state = state;
    for far in 0.. {
        let token = state.enemy_pile(enemy.definition().color)[0];
        let found = token.enemy() == enemy;
        let hex = if found {
            BETWEEN
        } else {
            Hex::new(-2 - far, 0)
        };
        state = apply(state, &Event::EnemyTokenPlaced { token, hex });
        if found {
            break;
        }
    }
    state
}

// C9 (spec #402) — MKUE p. 13, 6.c : un ennemi errant à côté de Léa et de la cité se bat avec sa part.
#[test]
fn provoked_enemy_counts_in_the_share() {
    use cooperatif::LEA;
    let hand = [rages(4), marches(1)].concat();
    let alone = dealt(one_each(), LEA, &hand, &rages(5));
    let provoking = roaming(alone.clone(), arcanum_core::Enemy::Diggers);
    let share = |view: &PlayerView| own_share_outcome(view, &normal());
    assert_eq!(share(&view(&alone, LEA)), Some(4.0));
    let mut seen = view(&provoking, LEA);
    assert_eq!(share(&seen), Some(-1.5));
    assert_eq!(decided(&provoking, LEA), Action::GiveUpCooperativeAssault);
    // L6 — Distorsion spatiale : l'entrée ne provoque personne.
    seen.move_rules.space_bending = true;
    assert_eq!(share(&seen), Some(4.0));
}

// C9 (spec #402) — L'ennemi errant compte aussi avant le tirage, pour qui propose et pour qui répond.
#[test]
fn provoked_enemy_counts_before_the_draw() {
    use cooperatif::*;
    let hand = [rages(4), marches(1)].concat();
    let invited = veteran(act(&two(), propose(&[(LEA, 2), (SAM, 1)])), SAM);
    let share = |state: &GameState| {
        let mut seen = view(state, SAM);
        seen.hand = hand.clone();
        own_share_outcome(&seen, &normal()).expect("l'entrée est payée")
    };
    let provoking = roaming(invited.clone(), arcanum_core::Enemy::Diggers);
    assert!(share(&provoking) < share(&invited));
}

// C10 (spec #402) — Compendium, *Cities* S12 : l'ennemi errant que Léa a engagé ne se bat plus avec la
// part de Sam, même encore debout.
#[test]
fn engaged_enemy_does_not_count_twice() {
    use cooperatif::*;
    let hand = [rages(3), marches(1)].concat();
    let share = |state: GameState| {
        let state = dealt(veteran(state, SAM), SAM, &hand, &rages(5));
        own_share_outcome(&view(&state, SAM), &normal()).expect("l'entrée est payée")
    };
    let roam = |state| roaming(state, arcanum_core::Enemy::Diggers);
    let (_, engaged) = fight(&roam(accepted_two()), |enemy| enemy.hex == CITY);
    assert!(!engaged.enemy_tokens_at(BETWEEN).is_empty());
    let none = share(sam_to_attack());
    assert_eq!(share(engaged), none);
    // Arrivé après l'entrée de Léa, il compterait.
    assert!(share(roam(sam_to_attack())) < none);
}

// C11 (spec #402) — MKUE p. 9, 5.c : assommé, le héros n'a plus sa main pour attaquer. Cinq Blessures
// (attaque 10, armure 2) avant l'attaque de deux Rages.
#[test]
fn knocked_out_hero_does_not_attack() {
    use arcanum_core::{BasicColor, Site};
    let view = fighter(&rages(2));
    for color in [BasicColor::Blue, BasicColor::White] {
        let rules = FightRules::at(Some(Site::City(color)), view.time_of_day);
        let victory = |knockout: f64| {
            let stakes = Stakes {
                reward: 10.0,
                knockout,
                ..STAKES
            };
            let foes = [(1.0, vec![plain_foe(3.0, 10.0)])];
            outlook(&Resources::real(&view), &foes, rules, &stakes).victory
        };
        assert_eq!((victory(6.0), victory(5.0)), (1.0, 0.0), "{color:?}");
    }
    // Toxique met autant de Blessures dans la défausse : elles n'assomment pas (quatre en main).
    let poison = able_foe(3.0, 8.0, arcanum_core::EnemyAbility::Poison);
    let stakes = Stakes {
        reward: 10.0,
        knockout: 5.0,
        ..STAKES
    };
    let rules = FightRules::at(Some(Site::City(BasicColor::Blue)), view.time_of_day);
    let hit = outlook(
        &Resources::real(&view),
        &[(1.0, vec![poison])],
        rules,
        &stakes,
    );
    assert_eq!((hit.victory, hit.wounds), (1.0, 8.0));
}

// C11 (spec #402) — La limite est celle du niveau du héros : cinq au niveau 1, six à partir du 5.
#[test]
fn knockout_follows_the_level() {
    use cooperatif::*;
    let state = dealt(one_each(), LEA, &[rages(4), marches(1)].concat(), &[]);
    let share = |limit| {
        let mut seen = view(&state, LEA);
        // Une Blessure par point d'attaque : les Mages de feu en font six et plus.
        seen.armor = 1;
        seen.hand_limit = limit;
        own_share_outcome(&seen, &normal()).expect("l'entrée est payée")
    };
    assert!(share(20) > share(5), "{} {}", share(20), share(5));
}

// C11 (spec #402) — MKUE p. 9, 5.c : la suite d'un combat engagé compte les Blessures déjà prises ;
// l'attaque avant les dégâts reste permise.
#[test]
fn knockout_counts_the_wounds_of_the_fight() {
    use arcanum_core::CombatPhase::{AssignDamage, Block, RangedAndSiege};
    let mut params = normal();
    params.note.expected_wound = -0.1;
    // Les Rôdeurs (attaque 4) : deux Blessures à un héros d'armure 2, dont la limite de main est 5.
    let wins = |phase, hand: &[CardId], taken: u32| {
        let seen = in_combat(phase, hand, |c| c.wounds_to_hand = taken);
        assert_eq!(seen.hand_limit, 5);
        prospect(&seen, &params).expect("un combat en cours") > 0.0
    };
    assert!(wins(Block, &rages(2), 2));
    assert!(!wins(Block, &rages(2), 3));
    assert!(wins(AssignDamage, &rages(2), 2));
    assert!(!wins(AssignDamage, &rages(2), 3));
    // Rapidité renforcée (Attaque à distance 3) avant les dégâts.
    let mut shot = in_combat(RangedAndSiege, &[card(BasicAction::Swiftness, 1)], |c| {
        c.wounds_to_hand = 3;
    });
    shot.source_dice_forbidden = false;
    shot.mana_tokens
        .push(ManaColor::Basic(arcanum_core::BasicColor::White));
    assert!(prospect(&shot, &params).expect("un combat en cours") > 0.0);
}

// C78 — MKUE p. 7, 3.a : entrer dans la cité coûte 2 points de déplacement. La main qui gagne sa part
// seulement avant de les payer ne propose pas ; avec une Marche de plus, elle propose.
#[test]
fn proposal_counts_the_way_in() {
    use cooperatif::*;
    let proposes = |hand: Vec<CardId>| {
        let (ruling, legal) = ruling(&veteran(two(), LEA), |v| v.hand = hand.clone());
        matches!(ruling, Ruling::Play(i) if matches!(legal[i], Action::ProposeCooperativeAssault { .. }))
    };
    assert!(!proposes(rages(3)));
    assert!(proposes(
        [rages(3), vec![card(BasicAction::March, 1)]].concat()
    ));
}

// C26 — Le module `heuristic` ne lit jamais l'état de la partie.
#[test]
fn heuristic_never_names_game_state() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/heuristic");
    let mut read = 0;
    for entry in std::fs::read_dir(&dir).expect("sources") {
        let path = entry.expect("entrée").path();
        let text = std::fs::read_to_string(&path).expect("source");
        assert!(!text.contains("GameState"), "{}", path.display());
        read += 1;
    }
    assert!(read >= 4, "note, plan, règles, paramètres");
}

// C33 (fil 3) — Finir le tour en défaussant une carte non-Blessure la retire de la réserve de la
// manche : la valeur espérée le voit, la note du nœud de départ non.
#[test]
fn turn_end_discard_costs_round_reserve() {
    let lea = real_view(Scenario::solo_conquest(), 1);
    let params = normal();
    let end = |discard: Vec<CardId>| Action::EndTurn {
        discard,
        reclaim: None,
        glade: None,
        steady_tempo: false,
    };
    let reasons = [FrontierReason::TurnEnd];
    let kept = frontier_value(&lea, &reasons, &end(Vec::new()), &params);
    let discarded = frontier_value(&lea, &reasons, &end(lea.hand[..1].to_vec()), &params);
    assert!(!lea.hand.is_empty());
    assert!(discarded < kept, "{discarded} < {kept}");
}

/// La valeur d'une fin de tour qui jette `discard`, et une Blessure de `glade` sur la clairière.
fn turn_end_worth(view: &PlayerView, discard: Vec<CardId>, glade: Option<WoundPile>) -> f64 {
    let action = Action::EndTurn {
        discard,
        reclaim: None,
        glade,
        steady_tempo: false,
    };
    frontier_value(view, &[FrontierReason::TurnEnd], &action, &normal())
}

/// Ce que valent deux Blessures jetées avec une Marche, au-delà de la Marche seule.
fn two_wounds_rested(view: &PlayerView) -> f64 {
    let march = card(BasicAction::March, 1);
    turn_end_worth(view, vec![march, wound(1), wound(2)], None)
        - turn_end_worth(view, vec![march], None)
}

// C79 (issue #435) — MKUE p. 6, 7.a : se reposer jette autant de Blessures qu'on veut avec une carte. Chacune
// vaut ce qu'elle coûtait en main ; la note du nœud de départ ne le voit pas.
#[test]
fn wounds_discarded_by_a_rest_leave_the_hand() {
    let lea = real_view(Scenario::solo_conquest(), 1);
    let relief = -2.0 * normal().note.wound_in_hand;
    let gap = two_wounds_rested(&lea);
    assert!(relief > 0.0 && (gap - relief).abs() < 1e-9, "{gap}");
}

// C80 (issue #435) — MKUE p. 11, *Wounds and Healing* 1.c : à la fin de la manche, la main retourne dans le
// paquet. Au dernier tour, annoncé par un joueur ou par le fantôme, ou au dernier de la partie, jeter ses
// Blessures ne sert à rien.
#[test]
fn a_rest_is_worth_nothing_on_the_last_turn() {
    let lea = real_view(Scenario::solo_conquest(), 1);
    let mut announced = lea.clone();
    announced.round_announced_by = Some(SOLO);
    assert_eq!(two_wounds_rested(&announced), 0.0);
    let mut dummy = lea.clone();
    dummy.dummy.as_mut().expect("un joueur fantôme").announced = true;
    assert_eq!(two_wounds_rested(&dummy), 0.0);
    let mut last = lea.clone();
    last.on_last_turn = true;
    assert_eq!(two_wounds_rested(&last), 0.0);
}

// C81 (issue #435) — MKUE p. 11, 4.a : la clairière retire la Blessure du jeu : elle ne coûte plus au score, et
// quitte la main si elle en vient.
#[test]
fn a_wound_thrown_on_the_glade_leaves_the_deck() {
    let mut lea = real_view(Scenario::solo_conquest(), 1);
    lea.provisional_score.wounds = 2;
    let params = normal();
    let gain =
        |glade| turn_end_worth(&lea, vec![], Some(glade)) - turn_end_worth(&lea, vec![], None);
    let score = 2.0 * params.note.score;
    let (hand, pile) = (gain(WoundPile::Hand), gain(WoundPile::DiscardPile));
    assert!((pile - score).abs() < 1e-9, "{pile}");
    assert!(
        (hand - score + params.note.wound_in_hand).abs() < 1e-9,
        "{hand}"
    );
}

// C81 (issue #435) — Sur la clairière, une Rage et une Blessure en main, Normal retire la Blessure du jeu au
// lieu de se reposer, ce qui la garderait dans son paquet.
#[test]
fn hero_throws_his_wound_on_the_glade() {
    let hand = [card(BasicAction::Rage, 1), wound(1)];
    let mut state = recruit_state(GLADE, &hand, &[], &[]);
    let wounds = |state: &GameState| view(state, SOLO).provisional_score.wounds;
    let (before, turn) = (wounds(&state), view(&state, SOLO).turn);
    for _ in 0..10 {
        if view(&state, SOLO).turn != turn {
            break;
        }
        let action = planned(&state, &normal(), 1);
        state = played_by_engine(&state, &action).1;
    }
    assert_eq!(wounds(&state), before - 1);
}

// C79 (issue #435) — MKUE p. 6, 7.a : une carte et quatre Blessures en main, rien d'autre à faire : Normal les
// jette toutes au lieu de passer ses tours avec.
#[test]
fn hero_rests_with_a_hand_of_wounds() {
    let mut hand: Vec<CardId> = (1..=4).map(wound).collect();
    hand.push(card(BasicAction::Rage, 1));
    let mut state = recruit_state(PLAIN_SW, &hand, &[], &[]);
    assert!(view(&state, SOLO).deck_size > 0);
    for _ in 0..10 {
        let action = planned(&state, &normal(), 1);
        if let Action::EndTurn { discard, .. } = &action {
            let wounds = discard.iter().filter(|card| card.card().is_wound());
            assert_eq!(wounds.count(), 4, "{discard:?}");
            return;
        }
        state = played_by_engine(&state, &action).1;
    }
    panic!("le tour ne finit pas");
}

// C34 (fil 3) — Une frontière atteinte en plein combat vaut en plus `frontier.combat` : la note
// n'y voit pas encore les Blessures à venir.
#[test]
fn frontier_in_combat_costs_more() {
    let fighting = view(&prowlers_attack_phase(), SOLO);
    assert!(fighting.combat.is_some());
    let mut calm = fighting.clone();
    calm.combat = None;
    let mut params = normal();
    params.frontier.combat = -4.0;
    let reasons = [FrontierReason::Random];
    let action = Action::NextCombatPhase;
    let gap = frontier_value(&fighting, &reasons, &action, &params)
        - frontier_value(&calm, &reasons, &action, &params);
    let notes = note(&fighting, &params) - note(&calm, &params);
    assert!(
        (gap - notes - params.frontier.combat).abs() < 1e-9,
        "{gap} {notes}"
    );
}

// --- Proposer de loin (spec #273) ---

/// Les propositions légales sont toutes écartées du choix de Léa.
fn sets_proposals_aside(state: &GameState) -> bool {
    let (ruling, legal) = ruling(state, |v| v.hand = rages(5));
    let mut proposals = (0..legal.len())
        .filter(|&i| matches!(legal[i], Action::ProposeCooperativeAssault { .. }))
        .peekable();
    assert!(proposals.peek().is_some());
    matches!(&ruling, Ruling::Plan { forbidden } if proposals.all(|i| forbidden.contains(&i)))
}

// C17 (spec #273, D3) — Léa gagnerait sa part, mais ne propose pas de loin ; à côté de la cité, si.
#[test]
fn computer_does_not_propose_from_afar() {
    use cooperatif::*;
    let state = veteran(remote(), LEA);
    assert!(sets_proposals_aside(&state));
    let near = placed(&state, LEA, NEAR_CITY);
    assert!(!sets_proposals_aside(&near));
    // Distorsion spatiale lancée, la cité à deux cases est jugée comme voisine.
    let bending = spell(arcanum_core::Spell::SpaceBending);
    let state = with_crystal(holding(state, LEA, &[bending]), LEA, BasicColor::Blue);
    assert!(!sets_proposals_aside(&bend_space(&state)));
    // Une seconde cité offerte de loin n'empêche pas de proposer celle d'à côté.
    let state = veteran(two_cities(), LEA);
    let proposed = ruled_action(&state, |v| v.hand = rages(8));
    assert!(matches!(proposed, Action::ProposeCooperativeAssault { city, .. } if city == CITY));
}

// C18 (spec #273) — Invité de loin, Sam répond comme à la même proposition faite par une voisine.
#[test]
fn computer_answers_a_remote_invitation() {
    use cooperatif::*;
    let near = placed(&remote(), LEA, NEAR_CITY);
    for start in [near, remote()] {
        let invited = veteran(act(&start, propose(&[(LEA, 2), (SAM, 1)])), SAM);
        let winning = |v: &mut PlayerView| v.hand = [rages(5), marches(1)].concat();
        assert_eq!(ruled_action(&invited, winning), ACCEPT);
        assert_eq!(ruled_action(&invited, |v| v.hand = marches(5)), REFUSE);
    }
}

// C82 — Spec #201 (D10, issue #453) : une simulation joue la suite entière du plan, pas seulement son premier
// coup : deux Herboristes dont un est sous Loyauté sans faille ne s'y redressent pas sans fin (Conquête en solitaire, graine 120052).
#[test]
fn simulated_player_does_not_ready_twins_forever() {
    let bonded = Event::UnitUnderBonds {
        player: SOLO,
        unit: UnitCard::new(Unit::Herbalists, 1),
    };
    let tired = Fortified {
        figure: PLAIN_SW,
        hand: vec![
            card(BasicAction::Rage, 1),
            card(BasicAction::Determination, 1),
        ],
        keep: None,
        tower: None,
        owned: (1..=2)
            .map(|copy| UnitCard::new(Unit::Herbalists, copy))
            .collect(),
        ..Fortified::default()
    }
    .state();
    let tired = apply(tired, &bonded);
    let token = legal_actions(&tired, SOLO)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateUnit { unit, ability: 2, .. } if unit.copy == 1)
        })
        .expect("Herboriste prêt");
    let tired = played_by_engine(&tired, &token).1;
    let turn = view(&tired, SOLO).turn;
    for level in [AiLevel::Hard, AiLevel::Expert] {
        let search = SearchParams::embedded(level).expect("paramètres de recherche");
        let params = AiParams {
            planner: search.policy,
            ..normal()
        };
        let mut state = tired.clone();
        let mut readied = 0;
        for _ in 0..10 {
            if view(&state, SOLO).turn != turn || pending_decision(&state).is_none() {
                break;
            }
            for action in policy_moves(&state, &params, &Interrupt::default()) {
                readied += usize::from(readies(&action));
                state = played_by_engine(&state, &action).1;
            }
        }
        assert!(readied <= 1, "{level:?} : {readied} redressements");
        assert_ne!(view(&state, SOLO).turn, turn, "{level:?} : le tour finit");
    }
}

// --- Un seul reviendra (spec #439) ---

/// Un seul reviendra à deux, manche `round` : au tour de A, sur `figure`, B deux cases plus loin.
fn homecoming(round: u32, figure: Hex) -> GameState {
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(3, Scenario::one_to_return(), Hero::Arythea)
    };
    let mut state = new_game(&config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply);
    let started = [
        Event::RoundEnded { round: round - 1 },
        Event::RoundStarted {
            round,
            time_of_day: if round.is_multiple_of(2) {
                TimeOfDay::Night
            } else {
                TimeOfDay::Day
            },
        },
    ];
    if round > 1 {
        state = started.iter().fold(state, apply);
    }
    let (me, rival) = (PlayerId(0), PlayerId(1));
    for (player, to) in [(me, figure), (rival, Hex::new(0, -2))] {
        state = apply(
            state,
            &Event::HeroMoved {
                player,
                from: Hex::ORIGIN,
                to,
                cost: 0,
            },
        );
    }
    // Les tactiques offertes, la première pour A.
    while let Some(tactics) = pending_decision(&state)
        .map(|decision| legal_actions(&state, decision.player))
        .filter(|legal| matches!(legal[0], Action::ChooseTactic { .. }))
    {
        let first = pending_decision(&state).expect("un choix").player == me;
        let tactic = if first {
            &tactics[0]
        } else {
            &tactics[tactics.len() - 1]
        };
        state = played_by_engine(&state, tactic).1;
    }
    assert_eq!(pending_decision(&state).expect("un tour").player, me);
    state
}

/// La case de A quand son tour finit, joué par Normal.
fn figure_after_the_turn(mut state: GameState) -> Option<Hex> {
    let me = PlayerId(0);
    for _ in 0..40 {
        if pending_decision(&state).map(|decision| decision.player) != Some(me) {
            break;
        }
        let action = planned(&state, &normal(), 1);
        state = played_by_engine(&state, &action).1;
    }
    state.figure(me)
}

// C23 (spec #439) — MKUE p. 22, *Special Rules* et *The Winner*.
#[test]
fn normal_leaves_then_returns_to_the_portal() {
    let portal = Hex::ORIGIN;
    assert_ne!(figure_after_the_turn(homecoming(1, portal)), Some(portal));
    for figure in [Hex::new(1, 0), Hex::new(1, -1), portal] {
        assert_eq!(
            figure_after_the_turn(homecoming(4, figure)),
            Some(portal),
            "depuis {figure:?}"
        );
    }
}

// C24 (spec #439) : hors d'Un seul reviendra, le retour au portail ne compte pour rien.
#[test]
fn homecoming_is_only_for_one_to_return() {
    let none = normal()
        .with_weights(
            &[
                ("note.homecoming".into(), 0.0),
                ("note.open_portal".into(), 0.0),
            ]
            .into_iter()
            .collect(),
        )
        .expect("poids valides");
    let others = ScenarioId::ALL
        .into_iter()
        .filter(|&id| id != ScenarioId::OneToReturn);
    for scenario in others.map(Scenario::of) {
        let players = if scenario.players().allows_several() {
            2
        } else {
            1
        };
        for round in 1..=u32::from(scenario.rounds()) {
            let mut seen = real_view(scenario, players);
            seen.round = round;
            assert_eq!(note(&seen, &normal()), note(&seen, &none));
        }
    }
    // Un seul reviendra : pas sur le portail ouvert le premier Jour, vers lui la dernière Nuit.
    let worth = |round: u32, hex: Hex, rival: Option<Hex>| {
        let mut seen = real_view(Scenario::one_to_return(), 2);
        seen.round = round;
        seen.figure = Some(hex);
        seen.opponents[0].figure = rival;
        note(&seen, &normal()) - note(&seen, &none)
    };
    let (portal, near, far) = (Hex::ORIGIN, Hex::new(1, 0), Hex::new(0, -2));
    assert!(worth(1, portal, None) < 0.0);
    assert_eq!(worth(1, near, None), 0.0);
    // Chez un autre, le combat ou la retraite l'y ramèneraient (A3).
    assert_eq!(worth(1, near, Some(near)), worth(1, portal, None));
    assert_eq!(worth(2, portal, None), 0.0);
    assert_eq!(worth(3, near, None), 0.0);
    assert!(worth(4, near, None) > worth(4, far, None) && worth(4, far, None) > 0.0);
    assert!(worth(4, portal, None) > worth(4, near, None) + 20.0);
    // Occupé par un autre, il reste à prendre.
    assert!(worth(4, portal, Some(portal)) < worth(4, portal, None) - 20.0);
}
