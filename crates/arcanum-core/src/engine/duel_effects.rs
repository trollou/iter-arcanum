//! Spec #228 : ce que font aux unités de l'autre joueur, dans un combat entre joueurs, les cartes,
//! unités, compétences et bannières qui visent un ennemi (MKUE p. 13, *Special Combat Effects*).
//! Une seule description par action, pour les actions légales (`legal/duel.rs`) et pour les
//! événements (`decide/duel.rs`).

use super::*;
use crate::{Duel, DuelPhase, DuelStep, DuelUnitChange, Resistance};

/// Comment l'action choisit ses unités.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    /// Aucune : l'effet touche toutes les unités, ou rien.
    Nothing,
    /// Une unité.
    One,
    /// Une à `n` unités (Bannière de peur renforcée).
    UpTo(usize),
    /// Une gratuite, les suivantes pour du Mouvement (Ailes de la nuit, spec 057).
    Wings,
}

/// Parmi quelles unités de l'autre joueur, non blessées.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pool {
    Any,
    /// Celles qui ont contribué à l'attaque en cours, non annulées (p. 13, 2.e et 4).
    Contributing,
    /// Avec au moins une résistance (Botte secrète ; Compendium, *Resistance Break* S2).
    Resistant,
}

/// Un changement posé sur une unité.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Kind(EnemyModifierKind),
    /// Tremblement de terre : selon que l'unité est fortifiée (D1).
    ByFortification {
        plain: EnemyModifierKind,
        fortified: EnemyModifierKind,
    },
    /// Botte secrète : −1 par résistance.
    ResistanceBreak,
}

/// Ce que fait une action aux unités de l'autre joueur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct UnitEffect {
    pub(super) source: ModifierSource,
    /// La couleur de l'effet : rouge et bleu ne touchent pas les résistants (p. 13, 2.a, 2.b).
    pub(super) color: Option<BasicColor>,
    pub(super) pick: Pick,
    pub(super) pool: Pool,
    /// Seulement une unité non fortifiée (Illusionnistes ; D1).
    pub(super) unfortified: bool,
    /// Sans unité à viser, l'action se joue pour ses points (parade, p. 13, 2.e).
    pub(super) optional: bool,
    pub(super) on_picked: Vec<Change>,
    /// Les unités choisies n'attaquent pas : leur contribution est retirée (p. 13, 4).
    pub(super) cancel: bool,
    /// Les unités choisies reçoivent une Blessure (p. 13, 2.c).
    pub(super) wound: bool,
    /// L'unité choisie est blessée si la parade réussit (Bouclier explosif, p. 13, 2.e).
    pub(super) mark: bool,
    /// Sur toutes les autres unités non blessées.
    pub(super) on_all: Vec<Change>,
    /// Les fortifications du site ignorées (Exposition de masse, D3).
    pub(super) lifts: bool,
    /// L'action apporte autre chose que l'effet sur les unités (points, autres modificateurs).
    pub(super) other_benefit: bool,
}

impl UnitEffect {
    fn new(source: ModifierSource, color: Option<BasicColor>) -> Self {
        UnitEffect {
            source,
            color,
            pick: Pick::Nothing,
            pool: Pool::Any,
            unfortified: false,
            optional: false,
            on_picked: Vec::new(),
            cancel: false,
            wound: false,
            mark: false,
            on_all: Vec::new(),
            lifts: false,
            other_benefit: false,
        }
    }

    /// Lit les modificateurs d'ennemi d'une option ; `card` : une carte (« l'ennemi » d'une
    /// parade est l'ennemi paré) plutôt qu'une capacité d'unité.
    fn read(&mut self, kinds: &[ModifierKind], card: bool) {
        for &kind in kinds {
            match kind {
                ModifierKind::OnTargetEnemy(kind)
                | ModifierKind::OnEnemy(kind)
                | ModifierKind::OnUnfortifiedEnemy(kind) => {
                    self.pick = Pick::One;
                    if kind == EnemyModifierKind::DoesNotAttack {
                        self.cancel = true;
                    } else {
                        self.on_picked.push(Change::Kind(kind));
                    }
                }
                ModifierKind::OnTargetEnemyByFortification { plain, fortified } => {
                    self.pick = Pick::One;
                    self.on_picked
                        .push(Change::ByFortification { plain, fortified });
                }
                ModifierKind::OnAllEnemies(kind) => {
                    self.lifts |= kind == EnemyModifierKind::LosesFortifications;
                    self.on_all.push(Change::Kind(kind));
                }
                ModifierKind::OnAllEnemiesByFortification { plain, fortified } => self
                    .on_all
                    .push(Change::ByFortification { plain, fortified }),
                ModifierKind::DestroyBlockedEnemy => {
                    self.pick = Pick::One;
                    self.mark = true;
                }
                ModifierKind::DeferredAttack { .. }
                | ModifierKind::FamePerEnemyDefeated
                | ModifierKind::IgnoreSiteFortifications => {}
                _ => self.other_benefit = true,
            }
        }
        // Bouclier de glace : « l'ennemi paré » (p. 13, 2.e).
        let on_blocked = kinds
            .iter()
            .any(|kind| matches!(kind, ModifierKind::OnEnemy(_)))
            && card;
        if self.cancel || self.mark || on_blocked {
            self.pool = Pool::Contributing;
        }
        self.unfortified = kinds
            .iter()
            .any(|kind| matches!(kind, ModifierKind::OnUnfortifiedEnemy(_)));
        if (self.mark || on_blocked) && !self.cancel {
            self.optional = true;
        }
        self.other_benefit |= kinds.contains(&ModifierKind::IgnoreSiteFortifications)
            || kinds.contains(&ModifierKind::DoublePhysicalAttacks);
    }

    fn read_effect(&mut self, effect: Effect) {
        match effect.resolved() {
            Effect::DestroyEnemy => {
                self.pick = Pick::One;
                self.wound = true;
            }
            Effect::DoesNotAttackPerMove => {
                self.pick = Pick::Wings;
                self.pool = Pool::Contributing;
                self.cancel = true;
            }
            Effect::CancelAttacks(count) => {
                self.pick = Pick::UpTo(usize::from(count));
                self.pool = Pool::Contributing;
                self.cancel = true;
            }
            Effect::ResistanceBreak => {
                self.pick = Pick::One;
                self.pool = Pool::Resistant;
                self.on_picked.push(Change::ResistanceBreak);
            }
            Effect::Nothing => {}
            other => self.other_benefit |= other.points().is_some_and(|points| points > 0),
        }
    }

    /// Vrai si l'action touche des unités.
    fn touches_units(&self) -> bool {
        self.pick != Pick::Nothing || !self.on_all.is_empty() || self.lifts
    }
}

/// Ce que fait `action` de `player` aux unités de l'autre ; `None` si rien.
pub(super) fn unit_effect(
    state: &GameState,
    player: PlayerId,
    action: &Action,
) -> Option<UnitEffect> {
    let effect = match action {
        Action::PlayCard { card, play } => {
            let source = ModifierSource::Card(*card);
            let color = card.card().definition().map(|definition| definition.color);
            let mut effect = UnitEffect::new(source, color);
            effect.read(card.modifiers(*play), true);
            effect.read_effect(card.effect(*play)?);
            effect
        }
        Action::ActivateUnit {
            unit,
            ability,
            option,
            ..
        } => {
            let definition = unit
                .unit
                .definition()
                .abilities
                .get(usize::from(*ability))?;
            let choice = definition.options().get(usize::from(*option))?;
            let color = match definition.mana {
                Some(ManaColor::Basic(color)) => Some(color),
                _ => None,
            };
            let mut effect = UnitEffect::new(ModifierSource::Unit(*unit), color);
            effect.read(&choice.modifiers, false);
            effect.read_effect(choice.effect);
            effect
        }
        Action::UseSkill {
            skill: Skill::ResistanceBreak,
            ..
        } => {
            let mut effect = UnitEffect::new(ModifierSource::Skill(Skill::ResistanceBreak), None);
            effect.read_effect(Effect::ResistanceBreak);
            effect
        }
        Action::UseBanner { unit, .. } if carries_fear(state, player, *unit) => {
            let mut effect = UnitEffect::new(ModifierSource::Unit(*unit), None);
            effect.pick = Pick::One;
            effect.pool = Pool::Contributing;
            effect.cancel = true;
            effect
        }
        _ => return None,
    };
    effect.touches_units().then_some(effect)
}

/// L'unité `unit` de `player` porte la Bannière de peur (spec 055).
pub(super) fn carries_fear(state: &GameState, player: PlayerId, unit: UnitCard) -> bool {
    state
        .player(player)
        .is_some_and(|p| crate::combat::carries(p, unit, Artifact::BannerOfFear))
}

/// Le moment de l'échange permet l'effet (MKUE p. 13, 2.c et 4 ; D2) : empêcher d'attaquer et
/// l'ennemi paré dans sa propre étape de parade ; détruire dans sa propre étape d'attaque en
/// mêlée ; les autres changements quand ils servent (spec 054, `enemy_kind_serves`).
pub(super) fn allowed_now(
    state: &GameState,
    player: PlayerId,
    duel: &Duel,
    effect: &UnitEffect,
) -> bool {
    let blocking = duel.step == DuelStep::Block && duel.blocker() == player;
    let attacking = duel.step == DuelStep::Attack && duel.attacker == player;
    if effect.pool == Pool::Contributing {
        return blocking;
    }
    if effect.wound && !(attacking && duel.phase == DuelPhase::Melee) {
        return false;
    }
    let Some(phase) = state.combat(player).map(|combat| combat.phase) else {
        return false;
    };
    effect
        .on_picked
        .iter()
        .chain(&effect.on_all)
        .all(|change| match *change {
            Change::Kind(kind) => crate::combat::enemy_kind_serves(kind, phase),
            Change::ByFortification { plain, .. } => crate::combat::enemy_kind_serves(plain, phase),
            Change::ResistanceBreak => true,
        })
}

/// Les unités non blessées de l'autre joueur que l'effet peut viser, dans l'ordre de sa zone.
pub(super) fn candidates(
    state: &GameState,
    player: PlayerId,
    duel: &Duel,
    effect: &UnitEffect,
) -> Vec<UnitCard> {
    let owner = duel.opponent(player);
    let Some(p) = state.player(owner) else {
        return Vec::new();
    };
    let units: Vec<UnitCard> = match effect.pool {
        Pool::Contributing => duel
            .contributions
            .iter()
            .filter(|contribution| !contribution.cancelled)
            .map(|contribution| contribution.unit)
            .collect(),
        _ if p.units_sit_out() => Vec::new(),
        _ => p
            .units
            .iter()
            .filter(|owned| owned.wounds == 0)
            .map(|owned| owned.card)
            .collect(),
    };
    units
        .into_iter()
        .filter(|&unit| affected_by(state, owner, unit, effect.color))
        .filter(|&unit| !effect.unfortified || !unit_fortified(state, duel, owner, unit))
        .filter(|&unit| match effect.pool {
            Pool::Resistant => !crate::duel::unit_resistances(state, owner, unit).is_empty(),
            Pool::Any | Pool::Contributing => true,
        })
        .collect()
}

/// MKUE p. 13, 2.a et 2.b : un effet rouge ne touche pas une unité résistante au Feu, bleu à la
/// Glace.
fn affected_by(
    state: &GameState,
    owner: PlayerId,
    unit: UnitCard,
    color: Option<BasicColor>,
) -> bool {
    let resistances = crate::duel::unit_resistances(state, owner, unit);
    match color {
        Some(BasicColor::Red) => !resistances.contains(&Resistance::Fire),
        Some(BasicColor::Blue) => !resistances.contains(&Resistance::Ice),
        _ => true,
    }
}

/// D1 (Compendium, *Combat* S10) : une unité du défenseur sur un site fortifié, tant que les
/// fortifications ne sont pas ignorées ni perdues par l'unité.
pub(super) fn unit_fortified(
    state: &GameState,
    duel: &Duel,
    owner: PlayerId,
    unit: UnitCard,
) -> bool {
    let ignored = duel.fortifications_lifted
        || state.player(duel.aggressor).is_some_and(|p| {
            p.modifiers
                .iter()
                .any(|modifier| modifier.kind == ModifierKind::IgnoreSiteFortifications)
        });
    owner == duel.defender
        && is_fortified_site(state, duel.hex)
        && !ignored
        && !crate::duel::unit_changes(state, owner, unit)
            .is_some_and(|changes| changes.fortification_lost)
}

/// Les événements de l'effet de `action` sur les unités `units` de l'autre joueur, et sur toutes
/// ses autres unités non blessées.
pub(super) fn unit_effect_events(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    units: &[UnitCard],
) -> Vec<Event> {
    let Some(duel) = state.duel.as_ref() else {
        return Vec::new();
    };
    let Some(effect) = unit_effect(state, player, action) else {
        return Vec::new();
    };
    let owner = duel.opponent(player);
    let mut events = Vec::new();
    let source = effect.source;
    for &unit in units {
        // MKUE p. 13, 4 : sa contribution retirée de l'attaque, par élément.
        if effect.cancel
            && let Some(contribution) = duel
                .contributions
                .iter()
                .find(|contribution| contribution.unit == unit && !contribution.cancelled)
        {
            events.push(Event::DuelContributionCancelled {
                player: owner,
                unit,
                points: contribution.points,
                source,
            });
        }
        for change in &effect.on_picked {
            events.extend(change_event(state, duel, owner, unit, *change, source));
        }
        if effect.mark {
            events.push(Event::DuelUnitMarked {
                player: owner,
                unit,
                source,
            });
        }
        if effect.wound {
            events.push(Event::DuelUnitAffected {
                player: owner,
                unit,
                change: DuelUnitChange::Wounded,
                source,
            });
            events.push(Event::UnitWounded {
                player: owner,
                unit,
                wounds: 1,
            });
        }
    }
    let others: Vec<UnitCard> = state
        .player(owner)
        .filter(|p| !p.units_sit_out())
        .map(|p| {
            p.units
                .iter()
                .filter(|owned| owned.wounds == 0 && !units.contains(&owned.card))
                .map(|owned| owned.card)
                .collect()
        })
        .unwrap_or_default();
    for unit in others {
        if !affected_by(state, owner, unit, effect.color) {
            continue;
        }
        for change in &effect.on_all {
            events.extend(change_event(state, duel, owner, unit, *change, source));
        }
    }
    if effect.lifts {
        events.push(Event::DuelFortificationsLifted { player });
    }
    events
}

/// L'événement d'un changement sur une unité ; aucun s'il ne change rien.
fn change_event(
    state: &GameState,
    duel: &Duel,
    owner: PlayerId,
    unit: UnitCard,
    change: Change,
    source: ModifierSource,
) -> Option<Event> {
    let kind = match change {
        Change::Kind(kind) => kind,
        Change::ByFortification { plain, fortified } => {
            if unit_fortified(state, duel, owner, unit) {
                fortified
            } else {
                plain
            }
        }
        Change::ResistanceBreak => {
            let count = crate::duel::unit_resistances(state, owner, unit).len();
            EnemyModifierKind::ArmorReduction {
                by: u8::try_from(count).unwrap_or(u8::MAX),
                min: 1,
            }
        }
    };
    let change = match kind {
        EnemyModifierKind::ArmorReduction { by: 0, .. } => return None,
        EnemyModifierKind::ArmorReduction { by, .. } => DuelUnitChange::ArmorReduced(by),
        EnemyModifierKind::LosesResistances => DuelUnitChange::ResistancesLost,
        EnemyModifierKind::LosesResistance(resistance) => {
            DuelUnitChange::ResistanceLost(resistance)
        }
        EnemyModifierKind::LosesFortifications => DuelUnitChange::FortificationLost,
        EnemyModifierKind::DoesNotAttack => return None,
    };
    Some(Event::DuelUnitAffected {
        player: owner,
        unit,
        change,
        source,
    })
}
