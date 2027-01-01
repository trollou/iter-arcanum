//! Spec #426 : le juge entraîné. Une formule apprise sur des parties jouées (`training`) prédit le score final d'une
//! position, à partir de faits de la vue du joueur ; en duel, l'écart avec le meilleur adversaire.

use std::path::Path;

use arcanum_core::{
    CityRule, CityState, DeedCard, GameState, Hex, OpponentView, OwnedUnit, PlayerId, PlayerView,
    TimeOfDay, final_score, final_standings, view,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::heuristic::{distance, last_turn_of_round, owned_cards, rampaging};

const SOLO: &str = include_str!("../../content/ai/juge-solitaire.ron");
const DUEL: &str = include_str!("../../content/ai/juge-duel.ron");

/// La distance de ce qui n'est pas sur la carte.
const FAR: f64 = 15.0;
/// Le niveau d'une cité qu'on ne voit pas encore : plus que toute vraie cité (11 au plus).
const NO_CITY: f64 = 20.0;

/// Ce que prédit un juge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// Le score final du joueur (MKUE p. 15).
    Score,
    /// Son écart avec le meilleur adversaire.
    Margin,
}

/// Une grandeur : son nom dans le fichier du juge, et le fait qu'elle lit.
type Feature = (&'static str, fn(&Position) -> f64);

/// Une position, avec ce que plusieurs grandeurs partagent.
struct Position<'a> {
    view: &'a PlayerView,
    figure: Option<Hex>,
    /// Ce qui reste de la partie, en manches.
    time_left: f64,
    cards: Vec<DeedCard>,
    rampaging: Vec<Hex>,
    face_down: Vec<Hex>,
    /// Les cités révélées, pas encore prises.
    open_cities: Vec<(Hex, &'a CityState)>,
    /// Les niveaux des cités qui restent à révéler, additionnés.
    hidden_levels: f64,
}

/// Les grandeurs de tout juge. La première est le score provisoire, auquel le juge ajoute sa prédiction.
const FEATURES: [Feature; 41] = [
    ("score", |p| p.view.provisional_score.total() as f64),
    ("time_left", |p| p.time_left),
    ("round", |p| f64::from(p.view.round)),
    ("cards_left", |p| cards_left(p.view)),
    ("day", |p| flag(p.view.time_of_day == TimeOfDay::Day)),
    ("last_turn", |p| flag(last_turn_of_round(p.view))),
    ("fame", |p| f64::from(p.view.fame)),
    ("fame_to_level", |p| {
        let missing = |next| f64::from(next) - f64::from(p.view.fame);
        p.view.next_level_fame.map_or(0.0, missing)
    }),
    ("level", |p| f64::from(p.view.level)),
    ("armor", |p| f64::from(p.view.armor)),
    ("hand_limit", |p| p.view.hand_limit as f64),
    ("command_tokens", |p| f64::from(p.view.command_tokens)),
    ("reputation", |p| f64::from(p.view.reputation.value())),
    ("skills", |p| p.view.skills.len() as f64),
    ("wounds", |p| p.cards_like(DeedCard::is_wound)),
    ("wounds_in_hand", |p| {
        count(&p.view.hand, |card| card.card().is_wound())
    }),
    ("advanced_actions", |p| {
        p.cards_like(DeedCard::is_advanced_action)
    }),
    ("spells", |p| p.cards_like(DeedCard::is_spell)),
    ("artifacts", |p| {
        p.cards_like(|card| matches!(card, DeedCard::Artifact(_)))
    }),
    ("cards", |p| p.cards.len() as f64),
    ("crystals", |p| f64::from(p.view.inventory.total())),
    ("units", |p| p.view.units.len() as f64),
    ("unit_levels", |p| unit_levels(&p.view.units, |_| true)),
    ("ready_unit_levels", |p| {
        unit_levels(&p.view.units, |unit| unit.ready && !unit.is_wounded())
    }),
    ("wounded_units", |p| {
        count(&p.view.units, |unit| unit.is_wounded())
    }),
    ("shields", |p| p.view.shields.len() as f64),
    ("countryside_tiles", |p| p.view.tile_deck.countryside as f64),
    ("core_tiles", |p| p.view.tile_deck.core as f64),
    ("rampaging_within_3", |p| p.within(&p.rampaging, 3)),
    ("rampaging_within_6", |p| p.within(&p.rampaging, 6)),
    ("rampaging", |p| p.rampaging.len() as f64),
    ("face_down_within_3", |p| p.within(&p.face_down, 3)),
    ("face_down_within_6", |p| p.within(&p.face_down, 6)),
    ("face_down", |p| p.face_down.len() as f64),
    ("open_cities", |p| p.open_cities.len() as f64),
    ("taken_cities", |p| {
        (p.view.cities.len() - p.open_cities.len()) as f64
    }),
    ("defeated_defenders", |p| p.city_shields(|_| true)),
    ("city_distance", |p| p.city_distance(p.figure)),
    ("weakest_city", |p| {
        let levels = p.open_cities.iter().map(|(_, city)| city.total_level());
        levels.min().map_or(NO_CITY, f64::from)
    }),
    ("open_city_levels", |p| {
        let levels = p.open_cities.iter().map(|(_, city)| city.total_level());
        levels.map(f64::from).sum()
    }),
    ("hidden_city_levels", |p| p.hidden_levels),
];

/// Celles qu'un juge de duel lit en plus : les adversaires, chacune chez celui qui en a le plus.
const RIVALS: [Feature; 13] = [
    ("rival_fame", |p| p.most(|rival| f64::from(rival.fame))),
    ("last_rival_fame", |p| {
        p.least(|rival| f64::from(rival.fame))
    }),
    ("rival_level", |p| p.most(|rival| f64::from(rival.level))),
    ("rival_unit_levels", |p| {
        p.most(|rival| unit_levels(&rival.units, |_| true))
    }),
    ("rival_skills", |p| {
        p.most(|rival| rival.skills.len() as f64)
    }),
    ("rival_crystals", |p| {
        p.most(|rival| f64::from(rival.inventory.total()))
    }),
    ("rival_cards_left", |p| {
        p.most(|rival| (rival.deck_size + rival.hand_size) as f64)
    }),
    ("rival_wounds", |p| {
        p.most(|rival| count(&rival.discard, |card| card.card().is_wound()))
    }),
    ("rival_distance", |p| {
        p.least(|rival| match (rival.figure, p.figure) {
            (Some(theirs), Some(mine)) => f64::from(distance(theirs, mine)),
            _ => FAR,
        })
    }),
    ("rival_city_distance", |p| {
        p.least(|rival| p.city_distance(rival.figure))
    }),
    ("rival_shields", |p| {
        let owners: Vec<PlayerId> = p.view.shields.values().copied().collect();
        count(&owners, |&owner| owner != p.view.player)
    }),
    ("own_defeated_defenders", |p| {
        p.city_shields(|owner| owner == p.view.player)
    }),
    ("own_cities", |p| {
        let cities: Vec<&CityState> = p.view.cities.values().collect();
        count(&cities, |city| city.leader == Some(p.view.player))
    }),
];

fn flag(value: bool) -> f64 {
    f64::from(u8::from(value))
}

fn count<T>(items: &[T], wanted: impl Fn(&T) -> bool) -> f64 {
    items.iter().filter(|item| wanted(item)).count() as f64
}

fn unit_levels(units: &[OwnedUnit], wanted: impl Fn(&OwnedUnit) -> bool) -> f64 {
    let wanted = units.iter().filter(|unit| wanted(unit));
    wanted
        .map(|unit| f64::from(unit.card.unit.definition().level))
        .sum()
}

/// Les cartes de la main et du deck : ce qui reste à jouer dans la manche.
fn cards_left(view: &PlayerView) -> f64 {
    (view.deck_size + view.hand.len()) as f64
}

/// Ce qui reste de la partie, en manches ; la manche en cours finit avec le premier deck vide, celui du
/// joueur ou du fantôme.
fn time_left(view: &PlayerView) -> f64 {
    let share = |left: f64, played: usize| left / (left + played as f64).max(1.0);
    let own = share(cards_left(view), view.discard.len() + view.play_area.len());
    let dummy = view.dummy.as_ref().map_or(1.0, |dummy| {
        share(dummy.deck_size as f64, dummy.discard.len())
    });
    let rounds = view.scenario.map_or(0, |scenario| scenario.rounds());
    f64::from(rounds) - f64::from(view.round) + own.min(dummy)
}

impl<'a> Position<'a> {
    fn new(view: &'a PlayerView) -> Position<'a> {
        let levels = match view.scenario.map(|scenario| (scenario, scenario.cities())) {
            // La Mégapole est la dernière cité révélée (MKUE p. 18).
            Some((scenario, _)) if scenario.megapolis().is_some() => {
                let others = scenario.city_levels().into_iter();
                others.chain(scenario.megapolis()).collect()
            }
            Some((_, CityRule::Levels(levels))) => levels.as_slice().to_vec(),
            _ => Vec::new(),
        };
        // La garnison d'une Mégapole est une seule, rangée à sa moitié gauche.
        let home = |hex: &Hex| view.city_of(*hex).is_none_or(|(home, _)| home == *hex);
        let open = view.cities.iter().filter(|(_, city)| !city.is_conquered());
        Position {
            view,
            figure: view.figure,
            time_left: time_left(view),
            cards: owned_cards(view).map(|card| card.card()).collect(),
            rampaging: rampaging(view),
            face_down: view
                .face_down_defenders
                .keys()
                .copied()
                .filter(home)
                .collect(),
            open_cities: open.map(|(&hex, city)| (hex, city)).collect(),
            hidden_levels: levels
                .iter()
                .skip(view.cities.len())
                .map(|&level| f64::from(level))
                .sum(),
        }
    }

    fn cards_like(&self, wanted: fn(DeedCard) -> bool) -> f64 {
        count(&self.cards, |&card| wanted(card))
    }

    /// Combien de ces cases sont à `reach` pas du héros ou moins.
    fn within(&self, hexes: &[Hex], reach: i32) -> f64 {
        let near = |figure| count(hexes, |&hex| distance(figure, hex) <= reach);
        self.figure.map_or(0.0, near)
    }

    /// La distance à la cité à prendre la plus proche.
    fn city_distance(&self, from: Option<Hex>) -> f64 {
        let nearest = |from| {
            let cities = self.open_cities.iter();
            let halves = cities.flat_map(|&(home, city)| city.hexes(home));
            halves.map(|half| distance(from, half)).min()
        };
        from.and_then(nearest).map_or(FAR, f64::from)
    }

    /// Les jetons Bouclier posés sur les cités : autant de défenseurs vaincus (MKUE p. 10, 1.a).
    fn city_shields(&self, wanted: impl Fn(PlayerId) -> bool) -> f64 {
        let cities = self.view.cities.values();
        cities
            .map(|city| count(&city.shields, |&owner| wanted(owner)))
            .sum()
    }

    fn most(&self, value: impl Fn(&OpponentView) -> f64) -> f64 {
        let values = self.view.opponents.iter().map(value);
        values.reduce(f64::max).unwrap_or(0.0)
    }

    fn least(&self, value: impl Fn(&OpponentView) -> f64) -> f64 {
        let values = self.view.opponents.iter().map(value);
        values.reduce(f64::min).unwrap_or(0.0)
    }
}

impl Target {
    fn table(self) -> impl Iterator<Item = &'static Feature> {
        let rivals: &[Feature] = match self {
            Target::Score => &[],
            Target::Margin => &RIVALS,
        };
        FEATURES.iter().chain(rivals)
    }

    /// Les noms de ses grandeurs, dans l'ordre de [`Target::features`].
    pub fn names(self) -> Vec<&'static str> {
        self.table().map(|(name, _)| *name).collect()
    }

    /// Ses grandeurs dans `view`.
    pub fn features(self, view: &PlayerView) -> Vec<f64> {
        let position = Position::new(view);
        self.table().map(|(_, read)| read(&position)).collect()
    }

    /// Ce qu'il fallait prédire pour le joueur `seat`, d'après les scores finaux de tous.
    pub fn outcome(self, scores: &[f64], seat: usize) -> f64 {
        let mine = scores.get(seat).copied().unwrap_or_default();
        let others = scores
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != seat);
        let best = others.map(|(_, &score)| score).reduce(f64::max);
        match self {
            Target::Score => mine,
            Target::Margin => mine - best.unwrap_or_default(),
        }
    }
}

/// Un juge refusé.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum JudgeError {
    #[error("unknown feature: {0}")]
    Unknown(String),
    #[error("missing feature: {0}")]
    Missing(String),
    #[error("feature given twice: {0}")]
    Twice(String),
    #[error("{0} must be a finite number")]
    NotFinite(String),
    #[error("invalid RON: {0}")]
    Ron(String),
    #[error("cannot read the file: {0}")]
    Read(String),
}

/// Un juge tel que son fichier l'écrit : une grandeur, son coefficient, et celui de son produit par le temps
/// restant. Une liste plutôt qu'une table : une grandeur en double s'y voit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JudgeFile {
    predicts: Target,
    constant: f64,
    features: Vec<(String, f64, f64)>,
}

/// Le juge entraîné : score provisoire + constante + somme des (a + b × temps restant) × grandeur.
#[derive(Clone, Debug, PartialEq)]
pub struct Judge {
    predicts: Target,
    constant: f64,
    /// `a` et `b` de chaque grandeur, dans l'ordre de `predicts`.
    weights: Vec<(f64, f64)>,
}

impl Judge {
    /// Un juge aux coefficients `weights`, un couple par nom de `predicts`.
    pub fn new(
        predicts: Target,
        constant: f64,
        weights: &[(f64, f64)],
    ) -> Result<Judge, JudgeError> {
        let names = predicts.names().into_iter().map(str::to_string);
        Judge::read(JudgeFile {
            predicts,
            constant,
            features: names
                .zip(weights)
                .map(|(name, &(a, b))| (name, a, b))
                .collect(),
        })
    }

    fn read(file: JudgeFile) -> Result<Judge, JudgeError> {
        let names = file.predicts.names();
        let mut weights = vec![None; names.len()];
        for (name, a, b) in file.features {
            let Some(index) = names.iter().position(|known| *known == name) else {
                return Err(JudgeError::Unknown(name));
            };
            if weights[index].is_some() {
                return Err(JudgeError::Twice(name));
            }
            if !(a.is_finite() && b.is_finite()) {
                return Err(JudgeError::NotFinite(name));
            }
            weights[index] = Some((a, b));
        }
        if !file.constant.is_finite() {
            return Err(JudgeError::NotFinite("constant".to_string()));
        }
        let missing = |name: &str| JudgeError::Missing(name.to_string());
        Ok(Judge {
            predicts: file.predicts,
            constant: file.constant,
            weights: names
                .iter()
                .zip(weights)
                .map(|(name, weight)| weight.ok_or_else(|| missing(name)))
                .collect::<Result<_, _>>()?,
        })
    }

    /// Lit et valide un juge écrit en RON.
    pub fn from_ron(text: &str) -> Result<Judge, JudgeError> {
        ron::from_str(text)
            .map_err(|error| JudgeError::Ron(error.to_string()))
            .and_then(Judge::read)
    }

    /// Lit et valide un fichier de juge.
    pub fn load(path: &Path) -> Result<Judge, JudgeError> {
        let text =
            std::fs::read_to_string(path).map_err(|error| JudgeError::Read(error.to_string()))?;
        Judge::from_ron(&text)
    }

    /// Le juge en RON, une grandeur par ligne, arrondi à cinq décimales.
    pub fn to_ron(&self) -> String {
        let names = self.predicts.names().into_iter();
        let features: String = names
            .zip(&self.weights)
            .map(|(name, (a, b))| format!("        (\"{name}\", {a:.5}, {b:.5}),\n"))
            .collect();
        format!(
            "(\n    predicts: {:?},\n    constant: {:.5},\n    features: [\n{features}    ],\n)\n",
            self.predicts, self.constant
        )
    }

    /// Le juge embarqué des parties en solitaire, qui prédit le score.
    pub fn solo() -> Judge {
        // Invariant : le fichier embarqué est lu et validé par un test (C1).
        Judge::from_ron(SOLO).expect("juge de solitaire embarqué valide")
    }

    /// Le juge embarqué des parties contre des adversaires, qui prédit l'écart de score.
    pub fn duel() -> Judge {
        // Invariant : le fichier embarqué est lu et validé par un test (C1).
        Judge::from_ron(DUEL).expect("juge de duel embarqué valide")
    }

    pub fn predicts(&self) -> Target {
        self.predicts
    }

    /// Ce que le joueur de `view` peut attendre de la partie en cours.
    pub fn predict(&self, view: &PlayerView) -> f64 {
        let time = time_left(view);
        let features = self.predicts.features(view);
        let gain: f64 = self
            .weights
            .iter()
            .zip(features)
            .map(|((a, b), feature)| (a + b * time) * feature)
            .sum();
        view.provisional_score.total() as f64 + self.constant + gain
    }

    /// La valeur de `state` pour `me` : ce que la partie a donné si elle est finie, sinon la prédiction.
    pub fn value(&self, state: &GameState, me: PlayerId) -> f64 {
        let seen = view(state, me);
        if seen.game_end.is_none() {
            return self.predict(&seen);
        }
        // Seul, les titres entre joueurs ne comptent pas.
        if self.predicts == Target::Score && seen.opponents.is_empty() {
            return final_score(state, me).total() as f64;
        }
        let players = final_standings(state).players;
        let seat = players.iter().position(|standing| standing.player == me);
        let scores: Vec<f64> = players.iter().map(|player| player.total as f64).collect();
        self.predicts.outcome(&scores, seat.unwrap_or(usize::MAX))
    }
}
