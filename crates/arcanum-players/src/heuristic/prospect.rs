//! Spec #201, avenant 3 : la suite d'un combat engagé, avec les cartes, les unités et le mana qui
//! restent. Un ennemi paré n'attaque plus, les points déjà joués comptent.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use arcanum_core::{
    Combat, CombatEnemy, CombatPhase, EnemyAbility, EnemyToken, Feature, InProgress, PlayerView,
    Site, attack_efficiency, block_efficiency,
};

use super::assault::{AssaultPlan, Fate, MAX_FULL_ASSAULT, ReadyHand, Spoils, ranked_plans};
use super::fight::{FightRules, Foe, Resources, Stakes, summoned_attack};
use super::params::AiParams;

/// L'issue de la suite du combat engagé contre des ennemis ; `None` sans combat en cours, ou contre
/// un héros. Même estimation qu'un assaut de cité : les ennemis tombent un à un.
pub fn prospect(view: &PlayerView, params: &AiParams) -> Option<f64> {
    prospect_with(view, params, &PlanMemo::default())
}

/// Des plans, et ce dont ils dépendent : les ennemis, les sorts qui leur sont ouverts, la récompense,
/// l'armure du héros et les Blessures qui l'assomment.
struct Planned {
    foes: Vec<Foe>,
    options: Vec<Vec<Fate>>,
    spoils: Spoils,
    armor: f64,
    knockout: f64,
    plans: Rc<Vec<AssaultPlan>>,
}

/// Les plans déjà calculés pendant un choix (A6) : ils ne dépendent pas de la main. Rangés par empreinte :
/// contre dix défenseurs (spec #502), un choix en garde des milliers.
#[derive(Default)]
pub(super) struct PlanMemo(RefCell<HashMap<u64, Vec<Planned>>>);

/// Ce qui distingue le plus souvent deux combats ; l'égalité complète tranche ensuite.
fn fingerprint(foes: &[Foe], options: &[Vec<Fate>], stakes: &Stakes) -> u64 {
    let mut hasher = DefaultHasher::new();
    for (foe, fates) in foes.iter().zip(options) {
        let points = (foe.armor.to_bits(), foe.attack.to_bits());
        (
            points,
            foe.abilities.len(),
            foe.resistances.len(),
            fates.len(),
        )
            .hash(&mut hasher);
    }
    (stakes.armor.to_bits(), stakes.knockout.to_bits()).hash(&mut hasher);
    hasher.finish()
}

impl PlanMemo {
    fn plans(
        &self,
        foes: &[Foe],
        options: &[Vec<Fate>],
        spoils: Spoils,
        stakes: &Stakes,
    ) -> Rc<Vec<AssaultPlan>> {
        let mut known = self.0.borrow_mut();
        let known = known.entry(fingerprint(foes, options, stakes)).or_default();
        let same = |one: &&Planned| {
            one.foes == foes
                && one.options == options
                && one.spoils == spoils
                && one.armor == stakes.armor
                && one.knockout == stakes.knockout
        };
        if let Some(same) = known.iter().find(same) {
            return Rc::clone(&same.plans);
        }
        let plans = ranked_plans(foes, options, spoils, stakes, f64::NEG_INFINITY);
        let plans = Rc::new(plans);
        known.push(Planned {
            foes: foes.to_vec(),
            options: options.to_vec(),
            spoils,
            armor: stakes.armor,
            knockout: stakes.knockout,
            plans: Rc::clone(&plans),
        });
        plans
    }
}

pub(super) fn prospect_with(view: &PlayerView, params: &AiParams, memo: &PlanMemo) -> Option<f64> {
    let combat = view
        .combat
        .as_ref()
        .filter(|combat| !combat.ended && combat.duel.is_none())?;
    let summoned = summoned_attack(view);
    let standing: Vec<Standing> = combat
        .enemies
        .iter()
        .filter(|enemy| !enemy.defeated)
        .map(|enemy| Standing::new(enemy, combat, summoned))
        .collect();
    if standing.is_empty() {
        return Some(0.0);
    }
    let stakes = Stakes {
        reward: 0.0,
        wound: params.note.expected_wound.abs(),
        armor: f64::from(view.armor),
        knockout: view.hand_limit as f64 - f64::from(combat.wounds_to_hand),
    };
    let site = combat_site(view, combat);
    let spoils = spoils(view, params, combat, site);
    let resources = Resources::real(view);
    let rules = FightRules {
        time: view.combat_time_of_day,
        ..FightRules::at(site, view.time_of_day)
    };
    let walls = standing.iter().any(|one| one.fortification > 0);
    let hand = ReadyHand::new(&resources, rules).with_ranged(!walls);
    let best = |standing: Vec<Standing>| {
        let (foes, options): (Vec<Foe>, Vec<Vec<Fate>>) =
            standing.into_iter().map(|one| (one.foe, one.fates)).unzip();
        memo.plans(&foes, &options, spoils, &stakes)
            .iter()
            .find(|plan| plan.is_feasible(&hand, &foes))
            .map(|plan| plan.outcome.value)
    };
    // L'attaque ou la parade en cours réussit, ses points comptés, ou bien elle échoue.
    let succeeds = completed(&standing, combat).and_then(best);
    let fails = best(abandoned(standing, combat));
    succeeds.into_iter().chain(fails).reduce(f64::max)
}

/// Ce que valent les ennemis déjà vaincus de ce combat, en plus de leur Gloire : leur part de la
/// cité, ou la récompense du site s'ils le sont tous. Compte jusqu'à la fin du tour : sans cela, une
/// suite qui vainc un défenseur perdait sa part au moment de la gagner.
pub(super) fn spoils_won(view: &PlayerView, params: &AiParams) -> f64 {
    let Some(combat) = view.combat.as_ref().filter(|combat| combat.duel.is_none()) else {
        return 0.0;
    };
    let spoils = spoils(view, params, combat, combat_site(view, combat));
    let defeated = combat.enemies.iter().filter(|enemy| enemy.defeated).count();
    let all = defeated > 0 && defeated == combat.enemies.len();
    let mine = matches!(combat_site(view, combat), Some(Site::Mine(_)));
    let part = if mine && defeated > 0 {
        spoils.all * super::fight::partial_share()
    } else {
        0.0
    };
    spoils.each * defeated as f64 + if all { spoils.all } else { part }
}

/// Le site du combat ; un assaut peut aussi provoquer des ennemis errants.
fn combat_site(view: &PlayerView, combat: &Combat) -> Option<Site> {
    combat
        .enemies
        .iter()
        .find_map(|enemy| match view.map.space(enemy.hex)?.feature {
            Some(Feature::Site(site)) => Some(site),
            _ => None,
        })
}

fn spoils(view: &PlayerView, params: &AiParams, combat: &Combat, site: Option<Site>) -> Spoils {
    match site {
        Some(Site::City(_)) => Spoils {
            each: params.goals.city_reward / garrison(view, combat.enemies.len()) as f64,
            all: 0.0,
        },
        site => Spoils {
            each: 0.0,
            all: site.map_or(0.0, |site| {
                combat
                    .enemies
                    .iter()
                    .find(|enemy| {
                        view.map.space(enemy.hex).and_then(|s| s.feature)
                            == Some(Feature::Site(site))
                    })
                    .map_or(0.0, |enemy| {
                        super::goals::site_reward(view, params, enemy.hex, site)
                    })
            }),
        },
    }
}

/// Les défenseurs entre lesquels se partage la cité : ceux de toutes les parts d'un assaut coopératif,
/// sinon ceux du combat.
pub(super) fn garrison(view: &PlayerView, fought: usize) -> usize {
    let shares = view
        .cooperative_assault
        .iter()
        .flat_map(|assault| &assault.shares);
    let shared: usize = shares.map(|share| usize::from(share.count)).sum();
    shared.max(fought).max(1)
}

/// Un ennemi encore debout, et les sorts qui lui restent ouverts.
#[derive(Clone, Debug)]
struct Standing {
    token: EnemyToken,
    foe: Foe,
    fortification: u8,
    fates: Vec<Fate>,
}

impl Standing {
    fn new(enemy: &CombatEnemy, combat: &Combat, summoned: f64) -> Standing {
        // La créature invoquée attaque à la place de l'Invocateur.
        let attacker = enemy.attacker().unwrap_or(enemy.token);
        let mut foe = Foe::new(attacker.enemy(), summoned);
        for color in enemy.city.iter().flat_map(|city| city.iter()) {
            foe.join_city(color);
        }
        foe.armor = f64::from(enemy.effective_armor());
        foe.resistances = enemy.effective_resistances();
        foe.fame = f64::from(enemy.token.enemy().definition().fame);
        // Le reste des dégâts après une assignation à une unité ; `foe.wounds` double Brutal.
        if let Some((_, left)) = combat.assigning.filter(|(token, _)| *token == enemy.token) {
            let brutal = foe.has(EnemyAbility::Brutal);
            foe.attack = f64::from(left) / if brutal { 2.0 } else { 1.0 };
        }
        let struck = combat.phase == CombatPhase::Attack
            || enemy.blocked
            || enemy.damage_assigned
            || enemy.does_not_attack();
        if struck {
            foe.attack = 0.0;
            foe.abilities.clear();
        }
        // Les murs sont dans `fortification`, celui du jeton compris.
        foe.abilities
            .retain(|&ability| ability != EnemyAbility::Fortified);

        let ranged = combat.phase == CombatPhase::RangedAndSiege;
        let missed = enemy.attacked_this_phase;
        let fortification = enemy.fortification();
        let mut fates = Vec::new();
        if ranged && !missed && fortification < 2 {
            fates.push(Fate::Sieged);
        }
        if (ranged || combat.phase == CombatPhase::Block) && !struck && !enemy.block_failed {
            fates.push(Fate::BlockedAndDefeated);
            if combat.enemies.len() <= MAX_FULL_ASSAULT {
                fates.push(Fate::Blocked);
            }
        }
        if combat.phase != CombatPhase::Attack || !missed {
            fates.push(Fate::Defeated);
        }
        fates.push(Fate::Left);
        Standing {
            token: enemy.token,
            foe,
            fortification,
            fates,
        }
    }
}

/// Les ennemis si l'attaque ou la parade en cours réussit, ses points déduits ; `None` sans rien en
/// cours.
fn completed(standing: &[Standing], combat: &Combat) -> Option<Vec<Standing>> {
    let mut standing = standing.to_vec();
    match combat.in_progress.as_ref()? {
        InProgress::Attack { targets, points } => {
            let aimed = |one: &Standing| targets.contains(&one.token);
            let resistances: Vec<_> = standing
                .iter()
                .filter(|one| aimed(one))
                .map(|one| one.foe.resistances.clone())
                .collect();
            let total = points
                .total(|element| attack_efficiency(element, resistances.iter().map(Vec::as_slice)));
            let fate = if combat.phase == CombatPhase::Attack {
                Fate::Defeated
            } else {
                Fate::Sieged
            };
            let mut left = f64::from(total);
            for one in standing.iter_mut().filter(|one| aimed(one)) {
                let used = left.min(one.foe.armor);
                one.foe.armor -= used;
                left -= used;
                one.fates = vec![fate];
            }
        }
        InProgress::Block { target, points } => {
            let one = standing.iter_mut().find(|one| one.token == *target)?;
            let points =
                f64::from(points.total(|element| block_efficiency(one.foe.element, element)));
            let swift = one.foe.has(EnemyAbility::Swift);
            let blocked = points / if swift { 2.0 } else { 1.0 };
            one.foe.attack = (one.foe.attack - blocked).max(0.0);
            one.fates = vec![Fate::BlockedAndDefeated, Fate::Blocked];
        }
        InProgress::DuelBlock { .. } => return None,
    }
    Some(standing)
}

/// Les ennemis si l'attaque ou la parade en cours échoue : plus visés dans cette phase.
fn abandoned(mut standing: Vec<Standing>, combat: &Combat) -> Vec<Standing> {
    match &combat.in_progress {
        Some(InProgress::Attack { targets, .. }) => {
            let fate = if combat.phase == CombatPhase::Attack {
                Fate::Defeated
            } else {
                Fate::Sieged
            };
            for one in standing
                .iter_mut()
                .filter(|one| targets.contains(&one.token))
            {
                one.fates.retain(|&other| other != fate);
            }
        }
        Some(InProgress::Block { target, .. }) => {
            for one in standing.iter_mut().filter(|one| one.token == *target) {
                one.fates
                    .retain(|fate| !matches!(fate, Fate::BlockedAndDefeated | Fate::Blocked));
            }
        }
        _ => {}
    }
    standing
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::Element;

    // Relecture de la spec #201 — Les mêmes ennemis, contre deux récompenses : une cité assaillie avec ou
    // sans ennemi errant provoqué ne se partage pas entre autant de vaincus. Les plans gardés pour l'une
    // ne valent pas pour l'autre.
    #[test]
    fn kept_plans_depend_on_the_spoils() {
        let foe = Foe {
            armor: 3.0,
            attack: 0.0,
            element: Element::Physical,
            abilities: Vec::new(),
            resistances: Vec::new(),
            fame: 2.0,
        };
        let stakes = Stakes {
            reward: 0.0,
            wound: 1.0,
            armor: 2.0,
            knockout: f64::INFINITY,
        };
        let memo = PlanMemo::default();
        let best = |each| {
            let spoils = Spoils { each, all: 0.0 };
            let fates = [vec![Fate::Defeated]];
            memo.plans(std::slice::from_ref(&foe), &fates, spoils, &stakes)[0]
                .outcome
                .value
        };
        assert_eq!((best(5.0), best(10.0)), (7.0, 12.0));
    }

    // Spec #402, C11 — Les Blessures déjà prises changent d'une suite à l'autre pendant un choix : les plans
    // gardés pour un héros encore loin d'être assommé ne valent pas pour l'autre.
    #[test]
    fn kept_plans_depend_on_the_knockout() {
        let foe = Foe {
            armor: 3.0,
            attack: 4.0,
            element: Element::Physical,
            abilities: Vec::new(),
            resistances: Vec::new(),
            fame: 5.0,
        };
        let memo = PlanMemo::default();
        let plans = |knockout| {
            let stakes = Stakes {
                reward: 0.0,
                wound: 1.0,
                armor: 2.0,
                knockout,
            };
            let fates = [vec![Fate::Defeated]];
            let foes = std::slice::from_ref(&foe);
            memo.plans(foes, &fates, Spoils::default(), &stakes).len()
        };
        assert_eq!((plans(3.0), plans(2.0)), (1, 0));
    }
}
