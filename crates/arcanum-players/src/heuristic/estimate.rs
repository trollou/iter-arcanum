//! Spec #201, avenant 1 : ce que le héros peut espérer de sa manche, pour juger un but (combat,
//! recrutement). Une approximation : la plus grande valeur d'un effet de chaque carte, sans les
//! résistances des ennemis ni les capacités qui doublent une attaque ou une parade.

use arcanum_core::{AttackKind, CardId, Effect, PlayerView, SkillState};

/// Les forces estimées de la manche : attaque (toutes sortes), attaque de siège, parade,
/// Influence.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Strength {
    pub attack: f64,
    pub siege: f64,
    pub block: f64,
    pub influence: f64,
}

impl Strength {
    fn add(self, other: Strength, share: f64) -> Strength {
        Strength {
            attack: self.attack + share * other.attack,
            siege: self.siege + share * other.siege,
            block: self.block + share * other.block,
            influence: self.influence + share * other.influence,
        }
    }

    /// Le plus grand de chaque force, effet par effet : une seule option se joue à la fois.
    fn best(self, other: Strength) -> Strength {
        Strength {
            attack: self.attack.max(other.attack),
            siege: self.siege.max(other.siege),
            block: self.block.max(other.block),
            influence: self.influence.max(other.influence),
        }
    }
}

/// Les forces d'un effet.
fn of_effect(effect: Effect) -> Strength {
    let attack = |amount: u8, kind: AttackKind| Strength {
        attack: f64::from(amount),
        siege: if kind == AttackKind::Siege {
            f64::from(amount)
        } else {
            0.0
        },
        ..Strength::default()
    };
    let block = |amount: u8| Strength {
        block: f64::from(amount),
        ..Strength::default()
    };
    let influence = |amount: u8| Strength {
        influence: f64::from(amount),
        ..Strength::default()
    };
    match effect {
        Effect::Attack { amount, kind, .. } | Effect::AttackWithWound { amount, kind, .. } => {
            attack(amount, kind)
        }
        Effect::AttackPerEnemy { amount, .. } => attack(amount, AttackKind::Melee),
        Effect::Block { amount, .. }
        | Effect::BlockPerEnemy { amount, .. }
        | Effect::IceBlockPerAbility(amount)
        | Effect::SwiftBlock(amount) => block(amount),
        Effect::Influence(amount)
        | Effect::InfluenceReputation { amount, .. }
        | Effect::InfluenceInInteraction { amount, .. }
        | Effect::InfluenceAndFame { amount, .. } => influence(amount),
        _ => Strength::default(),
    }
}

/// Les forces d'une carte : le plus grand de ses effets, de base ou renforcés, et au moins 1
/// d'attaque, de parade et d'Influence, jouée de côté (MKUE p. 4). Rien pour une Blessure.
fn of_card(card: CardId) -> Strength {
    let deed = card.card();
    if deed.is_wound() {
        return Strength::default();
    }
    let sideways = Strength {
        attack: 1.0,
        siege: 0.0,
        block: 1.0,
        influence: 1.0,
    };
    let Some(definition) = deed.definition() else {
        return sideways;
    };
    [definition.basic, definition.strong]
        .into_iter()
        .flat_map(|effect| (0..=u8::MAX).map_while(move |option| effect.option(option)))
        .map(of_effect)
        .fold(sideways, Strength::best)
}

/// Les forces de la manche : la main, `deck_share` × la pioche, les points du tour, les unités
/// prêtes et les compétences prêtes.
pub(super) fn round_strength(view: &PlayerView, deck_share: f64) -> Strength {
    let cards = |cards: &[CardId]| {
        cards
            .iter()
            .map(|&card| of_card(card))
            .fold(Strength::default(), |sum, card| sum.add(card, 1.0))
    };
    let units = view
        .units
        .iter()
        .filter(|unit| unit.ready && !unit.is_wounded())
        .map(|unit| {
            unit.card
                .unit
                .definition()
                .abilities
                .iter()
                .flat_map(|ability| ability.options())
                .map(|option| of_effect(option.effect))
                .fold(Strength::default(), Strength::best)
        });
    let skills = view
        .skills
        .iter()
        .filter(|skill| skill.state == SkillState::Ready)
        .map(|skill| {
            skill
                .skill
                .definition()
                .options()
                .iter()
                .map(|option| of_effect(option.effect(view.time_of_day)))
                .fold(Strength::default(), Strength::best)
        });
    let turn = Strength {
        influence: f64::from(view.influence_points.max(0)),
        ..Strength::default()
    };
    units
        .chain(skills)
        .fold(cards(&view.hand).add(turn, 1.0), |sum, more| {
            sum.add(more, 1.0)
        })
        .add(cards(&view.deck_cards), deck_share)
}
