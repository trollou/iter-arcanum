//! Spec #201, avenant 3 : les plans d'assaut d'une cité, un sort à chaque défenseur. Ils ne dépendent
//! pas de la main : calculés une fois par tirage, essayés ensuite avec chaque main (`fight.rs`).

use std::cell::OnceCell;
use std::rc::Rc;

use arcanum_core::EnemyAbility;

use super::fight::{
    ByElement, EPSILON, FightRules, Foe, Outlook, Resources, Source, Stakes, attack_after_blocks,
    resisted, spend,
};

/// Défenseurs d'une cité jusqu'auxquels tous les plans d'assaut sont comparés.
const MAX_FULL_ASSAULT: usize = 4;

/// Au-dessus des tolérances (`EPSILON`) cumulées d'un plan : le tri rapide n'en écarte aucun que la main
/// peut mener.
const MARGIN: f64 = 1e-6;

/// Le sort d'un défenseur pendant l'assaut d'une cité.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fate {
    /// Vaincu au siège : il n'attaque pas.
    Sieged,
    BlockedAndDefeated,
    Blocked,
    Defeated,
    Left,
}

impl Fate {
    const ALL: [Fate; 5] = [
        Fate::Sieged,
        Fate::BlockedAndDefeated,
        Fate::Blocked,
        Fate::Defeated,
        Fate::Left,
    ];

    /// Au-delà de `MAX_FULL_ASSAULT` défenseurs : aucun paré sans être vaincu.
    const BRIEF: [Fate; 4] = [
        Fate::Sieged,
        Fate::BlockedAndDefeated,
        Fate::Defeated,
        Fate::Left,
    ];

    fn is_defeated(self) -> bool {
        !matches!(self, Fate::Blocked | Fate::Left)
    }

    fn is_blocked(self) -> bool {
        matches!(self, Fate::BlockedAndDefeated | Fate::Blocked)
    }

    /// Son attaque atteint le héros.
    fn hits(self) -> bool {
        matches!(self, Fate::Defeated | Fate::Left)
    }
}

/// Un plan d'assaut : ce qu'il donne s'il est mené à bien, et ce qu'il demande aux sources.
#[derive(Clone, Debug)]
pub(super) struct AssaultPlan {
    pub(super) outcome: Outlook,
    /// L'armure à vaincre au siège, puis en phase d'attaque.
    sieged: f64,
    melee: f64,
    /// Les défenseurs à parer, un bit par rang, et les points qu'il y faut par élément d'attaque.
    blocked: u32,
    block: ByElement,
    /// Les éléments auxquels résiste un défenseur à vaincre ; les autres ne comptent pas.
    resisted: [bool; 4],
}

impl AssaultPlan {
    /// `None` si aucune main ne peut mener ce plan. Chaque vaincu rapporte sa Gloire et sa part de la
    /// récompense (MKUE p. 10, *Combat Outcomes* 1.a et 3.d).
    fn new(foes: &[Foe], fates: &[Fate], stakes: &Stakes) -> Option<AssaultPlan> {
        let share = stakes.reward / foes.len() as f64;
        let mut plan = AssaultPlan {
            outcome: Outlook::default(),
            sieged: 0.0,
            melee: 0.0,
            blocked: 0,
            block: [0.0; 4],
            resisted: [false; 4],
        };
        let mut paralyzed = false;
        let mut prize = 0.0;
        for (index, (foe, &fate)) in foes.iter().zip(fates).enumerate() {
            match fate {
                // Doublement fortifié, il n'est pas une cible à distance (MKUE p. 9, 3.a).
                Fate::Sieged if foe.has(EnemyAbility::Fortified) => return None,
                Fate::Sieged => plan.sieged += foe.armor,
                Fate::BlockedAndDefeated | Fate::Defeated => plan.melee += foe.armor,
                Fate::Blocked | Fate::Left => {}
            }
            if fate.is_defeated() {
                prize += foe.fame + share;
            }
            if fate.is_blocked() {
                plan.blocked |= 1 << index;
                plan.block[foe.element as usize] += foe.block_needed();
            }
            if fate.hits() {
                let wounds = foe.wounds(stakes.armor);
                plan.outcome.wounds += wounds;
                paralyzed |= wounds > 0.0 && foe.has(EnemyAbility::Paralyze);
            }
        }
        // Une Blessure d'un Paralysant défausse la main avant l'attaque.
        if paralyzed && plan.melee > 0.0 {
            return None;
        }
        let defeated = foes
            .iter()
            .zip(fates)
            .filter(|(_, fate)| fate.is_defeated());
        plan.resisted = resisted(defeated.map(|(foe, _)| foe.resistances.as_slice()));
        let won = fates.iter().all(|fate| fate.is_defeated());
        plan.outcome.victory = f64::from(u8::from(won));
        plan.outcome.value = prize - plan.outcome.wounds * stakes.wound;
        Some(plan)
    }

    /// La main y suffit-elle : le siège, puis les parades, puis l'attaque ?
    pub(super) fn is_feasible(&self, hand: &ReadyHand, foes: &[Foe]) -> bool {
        let (sources, limits) = hand.against(self.resisted);
        limits.allow(self) && self.is_carried_by(sources, foes)
    }

    fn is_carried_by(&self, sources: &[Source], foes: &[Foe]) -> bool {
        let mut left = sources.to_vec();
        spend(&mut left, self.sieged, |source| source.siege).is_some()
            && attack_after_blocks(&left, foes, self.blocked)
                .is_some_and(|attack| attack + EPSILON >= self.melee)
    }
}

/// Une main pour un combat, ses sources préparées une fois par groupe d'éléments résistés.
pub(super) struct ReadyHand<'a> {
    pub(super) resources: &'a Resources,
    pub(super) rules: FightRules,
    prepared: [OnceCell<(Rc<[Source]>, Limits)>; 16],
}

impl ReadyHand<'_> {
    pub(super) fn new(resources: &Resources, rules: FightRules) -> ReadyHand<'_> {
        ReadyHand {
            resources,
            rules,
            prepared: Default::default(),
        }
    }

    fn against(&self, resisted: [bool; 4]) -> &(Rc<[Source]>, Limits) {
        self.prepared[bits(resisted)].get_or_init(|| {
            let sources = self.resources.sources(resisted, self.rules);
            let limits = Limits::of(&sources);
            (sources, limits)
        })
    }
}

fn bits(set: [bool; 4]) -> usize {
    set.iter()
        .rev()
        .fold(0, |bits, &one| 2 * bits + usize::from(one))
}

/// Ce que des sources peuvent donner au plus : un tri rapide des plans, qui n'en écarte aucun de
/// faisable (A6). Une parade s'y compte en points d'attaque, au taux `price` ; chaque source donne au
/// mieux le plus grand de son attaque et de ses parades au taux, `most` par ensemble d'éléments
/// parés. Le tri est juste quel que soit le taux ; celui-ci, l'attaque totale sur la parade totale,
/// est serré quand les sources se ressemblent (main type).
struct Limits {
    price: ByElement,
    most: [f64; 16],
}

impl Limits {
    fn of(sources: &[Source]) -> Limits {
        let attack: f64 = sources.iter().map(|source| source.attack).sum();
        let price: ByElement = std::array::from_fn(|element| {
            let block: f64 = sources.iter().map(|source| source.block[element]).sum();
            if attack > 0.0 && block > 0.0 {
                attack / block
            } else {
                1.0
            }
        });
        let most = std::array::from_fn(|elements| {
            let best = |source: &Source| {
                (0..4)
                    .filter(|element| elements & (1 << element) != 0)
                    .map(|element| price[element] * source.block[element])
                    .fold(source.attack, f64::max)
            };
            sources.iter().map(best).sum()
        });
        Limits { price, most }
    }

    fn allow(&self, plan: &AssaultPlan) -> bool {
        let block: f64 = plan.block.iter().zip(self.price).map(|(b, p)| b * p).sum();
        let elements = bits(plan.block.map(|points| points > 0.0));
        plan.sieged + plan.melee + block <= self.most[elements] + MARGIN
    }
}

/// Les plans d'assaut contre ces défenseurs, un sort à chacun, de la meilleure valeur à celle de tout
/// laisser, que toute main peut mener.
pub(super) fn assault_plans(foes: &[Foe], stakes: &Stakes) -> Vec<AssaultPlan> {
    let fates: &[Fate] = if foes.len() <= MAX_FULL_ASSAULT {
        &Fate::ALL
    } else {
        &Fate::BRIEF
    };
    let mut chosen = vec![Fate::Left; foes.len()];
    let Some(left) = AssaultPlan::new(foes, &chosen, stakes) else {
        return Vec::new();
    };
    let mut plans = Vec::new();
    for code in 0..fates.len().pow(foes.len() as u32) {
        let mut rest = code;
        for fate in &mut chosen {
            *fate = fates[rest % fates.len()];
            rest /= fates.len();
        }
        plans.extend(
            AssaultPlan::new(foes, &chosen, stakes)
                .filter(|plan| plan.outcome.value > left.outcome.value),
        );
    }
    plans.sort_by(|a, b| b.outcome.value.total_cmp(&a.outcome.value));
    plans.push(left);
    plans
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::Element;
    use rand::{RngExt, SeedableRng};
    use rand_chacha::ChaCha8Rng;

    // Avenant 3, A6 : le tri rapide d'un plan ne change aucune issue. Sur des mains et des défenseurs
    // tirés au hasard, tout plan que les sources peuvent mener passe le tri.
    #[test]
    fn limits_never_reject_a_feasible_plan() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let stakes = Stakes {
            reward: 10.0,
            wound: 2.0,
            armor: 3.0,
        };
        let (mut feasible, mut rejected) = (0, 0);
        for _ in 0..300 {
            let mut points = |most: u32| f64::from(rng.random_range(0..=most)) / 2.0;
            let sources: Vec<Source> = (0..6)
                .map(|_| {
                    let siege = points(4);
                    Source {
                        attack: siege + points(6),
                        siege,
                        block: std::array::from_fn(|_| points(8)),
                        ..Source::default()
                    }
                })
                .collect();
            let foes: Vec<Foe> = Element::ALL[..3]
                .iter()
                .map(|&element| Foe {
                    armor: 1.0 + points(10),
                    attack: points(12),
                    element,
                    abilities: Vec::new(),
                    resistances: Vec::new(),
                    fame: 4.0,
                })
                .collect();
            let limits = Limits::of(&sources);
            for plan in assault_plans(&foes, &stakes) {
                if plan.is_carried_by(&sources, &foes) {
                    feasible += 1;
                    assert!(limits.allow(&plan), "{plan:?} {sources:?}");
                } else if !limits.allow(&plan) {
                    rejected += 1;
                }
            }
        }
        assert!(feasible > 100 && rejected > 100, "{feasible} {rejected}");
    }
}
