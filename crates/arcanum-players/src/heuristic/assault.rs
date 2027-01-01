//! Spec #201, avenant 3 : les plans d'assaut d'une cité, un sort à chaque défenseur ; ceux de la
//! suite d'un combat engagé aussi (`prospect.rs`). Ils ne dépendent
//! pas de la main : calculés une fois par tirage, essayés ensuite avec chaque main (`fight.rs`).

use std::cell::OnceCell;
use std::rc::Rc;

use arcanum_core::EnemyAbility;

use super::fight::{
    ByElement, EPSILON, FightRules, Foe, Outlook, Resources, Source, Stakes, attack_after_blocks,
    resisted, spend,
};

/// Défenseurs d'une cité jusqu'auxquels tous les plans d'assaut sont comparés.
pub(super) const MAX_FULL_ASSAULT: usize = 4;

/// Plans comparés au plus : ceux de cinq défenseurs, à quatre sorts chacun.
const MAX_PLANS: usize = 1024;

/// Au-dessus des tolérances (`EPSILON`) cumulées d'un plan : le tri rapide n'en écarte aucun que la main
/// peut mener.
const MARGIN: f64 = 1e-6;

/// Le sort d'un défenseur pendant l'assaut d'une cité.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Fate {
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

/// La récompense d'un combat, en plus de la Gloire des ennemis : `each` par ennemi vaincu (cité), `all`
/// s'ils le sont tous.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Spoils {
    pub(super) each: f64,
    pub(super) all: f64,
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

/// Ce qu'un ennemi demande et inflige, calculé une fois pour tous les plans (A6).
struct Harm {
    walled: bool,
    block: f64,
    wounds: f64,
    to_hand: f64,
    paralyzes: bool,
}

impl Harm {
    fn of(foe: &Foe, armor: f64) -> Harm {
        let wounds = foe.wounds(armor);
        Harm {
            walled: foe.has(EnemyAbility::Fortified),
            block: foe.block_needed(),
            wounds,
            to_hand: foe.wounds_to_hand(armor),
            paralyzes: wounds > 0.0 && foe.has(EnemyAbility::Paralyze),
        }
    }
}

impl AssaultPlan {
    /// `None` si aucune main ne peut mener ce plan, ou s'il ne vaut pas plus que `floor`. Chaque
    /// vaincu rapporte sa Gloire et sa part de la récompense (MKUE p. 10, *Combat Outcomes* 1.a et 3.d).
    fn new(
        foes: &[Foe],
        harms: &[Harm],
        fates: &[Fate],
        spoils: Spoils,
        stakes: &Stakes,
        floor: f64,
    ) -> Option<AssaultPlan> {
        let mut plan = AssaultPlan {
            outcome: Outlook::default(),
            sieged: 0.0,
            melee: 0.0,
            blocked: 0,
            block: [0.0; 4],
            resisted: [false; 4],
        };
        let mut paralyzed = false;
        let mut to_hand = 0.0;
        let mut prize = 0.0;
        for (index, ((foe, harm), &fate)) in foes.iter().zip(harms).zip(fates).enumerate() {
            match fate {
                // Doublement fortifié, il n'est pas une cible à distance (MKUE p. 9, 3.a).
                Fate::Sieged if harm.walled => return None,
                Fate::Sieged => plan.sieged += foe.armor,
                Fate::BlockedAndDefeated | Fate::Defeated => plan.melee += foe.armor,
                Fate::Blocked | Fate::Left => {}
            }
            if fate.is_defeated() {
                prize += foe.fame + spoils.each;
            }
            if fate.is_blocked() {
                plan.blocked |= 1 << index;
                plan.block[foe.element as usize] += harm.block;
            }
            if fate.hits() {
                plan.outcome.wounds += harm.wounds;
                to_hand += harm.to_hand;
                paralyzed |= harm.paralyzes;
            }
        }
        // Une Blessure d'un Paralysant, ou le héros assommé (MKUE p. 9, 5.c), défausse la main avant
        // l'attaque.
        if (paralyzed || to_hand >= stakes.knockout) && plan.melee > 0.0 {
            return None;
        }
        let won = fates.iter().all(|fate| fate.is_defeated());
        if won {
            plan.outcome.victory = 1.0;
            prize += spoils.all;
        }
        plan.outcome.value = prize - plan.outcome.wounds * stakes.wound;
        if plan.outcome.value <= floor {
            return None;
        }
        let defeated = foes
            .iter()
            .zip(fates)
            .filter(|(_, fate)| fate.is_defeated());
        plan.resisted = resisted(defeated.map(|(foe, _)| foe.resistances.as_slice()));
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
    /// Les attaques à distance comptent au siège : aucun ennemi n'est fortifié.
    ranged: bool,
    prepared: [OnceCell<(Rc<[Source]>, Limits)>; 16],
}

impl<'a> ReadyHand<'a> {
    pub(super) fn new(resources: &'a Resources, rules: FightRules) -> ReadyHand<'a> {
        ReadyHand {
            resources,
            rules,
            ranged: false,
            prepared: Default::default(),
        }
    }

    pub(super) fn with_ranged(self, ranged: bool) -> Self {
        Self { ranged, ..self }
    }

    fn against(&self, resisted: [bool; 4]) -> &(Rc<[Source]>, Limits) {
        self.prepared[bits(resisted)].get_or_init(|| {
            let mut sources = self.resources.sources(resisted, self.rules);
            if self.ranged {
                sources = sources
                    .iter()
                    .map(|source| Source {
                        siege: source.ranged,
                        ..*source
                    })
                    .collect();
            }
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
    let spoils = Spoils {
        each: stakes.reward / foes.len() as f64,
        all: 0.0,
    };
    let none = f64::NEG_INFINITY;
    // Tout laisser : toute main le peut.
    let left = ranked_plans(
        foes,
        &vec![vec![Fate::Left]; foes.len()],
        spoils,
        stakes,
        none,
    );
    let floor = left.first().map_or(none, |plan| plan.outcome.value);
    let options = vec![fates.to_vec(); foes.len()];
    let mut plans = ranked_plans(foes, &options, spoils, stakes, floor);
    plans.extend(left);
    plans
}

/// Ces `options`, où les ennemis les plus durs à vaincre sont laissés, un à un, tant qu'elles donnent plus
/// de `MAX_PLANS` plans : une Mégapole a jusqu'à dix défenseurs (spec #502).
fn bounded(foes: &[Foe], options: &[Vec<Fate>]) -> Vec<Vec<Fate>> {
    let mut options = options.to_vec();
    let mut hardest: Vec<usize> = (0..foes.len()).collect();
    hardest.sort_by(|&a, &b| foes[b].armor.total_cmp(&foes[a].armor));
    for index in hardest {
        if options.iter().map(Vec::len).product::<usize>() <= MAX_PLANS {
            break;
        }
        if options[index].contains(&Fate::Left) {
            options[index] = vec![Fate::Left];
        }
    }
    options
}

/// Les plans de valeur supérieure à `floor` qui donnent à chaque ennemi un sort de ses `options`, de
/// la meilleure valeur à la pire.
pub(super) fn ranked_plans(
    foes: &[Foe],
    options: &[Vec<Fate>],
    spoils: Spoils,
    stakes: &Stakes,
    floor: f64,
) -> Vec<AssaultPlan> {
    let harms: Vec<Harm> = foes.iter().map(|foe| Harm::of(foe, stakes.armor)).collect();
    let mut chosen = vec![Fate::Left; foes.len()];
    let options = bounded(foes, options);
    let count: usize = options.iter().map(Vec::len).product();
    let mut plans: Vec<AssaultPlan> = (0..count)
        .filter_map(|mut code| {
            for (fate, options) in chosen.iter_mut().zip(&options) {
                *fate = options[code % options.len()];
                code /= options.len();
            }
            AssaultPlan::new(foes, &harms, &chosen, spoils, stakes, floor)
        })
        .collect();
    plans.sort_by(|a, b| b.outcome.value.total_cmp(&a.outcome.value));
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
            knockout: f64::INFINITY,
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

    // Spec #502, C39 — MKUE p. 18 : une Mégapole a jusqu'à dix défenseurs. Jusqu'à cinq, un plan par sort
    // de chacun ; au-delà, pas plus que pour cinq, et vaincre un seul défenseur reste proposé.
    #[test]
    fn large_garrison_keeps_the_plans_bounded() {
        let stakes = Stakes {
            reward: 10.0,
            wound: 1.0,
            armor: 2.0,
            knockout: f64::INFINITY,
        };
        let garrison = |count: u8| -> Vec<Foe> {
            (0..count)
                .map(|rank| Foe {
                    armor: 3.0 + f64::from(rank),
                    attack: 1.0,
                    element: Element::Physical,
                    abilities: Vec::new(),
                    resistances: Vec::new(),
                    fame: 2.0,
                })
                .collect()
        };
        let plans = |foes: &[Foe]| {
            let options = vec![Fate::BRIEF.to_vec(); foes.len()];
            let none = f64::NEG_INFINITY;
            ranked_plans(foes, &options, Spoils::default(), &stakes, none)
        };
        for count in 1..=5 {
            assert_eq!(plans(&garrison(count)).len(), 4_usize.pow(count.into()));
        }
        // La main vainc l'un des plus faibles (armure 3 et 4), pas deux.
        let hand = [Source {
            attack: 4.0,
            ..Source::default()
        }];
        for count in 6..=10 {
            let foes = garrison(count);
            let plans = plans(&foes);
            assert!(plans.len() <= 1024, "{count} défenseurs : {}", plans.len());
            let best = plans.iter().find(|plan| plan.is_carried_by(&hand, &foes));
            let best = best.expect("tout laisser est toujours possible");
            assert!(best.melee > 0.0, "{count} défenseurs : {best:?}");
        }
    }
}
