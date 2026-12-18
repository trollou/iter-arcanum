//! Spec #300 : regroupement des actions légales équivalentes pour les joueurs automatiques. Deux
//! actions de même forme canonique (exemplaires, dés de même face, listes sans ordre) ne font qu'un
//! choix ; des règles simples fixent la défausse de fin de tour et les dés posés, et écartent les
//! actions dominées. Le moteur n'en sait rien : l'humain garde toutes ses actions légales.

use std::cmp::Reverse;
use std::collections::HashMap;

use arcanum_core::{
    Action, ArtifactChoices, BasicColor, BoostTarget, CardId, CardPlay, CastTargets, DeedCard,
    DieSetting, Effect, ManaColor, ManaPayment, Picks, PlayerView, PolarSource, SkillMana,
    SkillTarget, TimeOfDay, UnitCard, WoundPile,
};

/// Un choix regroupé : des actions légales équivalentes, jouées par leur représentant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionGroup {
    /// L'indice, dans les actions légales, de l'action jouée pour ce choix.
    pub representative: usize,
    /// Les indices de toutes les actions réunies, représentant compris, en ordre croissant.
    pub members: Vec<usize>,
}

/// Les règles qui fixent un choix au lieu de le laisser chercher (D9) ; les équivalences exactes
/// et les dominances sûres ne se coupent pas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupingRules {
    /// Règle de défausse de fin de tour (D3, D4).
    pub end_turn_discard: bool,
    /// Règle des dés posés (D5).
    pub set_dice: bool,
}

impl GroupingRules {
    pub const ALL: GroupingRules = GroupingRules {
        end_turn_discard: true,
        set_dice: true,
    };
    pub const EXACT: GroupingRules = GroupingRules {
        end_turn_discard: false,
        set_dice: false,
    };
}

impl Default for GroupingRules {
    fn default() -> Self {
        Self::ALL
    }
}

/// Les choix regroupés d'une décision, toutes règles appliquées.
pub fn group_actions(view: &PlayerView, legal: &[Action]) -> Vec<ActionGroup> {
    group_actions_with(view, legal, &GroupingRules::ALL)
}

/// Les choix regroupés d'une décision avec ces règles, rangés dans l'ordre de leur représentant.
pub fn group_actions_with(
    view: &PlayerView,
    legal: &[Action],
    rules: &GroupingRules,
) -> Vec<ActionGroup> {
    let kept = kept_actions(view, legal, rules);
    let canon = Canon {
        source: &view.source,
        erase_set_dice: rules.set_dice,
    };
    let mut keys: HashMap<Action, usize> = HashMap::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    for (index, action) in legal.iter().enumerate().filter(|&(i, _)| kept[i]) {
        let slot = *keys.entry(canon.action(action)).or_insert_with(|| {
            members.push(Vec::new());
            members.len() - 1
        });
        members[slot].push(index);
    }
    let mut groups: Vec<ActionGroup> = members
        .into_iter()
        .map(|members| ActionGroup {
            representative: representative(view, legal, &members, rules),
            members,
        })
        .collect();
    groups.sort_by_key(|group| group.representative);
    groups
}

/// La forme canonique d'une action (D1) : exemplaires numérotés 0, dés par la première position de
/// leur face, listes sans ordre triées.
pub fn canonical_action(view: &PlayerView, action: &Action) -> Action {
    Canon {
        source: &view.source,
        erase_set_dice: false,
    }
    .action(action)
}

/// Le représentant d'un choix : le premier, sauf pour des dés posés réunis par couleurs (D5).
fn representative(
    view: &PlayerView,
    legal: &[Action],
    members: &[usize],
    rules: &GroupingRules,
) -> usize {
    let first = members[0];
    if !rules.set_dice || set_dice_of(&legal[first]).is_empty() {
        return first;
    }
    members
        .iter()
        .copied()
        .min_by_key(|&index| dice_score(view, &set_dice_of(&legal[index])))
        .unwrap_or(first)
}

/// D5 : les dés pris, du meilleur au moins bon : déjà de la couleur visée, puis inutilisables
/// autrement ce tour, puis de la face la plus nombreuse.
fn dice_score(view: &PlayerView, settings: &[DieSetting]) -> Vec<(u8, Reverse<usize>)> {
    let unusable = match view.combat_time_of_day {
        TimeOfDay::Day => ManaColor::Black,
        TimeOfDay::Night => ManaColor::Gold,
    };
    let mut score: Vec<(u8, Reverse<usize>)> = settings
        .iter()
        .map(|setting| match view.source.get(usize::from(setting.die)) {
            Some(&face) => {
                let tier = if face == ManaColor::Basic(setting.color) {
                    0
                } else if face == unusable {
                    1
                } else {
                    2
                };
                let count = view.source.iter().filter(|&&f| f == face).count();
                (tier, Reverse(count))
            }
            None => (3, Reverse(0)),
        })
        .collect();
    score.sort_unstable();
    score
}

/// Les dés mis sur une couleur par une action, carte imbriquée comprise.
fn set_dice_of(action: &Action) -> Vec<DieSetting> {
    let play = match action {
        Action::PlayCard { play, .. }
        | Action::PlayRepetition { play, .. }
        | Action::PlayCardOnUnit { play, .. } => *play,
        Action::OnDuelUnits { action, .. } => return set_dice_of(action),
        _ => return Vec::new(),
    };
    let (own, with) = match play {
        CardPlay::Strong { set_dice, with, .. } | CardPlay::Boosted { set_dice, with, .. } => {
            (set_dice, with)
        }
        CardPlay::Basic { with, .. } => ([None; 2], with),
        _ => return Vec::new(),
    };
    own.iter()
        .chain(with.iter().flat_map(|boost| boost.set_dice.iter()))
        .flatten()
        .copied()
        .collect()
}

/// La réécriture canonique (D1, D6). Avec `erase_set_dice`, les dés posés ne gardent que leur
/// couleur (règle des dés posés, D5).
struct Canon<'a> {
    source: &'a [ManaColor],
    erase_set_dice: bool,
}

fn card(card: CardId) -> CardId {
    CardId::new(card.card(), 0)
}

fn sorted_cards(cards: &[CardId]) -> Vec<CardId> {
    let mut cards: Vec<CardId> = cards.iter().copied().map(card).collect();
    cards.sort_unstable();
    cards
}

fn card_picks(picks: Picks<CardId>) -> Picks<CardId> {
    Picks::of(&picks.iter().map(card).collect::<Vec<_>>())
}

/// Un exemplaire d'unité de l'offre : deux exemplaires y sont identiques (revue de Mathieu).
fn offer_unit(unit: UnitCard) -> UnitCard {
    UnitCard { copy: 0, ..unit }
}

fn color_rank(color: BasicColor) -> usize {
    BasicColor::ALL
        .iter()
        .position(|&c| c == color)
        .unwrap_or(usize::MAX)
}

impl Canon<'_> {
    /// La première position d'un dé de même face ; une position hors de la Source reste (L3).
    fn die(&self, die: u8) -> u8 {
        let Some(face) = self.source.get(usize::from(die)) else {
            return die;
        };
        self.source
            .iter()
            .position(|f| f == face)
            .and_then(|first| u8::try_from(first).ok())
            .unwrap_or(die)
    }

    fn dice(&self, dice: &[u8]) -> Vec<u8> {
        let mut dice: Vec<u8> = dice.iter().map(|&die| self.die(die)).collect();
        dice.sort_unstable();
        dice
    }

    fn mana(&self, mana: ManaPayment) -> ManaPayment {
        match mana {
            ManaPayment::Die(die) => ManaPayment::Die(self.die(die)),
            ManaPayment::Invocation(c) => ManaPayment::Invocation(card(c)),
            ManaPayment::Polarized { from, source } => ManaPayment::Polarized {
                from,
                source: self.polar(source),
            },
            other => other,
        }
    }

    fn polar(&self, source: PolarSource) -> PolarSource {
        match source {
            PolarSource::Die(die) => PolarSource::Die(self.die(die)),
            PolarSource::Invocation(c) => PolarSource::Invocation(card(c)),
            other => other,
        }
    }

    fn settings(&self, settings: [Option<DieSetting>; 2]) -> [Option<DieSetting>; 2] {
        let mut list: Vec<DieSetting> = settings
            .iter()
            .flatten()
            .map(|setting| DieSetting {
                die: if self.erase_set_dice {
                    u8::MAX
                } else {
                    self.die(setting.die)
                },
                color: setting.color,
            })
            .collect();
        list.sort_unstable_by_key(|setting| (setting.die, color_rank(setting.color)));
        let mut out = [None; 2];
        for (slot, setting) in out.iter_mut().zip(list) {
            *slot = Some(setting);
        }
        out
    }

    fn boost(&self, boost: BoostTarget) -> BoostTarget {
        BoostTarget {
            card: card(boost.card),
            option: boost.option,
            discard: boost.discard.map(card),
            set_dice: self.settings(boost.set_dice),
        }
    }

    fn artifact(&self, choices: ArtifactChoices) -> ArtifactChoices {
        ArtifactChoices {
            discard: card_picks(choices.discard),
            gain: choices.gain.map(card),
            ..choices
        }
    }

    fn play(&self, play: CardPlay) -> CardPlay {
        match play {
            CardPlay::Basic {
                option,
                discard,
                mana,
                with,
                gain,
                die,
            } => CardPlay::Basic {
                option,
                discard: discard.map(card),
                mana: mana.map(|m| self.mana(m)),
                with: with.map(|b| self.boost(b)),
                gain: gain.map(card),
                die: die.map(|d| self.die(d)),
            },
            CardPlay::Sideways(sideways) => CardPlay::Sideways(sideways),
            CardPlay::SidewaysSkill {
                sideways,
                skill,
                option,
                mana,
            } => CardPlay::SidewaysSkill {
                sideways,
                skill,
                option,
                mana: mana.map(|m| SkillMana {
                    color: m.color,
                    payment: self.mana(m.payment),
                }),
            },
            CardPlay::Strong {
                option,
                discard,
                mana,
                set_dice,
                with,
                extra_mana,
                gain,
            } => CardPlay::Strong {
                option,
                discard: discard.map(card),
                mana: self.mana(mana),
                set_dice: self.settings(set_dice),
                with: with.map(|b| self.boost(b)),
                extra_mana: extra_mana.map(|m| self.mana(m)),
                gain: gain.map(card),
            },
            CardPlay::Boosted {
                option,
                discard,
                set_dice,
                with,
                extra_mana,
                gain,
            } => CardPlay::Boosted {
                option,
                discard: discard.map(card),
                set_dice: self.settings(set_dice),
                with: with.map(|b| self.boost(b)),
                extra_mana: extra_mana.map(|m| self.mana(m)),
                gain: gain.map(card),
            },
            CardPlay::Cast {
                option,
                mana,
                black,
                extra_mana,
                enemy,
                from_offer,
                targets,
            } => CardPlay::Cast {
                option,
                mana: self.mana(mana),
                black: black.map(|m| self.mana(m)),
                extra_mana: extra_mana.map(|m| self.mana(m)),
                enemy,
                from_offer,
                targets: CastTargets {
                    die: targets.die.map(|d| self.die(d)),
                    ..targets
                },
            },
            CardPlay::Artifact { option, choices } => CardPlay::Artifact {
                option,
                choices: self.artifact(choices),
            },
            CardPlay::ThrowAway { option, choices } => CardPlay::ThrowAway {
                option,
                choices: self.artifact(choices),
            },
        }
    }

    fn manas(&self, mana: &[ManaPayment]) -> Vec<ManaPayment> {
        mana.iter().map(|&m| self.mana(m)).collect()
    }

    /// Une variante qui n'a ni carte ni dé reste telle quelle : elle perd le regroupement, jamais
    /// l'exactitude.
    fn action(&self, action: &Action) -> Action {
        match action {
            Action::OnDuelUnits { action, units } => Action::OnDuelUnits {
                action: Box::new(self.action(action)),
                units: units.clone(),
            },
            Action::PlayCard { card: c, play } => Action::PlayCard {
                card: card(*c),
                play: self.play(*play),
            },
            Action::EndTurn {
                discard,
                reclaim,
                glade,
                steady_tempo,
            } => Action::EndTurn {
                discard: sorted_cards(discard),
                reclaim: reclaim.map(card),
                glade: *glade,
                steady_tempo: *steady_tempo,
            },
            Action::RethinkDiscard { cards } => Action::RethinkDiscard {
                cards: sorted_cards(cards),
            },
            Action::PrepareCard { card: c } => Action::PrepareCard { card: card(*c) },
            Action::StealDie { die } => Action::StealDie {
                die: self.die(*die),
            },
            Action::ManaSearch { dice } => Action::ManaSearch {
                dice: self.dice(dice),
            },
            Action::MidnightMeditation { cards } => Action::MidnightMeditation {
                cards: sorted_cards(cards),
            },
            Action::GainAdvancedAction { card: c } => Action::GainAdvancedAction { card: card(*c) },
            Action::UseSkill {
                skill,
                option,
                unit,
                target,
            } => Action::UseSkill {
                skill: *skill,
                option: *option,
                unit: *unit,
                target: target.map(|target| match target {
                    SkillTarget::Die(die) => SkillTarget::Die(self.die(die)),
                    other => other,
                }),
            },
            Action::RecruitUnit {
                unit,
                disband,
                bonds,
            } => Action::RecruitUnit {
                unit: offer_unit(*unit),
                disband: *disband,
                bonds: *bonds,
            },
            Action::ActivateUnit {
                unit,
                ability,
                option,
                mana,
                target,
                enemy,
                leadership,
            } => Action::ActivateUnit {
                unit: *unit,
                ability: *ability,
                option: *option,
                mana: self.manas(mana),
                target: *target,
                enemy: *enemy,
                leadership: *leadership,
            },
            Action::PlayRepetition { play, unit } => Action::PlayRepetition {
                play: self.play(*play),
                unit: *unit,
            },
            Action::PlayCardOnUnit {
                card: c,
                play,
                target,
            } => Action::PlayCardOnUnit {
                card: card(*c),
                play: self.play(*play),
                target: *target,
            },
            Action::BuyAdvancedAction { card: c } => Action::BuyAdvancedAction { card: card(*c) },
            Action::BuySpell { card: c, mana } => Action::BuySpell {
                card: card(*c),
                mana: self.mana(*mana),
            },
            Action::TakeArtifact { card: c } => Action::TakeArtifact { card: card(*c) },
            Action::TakeSpell { card: c } => Action::TakeSpell { card: card(*c) },
            Action::PayAltarTribute { mana } => Action::PayAltarTribute {
                mana: self.manas(mana),
            },
            Action::AssignBanner { card: c, unit } => Action::AssignBanner {
                card: card(*c),
                unit: *unit,
            },
            Action::ReclaimBanners { banners } => Action::ReclaimBanners {
                banners: banners.iter().copied().map(card).collect(),
            },
            Action::TakeUnitReward { unit, disband } => Action::TakeUnitReward {
                unit: offer_unit(*unit),
                disband: *disband,
            },
            Action::PayForCrystal { color, mana } => Action::PayForCrystal {
                color: *color,
                mana: self.mana(*mana),
            },
            Action::PlaceOnDeck { top, order } => Action::PlaceOnDeck {
                top: *top,
                order: order.iter().copied().map(card).collect(),
            },
            Action::LearnAdvancedAction { card: c } => {
                Action::LearnAdvancedAction { card: card(*c) }
            }
            other => other.clone(),
        }
    }
}

// --- Actions écartées : règles du soin, de défausse, et actions dominées (D3, D8) ---

/// Vrai pour chaque action légale gardée par les règles.
fn kept_actions(view: &PlayerView, legal: &[Action], rules: &GroupingRules) -> Vec<bool> {
    let any = |f: fn(&Action) -> bool| legal.iter().any(f);
    let healing = any(|a| matches!(a, Action::SpendHealing { .. }));
    let free_unit = any(|a| matches!(a, Action::TakeUnitReward { disband: None, .. }));
    let assignable = any(|a| matches!(a, Action::AssignDuelDamage { .. }));
    let basics: Vec<(DeedCard, Effect)> = legal.iter().filter_map(plain_basic_effect).collect();
    let mut kept: Vec<bool> = legal
        .iter()
        .map(|action| {
            !(healing && loses_healing(action)
                || free_unit && matches!(action, Action::DeclineUnitReward)
                || assignable && matches!(action, Action::EndDuelDamage)
                || sideways_dominated(action, &basics))
        })
        .collect();
    if rules.end_turn_discard && !healing {
        apply_discard_rule(view, legal, &mut kept);
    }
    kept
}

/// Les points de soin disparaissent à la fin du tour et en entrant en combat (MKUE p. 11,
/// *Wounds and Healing* 1.c).
fn loses_healing(action: &Action) -> bool {
    matches!(
        action,
        Action::EndTurn { .. }
            | Action::Challenge { .. }
            | Action::StartCombat
            | Action::EnterAdventureSite
            | Action::BurnMonastery
            | Action::AttackPlayer { .. }
            | Action::ProposeCooperativeAssault { .. }
    )
}

/// L'effet d'une option de base jouée sans mana ni carte défaussée (D8, 1).
fn plain_basic_effect(action: &Action) -> Option<(DeedCard, Effect)> {
    let Action::PlayCard { card, play } = action else {
        return None;
    };
    let CardPlay::Basic {
        discard: None,
        mana: None,
        with: None,
        gain: None,
        die: None,
        ..
    } = play
    else {
        return None;
    };
    Some((card.card(), card.effect(*play)?))
}

/// D8, 1 : un jeu de côté sous une option de base légale de la même carte qui donne au moins
/// autant de la même sorte d'effet.
fn sideways_dominated(action: &Action, basics: &[(DeedCard, Effect)]) -> bool {
    let Action::PlayCard { card, play } = action else {
        return false;
    };
    if !matches!(play, CardPlay::Sideways(_) | CardPlay::SidewaysSkill { .. }) {
        return false;
    }
    let Some(side) = card.effect(*play) else {
        return false;
    };
    basics
        .iter()
        .any(|&(deed, basic)| deed == card.card() && dominates(basic, side))
}

fn dominates(basic: Effect, side: Effect) -> bool {
    match (basic, side) {
        (Effect::Move(a), Effect::Move(b)) | (Effect::Influence(a), Effect::Influence(b)) => a >= b,
        (
            Effect::Attack {
                amount: a,
                element: e,
                kind: k,
            },
            Effect::Attack {
                amount: b,
                element: f,
                kind: l,
            },
        ) => e == f && k == l && a >= b,
        (
            Effect::Block {
                amount: a,
                element: e,
            },
            Effect::Block {
                amount: b,
                element: f,
            },
        ) => e == f && a >= b,
        _ => false,
    }
}

/// D4 : une action de base, puis une action avancée, un sort, un artefact.
fn usefulness(card: DeedCard) -> u8 {
    match card {
        DeedCard::Basic(_) => 0,
        DeedCard::Advanced(_) => 1,
        DeedCard::Spell(_) => 2,
        DeedCard::Artifact(_) | DeedCard::Wound => 3,
    }
}

/// La carte non-Blessure la moins utile, la première de la main à égalité.
fn least_useful(hand: &[DeedCard]) -> Option<DeedCard> {
    hand.iter()
        .copied()
        .filter(|card| !card.is_wound())
        .min_by_key(|&card| usefulness(card))
}

fn glade_rank(glade: Option<WoundPile>) -> u8 {
    match glade {
        Some(WoundPile::Hand) => 0,
        Some(WoundPile::DiscardPile) => 1,
        None => 2,
    }
}

/// Une fin de tour vue par la règle : défausse (multiensemble), reprise, clairière, Temporisation.
struct TurnEnd {
    index: usize,
    discard: Vec<DeedCard>,
    reclaim: Option<DeedCard>,
    glade: Option<WoundPile>,
    steady_tempo: bool,
}

fn turn_end(index: usize, action: &Action) -> Option<TurnEnd> {
    let Action::EndTurn {
        discard,
        reclaim,
        glade,
        steady_tempo,
    } = action
    else {
        return None;
    };
    let mut discard: Vec<DeedCard> = discard.iter().map(|c| c.card()).collect();
    discard.sort_unstable();
    Some(TurnEnd {
        index,
        discard,
        reclaim: reclaim.map(|c| c.card()),
        glade: *glade,
        steady_tempo: *steady_tempo,
    })
}

/// Les défausses que la règle garde pour cette main (sans la carte reprise) : la fin ordinaire,
/// le repos standard et le repos prolongé (MKUE p. 6, 5.a et 7.a ; p. 11, 7.a).
fn discard_candidates(hand: &[DeedCard], empty_allowed: bool) -> Vec<Vec<DeedCard>> {
    let least = least_useful(hand);
    let wounds = hand.iter().filter(|card| card.is_wound()).count();
    let mut candidates = Vec::new();
    if empty_allowed {
        candidates.push(Vec::new());
    } else if let Some(least) = least {
        candidates.push(vec![least]);
    }
    if wounds > 0 {
        if let Some(least) = least {
            let mut rest = vec![least];
            rest.extend(std::iter::repeat_n(DeedCard::Wound, wounds));
            rest.sort_unstable();
            candidates.push(rest);
        } else {
            candidates.push(vec![DeedCard::Wound]);
        }
    }
    candidates
}

/// D3 : parmi les fins de tour, ne garde que celles de la règle, pour chaque combinaison de
/// Temporisation et de reprise ; la Blessure de la clairière jetée si c'est permis. Repli : la
/// première fin légale.
fn apply_discard_rule(view: &PlayerView, legal: &[Action], kept: &mut [bool]) {
    let ends: Vec<TurnEnd> = legal
        .iter()
        .enumerate()
        .filter(|&(i, _)| kept[i])
        .filter_map(|(i, action)| turn_end(i, action))
        .collect();
    let Some(first) = ends.first().map(|end| end.index) else {
        return;
    };
    // L5 : après une retraite forcée, la main d'après, Blessures comprises.
    let hand: Vec<DeedCard> = view
        .after_withdrawal
        .as_deref()
        .map_or(&view.hand, |after| &after.hand)
        .iter()
        .map(|c| c.card())
        .collect();
    let rule_reclaim = if ends.iter().any(|end| end.reclaim == Some(DeedCard::Wound)) {
        Some(DeedCard::Wound)
    } else {
        least_useful(&hand)
    };
    let mut keep = vec![false; legal.len()];
    let mut buckets: Vec<(bool, Option<DeedCard>)> = Vec::new();
    for end in &ends {
        let bucket = (end.steady_tempo, end.reclaim);
        if (end.reclaim.is_none() || end.reclaim == rule_reclaim) && !buckets.contains(&bucket) {
            buckets.push(bucket);
        }
    }
    for (steady_tempo, reclaim) in buckets {
        let members: Vec<&TurnEnd> = ends
            .iter()
            .filter(|end| end.steady_tempo == steady_tempo && end.reclaim == reclaim)
            .collect();
        let mut rest_of_hand = hand.clone();
        if let Some(position) = reclaim.and_then(|r| rest_of_hand.iter().position(|&c| c == r)) {
            rest_of_hand.remove(position);
        }
        let empty_allowed = members.iter().any(|end| end.discard.is_empty());
        for candidate in discard_candidates(&rest_of_hand, empty_allowed) {
            let matching: Vec<&&TurnEnd> = members
                .iter()
                .filter(|end| end.discard == candidate)
                .collect();
            let Some(best) = matching.iter().map(|end| glade_rank(end.glade)).min() else {
                continue;
            };
            for end in matching {
                if glade_rank(end.glade) == best {
                    keep[end.index] = true;
                }
            }
        }
    }
    if !ends.iter().any(|end| keep[end.index]) {
        keep[first] = true;
    }
    for end in &ends {
        kept[end.index] = keep[end.index];
    }
}
