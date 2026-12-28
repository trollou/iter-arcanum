//! Essai (#387) : le juge entraîné. Une position, à la fin d'un tour : le score final attendu.
//! `JUDGE_FEATURES=<dossier>` écrit les grandeurs de chaque début de tour, un fichier par siège (sa graine).
use std::io::Write;
use std::sync::{Arc, LazyLock};

use arcanum_core::{AiLevel, DeedCard, Hex, PlayerView, TimeOfDay};

use super::fight::{FightRules, Resources};
use super::note::{ChoiceMemo, cities_open, distance, goal_term, rampaging, turn_end_note};
use super::params::AiParams;

static BASE: LazyLock<AiParams> = LazyLock::new(|| {
    let normal = AiParams::embedded(AiLevel::Normal).expect("normal");
    crate::search::Campaign::embedded().weights(&normal, crate::search::Phase::Growth)
});

/// Un modèle linéaire : constante, poids des grandeurs, puis des mêmes multipliées par le temps restant.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Model {
    b: f64,
    w: Vec<f64>,
    /// Écart au meilleur adversaire, plutôt que score.
    #[serde(default)]
    pub margin: bool,
}

pub fn load(path: &str) -> Arc<Model> {
    Arc::new(serde_json::from_str(&std::fs::read_to_string(path).expect("modèle")).expect("json"))
}

impl Model {
    /// La partie continue : le score final attendu.
    pub fn predict(&self, seen: &PlayerView) -> f64 {
        let f = features(seen);
        let n = self.w.len() / 2;
        let rem = f[1];
        let value: f64 = (0..n)
            .map(|i| (self.w[i] + self.w[n + i] * rem) * f[i])
            .sum();
        seen.provisional_score.total() as f64 + self.b + value
    }
}

pub fn features(view: &PlayerView) -> Vec<f64> {
    let params = &*BASE;
    let memo = ChoiceMemo::default();
    let rounds = f64::from(view.scenario.map_or(6, |s| s.rounds()));
    // Ce qu'il reste de la partie, en manches ; la réserve de cartes dit où en est la manche.
    let left = view.deck_size as f64 + view.hand.len() as f64;
    let total = view.deck_cards.len().max(view.deck_size)
        + view.hand.len()
        + view.discard.len()
        + view.play_area.len();
    let dummy = view
        .dummy
        .as_ref()
        .map_or(0.0, |d| d.deck_size as f64 / 16.0);
    let within = (left / total.max(1) as f64).min(dummy.max(0.0));
    let rem = rounds - f64::from(view.round) + within;
    let cards: Vec<DeedCard> = view
        .hand
        .iter()
        .chain(&view.deck_cards)
        .chain(&view.discard)
        .copied()
        .chain(view.play_area.iter().map(|p| p.card))
        .map(|c| c.card())
        .collect();
    let count = |f: &dyn Fn(&DeedCard) -> bool| cards.iter().filter(|c| f(c)).count() as f64;
    let figure = view.figure.unwrap_or(Hex::new(0, 0));
    let near =
        |hexes: &[Hex], n: i32| hexes.iter().filter(|&&h| distance(figure, h) <= n).count() as f64;
    let errant = rampaging(view);
    let forts: Vec<Hex> = view.face_down_defenders.keys().copied().collect();
    let cities: Vec<Hex> = view
        .cities
        .iter()
        .filter(|(_, c)| c.leader.is_none())
        .map(|(&h, _)| h)
        .collect();
    let mut dists: Vec<i32> = cities.iter().map(|&h| distance(figure, h)).collect();
    dists.sort();
    let defeated: usize = view.cities.values().map(|c| c.shields.len()).sum();
    // Niveaux restant à prendre : la cité visible la plus faible, et le total.
    let levels_of: Vec<f64> = match view.scenario.map(|s| s.cities()) {
        Some(arcanum_core::CityRule::Levels(l)) => (0..2).map(|i| f64::from(l.level(i))).collect(),
        _ => vec![0.0; 2],
    };
    let hidden: f64 = levels_of.iter().skip(view.cities.len()).sum();
    let open: Vec<f64> = view
        .cities
        .values()
        .filter(|c| c.leader.is_none())
        .map(|c| f64::from(c.level))
        .collect();
    let weakest = open.iter().copied().fold(20.0, f64::min);
    let to_take = hidden + open.iter().sum::<f64>();
    let typical = Resources::typical(view);
    let rules = FightRules {
        fortified: false,
        units: true,
        time: view.time_of_day,
        city: None,
    };
    let sum = |resisted: [bool; 4]| {
        let s = typical.sources(resisted, rules);
        (
            s.iter().map(|x| x.attack).sum::<f64>(),
            s.iter().map(|x| x.ranged).sum::<f64>(),
            s.iter().map(|x| x.siege).sum::<f64>(),
            s.iter().map(|x| x.block[0]).sum::<f64>(),
        )
    };
    let (attack, ranged, siege, block) = sum([false; 4]);
    let physical = sum([true, false, false, false]).0;
    let ready: f64 = view
        .units
        .iter()
        .filter(|u| u.ready && !u.is_wounded())
        .map(|u| f64::from(u.card.unit.definition().level))
        .sum();
    let levels: f64 = view
        .units
        .iter()
        .map(|u| f64::from(u.card.unit.definition().level))
        .sum();
    let hurt = view.units.iter().filter(|u| u.is_wounded()).count() as f64;
    let note = turn_end_note(view, params);
    let goal = goal_term(view, params, &memo, &[]);
    let score = view.provisional_score.total() as f64;
    let mut out = vec![
        score,
        rem,
        f64::from(view.round),
        left,
        f64::from(view.fame),
        f64::from(view.level),
        view.next_level_fame
            .map_or(0.0, |n| f64::from(n) - f64::from(view.fame)),
        f64::from(view.armor),
        view.hand_limit as f64,
        f64::from(view.command_tokens),
        view.units.len() as f64,
        levels,
        ready,
        hurt,
        count(&|c| c.is_wound()),
        view.hand.iter().filter(|c| c.card().is_wound()).count() as f64,
        count(&|c| matches!(c, DeedCard::Advanced(_))),
        count(&|c| matches!(c, DeedCard::Spell(_))),
        count(&|c| matches!(c, DeedCard::Artifact(_))),
        cards.len() as f64,
        f64::from(view.inventory.total()),
        f64::from(view.reputation.value()),
        view.skills.len() as f64,
        view.shields.len() as f64,
        view.tile_deck.countryside as f64,
        view.tile_deck.core as f64,
        near(&errant, 3),
        near(&errant, 6),
        errant.len() as f64,
        near(&forts, 3),
        near(&forts, 6),
        forts.len() as f64,
        cities.len() as f64,
        f64::from(*dists.first().unwrap_or(&15)),
        defeated as f64,
        view.cities.values().filter(|c| c.leader.is_some()).count() as f64,
        attack,
        ranged,
        siege,
        block,
        physical,
        goal,
        note - score,
        f64::from(u8::from(view.time_of_day == TimeOfDay::Day)),
        f64::from(u8::from(
            view.on_last_turn || view.round_announced_by.is_some(),
        )),
        f64::from(u8::from(cities_open(view))),
        weakest,
        to_take,
    ];
    out.extend(others(view));
    out
}

/// Les adversaires ou équipiers : le plus fort et la somme.
fn others(view: &PlayerView) -> Vec<f64> {
    let max = |f: &dyn Fn(&arcanum_core::OpponentView) -> f64| {
        view.opponents.iter().map(f).fold(0.0, f64::max)
    };
    let min = |f: &dyn Fn(&arcanum_core::OpponentView) -> f64| {
        view.opponents.iter().map(f).fold(1e9, f64::min).min(200.0)
    };
    let units = |o: &arcanum_core::OpponentView| {
        o.units
            .iter()
            .map(|u| f64::from(u.card.unit.definition().level))
            .sum::<f64>()
    };
    let wounds = |o: &arcanum_core::OpponentView| {
        o.discard.iter().filter(|c| c.card().is_wound()).count() as f64
    };
    let figure = view.figure.unwrap_or(Hex::new(0, 0));
    let city = |o: &arcanum_core::OpponentView| {
        o.figure.map_or(15.0, |f| {
            f64::from(
                view.cities
                    .iter()
                    .filter(|(_, c)| c.leader.is_none())
                    .map(|(&h, _)| distance(f, h))
                    .min()
                    .unwrap_or(15),
            )
        })
    };
    let theirs = view.shields.values().filter(|&&p| p != view.player).count() as f64;
    let own_city = view
        .cities
        .values()
        .map(|c| c.shields.iter().filter(|&&p| p == view.player).count())
        .sum::<usize>() as f64;
    let own_led = view
        .cities
        .values()
        .filter(|c| c.leader == Some(view.player))
        .count() as f64;
    vec![
        max(&|o| f64::from(o.fame)),
        min(&|o| f64::from(o.fame)),
        max(&|o| f64::from(o.level)),
        max(&units),
        max(&|o| o.skills.len() as f64),
        max(&|o| f64::from(o.inventory.total())),
        max(&|o| o.deck_size as f64 + o.hand_size as f64),
        min(&|o| o.figure.map_or(15.0, |f| f64::from(distance(f, figure)))),
        min(&city),
        theirs,
        own_city,
        own_led,
        max(&wounds),
    ]
}

static OUT: LazyLock<Option<String>> = LazyLock::new(|| std::env::var("JUDGE_FEATURES").ok());

/// Au premier choix d'un tour, écrit les grandeurs de la position.
#[derive(Default)]
pub struct Recorder {
    seed: u64,
    last: (u32, u32),
}

impl Recorder {
    pub fn new(seed: u64) -> Self {
        Self { seed, last: (0, 0) }
    }
    pub fn see(&mut self, view: &PlayerView) {
        let Some(dir) = OUT.as_ref() else { return };
        if self.last == (view.round, view.turn) || view.figure.is_none() {
            return;
        }
        self.last = (view.round, view.turn);
        let line = serde_json::to_string(&features(view)).unwrap_or_default();
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(format!("{dir}/{}", self.seed));
        if let Ok(mut file) = file {
            let _ = writeln!(file, "{line}");
        }
    }
}
