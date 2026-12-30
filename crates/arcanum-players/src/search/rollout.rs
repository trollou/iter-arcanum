//! Spec #303 : une simulation, et leur répartition entre les fils d'une recherche.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use arcanum_core::{
    Action, GameRngs, GameState, Interrupt, PlayerId, Simulator, pending_decision, simulate, view,
};

use crate::heuristic::{AiParams, Ruling, plan_moves, rule, turn_end_note};
use crate::random::ends_turn;

use super::judge::Judge;

/// Plafond de coups d'une simulation, contre une boucle sans fin. La plus longue mesurée en a 161 (issue #456 :
/// plus de 222 000 simulations, parties de un à quatre joueurs).
const MAX_STEPS: usize = 500;

/// Les coups du joueur dont `state` attend la décision, d'après sa seule vue (C16) : ceux de ses règles,
/// sinon la suite de son planificateur. Vides sans décision.
pub fn policy_moves(state: &GameState, params: &AiParams, interrupt: &Interrupt) -> Vec<Action> {
    let Some(simulator) = Simulator::new(state) else {
        return Vec::new();
    };
    let root = simulator.root();
    let legal = root.legal_actions();
    match rule(&root.view(), &legal, params) {
        Ruling::Play(index) => vec![legal[index].clone()],
        Ruling::Plan { forbidden } => plan_moves(root, params, &forbidden, interrupt),
    }
}

/// Ce que toutes les simulations d'une recherche partagent.
pub(super) struct Rollout<'a> {
    pub me: PlayerId,
    /// La note finale : les poids en cours (Normal ou campagne), quelle que soit la stratégie.
    pub note: &'a AiParams,
    /// Spec #426 : le juge entraîné qui la remplace.
    pub judge: Option<&'a Judge>,
    /// Les joueurs simulés autres que `me`.
    pub others: &'a AiParams,
    pub horizon: u32,
    pub interrupt: &'a Interrupt,
}

impl Rollout<'_> {
    /// Joue `line` depuis l'état tiré `state`, puis `mine` pour le joueur et `others` pour les autres,
    /// chacun avec sa vue, jusqu'à la fin de l'horizon : la note de fin du tour du joueur, ou la valeur que donne
    /// le juge au début de la décision suivante, récompenses du tour choisies.
    pub fn value(&self, mut state: GameState, line: &[Action], mine: &AiParams, seed: u64) -> f64 {
        let mut rngs = GameRngs::new(seed);
        let mut queue: VecDeque<Action> = line.iter().cloned().collect();
        let mut owner = self.me;
        let mut turns = 0;
        // Avec un juge entraîné, le tour qui finit l'horizon : ses récompenses se choisissent encore.
        let mut last = None;
        for _ in 0..MAX_STEPS {
            if self.interrupt.raised() {
                break;
            }
            let Some(decision) = pending_decision(&state) else {
                break;
            };
            let player = decision.player;
            // Un tour de plus (Distorsion temporelle) garde le numéro du tour.
            let extra = state.extra_turn(player);
            let now = (state.round(), state.turn(), player, extra);
            if last.is_some_and(|last| last != now) {
                break;
            }
            if player != owner {
                queue.clear();
                owner = player;
            }
            if queue.is_empty() {
                let policy = if player == self.me { mine } else { self.others };
                queue.extend(policy_moves(&state, policy, self.interrupt));
            }
            let Some(action) = queue.pop_front() else {
                break;
            };
            match simulate(&state, player, &action, &mut rngs) {
                Ok(next) => state = next,
                // L2 : ce que la suite supposait n'est pas vrai de ce tirage, un plan neuf la remplace.
                Err(_) => {
                    queue.clear();
                    continue;
                }
            }
            if player == self.me && ends_turn(&action) {
                turns += 1;
                if turns >= self.horizon {
                    if self.judge.is_none() {
                        break;
                    }
                    last = Some(now);
                }
            }
        }
        match self.judge {
            Some(judge) => judge.value(&state, self.me),
            None => turn_end_note(&view(&state, self.me), self.note),
        }
    }
}

/// `work` sur chaque élément, réparti entre `threads` fils ; les résultats dans l'ordre des éléments.
pub(super) fn spread<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    if threads <= 1 || items.len() <= 1 {
        return items.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        break;
                    };
                    let result = work(item);
                    if let Ok(mut done) = done.lock() {
                        done.push((index, result));
                    }
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_default();
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use super::super::judge::Target;
    use super::*;
    use arcanum_core::{
        AiLevel, BasicColor, CommonCard, CommonDeck, Event, GameConfig, Hero, Offer, Scenario,
        Unit, UnitCard, apply, legal_actions, new_game,
    };

    fn params() -> AiParams {
        let mut params = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
        params.planner.beam_width = 1;
        params.planner.combat_beam_width = 2;
        params.planner.max_nodes = 20;
        params
    }

    /// Une partie en solitaire, jouée en finissant ses tours, à la première décision où `ready`.
    fn state_where(ready: impl Fn(&[Action]) -> bool) -> GameState {
        let config = GameConfig::solo(3, Scenario::first_reconnaissance(), Hero::Tovak);
        let mut rngs = config.rngs();
        let state = new_game(&config, &mut rngs)
            .iter()
            .fold(GameState::default(), apply);
        play_until(state, &mut rngs, ready)
    }

    /// `state`, joué en finissant ses tours, à la première décision où `ready`.
    fn play_until(
        mut state: GameState,
        rngs: &mut GameRngs,
        ready: impl Fn(&[Action]) -> bool,
    ) -> GameState {
        loop {
            let player = pending_decision(&state).expect("la partie continue").player;
            let legal = legal_actions(&state, player);
            if ready(&legal) {
                return state;
            }
            // La dernière fin de tour défausse le plus.
            let ending = |action: &&Action| matches!(action, Action::EndTurn { .. });
            let action = legal.iter().rfind(ending).unwrap_or(&legal[0]);
            state = simulate(&state, player, action, rngs).expect("légale");
        }
    }

    fn value(state: &GameState, line: &[Action]) -> f64 {
        judged_value(state, line, None)
    }

    fn judged_value(state: &GameState, line: &[Action], judge: Option<&Judge>) -> f64 {
        let params = params();
        let rollout = Rollout {
            me: pending_decision(state).expect("une décision").player,
            note: &params,
            judge,
            others: &params,
            horizon: 1,
            interrupt: &Interrupt::default(),
        };
        rollout.value(state.clone(), line, &params, 7)
    }

    /// Un juge de constante 1000 dont seules ces grandeurs comptent, sans le temps restant.
    fn judge(predicts: Target, weights: &[(&str, f64)]) -> Judge {
        let names = predicts.names();
        let weight = |name: &&str| {
            let known = weights.iter().find(|(known, _)| known == name);
            (known.map_or(0.0, |(_, weight)| *weight), 0.0)
        };
        let weights: Vec<(f64, f64)> = names.iter().map(weight).collect();
        Judge::new(predicts, 1_000.0, &weights).expect("juge valide")
    }

    // Spec #426, C4 — MKUE p. 11, End of the Turn 6 et 7 : la carte d'un niveau gagné, choisie après la fin du tour,
    // est dans la position jugée.
    #[test]
    fn judged_position_includes_turn_rewards() {
        let playing = |legal: &[Action]| {
            legal
                .iter()
                .any(|action| matches!(action, Action::PlayCard { .. }))
        };
        // La Gloire du niveau 2, dont la récompense est une action avancée et une compétence.
        let fame = Event::EnemiesDefeated {
            player: PlayerId::SOLO,
            enemies: Vec::new(),
            fame: 3,
        };
        let state = apply(state_where(playing), &fame);
        let ending = |action: &Action| ends_turn(action);
        let mut rngs = GameRngs::new(7);
        let ready = play_until(state, &mut rngs, |legal| legal.iter().any(ending));
        let legal = legal_actions(&ready, PlayerId::SOLO);
        let end = legal.into_iter().rfind(ending).expect("une fin de tour");
        let after = simulate(&ready, PlayerId::SOLO, &end, &mut GameRngs::new(7)).expect("légale");
        let waiting = legal_actions(&after, PlayerId::SOLO);
        assert!(!playing(&waiting), "une récompense attend : {waiting:?}");
        assert_eq!((after.turn(), after.round()), (ready.turn(), ready.round()));
        let score = view(&after, PlayerId::SOLO).provisional_score.total() as f64;
        let cards = judge(Target::Score, &[("advanced_actions", 100.0)]);
        // Une action avancée rapporte aussi un point (MKUE p. 15).
        assert_eq!(
            judged_value(&ready, &[end], Some(&cards)),
            1_000.0 + score + 1.0 + 100.0
        );
    }

    // Spec #426, C4 — Distorsion temporelle : le tour de plus qui suit la fin du tour est la décision suivante. Il garde
    // le numéro du tour et le joueur, et se juge à son début, pas une fois joué.
    #[test]
    fn extra_turn_is_judged_at_its_start() {
        let ending = |action: &Action| ends_turn(action);
        let state = state_where(|legal| legal.iter().any(ending));
        let pending = Event::CardsReturnedToHand {
            player: PlayerId::SOLO,
            cards: Vec::new(),
        };
        let state = apply(state, &pending);
        let legal = legal_actions(&state, PlayerId::SOLO);
        // Celle qui garde le plus de cartes, à jouer au tour de plus.
        let end = legal.into_iter().find(ending).expect("une fin de tour");
        let after = simulate(&state, PlayerId::SOLO, &end, &mut GameRngs::new(7)).expect("légale");
        assert!(after.extra_turn(PlayerId::SOLO));
        assert_eq!((after.turn(), after.round()), (state.turn(), state.round()));
        let judge = judge(Target::Score, &[("cards_left", 1.0)]);
        assert_eq!(
            judged_value(&state, &[end], Some(&judge)),
            judge.value(&after, PlayerId::SOLO)
        );
    }

    // Spec #426, C3 — MKUE p. 15 : la partie finie dans la simulation a son score, ou son écart, sans prédiction.
    #[test]
    fn finished_game_is_scored_not_predicted() {
        for (players, predicts) in [(1, Target::Score), (2, Target::Score), (2, Target::Margin)] {
            let scenario = if players == 1 {
                Scenario::solo_conquest()
            } else {
                Scenario::blitz_conquest()
            };
            let config = GameConfig {
                heroes: vec![Hero::Tovak, Hero::Arythea][..players].to_vec(),
                player_names: vec!["A".to_string(); players],
                ..GameConfig::solo(3, scenario, Hero::Tovak)
            };
            let mut rngs = config.rngs();
            let mut state = new_game(&config, &mut rngs)
                .iter()
                .fold(GameState::default(), apply);
            // Un combat gagné, et des cristaux, qui donnent un titre à plusieurs mais pas seul (MKUE p. 15).
            let mut events = vec![Event::EnemiesDefeated {
                player: PlayerId(0),
                enemies: Vec::new(),
                fame: 2,
            }];
            events.extend(
                [BasicColor::Red, BasicColor::Blue]
                    .repeat(2)
                    .into_iter()
                    .map(|color| Event::CrystalGained {
                        player: PlayerId(0),
                        color,
                    }),
            );
            state = events.iter().fold(state, apply);
            let mut before = state.clone();
            while let Some(decision) = pending_decision(&state) {
                let legal = legal_actions(&state, decision.player);
                let ending = |action: &&Action| ends_turn(action);
                let action = legal.iter().rfind(ending).unwrap_or(&legal[0]);
                before = std::mem::take(&mut state);
                state = simulate(&before, decision.player, action, &mut rngs).expect("légale");
            }
            let me = pending_decision(&before).expect("la dernière").player;
            let judge = judge(predicts, &[("fame", 100.0)]);
            let standings = arcanum_core::final_standings(&state);
            let total = |player: PlayerId| {
                let mut players = standings.players.iter();
                let found = players.find(|standing| standing.player == player);
                found.expect("classé").total as f64
            };
            let expected = match (players, predicts) {
                (1, _) => arcanum_core::final_score(&state, me).total() as f64,
                (_, Target::Score) => total(me),
                (_, Target::Margin) => total(me) - total(PlayerId(1 - me.0)),
            };
            assert_eq!(
                judged_value(&before, &[], Some(&judge)),
                expected,
                "{players} {predicts:?}"
            );
            // Encore en cours, elle est prédite.
            assert!(judge.value(&before, me) >= 1_000.0);
            if predicts == Target::Margin {
                assert_ne!(expected, 0.0);
            }
        }
    }

    /// Une partie avec deux Herboristes, et une suite de `moves` coups sans fin possible (chacun redresse
    /// l'autre à tour de rôle, coups légaux), à la fin de laquelle le tour n'est pas fini.
    fn back_and_forth(moves: usize) -> (GameState, Vec<Action>, GameState) {
        let playing = |legal: &[Action]| {
            legal
                .iter()
                .any(|action| matches!(action, Action::PlayCard { .. }))
        };
        let [first, second] = [1, 2].map(|copy| UnitCard::new(Unit::Herbalists, copy));
        let mut events = vec![Event::CommonDeckShuffled {
            deck: CommonDeck::RegularUnits,
            order: vec![CommonCard::Unit(first), CommonCard::Unit(second)],
        }];
        for unit in [first, second] {
            events.push(Event::OfferCardDealt {
                offer: Offer::Units,
                card: CommonCard::Unit(unit),
            });
            events.push(Event::UnitRecruited {
                player: PlayerId::SOLO,
                unit,
                cost: 0,
            });
        }
        let start = events.iter().fold(state_where(playing), apply);
        let mut state = start.clone();
        let mut line = Vec::new();
        for index in 0..moves {
            // Le premier coup épuise `first` ; ensuite chacun redresse celui qui vient de servir.
            let (used, readied) = match index {
                0 => (first, None),
                odd if odd % 2 == 1 => (second, Some(first)),
                _ => (first, Some(second)),
            };
            let action = legal_actions(&state, PlayerId::SOLO)
                .into_iter()
                .find(|action| {
                    matches!(action, Action::ActivateUnit { unit, target, .. }
                        if *unit == used && *target == readied)
                })
                .expect("Herboriste prêt");
            state =
                simulate(&state, PlayerId::SOLO, &action, &mut GameRngs::new(7)).expect("légale");
            line.push(action);
        }
        (start, line, state)
    }

    /// La suite `line`, puis la fin du tour : la note de la simulation, et celle du tour fini.
    fn value_then_end(start: &GameState, mut line: Vec<Action>, played: &GameState) -> (f64, f64) {
        let legal = legal_actions(played, PlayerId::SOLO);
        let end = legal.into_iter().rfind(ends_turn).expect("une fin de tour");
        let ended = simulate(played, PlayerId::SOLO, &end, &mut GameRngs::new(7)).expect("légale");
        line.push(end);
        let note = turn_end_note(&view(&ended, PlayerId::SOLO), &params());
        (value(start, &line), note)
    }

    // Issue #456 : une boucle sans fin ne retient pas la simulation, coupée et notée là où elle en est.
    #[test]
    fn endless_simulation_is_cut() {
        let (start, line, played) = back_and_forth(1_000);
        let cut = turn_end_note(&view(&played, PlayerId::SOLO), &params());
        let (value, ended) = value_then_end(&start, line, &played);
        assert_ne!(cut, ended, "la fin du tour change la note");
        assert_eq!(value, cut);
    }

    // Issue #456 : le plafond reste loin de la plus longue simulation mesurée (161 coups) ; 300 ne sont
    // pas coupés.
    #[test]
    fn long_simulation_is_not_cut() {
        let (start, line, played) = back_and_forth(300);
        let (value, ended) = value_then_end(&start, line, &played);
        assert_eq!(value, ended);
    }

    // Spec #303 — MKUE p. 6, 3 : l'annonce de la fin de la manche tient lieu de tour ; l'horizon la compte.
    #[test]
    fn announcing_the_round_end_is_a_turn() {
        let announce = Action::AnnounceEndOfRound;
        let state = state_where(|legal| legal.contains(&announce));
        let mut rngs = GameRngs::new(7);
        let after = simulate(&state, PlayerId::SOLO, &announce, &mut rngs).expect("légale");
        let expected = turn_end_note(&view(&after, PlayerId::SOLO), &params());
        assert_eq!(value(&state, &[announce]), expected);
    }

    // Spec #303, L2 — Un coup devenu illégal dans l'état tiré : un plan neuf depuis cet état.
    #[test]
    fn illegal_move_is_replaced_by_a_fresh_plan() {
        let playing = |legal: &[Action]| {
            legal
                .iter()
                .any(|action| matches!(action, Action::PlayCard { .. }))
        };
        let state = state_where(playing);
        let illegal = Action::AnnounceEndOfRound;
        assert!(!legal_actions(&state, PlayerId::SOLO).contains(&illegal));
        let planned = value(&state, &[]);
        let untouched = turn_end_note(&view(&state, PlayerId::SOLO), &params());
        assert_ne!(planned, untouched, "le tour a été joué");
        assert_eq!(value(&state, &[illegal]), planned);
    }
}
