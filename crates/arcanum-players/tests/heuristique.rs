//! Spec #201 : le joueur heuristique des niveaux Facile et Normal (paramètres, niveaux, note,
//! planificateur, règles).

use arcanum_core::{
    Action, AdvancedAction, AiLevel, AiSeat, BasicAction, BasicColor, CardId, CardPlay, DeedCard,
    Event, EventLog, FrontierReason, GameConfig, GameRunner, GameState, Hero, Hex, ManaColor,
    Offer, OwnedUnit, Player, PlayerId, PlayerView, Reputation, Scenario, Seat, SimStep, Simulator,
    Skill, SkillState, SkillView, StepOutcome, Tactic, TileId, TilePosition, TimeOfDay, Unit,
    UnitCard, apply, decide, legal_actions, new_game, pending_decision, view,
};
use arcanum_players::ai_player;
use arcanum_players::grouping::group_actions;
use arcanum_players::heuristic::{
    AiParams, AiParamsError, FightRules, Foe, Outlook, Resources, Ruling, Stakes, frontier_value,
    note, outlook, plan, prospect, rule, turn_end_note,
};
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

/// La même vue sans unité, figurine sur `figure`. Les tests des sites fortifiés la posent sur le
/// site : les trajets de l'ordinateur n'entrent sur aucun d'eux, même conquis.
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

// Issue #363 — MKUE p. 8, 1 : une tour de mage conquise par un autre joueur attire aussi.
#[test]
fn conquered_mage_tower_of_another_player_attracts() {
    let params = normal();
    let mut view = recruit_view_at(MAGE_TOWER, &[Unit::Illusionists]);
    // Le monastère, où se recrutent aussi les Illusionnistes, est incendié.
    view.burned_monasteries.push(MONASTERY);
    assert_eq!(recruit_part(&view, &params), 0.0);
    view.shields.insert(MAGE_TOWER, PlayerId(1));
    assert!(recruit_part(&view, &params) > 0.0);
}

// Issue #363 — Compendium, *Scenarios* S9 (spec #198) : la forteresse d'un allié attire, celle
// d'un adversaire non.
#[test]
fn allied_keep_attracts_but_not_an_opponents() {
    let params = normal();
    let mut view = recruit_view_at(KEEP, &[Unit::UtemSwordsmen]);
    view.shields.insert(KEEP, PlayerId(1));
    view.scenario = Some(Scenario::blitz_conquest());
    assert_eq!(recruit_part(&view, &params), 0.0);
    view.scenario = Some(Scenario::blitz_cooperation());
    assert!(recruit_part(&view, &params) > 0.0);
}

// Issue #363 — Compendium, *Cities* S19 (spec 062) : une cité conquise attire, quel que soit son
// Seigneur.
#[test]
fn conquered_city_of_another_leader_attracts() {
    let params = normal();
    let city = City {
        figure: CITY,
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

/// L'action que joue Normal : ses règles, puis le planificateur sans les actions écartées.
fn decided(state: &GameState, player: PlayerId) -> Action {
    let params = normal();
    let legal = legal_actions(state, player);
    let choice = match rule(&view(state, player), &legal, &params) {
        Ruling::Play(index) => index,
        Ruling::Plan { forbidden } => {
            let simulator = Simulator::new(state).expect("une décision attend");
            plan(simulator.root(), &params, &mut rng(1), &forbidden).choice
        }
    };
    legal[choice].clone()
}

/// Deux Herboristes, le premier épuisé à gagner un jeton vert.
fn tired_herbalist() -> GameState {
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
        owned: (1..=2)
            .map(|copy| UnitCard::new(Unit::Herbalists, copy))
            .collect(),
        ..Fortified::default()
    }
    .state();
    let token = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateUnit { unit, ability: 2, .. } if unit.copy == 1)
        })
        .expect("Herboriste prêt");
    played_by_engine(&state, &token).1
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
    let state = tired_herbalist();
    let legal = legal_actions(&state, SOLO);
    let ready = legal.iter().position(readies).expect("redressement légal");
    let mut view = view(&state, SOLO);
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
    // L'invité : accepte avec 4 cartes non-Blessure, refuse avec 1.
    let invited = act(&two(), propose(&[(LEA, 2), (SAM, 1)]));
    assert_eq!(picker(&invited), SAM);
    let cards = |count: usize| {
        (1..=count as u16)
            .map(|copy| card(BasicAction::March, copy))
            .collect::<Vec<_>>()
    };
    assert_eq!(ruled_action(&invited, |v| v.hand = cards(4)), ACCEPT);
    assert_eq!(
        ruled_action(&invited, |v| {
            v.hand = cards(1);
            v.hand.push(wound(1));
        }),
        REFUSE
    );
    // Il ne renonce pas avec une carte non-Blessure en main.
    let accepted = accepted_two();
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

// C77 — D14 : l'assaut accepté est mené, même avec une main trop faible pour y gagner. Sans cela, Normal
// jouait toutes ses cartes de côté, puis renonçait la main vide.
#[test]
fn accepted_assault_is_carried_out() {
    use cooperatif::*;
    let marches: Vec<CardId> = (1..=5).map(|copy| card(BasicAction::March, copy)).collect();
    let mut state = dealt(accepted_two(), LEA, &marches, &rages(5));
    for _ in 0..10 {
        if state.figure(LEA) == Some(CITY) {
            return;
        }
        let action = decided(&state, LEA);
        assert_ne!(action, Action::GiveUpCooperativeAssault);
        state = act(&state, action);
    }
    panic!("Léa n'entre pas dans la cité");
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

// Essai #402 : les situations des cas de la spec, lancées avec et sans ESSAI=finir,accepter,renoncer,errants,assomme.
#[test]
fn essai_402() {
    use arcanum_core::{CombatPhase, EnemyColor};
    use arcanum_players::heuristic::own_share_outcome;
    use cooperatif::*;
    let marches = |n: u16| -> Vec<CardId> { (1..=n).map(|c| card(BasicAction::March, c)).collect() };
    let names = |state: &GameState, player| {
        share_of(state, player).iter().map(|t| format!("{:?}", t)).collect::<Vec<_>>()
    };
    // Fin de combat.
    for (tag, hand) in [("1 rage", 1), ("2 rages", 2), ("3 rages", 3), ("4 rages", 4), ("5 rages", 5)] {
        let state = act(&two_with(&[EnemyColor::Violet, EnemyColor::Violet]), propose(&[(LEA, 1), (SAM, 1)]));
        let state = act(&state, ACCEPT);
        let state = dealt(veteran(state, LEA), LEA, &[marches(2), rages(hand)].concat(), &rages(5));
        let state = enter(&state);
        let state = act(&state, Action::StartCombat);
        let state = apply(state, &Event::CombatPhaseStarted { player: LEA, phase: CombatPhase::Attack });
        println!("C1 {tag} {:?} -> {:?}", names(&state, LEA), decided(&state, LEA));
    }
    // Répondre.
    let invited = act(&two(), propose(&[(LEA, 2), (SAM, 1)]));
    let vet = veteran(invited.clone(), SAM);
    for (tag, state, hand) in [("5 marches", &invited, marches(5)), ("5 rages", &invited, rages(5)), ("vet 5 marches", &vet, marches(5)), ("vet 5 rages", &vet, rages(5)), ("vet 2 rages+1 marche", &vet, [rages(2), marches(1)].concat()), ("vet 4 rages + marche", &vet, [rages(4), marches(1)].concat()), ("vet 6 rages + marche", &vet, [rages(6), marches(1)].concat())] {
        let mut seen = view(state, SAM);
        seen.hand = hand.clone();
        println!("C2 {tag} {:?} {:?}", own_share_outcome(&seen, &normal()), ruled_action(state, |v| v.hand = hand.clone()));
    }
    // Renoncer.
    for (tag, vet, hand) in [("5 marches", false, marches(5)), ("vet 5 rages+marche", true, [rages(5), marches(1)].concat()), ("vet 8 rages", true, rages(8)), ("vet 5 marches", true, marches(5))] {
        let state = if vet { veteran(accepted_two(), LEA) } else { accepted_two() };
        let state = dealt(state, LEA, &hand, &rages(5));
        println!("C3 {tag} {:?} {:?} {:?}", names(&state, LEA), own_share_outcome(&view(&state, LEA), &normal()), decided(&state, LEA));
    }
    // Ennemi errant provoqué.
    let roaming_hex = Hex::new(3, -5);
    for n in 1..=8 {
        let base = act(&two_with(&[EnemyColor::Violet, EnemyColor::Violet]), propose(&[(LEA, 1), (SAM, 1)]));
        let hand = [marches(1), rages(n)].concat();
        let base = dealt(veteran(act(&base, ACCEPT), LEA), LEA, &hand, &rages(5));
        let token = base.enemy_pile(EnemyColor::Green)[0];
        let with = apply(base.clone(), &Event::EnemyTokenPlaced { token, hex: roaming_hex });
        let v = |s: &GameState| own_share_outcome(&view(s, LEA), &normal());
        println!("C4 {n} rages {token:?} sans {:?} avec {:?} -> {:?}", v(&base), v(&with), decided(&with, LEA));
    }
    // Ennemi errant qui renverse l'issue ; un ennemi déjà engagé par Léa ne compte plus pour Sam.
    for nth in 0..4 {
        for (vet, n) in [(false, 3), (false, 4), (false, 5), (true, 3), (true, 5)] {
            let base = act(&two_with(&[EnemyColor::Violet, EnemyColor::Violet]), propose(&[(LEA, 1), (SAM, 1)]));
            let hand = [marches(1), rages(n)].concat();
            let base = act(&base, ACCEPT);
            let base = if vet { veteran(base, LEA) } else { base };
            let base = dealt(base, LEA, &hand, &rages(5));
            let mut with = base.clone();
            for k in 0..=nth {
                let token = with.enemy_pile(EnemyColor::Green)[0];
                let hex = if k == nth { roaming_hex } else { Hex::new(-2 - k as i32, 0) };
                with = apply(with, &Event::EnemyTokenPlaced { token, hex });
            }
            let v = |s: &GameState| own_share_outcome(&view(s, LEA), &normal());
            println!("C5 vet {vet} {n} rages {:?} sans {:?} avec {:?}", with.enemy_tokens_at(roaming_hex), v(&base), v(&with));
        }
    }
    for n in [2, 3, 5] {
        let before = accepted_two();
        let token = before.enemy_pile(EnemyColor::Green)[0];
        let place = |s: GameState| apply(s, &Event::EnemyTokenPlaced { token, hex: roaming_hex });
        let hand = [marches(1), rages(n)].concat();
        let sam = |s: GameState| dealt(veteran(s, SAM), SAM, &hand, &rages(5));
        let (_, engaged) = fight(&place(before.clone()), |enemy| enemy.hex == CITY);
        let engaged = sam(engaged);
        let fresh = sam(place(fight_all(&before).1));
        let none = sam(fight_all(&before).1);
        let v = |s: &GameState| own_share_outcome(&view(s, SAM), &normal());
        println!("C6 {n} {:?} engagé par Léa {:?} neuf {:?} sans errant {:?}", names(&none, SAM), v(&engaged), v(&fresh), v(&none));
    }
}

#[test]
fn essai_402_assomme() {
    use arcanum_core::{BasicColor, Site};
    let view = fighter(&rages(2));
    for color in [BasicColor::Blue, BasicColor::White, BasicColor::Red, BasicColor::Green] {
        for knockout in [f64::INFINITY, 6.0, 5.0] {
            let rules = FightRules::at(Some(Site::City(color)), view.time_of_day);
            let stakes = Stakes { reward: 10.0, knockout, ..STAKES };
            let out = outlook(&Resources::real(&view), &[(1.0, vec![plain_foe(3.0, 10.0)])], rules, &stakes);
            println!("{color:?} {knockout} {:?}", (out.victory, out.wounds, out.value));
        }
    }
}
