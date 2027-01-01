//! Spec #201, avenant 2 : l'issue d'un combat estimée sur un tour, sans le jouer. Une fonction
//! pure, partagée par les buts de combat et l'entrée d'un site d'aventure.
//!
//! Approximations voulues : couleurs du mana ignorées par la main type, aucun effet autre que
//! l'Attaque et la Parade, dégâts au héros seul, une seule attaque pour tous les ennemis.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use arcanum_core::{
    AttackKind, BasicColor, BasicEffect, CityColors, Cost, DeedCard, Effect, Efficiency, Element,
    Enemy, EnemyAbility, EnemyAttack, EnemyColor, ManaColor, PlayerView, Resistance, Site, Skill,
    SkillEffect, SkillState, TimeOfDay, UnitCard, attack_efficiency, block_efficiency,
};

use super::assault::{AssaultPlan, ReadyHand, assault_plans};
use super::params::AiParams;

/// Tolérance des comparaisons : une main type additionne des moyennes.
pub(super) const EPSILON: f64 = 1e-9;

/// Au-delà, on ne compare que « tout parer » et « ne rien parer ».
const MAX_BLOCK_SETS: usize = 3;

/// Des points par élément, dans l'ordre de `Element::ALL`.
pub(super) type ByElement = [f64; 4];

/// Ce qu'une source (carte, unité, compétence) peut donner, une option à la fois.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Powers {
    /// Toute attaque, en phase d'attaque.
    attack: ByElement,
    /// Attaques à distance et de siège.
    ranged: ByElement,
    siege: ByElement,
    block: ByElement,
}

/// Les règles du lieu du combat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FightRules {
    /// Site fortifié : ses défenseurs le sont (MKUE p. 9, 3.a).
    pub fortified: bool,
    /// Les unités combattent.
    pub units: bool,
    /// Le moment de la journée des compétences.
    pub time: TimeOfDay,
    /// La cité assaillie : ses défenseurs ont son bonus (MKUE p. 10, *City Assaults* 1) et tombent
    /// un à un, d'un assaut à l'autre (avenant 3).
    pub city: Option<CityColors>,
    /// Maquette #440 : les ennemis vaincus le restent, les autres attendent (mine).
    pub lasting: bool,
}

impl FightRules {
    /// Les règles d'un combat sur cette case : un site, ou aucun (ennemi errant). Donjon et
    /// tombeau : Règles de Nuit, sans unités (cartes de site).
    pub fn at(site: Option<Site>, time: TimeOfDay) -> FightRules {
        let underground = matches!(site, Some(Site::Dungeon | Site::Tomb));
        let night = underground || matches!(site, Some(Site::Mine(_)));
        FightRules {
            fortified: site.is_some_and(Site::is_fortified),
            units: !underground,
            time: if night { TimeOfDay::Night } else { time },
            lasting: matches!(site, Some(Site::Mine(_))),
            city: match site {
                Some(Site::City(color)) => Some(color.into()),
                _ => None,
            },
        }
    }

    /// Les règles d'un assaut contre une cité de ces couleurs, celles des deux moitiés d'une Mégapole
    /// (spec #502).
    pub fn in_city(colors: CityColors, time: TimeOfDay) -> FightRules {
        FightRules {
            fortified: true,
            units: true,
            time,
            city: Some(colors),
            lasting: false,
        }
    }
}

/// Un ennemi à combattre, sans le bonus de la cité (`FightRules::city`).
#[derive(Clone, Debug, PartialEq)]
pub struct Foe {
    pub armor: f64,
    pub attack: f64,
    pub element: Element,
    pub abilities: Vec<EnemyAbility>,
    pub resistances: Vec<Resistance>,
    pub fame: f64,
}

/// Ce que rapporte et coûte le combat, en unités de note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stakes {
    /// La récompense du site, en plus de la Gloire des ennemis.
    pub reward: f64,
    /// Le coût d'une Blessure (positif).
    pub wound: f64,
    /// L'armure du héros.
    pub armor: f64,
    /// Les Blessures en main qui l'assomment : il défausse alors sa main (MKUE p. 9, 5.c).
    pub knockout: f64,
}

/// L'issue estimée : la probabilité de victoire, les Blessures attendues du héros et la valeur
/// `victoire × (Gloire + récompense) − Blessures × coût`, moyenne des tirages. Dans une cité, chaque
/// défenseur vaincu compte pour lui-même (avenant 3), et la victoire est de les vaincre tous.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outlook {
    pub victory: f64,
    pub wounds: f64,
    pub value: f64,
}

/// Les éléments divisés par deux en attaque, puis les règles du lieu qui changent les sources.
type SourcesKey = ([bool; 4], bool, TimeOfDay);

/// Les sources d'un tour de combat, chacune jouée une fois, en attaque ou en parade.
#[derive(Clone, Debug)]
pub struct Resources {
    /// Les sources déjà calculées : des dizaines de tirages n'ont que quelques résistances (A6).
    computed: RefCell<Vec<(SourcesKey, Rc<[Source]>)>>,
    cards: Vec<Powerable>,
    units: Vec<Powerable>,
    supply: Supply,
    /// Les options des compétences prêtes, de jour puis de nuit.
    skills: Vec<(Powers, Powers)>,
}

/// Ce que coûte une source de points de déplacement : la carte de ce rang dans la main, l'unité de
/// ce rang, ou rien qui serve au combat (compétence).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spent {
    Card(usize),
    Unit(usize),
    Skill,
}

/// Une carte ou une unité : ses options sans mana, et avec un mana de sa couleur.
#[derive(Clone, Copy, Debug, Default)]
struct Powerable {
    color: Option<BasicColor>,
    free: Powers,
    powered: Powers,
}

/// D'où viennent les cartes et le mana d'un combat.
#[derive(Clone, Debug)]
enum Supply {
    /// La main réelle, et le mana de ce tour par couleur.
    Real(Mana),
    /// Main type : `count` sources, chacune la moyenne des cartes, et autant d'effets renforcés
    /// que de `mana`, couleurs ignorées.
    Typical { count: usize, mana: f64 },
}

/// Le mana du tour (MKUE p. 5, *Using Mana*).
#[derive(Clone, Debug)]
struct Mana {
    /// Cristaux et jetons, dans l'ordre de `BasicColor::ALL`.
    owned: [u32; 4],
    gold: usize,
    /// Dés encore permis, et ceux de la Source encore à prendre.
    dice: usize,
    source: Vec<ManaColor>,
}

impl Mana {
    fn of(view: &PlayerView) -> Mana {
        let tokens = |color| view.mana_tokens.iter().filter(|&&t| t == color).count();
        let free = |die: &u8| !view.dice_taken.contains(die) && !view.dice_set.contains(die);
        Mana {
            owned: BasicColor::ALL.map(|color| {
                let tokens = tokens(ManaColor::Basic(color)) as u32;
                tokens + u32::from(view.inventory.crystals(color))
            }),
            gold: tokens(ManaColor::Gold),
            dice: if view.source_dice_forbidden {
                0
            } else {
                view.dice_limit.saturating_sub(view.dice_taken.len())
            },
            source: (0u8..)
                .zip(&view.source)
                .filter(|(die, _)| free(die))
                .map(|(_, &face)| face)
                .collect(),
        }
    }

    /// Prend un mana de `color` : un dé de cette couleur, sinon un cristal ou un jeton, sinon de
    /// l'or, le jour seulement. Faux s'il n'y en a plus.
    fn spend(&mut self, color: BasicColor, time: TimeOfDay) -> bool {
        let day = time == TimeOfDay::Day;
        if self.take_die(ManaColor::Basic(color)) {
            return true;
        }
        let owned = &mut self.owned[color as usize];
        if *owned > 0 {
            *owned -= 1;
            return true;
        }
        if day && self.take_die(ManaColor::Gold) {
            return true;
        }
        if day && self.gold > 0 {
            self.gold -= 1;
            return true;
        }
        false
    }

    fn take_die(&mut self, face: ManaColor) -> bool {
        if self.dice == 0 {
            return false;
        }
        let Some(die) = self.source.iter().position(|&other| other == face) else {
            return false;
        };
        self.source.swap_remove(die);
        self.dice -= 1;
        true
    }
}

impl Powerable {
    /// Un sort demande un mana dès son effet de base ; une Blessure ne donne rien.
    fn of_card(deed: DeedCard) -> Powerable {
        if deed.is_wound() {
            return Powerable::default();
        }
        let sideways = Powers::sideways();
        let Some(definition) = deed.definition() else {
            return Powerable {
                color: None,
                free: sideways,
                powered: sideways,
            };
        };
        let effects = |effect: BasicEffect| {
            Powers::of_effects((0..=u8::MAX).map_while(move |option| effect.option(option)))
        };
        let basic = effects(definition.basic).best(sideways);
        let (free, powered) = if matches!(deed, DeedCard::Spell(_)) {
            (sideways, basic)
        } else {
            (basic, effects(definition.strong).best(basic))
        };
        Powerable {
            color: Some(definition.color),
            free,
            powered,
        }
    }

    /// Une unité : ses capacités gratuites, et toutes celles qu'un seul mana permet.
    fn of_unit(card: UnitCard) -> Powerable {
        let abilities = &card.unit.definition().abilities;
        let color = abilities.iter().find_map(|ability| match ability.mana {
            Some(ManaColor::Basic(color)) => Some(color),
            _ => None,
        });
        let powers = |mana: &[Option<ManaColor>]| {
            Powers::of_effects(
                abilities
                    .iter()
                    .filter(|ability| mana.contains(&ability.mana))
                    .flat_map(|ability| ability.options())
                    .filter(|option| option.extra_mana.is_empty())
                    .map(|option| option.effect),
            )
        };
        Powerable {
            color,
            free: powers(&[None]),
            powered: powers(&[None, color.map(ManaColor::Basic)]),
        }
    }

    /// Ses valeurs sans mana, et ce que le mana leur ajoute.
    pub(super) fn sources(&self, resisted: [bool; 4]) -> (Source, Source) {
        let free = Source::new(&self.free, resisted);
        let gain = Source::new(&self.powered, resisted).plus(free, -1.0);
        (free, gain)
    }
}

impl Powers {
    fn of_effect(effect: Effect) -> Powers {
        let mut powers = Powers::default();
        match effect.resolved() {
            Effect::Attack {
                amount,
                element,
                kind,
            } => {
                let (amount, element) = (f64::from(amount), element as usize);
                powers.attack[element] = amount;
                if kind != AttackKind::Melee {
                    powers.ranged[element] = amount;
                }
                if kind == AttackKind::Siege {
                    powers.siege[element] = amount;
                }
            }
            Effect::Block { amount, element }
            | Effect::BlockPerEnemy {
                amount, element, ..
            } => {
                powers.block[element as usize] = f64::from(amount);
            }
            Effect::IceBlockPerAbility(amount) => {
                powers.block[Element::Ice as usize] = f64::from(amount);
            }
            Effect::SwiftBlock(amount) => {
                powers.block[Element::Physical as usize] = f64::from(amount);
            }
            _ => {}
        }
        powers
    }

    /// Jouée de côté : 1 d'attaque ou de parade physique, jamais à distance (MKUE p. 9, 3.b).
    fn sideways() -> Powers {
        let mut powers = Powers::default();
        powers.attack[Element::Physical as usize] = 1.0;
        powers.block[Element::Physical as usize] = 1.0;
        powers
    }

    /// Le plus grand de chaque valeur : une seule option se jouera.
    fn best(self, other: Powers) -> Powers {
        let max = |a: ByElement, b: ByElement| std::array::from_fn(|i| a[i].max(b[i]));
        Powers {
            attack: max(self.attack, other.attack),
            ranged: max(self.ranged, other.ranged),
            siege: max(self.siege, other.siege),
            block: max(self.block, other.block),
        }
    }

    fn of_effects(effects: impl Iterator<Item = Effect>) -> Powers {
        effects
            .map(Powers::of_effect)
            .fold(Powers::default(), Powers::best)
    }
}

/// Ce que vaut une source contre un groupe d'ennemis, résistances et efficacité comprises.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Source {
    pub(super) attack: f64,
    pub(super) ranged: f64,
    pub(super) siege: f64,
    /// Contre une attaque de chaque élément.
    pub(super) block: ByElement,
}

impl Source {
    /// Les valeurs de `powers`, chaque élément de `resisted` divisé par deux en attaque.
    fn new(powers: &Powers, resisted: [bool; 4]) -> Source {
        let attack = |points: &ByElement| {
            points
                .iter()
                .zip(resisted)
                .map(|(&amount, resisted)| if resisted { amount / 2.0 } else { amount })
                .fold(0.0, f64::max)
        };
        Source {
            attack: attack(&powers.attack),
            ranged: attack(&powers.ranged),
            siege: attack(&powers.siege),
            block: Element::ALL.map(|incoming| {
                Element::ALL
                    .iter()
                    .map(|&element| {
                        let amount = powers.block[element as usize];
                        match block_efficiency(incoming, element) {
                            Efficiency::Full => amount,
                            Efficiency::Halved => amount / 2.0,
                        }
                    })
                    .fold(0.0, f64::max)
            }),
        }
    }

    /// `self + share × other`.
    fn plus(self, other: Source, share: f64) -> Source {
        Source {
            attack: self.attack + share * other.attack,
            ranged: self.ranged + share * other.ranged,
            siege: self.siege + share * other.siege,
            block: std::array::from_fn(|i| self.block[i] + share * other.block[i]),
        }
    }

    /// Ce que le mana ajoute à la meilleure attaque ou à la meilleure parade.
    fn largest(&self) -> f64 {
        self.block.into_iter().fold(self.attack, f64::max)
    }
}

impl Resources {
    /// La main réelle, pour un combat de ce tour.
    pub fn real(view: &PlayerView) -> Resources {
        let hand: Vec<DeedCard> = view.hand.iter().map(|card| card.card()).collect();
        Resources::of(view, &hand, Supply::Real(Mana::of(view)), &[])
    }

    /// Les ressources réelles possibles une fois payés `cost` points de déplacement, 2 au plus
    /// (MKUE p. 4 et p. 7, 3) : sans les cartes ou l'unité dépensées par une source qui y suffit
    /// seule, ou par deux sources d'un point (issue #408).
    pub(super) fn after_moving(view: &PlayerView, cost: u32) -> Vec<Resources> {
        let hand: Vec<DeedCard> = view.hand.iter().map(|card| card.card()).collect();
        let without = |spent: &[Spent]| {
            let kept = hand.iter().enumerate();
            let kept: Vec<DeedCard> = kept
                .filter(|(index, _)| !spent.contains(&Spent::Card(*index)))
                .map(|(_, &card)| card)
                .collect();
            Resources::of(view, &kept, Supply::Real(Mana::of(view)), spent)
        };
        if cost == 0 {
            return vec![without(&[])];
        }
        let sources = move_sources(view, &hand);
        let (alone, partial): (Vec<_>, Vec<_>) =
            sources.into_iter().partition(|&(points, _)| points >= cost);
        // `partial` n'a que des sources d'un point, et `cost` vaut alors 2 : toute paire suffit.
        let one = alone.iter().map(|&(_, spent)| without(&[spent]));
        let two = partial
            .iter()
            .enumerate()
            .flat_map(|(rank, &(_, a))| partial[rank + 1..].iter().map(move |&(_, b)| [a, b]));
        one.chain(two.map(|pair| without(&pair))).collect()
    }

    /// La main type d'un tour à venir : `hand_limit` fois la carte moyenne de la main et de la
    /// pioche ; pioche vide, de toutes ses cartes (la manche suivante). Un dé de la Source : les
    /// jetons de ce tour auront disparu.
    pub fn typical(view: &PlayerView) -> Resources {
        let cards = typical_cards(view);
        let supply = Supply::Typical {
            count: view.hand_limit.min(cards.len()),
            mana: 1.0 + f64::from(view.inventory.total()),
        };
        Resources::of(view, &cards, supply, &[])
    }

    /// Les unités de `spent` ne combattent pas.
    fn of(view: &PlayerView, cards: &[DeedCard], supply: Supply, spent: &[Spent]) -> Resources {
        let skills = ready_skills(view).map(|skill| {
            let options = skill.definition().options();
            let at = |time| Powers::of_effects(options.iter().map(|o| o.effect(time)));
            (at(TimeOfDay::Day), at(TimeOfDay::Night))
        });
        Resources {
            computed: RefCell::default(),
            cards: cards.iter().copied().map(Powerable::of_card).collect(),
            units: ready_units(view)
                .filter(|(index, _)| !spent.contains(&Spent::Unit(*index)))
                .map(|(_, card)| Powerable::of_unit(card))
                .collect(),
            supply,
            skills: skills.collect(),
        }
    }

    /// Les sources contre des ennemis attaqués ensemble, qui résistent à ces éléments (`resisted`).
    pub(super) fn sources(&self, resisted: [bool; 4], rules: FightRules) -> Rc<[Source]> {
        let key = (resisted, rules.units, rules.time);
        let mut computed = self.computed.borrow_mut();
        if let Some((_, sources)) = computed.iter().find(|(known, _)| *known == key) {
            return Rc::clone(sources);
        }
        let sources: Rc<[Source]> = self.compute(resisted, rules).into();
        computed.push((key, Rc::clone(&sources)));
        sources
    }

    /// Le mana va aux cartes, et aux unités de la main réelle, où il gagne le plus.
    fn compute(&self, resisted: [bool; 4], rules: FightRules) -> Vec<Source> {
        let units = if rules.units { &self.units[..] } else { &[] };
        let mut sources: Vec<Source> = match &self.supply {
            Supply::Real(mana) => {
                let mut mana = mana.clone();
                let mut all: Vec<(Option<BasicColor>, (Source, Source))> = self
                    .cards
                    .iter()
                    .chain(units)
                    .map(|one| (one.color, one.sources(resisted)))
                    .collect();
                all.sort_by(|(_, (_, a)), (_, (_, b))| b.largest().total_cmp(&a.largest()));
                all.into_iter()
                    .map(|(color, (free, gain))| {
                        let powered = gain.largest() > 0.0
                            && color.is_some_and(|color| mana.spend(color, rules.time));
                        if powered { free.plus(gain, 1.0) } else { free }
                    })
                    .collect()
            }
            &Supply::Typical { count, mana } => {
                let each = 1.0 / self.cards.len().max(1) as f64;
                let share = (mana / count.max(1) as f64).min(1.0);
                let average = self.cards.iter().fold(Source::default(), |sum, card| {
                    let (free, gain) = card.sources(resisted);
                    sum.plus(free, each).plus(gain, each * share)
                });
                let units = units
                    .iter()
                    .map(|unit| Source::new(&unit.powered, resisted));
                std::iter::repeat_n(average, count).chain(units).collect()
            }
        };
        sources.extend(self.skills.iter().map(|(day, night)| {
            let powers = match rules.time {
                TimeOfDay::Day => day,
                TimeOfDay::Night => night,
            };
            Source::new(powers, resisted)
        }));
        sources
    }
}

/// Ce qui peut donner des points de déplacement avant d'entrer, avec ce qu'il donne : cartes, effet
/// de base ou jouées de côté (MKUE p. 7, 3), unités et compétences prêtes (issue #408). Sans mana :
/// renforcer une carte ou Pouvoir universel est ignoré ; aucune unité n'en demande pour se déplacer.
fn move_sources(view: &PlayerView, hand: &[DeedCard]) -> Vec<(u32, Spent)> {
    let sideways: Vec<Skill> = ready_skills(view)
        .filter(|skill| skill.definition().effect == SkillEffect::Sideways)
        .collect();
    let cards = hand.iter().enumerate().map(|(index, &card)| {
        let boosted = sideways.iter().flat_map(|skill| {
            (0..skill.sideways_options())
                .filter_map(move |option| skill.sideways_value(option, card, None))
        });
        let plain = if card.is_wound() {
            0
        } else {
            moves(card).max(1)
        };
        let points = boosted.map(u32::from).fold(plain, u32::max);
        (points, Spent::Card(index))
    });
    let units = ready_units(view).map(|(index, card)| {
        let abilities = card.unit.definition().abilities.iter();
        let points = abilities
            .flat_map(|ability| ability.options())
            .map(|option| match option.effect.resolved() {
                Effect::Move(amount) => u32::from(amount),
                _ => 0,
            })
            .max();
        (points.unwrap_or(0), Spent::Unit(index))
    });
    let ready = ready_units(view).count() as u32;
    let skills = ready_skills(view).map(|skill| {
        let options = skill.definition().options().iter();
        let points = options
            .map(|option| match option.effect(view.time_of_day).resolved() {
                Effect::Move(amount) => u32::from(amount),
                // Plafonné à 3 : au-dessus de ce que coûte une entrée.
                Effect::MovePerUnit { .. } => ready,
                _ => 0,
            })
            .max();
        (points.unwrap_or(0), Spent::Skill)
    });
    cards
        .chain(units)
        .chain(skills)
        .filter(|&(points, _)| points > 0)
        .collect()
}

/// Les points de déplacement que l'effet de base d'une action donne à elle seule ; 0 si elle demande
/// une autre carte à défausser (Improvisation : deux cartes dépensées, comme deux cartes de côté).
fn moves(card: DeedCard) -> u32 {
    let Some(definition) = card
        .definition()
        .filter(|_| !matches!(card, DeedCard::Spell(_)))
        .filter(|definition| {
            matches!(
                definition.basic,
                BasicEffect::Options {
                    cost: Cost::None,
                    ..
                }
            )
        })
    else {
        return 0;
    };
    (0..=u8::MAX)
        .map_while(|option| definition.basic.option(option))
        .filter_map(|effect| match effect.resolved() {
            Effect::Move(amount) => Some(u32::from(amount)),
            Effect::MoveAndHeal { movement, .. } => Some(u32::from(movement)),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// Les éléments divisés par deux contre des ennemis de ces résistances, attaqués ensemble.
pub(super) fn resisted<'a>(
    resistances: impl Iterator<Item = &'a [Resistance]> + Clone,
) -> [bool; 4] {
    Element::ALL
        .map(|element| attack_efficiency(element, resistances.clone()) == Efficiency::Halved)
}

/// Les unités qui peuvent combattre, avec leur rang.
fn ready_units(view: &PlayerView) -> impl Iterator<Item = (usize, UnitCard)> + '_ {
    view.units
        .iter()
        .enumerate()
        .filter(|(_, unit)| unit.ready && !unit.is_wounded())
        .map(|(index, unit)| (index, unit.card))
}

fn ready_skills(view: &PlayerView) -> impl Iterator<Item = Skill> + '_ {
    view.skills
        .iter()
        .filter(|skill| skill.state == SkillState::Ready)
        .map(|skill| skill.skill)
}

/// Les cartes dont la main type est la moyenne.
fn typical_cards(view: &PlayerView) -> Vec<DeedCard> {
    let mut cards = view.hand.clone();
    if view.deck_size == 0 {
        cards.extend(&view.discard);
        cards.extend(view.play_area.iter().map(|played| played.card));
    } else {
        cards.extend(&view.deck_cards);
    }
    let mut cards: Vec<DeedCard> = cards.iter().map(|card| card.card()).collect();
    cards.sort_unstable();
    cards
}

impl Foe {
    /// Un ennemi ; s'il invoque, il attaque de `summoned`.
    pub fn new(enemy: Enemy, summoned: f64) -> Foe {
        let definition = enemy.definition();
        Foe {
            armor: f64::from(definition.armor),
            attack: attack_value(definition.attack).unwrap_or(summoned),
            element: definition.attack.element().unwrap_or(Element::Physical),
            abilities: definition.abilities.clone(),
            resistances: definition.resistances.clone(),
            fame: f64::from(definition.fame),
        }
    }

    /// Défenseur d'une cité, il en a le bonus (MKUE p. 10, *City Assaults* 1). La créature d'un
    /// Invocateur a une attaque physique : elle l'a aussi.
    pub(super) fn join_city(&mut self, city: BasicColor) {
        match (city, self.element) {
            (BasicColor::White, _) => self.armor += 1.0,
            (BasicColor::Blue, Element::Fire | Element::Ice) => self.attack += 2.0,
            (BasicColor::Blue, Element::ColdFire) => self.attack += 1.0,
            (BasicColor::Red, Element::Physical) => self.abilities.push(EnemyAbility::Brutal),
            (BasicColor::Green, Element::Physical) => self.abilities.push(EnemyAbility::Poison),
            _ => {}
        }
    }

    pub(super) fn has(&self, ability: EnemyAbility) -> bool {
        self.abilities.contains(&ability)
    }

    /// La parade qui l'arrête ; double contre Vif (MKUE p. 9, *Block Phase* 6.a).
    pub(super) fn block_needed(&self) -> f64 {
        if self.has(EnemyAbility::Swift) {
            2.0 * self.attack
        } else {
            self.attack
        }
    }

    /// Les Blessures que le héros prend en main s'il n'est pas paré : son attaque, double si Brutal, par
    /// tranche d'armure (MKUE p. 9, *Assign Damage* ; p. 24). Elles seules l'assomment (5.c).
    pub(super) fn wounds_to_hand(&self, armor: f64) -> f64 {
        let brutal = if self.has(EnemyAbility::Brutal) {
            2.0
        } else {
            1.0
        };
        (brutal * self.attack / armor.max(1.0) - EPSILON)
            .ceil()
            .max(0.0)
    }

    /// Toutes ses Blessures : Toxique en met autant dans la défausse.
    pub(super) fn wounds(&self, armor: f64) -> f64 {
        let wounds = self.wounds_to_hand(armor);
        if self.has(EnemyAbility::Poison) {
            2.0 * wounds
        } else {
            wounds
        }
    }
}

/// L'attaque imprimée ; `None` pour une invocation.
fn attack_value(attack: EnemyAttack) -> Option<f64> {
    match attack {
        EnemyAttack::Physical(value)
        | EnemyAttack::Fire(value)
        | EnemyAttack::Ice(value)
        | EnemyAttack::ColdFire(value) => Some(f64::from(value)),
        EnemyAttack::Summon => None,
    }
}

/// Les jetons de `color` encore inconnus (D7), avec leur nombre : les définitions, moins les jetons
/// défaussés et ceux visibles sur le plateau de jeu.
fn unknown(view: &PlayerView, color: EnemyColor) -> Vec<(Enemy, usize)> {
    let seen = |enemy: Enemy| {
        view.enemy_discards
            .get(&color)
            .into_iter()
            .flatten()
            .chain(view.enemy_tokens.values().flatten())
            .filter(|token| token.enemy() == enemy)
            .count()
    };
    Enemy::ALL
        .into_iter()
        .filter(|enemy| enemy.definition().color == color)
        .map(|enemy| {
            let left = usize::from(enemy.definition().count).saturating_sub(seen(enemy));
            (enemy, left)
        })
        .filter(|&(_, left)| left > 0)
        .collect()
}

/// L'attaque moyenne d'une créature invoquée : un jeton marron encore inconnu.
pub(super) fn summoned_attack(view: &PlayerView) -> f64 {
    let brown = unknown(view, EnemyColor::Brown);
    let total: usize = brown.iter().map(|&(_, count)| count).sum();
    brown
        .iter()
        .filter_map(|&(enemy, count)| Some(attack_value(enemy.definition().attack)? * count as f64))
        .sum::<f64>()
        / total.max(1) as f64
}

/// Les groupes d'ennemis possibles et leur poids : `known`, plus un tirage sans remise par couleur
/// de `hidden`. Vide si une couleur n'a plus de jeton inconnu.
fn draws(view: &PlayerView, known: &[Enemy], hidden: &[EnemyColor]) -> Vec<(f64, Vec<Foe>)> {
    // Un groupe trié par tirage : les ordres d'une même paire se confondent.
    let mut groups: BTreeMap<Vec<Enemy>, f64> = BTreeMap::from([(Vec::new(), 1.0)]);
    for &color in hidden {
        let left = unknown(view, color);
        let mut next = BTreeMap::new();
        for (group, weight) in &groups {
            for &(enemy, count) in &left {
                let drawn = group.iter().filter(|&&other| other == enemy).count();
                if count > drawn {
                    let mut group = group.clone();
                    group.push(enemy);
                    group.sort_unstable();
                    *next.entry(group).or_insert(0.0) += weight * (count - drawn) as f64;
                }
            }
        }
        groups = next;
    }
    let summoned = summoned_attack(view);
    groups
        .into_iter()
        .map(|(group, weight)| {
            let foes = known.iter().copied().chain(group);
            (
                weight,
                foes.map(|enemy| Foe::new(enemy, summoned)).collect(),
            )
        })
        .collect()
}

/// Au-delà, les tirages d'une garnison cachée sont échantillonnés (A6).
const MAX_DRAWS: usize = 40;

/// Au plus `MAX_DRAWS` tirages de même poids, pris à intervalles réguliers des plus faibles aux plus
/// forts : une garnison de quatre jetons cachés en a des centaines, essayés avec chaque main.
fn sampled(mut draws: Vec<(f64, Vec<Foe>)>) -> Vec<(f64, Vec<Foe>)> {
    if draws.len() <= MAX_DRAWS {
        return draws;
    }
    let strength = |foes: &[Foe]| foes.iter().map(|foe| foe.armor + foe.attack).sum::<f64>();
    draws.sort_by(|(_, a), (_, b)| strength(a).total_cmp(&strength(b)));
    let total: f64 = draws.iter().map(|(weight, _)| weight).sum();
    let step = total / MAX_DRAWS as f64;
    let (mut passed, mut next) = (0.0, step / 2.0);
    let mut kept = Vec::with_capacity(MAX_DRAWS);
    for (weight, foes) in draws {
        passed += weight;
        // Un tirage plus lourd qu'un intervalle en représente plusieurs.
        let mut share = 0.0;
        while next < passed && next < total {
            share += 1.0;
            next += step;
        }
        if share > 0.0 {
            kept.push((share, foes));
        }
    }
    kept
}

/// Un combat à venir : ses ennemis connus, les couleurs des jetons encore cachés, ses règles et la
/// récompense du site.
#[derive(Clone, Debug)]
pub(super) struct Fight {
    pub known: Vec<Enemy>,
    pub hidden: Vec<EnemyColor>,
    pub rules: FightRules,
    pub reward: f64,
}

impl Fight {
    fn key(&self) -> FightKey {
        let reward = self.reward.to_bits();
        (self.known.clone(), self.hidden.clone(), self.rules, reward)
    }

    fn stakes(&self, view: &PlayerView, params: &AiParams) -> Stakes {
        Stakes {
            reward: self.reward,
            wound: params.note.expected_wound.abs(),
            armor: f64::from(view.armor),
            knockout: view.hand_limit as f64,
        }
    }
}

/// Ce dont dépend la main type.
#[derive(PartialEq, Eq, Hash)]
struct HandKey {
    cards: Vec<DeedCard>,
    limit: usize,
    crystals: u32,
    armor: u8,
    units: Vec<UnitCard>,
    skills: Vec<Skill>,
}

impl HandKey {
    fn of(view: &PlayerView) -> HandKey {
        HandKey {
            cards: typical_cards(view),
            limit: view.hand_limit,
            crystals: view.inventory.total(),
            armor: view.armor,
            units: ready_units(view).map(|(_, card)| card).collect(),
            skills: ready_skills(view).collect(),
        }
    }
}

/// Un combat : ennemis connus, couleurs des jetons cachés, règles, récompense (ses bits).
type FightKey = (Vec<Enemy>, Vec<EnemyColor>, FightRules, u64);

type Encounters = Rc<Vec<(f64, Encounter)>>;

/// Les issues déjà estimées pendant un choix (A6). Les jetons inconnus n'y changent pas : en
/// révéler un est une frontière, et un ennemi vaincu passe du plateau de jeu à la défausse.
#[derive(Default)]
pub(super) struct OutlookMemo {
    /// Avec l'armure du héros (ses bits), dont dépendent les plans d'assaut ; sa limite de main aussi, mais
    /// elle ne change pas pendant un choix.
    encounters: RefCell<HashMap<(FightKey, u64), Encounters>>,
    typical: RefCell<HashMap<HandKey, HashMap<FightKey, f64>>>,
}

impl OutlookMemo {
    fn encounters(&self, view: &PlayerView, fight: &Fight, stakes: &Stakes) -> Encounters {
        let mut known = self.encounters.borrow_mut();
        let entry = known.entry((fight.key(), stakes.armor.to_bits()));
        Rc::clone(entry.or_insert_with(|| {
            let draws = sampled(draws(view, &fight.known, &fight.hidden));
            Rc::new(encounters(draws, fight.rules, stakes))
        }))
    }

    /// L'issue de `fight` avec ces ressources.
    pub(super) fn value(
        &self,
        view: &PlayerView,
        fight: &Fight,
        params: &AiParams,
        resources: &Resources,
    ) -> f64 {
        let stakes = fight.stakes(view, params);
        let encounters = self.encounters(view, fight, &stakes);
        average(resources, &encounters, fight.rules, &stakes).value
    }

    /// La valeur d'un combat de ce tour, avec la main réelle.
    pub(super) fn real(&self, view: &PlayerView, fight: &Fight, params: &AiParams) -> f64 {
        self.value(view, fight, params, &Resources::real(view))
    }

    /// La valeur de chaque combat avec la main type.
    pub(super) fn typical(
        &self,
        view: &PlayerView,
        fights: &[&Fight],
        params: &AiParams,
    ) -> Vec<f64> {
        let mut hands = self.typical.borrow_mut();
        let known = hands.entry(HandKey::of(view)).or_default();
        let mut resources = None;
        fights
            .iter()
            .map(|fight| {
                *known.entry(fight.key()).or_insert_with(|| {
                    let resources = resources.get_or_insert_with(|| Resources::typical(view));
                    self.value(view, fight, params, resources)
                })
            })
            .collect()
    }
}

/// Un tirage possible des ennemis, prêt à être combattu.
#[derive(Debug)]
struct Encounter {
    foes: Vec<Foe>,
    /// Dans une cité, ses plans d'assaut : ils ne dépendent pas de la main (A6).
    assaults: Vec<AssaultPlan>,
}

impl Encounter {
    fn new(mut foes: Vec<Foe>, rules: FightRules, stakes: &Stakes) -> Encounter {
        let Some(city) = rules.city else {
            return Encounter {
                foes,
                assaults: Vec::new(),
            };
        };
        for color in city.iter() {
            foes.iter_mut().for_each(|foe| foe.join_city(color));
        }
        Encounter {
            assaults: assault_plans(&foes, stakes),
            foes,
        }
    }

    fn outcome(&self, hand: &ReadyHand, stakes: &Stakes) -> Outlook {
        let rules = hand.rules;
        if rules.city.is_some() {
            return self
                .assaults
                .iter()
                .find(|plan| plan.is_feasible(hand, &self.foes))
                .map_or_else(Outlook::default, |plan| plan.outcome);
        }
        let resisted = resisted(self.foes.iter().map(|foe| foe.resistances.as_slice()));
        let sources = hand.resources.sources(resisted, rules);
        best_plan(&sources, &self.foes, rules, stakes)
    }
}

/// L'issue du combat contre les tirages possibles, chacun avec son poids : la moyenne des issues,
/// pas l'issue d'un ennemi moyen.
pub fn outlook(
    resources: &Resources,
    draws: &[(f64, Vec<Foe>)],
    rules: FightRules,
    stakes: &Stakes,
) -> Outlook {
    average(
        resources,
        &encounters(draws.to_vec(), rules, stakes),
        rules,
        stakes,
    )
}

fn encounters(
    draws: Vec<(f64, Vec<Foe>)>,
    rules: FightRules,
    stakes: &Stakes,
) -> Vec<(f64, Encounter)> {
    draws
        .into_iter()
        .map(|(weight, foes)| (weight, Encounter::new(foes, rules, stakes)))
        .collect()
}

fn average(
    resources: &Resources,
    draws: &[(f64, Encounter)],
    rules: FightRules,
    stakes: &Stakes,
) -> Outlook {
    let total: f64 = draws.iter().map(|(weight, _)| weight).sum();
    if total <= 0.0 {
        return Outlook::default();
    }
    let hand = ReadyHand::new(resources, rules);
    draws
        .iter()
        .fold(Outlook::default(), |sum, (weight, encounter)| {
            let outcome = encounter.outcome(&hand, stakes);
            let share = weight / total;
            Outlook {
                victory: sum.victory + share * outcome.victory,
                wounds: sum.wounds + share * outcome.wounds,
                value: sum.value + share * outcome.value,
            }
        })
}

/// Le meilleur plan en valeur : vaincre à distance, ou parer un ensemble d'ennemis puis attaquer.
fn best_plan(sources: &[Source], foes: &[Foe], rules: FightRules, stakes: &Stakes) -> Outlook {
    let armor: f64 = foes.iter().map(|foe| foe.armor).sum();
    let prize = stakes.reward + foes.iter().map(|foe| foe.fame).sum::<f64>();
    if ranged_total(sources, foes, rules) + EPSILON >= armor {
        return Outlook {
            victory: 1.0,
            wounds: 0.0,
            value: prize,
        };
    }
    let all = (1u32 << foes.len()) - 1;
    let sets: Vec<u32> = if foes.len() <= MAX_BLOCK_SETS {
        (0..=all).collect()
    } else {
        vec![0, all]
    };
    sets.into_iter()
        .filter_map(|blocked| {
            let attack = attack_after_blocks(sources, foes, blocked)?;
            let hits = |index: usize| blocked & (1 << index) == 0;
            let mut wounds = 0.0;
            let mut paralyzed = false;
            for (_, foe) in foes.iter().enumerate().filter(|&(index, _)| hits(index)) {
                let taken = foe.wounds(stakes.armor);
                wounds += taken;
                paralyzed |= taken > 0.0 && foe.has(EnemyAbility::Paralyze);
            }
            let won = !paralyzed && attack + EPSILON >= armor;
            if !won && rules.lasting && !paralyzed && foes.len() > 1 {
                // Un seul vaincu : sa Gloire, et une part de la récompense.
                let part = foes
                    .iter()
                    .filter(|foe| attack + EPSILON >= foe.armor)
                    .map(|foe| foe.fame + stakes.reward * partial_share())
                    .fold(0.0, f64::max);
                return Some(Outlook {
                    victory: 0.0,
                    wounds,
                    value: part - wounds * stakes.wound,
                });
            }
            Some(Outlook {
                victory: if won { 1.0 } else { 0.0 },
                wounds,
                value: if won { prize } else { 0.0 } - wounds * stakes.wound,
            })
        })
        .max_by(|a, b| a.value.total_cmp(&b.value))
        .unwrap_or_default()
}

/// Maquette #440 : `MINES_PART`, la part de la récompense pour un ennemi sur deux.
pub(super) fn partial_share() -> f64 {
    static SHARE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *SHARE.get_or_init(|| {
        std::env::var("MINES_PART")
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0.3)
    })
}

/// Les points de la phase d'attaque à distance : contre un fortifié, seulement de siège ; contre un
/// doublement fortifié, aucun (MKUE p. 9, 3.a).
fn ranged_total(sources: &[Source], foes: &[Foe], rules: FightRules) -> f64 {
    let walls = foes
        .iter()
        .map(|foe| u8::from(rules.fortified) + u8::from(foe.has(EnemyAbility::Fortified)))
        .max()
        .unwrap_or(0);
    match walls {
        0 => sources.iter().map(|source| source.ranged).sum(),
        1 => sources.iter().map(|source| source.siege).sum(),
        _ => 0.0,
    }
}

/// L'attaque des sources qui restent une fois parés les ennemis de `blocked` ; `None` si les
/// parades n'y suffisent pas.
pub(super) fn attack_after_blocks(sources: &[Source], foes: &[Foe], blocked: u32) -> Option<f64> {
    let mut left = sources.to_vec();
    for (index, foe) in foes.iter().enumerate() {
        if blocked & (1 << index) != 0 {
            let block = |source: &Source| source.block[foe.element as usize];
            spend(&mut left, foe.block_needed(), block)?;
        }
    }
    Some(left.iter().map(|source| source.attack).sum())
}

/// Retire de `left` de quoi réunir `needed` points : d'abord les sources qui en donnent plus
/// qu'elles n'attaquent. `None` si elles n'y suffisent pas.
pub(super) fn spend(
    left: &mut Vec<Source>,
    mut needed: f64,
    points: impl Fn(&Source) -> f64,
) -> Option<()> {
    // Les meilleures à la fin : `pop` les prend d'abord.
    left.sort_by(|a, b| {
        let relative = |source: &Source| points(source) - source.attack;
        relative(a)
            .total_cmp(&relative(b))
            .then(points(a).total_cmp(&points(b)))
    });
    let mut spared = Vec::new();
    while needed > EPSILON {
        let source = left.pop()?;
        if points(&source) > 0.0 {
            needed -= points(&source);
        } else {
            spared.push(source);
        }
    }
    left.extend(spared);
    Some(())
}
