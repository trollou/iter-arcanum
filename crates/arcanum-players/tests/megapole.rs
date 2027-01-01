//! Spec #502 : les ordinateurs et la Mégapole, deux cités sur une tuile.

use arcanum_core::{
    Action, AiSeat, BasicAction, BasicColor, CardId, CityColors, CommonCard, Enemy, EnemyColor,
    EnemyToken, Event, GameState, Hex, Offer, PlayerId, PlayerView, Scenario, Simulator, TileId,
    Unit, UnitCard, apply, legal_actions, pending_decision, view,
};
use arcanum_players::ai_player;
use arcanum_players::heuristic::{
    AiParams, FightRules, Foe, Resources, Stakes, note, outlook, own_share_outcome, prospect,
    threshold_outcome,
};
use arcanum_players::search::Target;

// Décors partagés avec les tests d'arcanum-core.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
#[path = "../../arcanum-core/tests/cooperatif/mod.rs"]
mod cooperatif;

use arene::*;
use cooperatif::{LEA, SAM};

/// Colline voisine de la seule moitié gauche, plaine voisine de la seule moitié droite, plaine voisine des
/// deux.
const LEFT: Hex = NEAR_CITY;
const RIGHT: Hex = Hex::new(5, -4);
const BOTH: Hex = Hex::new(5, -6);

/// Assez pour que chaque bonus change l'issue de l'assaut.
const RAGES: u16 = 7;

fn normal() -> AiParams {
    AiParams::embedded(arcanum_core::AiLevel::Normal).expect("paramètres de Normal")
}

fn cards(action: BasicAction, count: u16) -> Vec<CardId> {
    (1..=count).map(|copy| card(action, copy)).collect()
}

fn hand() -> Vec<CardId> {
    [
        cards(BasicAction::March, 2),
        cards(BasicAction::Rage, RAGES),
    ]
    .concat()
}

/// Mages de feu à gauche, Épéistes à droite : chacun subit le bonus d'une des couleurs, ou des deux (bleu :
/// attaque de feu + 2 ; blanc : armure + 1).
fn garrisons() -> [Vec<EnemyToken>; 2] {
    [
        vec![token(Enemy::FireMages, 1)],
        vec![token(Enemy::Swordsmen, 1)],
    ]
}

/// Une Mégapole bleue et blanche, défenseurs visibles ou non, la figurine sur `figure`.
fn megapolis(figure: Hex, [left, right]: [Vec<EnemyToken>; 2], face_up: bool) -> City {
    City {
        scenario: Scenario::sandbox()
            .with_megapolis(9)
            .expect("une cité à la pioche"),
        figure,
        hand: hand(),
        defenders: left,
        right: Some(RightHalf {
            color: BasicColor::White,
            level: 4,
            defenders: right,
        }),
        east: Some(TileId::Countryside(3)),
        face_up,
        ..City::default()
    }
}

/// L'issue estimée de l'assaut par le pas vers `half`, avant le combat.
fn assault_from(figure: Hex, half: Hex) -> f64 {
    let mut state = megapolis(figure, garrisons(), true).state();
    for copy in 1..=2 {
        state = done(&state, basic(card(BasicAction::March, copy)));
    }
    let state = done(&state, Action::MoveHero { to: half });
    threshold_outcome(&view(&state, SOLO), &normal()).expect("au seuil de l'assaut")
}

/// La même issue, calculée contre les deux défenseurs avec les bonus de ces couleurs.
fn expected_outcome(colors: CityColors) -> f64 {
    let params = normal();
    let decor = megapolis(RIGHT, garrisons(), true);
    let mut seen = view(&decor.state(), SOLO);
    seen.hand = cards(BasicAction::Rage, RAGES);
    let foes = garrisons().concat();
    let foes = foes.iter().map(|one| Foe::new(one.enemy(), 0.0)).collect();
    let stakes = Stakes {
        reward: params.goals.city_reward,
        wound: params.note.expected_wound.abs(),
        armor: f64::from(seen.armor),
        knockout: seen.hand_limit as f64,
    };
    let rules = FightRules::in_city(colors, seen.time_of_day);
    outlook(&Resources::real(&seen), &[(1.0, foes)], rules, &stakes).value
}

/// La part des cités dans la note, main et pioche sans rien d'autre que des Rages.
fn cities_part(view: &PlayerView, runner_up: f64) -> f64 {
    let mut params = normal();
    params.goals.runner_up = runner_up;
    params.goals.exploration = 0.0;
    params.goals.combat = 0.0;
    params.goals.recruitment = 0.0;
    part(view, params, |goals| goals.cities = 0.0)
}

/// Ce que perd la note quand `drop` retire un but.
fn part(
    view: &PlayerView,
    params: AiParams,
    drop: impl Fn(&mut arcanum_players::heuristic::GoalParams),
) -> f64 {
    let mut view = view.clone();
    view.hand = cards(BasicAction::Rage, RAGES + 1);
    view.hand_limit = view.hand.len();
    view.deck_cards.clear();
    let mut none = params.clone();
    drop(&mut none.goals);
    note(&view, &params) - note(&view, &none)
}

// C37 — MKUE p. 18, *Megapolis* : depuis l'une ou l'autre moitié, la même garnison entière avec les
// deux bonus, et une seule cité à prendre.
#[test]
fn computer_sees_one_megapolis() {
    let white = Some(BasicColor::White);
    let both = expected_outcome(CityColors::new(BasicColor::Blue, white));
    assert_ne!(both, expected_outcome(BasicColor::Blue.into()));
    assert_ne!(both, expected_outcome(BasicColor::White.into()));
    assert_eq!(assault_from(LEFT, CITY), both);
    assert_eq!(assault_from(RIGHT, RIGHT_HALF), both);

    // Le but, à un pas de l'une, de l'autre ou des deux.
    for face_up in [true, false] {
        let goal = |figure, garrisons, runner_up| {
            let view = view(&megapolis(figure, garrisons, face_up).state(), SOLO);
            cities_part(&view, runner_up)
        };
        let left = goal(LEFT, garrisons(), 0.0);
        assert!(left > 0.0, "{left}");
        assert_eq!(goal(RIGHT, garrisons(), 0.0), left);
        assert_eq!(goal(BOTH, garrisons(), 1.0), left);
        // La couleur de la moitié droite y compte.
        let mut red = megapolis(LEFT, garrisons(), face_up);
        red.right.as_mut().expect("moitié droite").color = BasicColor::Red;
        assert_ne!(cities_part(&view(&red.state(), SOLO), 0.0), left);
        // Il ne reste qu'un défenseur, sur une moitié ou l'autre : la même cité.
        let last = || vec![token(Enemy::Guardsmen, 1)];
        let on_the_right = goal(LEFT, [Vec::new(), last()], 0.0);
        assert!(on_the_right > 0.0);
        assert_eq!(on_the_right, goal(LEFT, [last(), Vec::new()], 0.0));
    }
}

// C37 — Les grandeurs du juge : une seule cité à prendre, de niveau 9, à un pas des deux côtés ; cachée, elle
// compte pour le niveau réglé.
#[test]
fn judge_sees_one_megapolis() {
    let read = |view: &PlayerView, name: &str| {
        let index = Target::Score.names().iter().position(|one| *one == name);
        Target::Score.features(view)[index.expect(name)]
    };
    for figure in [LEFT, RIGHT, BOTH] {
        let view = view(&megapolis(figure, garrisons(), false).state(), SOLO);
        for (name, value) in [
            ("open_cities", 1.0),
            ("weakest_city", 9.0),
            ("open_city_levels", 9.0),
            ("city_distance", 1.0),
            ("hidden_city_levels", 0.0),
        ] {
            assert_eq!(read(&view, name), value, "{name} de {figure:?}");
        }
        assert_eq!(read(&view, "face_down"), 1.0, "une garnison");
    }
    let start = |scenario: Scenario| view(&cooperatif::start(scenario, 2), LEA);
    let blitz = Scenario::blitz_cooperation();
    let hidden = |scenario| read(&start(scenario), "hidden_city_levels");
    let levels = blitz.city_levels();
    assert_eq!(
        hidden(blitz),
        levels.iter().map(|&l| f64::from(l)).sum::<f64>()
    );
    let set = blitz.with_megapolis(20).expect("deux cités");
    assert_eq!(hidden(set), f64::from(levels[0]) + 20.0);
}

/// Coopération éclair à deux : une Mégapole à deux défenseurs, Léa sur `lea`, deux Marches et des Rages en main.
fn together(lea: Hex, rages: u16) -> GameState {
    let scenario = Scenario::blitz_cooperation()
        .with_megapolis(9)
        .expect("deux cités");
    let state = apply(
        cooperatif::start(scenario, 2),
        &Event::DummyTacticDrawn {
            tactic: arcanum_core::Tactic::Planning,
        },
    );
    let state = cooperatif::take(&state, SAM, arcanum_core::Tactic::GreatStart);
    let state = cooperatif::take(&state, LEA, arcanum_core::Tactic::EarlyBird);
    let east = (3..=11)
        .map(TileId::Countryside)
        .find(|&free| state.map().tiles().all(|(_, tile)| tile != free))
        .expect("une tuile de campagne libre");
    let state = apply(
        state,
        &Event::TileRevealed {
            tile: east,
            position: KEEP_POSITION,
        },
    );
    let state = cooperatif::with_city(state, &[]);
    let mut state = apply(
        state,
        &Event::MegapolisPlaced {
            city: CITY,
            hex: RIGHT_HALF,
            color: BasicColor::White,
            level: 4,
        },
    );
    for (hex, color) in [(CITY, EnemyColor::Violet), (RIGHT_HALF, EnemyColor::Grey)] {
        let token = state.enemy_pile(color)[0];
        state = apply(state, &Event::DefenderPlaced { token, hex });
        state = apply(state, &Event::EnemyTokenRevealed { hex, token });
    }
    let state = cooperatif::placed(&cooperatif::placed(&state, LEA, lea), SAM, BOTH);
    let hand = [
        cards(BasicAction::March, 2),
        cards(BasicAction::Rage, rages),
    ]
    .concat();
    cooperatif::holding(state, LEA, &hand)
}

// C37 — Le combat engagé : chaque défenseur y garde le bonus des deux couleurs (vert : Toxique, attaque
// physique).
#[test]
fn engaged_fight_counts_both_bonuses() {
    let mut decor = megapolis(LEFT, garrisons(), true);
    decor.right.as_mut().expect("moitié droite").color = BasicColor::Green;
    decor.hand.truncate(3);
    let mut state = decor.state();
    for copy in 1..=2 {
        state = done(&state, basic(card(BasicAction::March, copy)));
    }
    let state = done(&state, Action::MoveHero { to: CITY });
    let both = view(&done(&state, Action::StartCombat), SOLO);
    let mut blue = both.clone();
    let combat = blue.combat.as_mut().expect("combat engagé");
    for enemy in &mut combat.enemies {
        enemy.city = Some(BasicColor::Blue.into());
    }
    let worth = |view: &PlayerView| prospect(view, &normal()).expect("combat engagé");
    assert!(worth(&both) < worth(&blue));
}

// C37 — MKUE p. 13, 5 et 6 : en assaut coopératif, la part vaut autant d'un côté que de l'autre ; une
// fois dans la cité, par n'importe quelle moitié, la part n'est comptée qu'une fois.
#[test]
fn computer_values_its_share_of_a_megapolis_from_either_side() {
    let entered = |lea: Hex, half: Hex, rages: u16| {
        let proposed = together(lea, rages);
        let share = cooperatif::propose(&[(LEA, 1), (SAM, 1)]);
        let state = cooperatif::act(&proposed, share);
        let drawn = |state: &GameState| own_share_outcome(&view(state, LEA), &normal());
        let before = drawn(&state).expect("Léa peut entrer");
        let state = cooperatif::act(&state, cooperatif::ACCEPT);
        let state = cooperatif::move_points(&state, 2);
        let taken = drawn(&state).expect("l'entrée est payée");
        let state = cooperatif::act(&state, Action::MoveHero { to: half });
        let here = threshold_outcome(&view(&state, LEA), &normal());
        (before, taken, here.expect("au seuil"))
    };
    // Des mains qui suffisent tout juste, ou pas.
    for rages in 1..=RAGES {
        let left = entered(LEFT, CITY, rages);
        assert_eq!(entered(RIGHT, RIGHT_HALF, rages), left);
        // L'entrée payée, la même issue avant et après le pas.
        assert_eq!(left.1, left.2, "{rages} Rages");
    }

    // La part tirée garde les deux bonus : rouge, des Épéistes Brutaux.
    let state = cooperatif::act(
        &together(LEFT, RAGES),
        cooperatif::propose(&[(LEA, 1), (SAM, 1)]),
    );
    let mut seen = view(&cooperatif::act(&state, cooperatif::ACCEPT), LEA);
    seen.hand = cards(BasicAction::March, 3);
    seen.hand.extend(cards(BasicAction::Rage, 3));
    let assault = seen.cooperative_assault.as_mut().expect("assaut accepté");
    assault.shares[0].enemies = vec![token(Enemy::Swordsmen, 1)];
    let mut worth = |color: BasicColor| {
        let city = seen.cities.get_mut(&CITY).expect("la Mégapole");
        city.second.as_mut().expect("moitié droite").color = color;
        own_share_outcome(&seen, &normal()).expect("Léa peut entrer")
    };
    assert!(worth(BasicColor::Red) < worth(BasicColor::Blue));
}

// C37 — MKUE p. 13, 2.d : un équipier au pied d'une moitié ou de l'autre attire autant vers la même cité.
#[test]
fn teammate_beside_either_half_attracts() {
    let pull = |mate| {
        let state = cooperatif::placed(&together(LEFT, RAGES), SAM, mate);
        let mut view = view(&state, LEA);
        // Trop forts pour elle seule.
        view.enemy_tokens.insert(
            CITY,
            (1..=2).map(|copy| token(Enemy::Golems, copy)).collect(),
        );
        cities_part(&view, 0.0)
    };
    let beside = pull(Hex::new(3, -5));
    assert!(
        beside > pull(cooperatif::FAR),
        "{beside} {}",
        pull(cooperatif::FAR)
    );
    assert_eq!(pull(Hex::new(6, -5)), beside);
}

// C37 — MKUE p. 7, 4.c : l'entrée par une moitié ne provoque que l'ennemi errant voisin d'elle aussi.
// Voisine des deux, Léa entre par le côté où personne ne l'attend.
#[test]
fn share_of_a_megapolis_avoids_the_provoked_enemy() {
    let share = |rampaging: &[Hex]| {
        let state = together(BOTH, RAGES);
        let state = cooperatif::placed(&state, SAM, LEFT);
        let proposal = cooperatif::propose(&[(LEA, 1), (SAM, 1)]);
        let state = cooperatif::act(&state, proposal);
        let mut seen = view(&state, LEA);
        for &hex in rampaging {
            seen.enemy_tokens
                .insert(hex, vec![token(Enemy::HighDragon, 1)]);
        }
        own_share_outcome(&seen, &normal()).expect("Léa peut entrer")
    };
    // Voisines de Léa et d'une seule moitié : gauche, puis droite.
    let (near_left, near_right) = (Hex::new(4, -6), Hex::new(6, -6));
    let free = share(&[]);
    assert_eq!(share(&[near_left]), free);
    assert_eq!(share(&[near_right]), free);
    assert!(share(&[near_left, near_right]) < free);
}

/// La Mégapole conquise par un autre joueur, l'offre réduite à `unit`.
fn taken(figure: Hex, unit: Unit, leader: Option<PlayerId>) -> PlayerView {
    let decor = megapolis(figure, [Vec::new(), Vec::new()], true);
    let mut view = view(&decor.state(), SOLO);
    view.offers
        .insert(Offer::Units, vec![CommonCard::Unit(UnitCard::new(unit, 1))]);
    for city in view.cities.values_mut() {
        city.leader = leader;
    }
    view
}

/// La part du recrutement dans la note.
fn recruitment_part(view: &PlayerView, runner_up: f64) -> f64 {
    let mut params = normal();
    params.goals.runner_up = runner_up;
    params.goals.cities = 0.0;
    params.goals.exploration = 0.0;
    params.goals.combat = 0.0;
    part(view, params, |goals| goals.recruitment = 0.0)
}

// C37 — MKUE p. 18 : conquise, elle est un seul lieu où recruter, le même des deux côtés.
#[test]
fn conquered_megapolis_is_one_place_to_recruit() {
    let pull = |figure, leader, runner_up| {
        recruitment_part(&taken(figure, Unit::AltemMages, leader), runner_up)
    };
    let left = pull(LEFT, Some(SAM), 0.0);
    assert!(left > 0.0);
    assert_eq!(pull(LEFT, None, 0.0), 0.0);
    assert_eq!(pull(RIGHT, Some(SAM), 0.0), left);
    assert_eq!(pull(BOTH, Some(SAM), 1.0), left);
}

// C37 — MKUE p. 7, 3.a : conquise, les trajets passent par sa moitié droite aussi, pour 2 points. Les Rôdeurs
// s'attaquent depuis elle, à un pas.
#[test]
fn travel_crosses_the_right_half_of_a_conquered_megapolis() {
    let pull = |figure| {
        let mut view = taken(figure, Unit::AltemMages, Some(SAM));
        view.enemy_tokens
            .insert(BOTH, vec![token(Enemy::Prowlers, 1)]);
        let mut params = normal();
        params.goals.runner_up = 0.0;
        params.goals.cities = 0.0;
        params.goals.exploration = 0.0;
        params.goals.recruitment = 0.0;
        part(&view, params, |goals| goals.combat = 0.0)
    };
    let (beside, there) = (pull(RIGHT), pull(RIGHT_HALF));
    let expected = there * (1.0 - 2.0 / normal().goals.reach);
    assert!(
        there > 0.0 && (beside - expected).abs() < 1e-9,
        "{beside} ≠ {expected}"
    );
}

// Spec #502, A3 — Un combat engagé contre dix défenseurs, joué jusqu'à la fin du tour : aucune décision de
// plus de 2 s pour Normal, de 5 s pour Difficile. À lancer en mode release :
// `cargo test --release -p arcanum-players --test megapole -- --ignored --nocapture`.
#[test]
#[ignore = "mesure de temps, en mode release"]
fn fight_against_ten_defenders_is_decided_in_time() {
    use Enemy::*;
    use arcanum_core::AiLevel::{Hard, Normal};
    let decor = City {
        defenders: vec![
            token(FireMages, 1),
            token(IceMages, 1),
            token(Freezers, 1),
            token(Golems, 1),
            token(AltemMages, 1),
        ],
        right: Some(RightHalf {
            color: BasicColor::Green,
            level: 11,
            defenders: vec![
                token(Monks, 1),
                token(Illusionists, 1),
                token(Gunners, 1),
                token(AltemGuardsmen, 1),
                token(Swordsmen, 1),
            ],
        }),
        hand: [
            BasicAction::March,
            BasicAction::Stamina,
            BasicAction::Rage,
            BasicAction::Determination,
            BasicAction::Concentration,
            BasicAction::Crystallize,
            BasicAction::Improvisation,
            BasicAction::Tranquility,
        ]
        .map(|action| card(action, 1))
        .to_vec(),
        ..megapolis(BOTH, garrisons(), true)
    };
    let mut state = decor.state();
    for level in 2..=7 {
        let player = SOLO;
        state = apply(state, &Event::LevelGained { player, level });
    }
    let state = done(&state, basic(card(BasicAction::March, 1)));
    let state = done(&state, Action::MoveHero { to: CITY });
    let engaged = done(&state, Action::StartCombat);
    assert_eq!(engaged.combat(SOLO).expect("combat").enemies.len(), 10);
    for (level, limit) in [(Normal, 2.0), (Hard, 5.0)] {
        for seed in 1..=3 {
            let mut player = ai_player(&AiSeat { level, seed }, 0);
            let mut state = engaged.clone();
            let turn = view(&state, SOLO).turn;
            let mut times = Vec::new();
            while view(&state, SOLO).turn == turn && pending_decision(&state).is_some() {
                let legal = legal_actions(&state, SOLO);
                let simulator = Simulator::new(&state).expect("une décision attend");
                let started = std::time::Instant::now();
                player.request_with_simulator(&view(&state, SOLO), &legal, simulator);
                let action = legal[player.poll().expect("réponse immédiate")].clone();
                times.push(started.elapsed().as_secs_f64());
                state = done(&state, action);
            }
            let worst = times.iter().copied().fold(0.0, f64::max);
            let fame = state.fame(SOLO) - engaged.fame(SOLO);
            println!(
                "{level:?}, graine {seed} : {} décisions, au pire {worst:.2} s, {fame} de Gloire",
                times.len()
            );
            assert!(worst <= limit, "{level:?}, graine {seed} : {worst:.2} s");
        }
    }
}
