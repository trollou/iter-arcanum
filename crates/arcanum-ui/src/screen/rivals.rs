//! Effets contre les autres joueurs (spec #206) : ceux en place contre le joueur, la Blessure que
//! coûterait un mana, les réponses à un sort, ce que les autres lui ont fait.

use arcanum_core::{
    CenterSkillView, DeedCard, PlayerId, RivalSource, RivalStage, Skill, Spell, SufferedKind,
};

use super::*;

/// La section « Effets contre vous » (C58), sous les compétences du joueur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RivalEffects {
    pub title: String,
    pub lines: Vec<RivalEffectLine>,
}

/// « Source gelée de Max », ce que l'effet change pour le joueur, et le texte de la compétence ou
/// du sort en infobulle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RivalEffectLine {
    pub text: String,
    pub effect: String,
    pub tooltip: String,
}

/// La fenêtre de la victime (C61) ou du lanceur (C62).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RivalWindow {
    pub title: String,
    pub hands: Vec<ShownHandView>,
    /// Les cartes à défausser ou à voler, ou les unités à épuiser, chacune avec son bouton.
    pub cards: Vec<OfferCardView>,
    /// Les cristaux perdus à prendre.
    pub crystals: Vec<TokenButton>,
    /// « Aucun », ou « Fermer » quand il n'y a que des mains à voir ; rien pour la victime.
    pub decline: Option<Button>,
}

/// Une main montrée par Lecture d'esprit : la phrase, puis les cartes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownHandView {
    pub text: String,
    pub cards: Vec<OfferCardView>,
}

/// « Depuis votre dernier tour » (C63), une ligne par effet subi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SufferedNote {
    pub title: String,
    pub lines: Vec<String>,
}

/// Vrai dans une partie où les joueurs s'attaquent par leurs compétences et leurs sorts.
pub(super) fn with_interactions(view: &PlayerView) -> bool {
    view.scenario
        .is_some_and(|scenario| scenario.interactions())
}

/// La Source gelée d'un autre joueur est en place (C58).
pub(super) fn source_frozen(view: &PlayerView) -> bool {
    rival_skills(view).any(|center| center.skill == Skill::SourceFreeze)
}

/// Les compétences compétitives des autres joueurs, au centre.
fn rival_skills(view: &PlayerView) -> impl Iterator<Item = &CenterSkillView> {
    view.center_skills
        .iter()
        .filter(|center| center.owner != view.player && center.skill.definition().competitive)
}

// --- C58 : les effets en place ---

/// Les effets des autres en place contre le joueur, compétences puis Malédictions de mana.
pub(super) fn rival_effects(view: &PlayerView, catalog: &Catalog) -> Option<RivalEffects> {
    let of = |name: &str, owner: PlayerId| {
        catalog.format(
            "skill.center_of",
            &[
                ("skill", name),
                ("player", &display_name(view, owner, catalog)),
            ],
        )
    };
    let colored =
        |key: &str, color: ManaColor| catalog.format(key, &[("color", &mana_name(color, catalog))]);
    let skills = rival_skills(view).map(|center| RivalEffectLine {
        text: of(&catalog.text(&center.skill.label_key()), center.owner),
        effect: match (center.skill, center.color) {
            (Skill::SourceFreeze, _) => catalog.text("competition.freeze"),
            (Skill::PrayerOfWeather, _) => catalog.text("competition.weather"),
            (Skill::ManaExploit, Some(color)) => colored("competition.exploit", color),
            _ => String::new(),
        },
        tooltip: super::skills::skill_tooltip(center.skill, false, catalog),
    });
    let curse = CardId::new(DeedCard::Spell(Spell::ManaClaim), 0);
    let curses = view.curses.iter().map(|cursed| RivalEffectLine {
        text: of(&spell_name(curse, true, catalog), cursed.owner),
        effect: colored("competition.curse", ManaColor::Basic(cursed.color)),
        tooltip: super::text::full_effect_text(curse, true, catalog).unwrap_or_default(),
    });
    let lines: Vec<RivalEffectLine> = skills.chain(curses).collect();
    (!lines.is_empty()).then(|| RivalEffects {
        title: catalog.text("competition.against_title"),
        lines,
    })
}

// --- C59 : la Blessure d'un paiement ---

/// « 1 Blessure(s) » que coûterait un paiement de ces couleurs, une fois par couleur.
fn payment_wounds_text(
    view: &PlayerView,
    colors: impl IntoIterator<Item = ManaColor>,
    catalog: &Catalog,
) -> Option<String> {
    let mut distinct: Vec<ManaColor> = Vec::new();
    for color in colors {
        if !distinct.contains(&color) {
            distinct.push(color);
        }
    }
    let count: usize = view
        .payment_wounds
        .iter()
        .filter(|(color, _)| distinct.contains(color))
        .map(|(_, wounds)| wounds)
        .sum();
    (count > 0).then(|| {
        catalog.format(
            "competition.payment_wound",
            &[("count", &count.to_string())],
        )
    })
}

/// Le libellé d'un paiement, suivi de sa Blessure : « Dé bleu · 1 Blessure(s) ».
pub(super) fn with_payment_wounds(
    label: String,
    view: &PlayerView,
    colors: impl IntoIterator<Item = ManaColor>,
    catalog: &Catalog,
) -> String {
    match payment_wounds_text(view, colors, catalog) {
        Some(wounds) => format!("{label} · {wounds}"),
        None => label,
    }
}

/// La même Blessure en marque d'un bouton d'effet : « · 1 Blessure(s) ».
pub(super) fn payment_wounds_mark(
    view: &PlayerView,
    colors: impl IntoIterator<Item = ManaColor>,
    catalog: &Catalog,
) -> Option<String> {
    payment_wounds_text(view, colors, catalog).map(|wounds| format!("· {wounds}"))
}

/// Les marques d'un bouton d'effet, à la suite : « ÷2 · 1 Blessure(s) ».
pub(super) fn joined_marks(first: Option<String>, second: Option<String>) -> Option<String> {
    match (first, second) {
        (Some(first), Some(second)) => Some(format!("{first} {second}")),
        (first, second) => first.or(second),
    }
}

// --- C64 : le cristal de Source gelée ---

/// « Prenez d'abord le cristal de Source gelée. », tant qu'il peut être pris.
pub(super) fn frozen_crystal_reason(legal_actions: &[Action], catalog: &Catalog) -> Option<String> {
    legal_actions
        .iter()
        .any(|action| matches!(action, Action::TakeFrozenCrystal { .. }))
        .then(|| {
            catalog.format(
                "competition.freeze_first",
                &[("skill", &catalog.text(&Skill::SourceFreeze.label_key()))],
            )
        })
}

/// Un bouton par couleur que montre la Source, sur la ligne de Source gelée.
pub(super) fn frozen_crystal_buttons(
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Vec<EffectButton> {
    legal_actions
        .iter()
        .enumerate()
        .filter_map(|(index, action)| match action {
            Action::TakeFrozenCrystal { color } => {
                let label = catalog.format(
                    "competition.take_crystal",
                    &[("color", &color_name(*color, catalog))],
                );
                Some(EffectButton {
                    condition: None,
                    face: EffectFace::Crystal {
                        color: ManaColor::Basic(*color),
                        label: label.clone(),
                    },
                    mark: None,
                    color: None,
                    second_color: None,
                    command: Some(Command::Play(index)),
                    tooltip: label,
                })
            }
            _ => None,
        })
        .collect()
}

// --- C61, C62 : les réponses à un sort ---

/// « Lecture d'esprit de Léa : défaussez une carte », pour la victime qui répond.
pub(crate) fn discard_title(
    view: &PlayerView,
    player: PlayerId,
    catalog: &Catalog,
) -> Option<String> {
    let effect = view.rival_effect.as_ref()?;
    let discarding = matches!(effect.stage, RivalStage::Discards { .. });
    (discarding && effect.decider() == player).then(|| {
        catalog.format(
            "competition.discard_title",
            &[
                ("skill", &card_name(effect.spell, catalog)),
                ("player", &display_name(view, effect.caster, catalog)),
            ],
        )
    })
}

/// « Sam choisit une carte à défausser », pour les autres.
pub(super) fn rival_waiting(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    let effect = view.rival_effect.as_ref()?;
    let decider = effect.decider();
    (matches!(effect.stage, RivalStage::Discards { .. }) && decider != view.player).then(|| {
        catalog.format(
            "competition.waiting",
            &[("player", &display_name(view, decider, catalog))],
        )
    })
}

fn shown_hand_text(view: &PlayerView, player: PlayerId, catalog: &Catalog) -> String {
    catalog.format(
        "competition.hand_shown",
        &[("player", &display_name(view, player, catalog))],
    )
}

/// Les mains montrées à tous ce tour, en une ligne chacune (C62).
pub(super) fn shown_hand_lines(view: &PlayerView, catalog: &Catalog) -> Vec<String> {
    view.shown_hands
        .iter()
        .map(|hand| {
            let cards: Vec<String> = hand
                .cards
                .iter()
                .map(|&card| card_name(card, catalog))
                .collect();
            format!(
                "{} {}",
                shown_hand_text(view, hand.player, catalog),
                cards.join(", ")
            )
            .trim_end()
            .to_owned()
        })
        .collect()
}

/// La fenêtre de la victime, qui défausse (C61) ; celle du lanceur, qui vole, prend un cristal,
/// épuise une unité, ou lit les mains montrées (C62).
pub(super) fn rival_window(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<RivalWindow> {
    let hands = || -> Vec<ShownHandView> {
        view.shown_hands
            .iter()
            .filter(|hand| hand.by == view.player)
            .map(|hand| ShownHandView {
                text: shown_hand_text(view, hand.player, catalog),
                cards: hand
                    .cards
                    .iter()
                    .map(|&card| super::hand::window_card(card, catalog))
                    .collect(),
            })
            .collect()
    };
    let Some(effect) = &view.rival_effect else {
        let hands = hands();
        return (!hands.is_empty()).then(|| RivalWindow {
            title: catalog.text(Spell::MindRead.label_key()),
            hands,
            cards: Vec::new(),
            crystals: Vec::new(),
            decline: Some(Button {
                label: catalog.text("offers.close"),
                command: Command::CloseShownHands,
                shortcut: shortcut_label(Shortcut::Cancel, catalog),
            }),
        });
    };
    if effect.decider() != view.player {
        return None;
    }
    let (title, hands) = match &effect.stage {
        RivalStage::Discards { .. } => (discard_title(view, view.player, catalog)?, Vec::new()),
        RivalStage::Steal { .. } => (catalog.text("competition.steal_title"), hands()),
        RivalStage::LostCrystals { .. } => (catalog.text("competition.crystal_title"), Vec::new()),
        RivalStage::Units { opponents, .. } => (
            catalog.format(
                "competition.unit_title",
                &[(
                    "player",
                    &opponents
                        .first()
                        .map(|&player| display_name(view, player, catalog))
                        .unwrap_or_default(),
                )],
            ),
            Vec::new(),
        ),
    };
    let mut window = RivalWindow {
        title,
        hands,
        cards: Vec::new(),
        crystals: Vec::new(),
        decline: None,
    };
    for (index, action) in legal_actions.iter().enumerate() {
        let button = |key: &str| Button {
            label: catalog.text(key),
            command: Command::Play(index),
            shortcut: None,
        };
        match action {
            Action::DiscardForRival { card } => window.cards.push(OfferCardView {
                take: Some(button("discard_choice.pick")),
                ..super::hand::window_card(*card, catalog)
            }),
            Action::StealCard { from, card } => window.cards.push(OfferCardView {
                take: Some(button("offers.take")),
                mark: Some(display_name(view, *from, catalog)),
                ..super::hand::window_card(*card, catalog)
            }),
            Action::SpendRivalUnit { unit, .. } => window.cards.push(OfferCardView {
                take: Some(button("competition.unit_spend")),
                ..super::offers::unit_card(*unit, catalog)
            }),
            Action::TakeLostCrystal { color } => window.crystals.push(TokenButton {
                color: ManaColor::Basic(*color),
                label: color_name(*color, catalog),
                command: Command::Play(index),
                shortcut: None,
            }),
            Action::DeclineInteraction => window.decline = Some(button("competition.decline")),
            _ => {}
        }
    }
    Some(window)
}

// --- C63 : les effets subis ---

/// « Depuis votre dernier tour », une ligne par effet ; les Blessures d'une même source ensemble.
pub(crate) fn suffered_note(view: &PlayerView, catalog: &Catalog) -> Option<SufferedNote> {
    let source_name = |source: RivalSource| match source {
        RivalSource::Skill(skill) => catalog.text(&skill.label_key()),
        // Seul son effet renforcé blesse : « Malédiction de mana ».
        RivalSource::Card(card) => {
            let cursed = card.card() == DeedCard::Spell(Spell::ManaClaim);
            spell_name(card, cursed, catalog)
        }
    };
    let mut lines: Vec<String> = Vec::new();
    let mut wounded: Vec<(PlayerId, RivalSource)> = Vec::new();
    for effect in &view.suffered {
        let (key, detail) = match effect.kind {
            SufferedKind::Wound => {
                let author = (effect.by, effect.source);
                if wounded.contains(&author) {
                    continue;
                }
                wounded.push(author);
                let count = view
                    .suffered
                    .iter()
                    .filter(|other| {
                        other.kind == SufferedKind::Wound && (other.by, other.source) == author
                    })
                    .count();
                ("suffered.wound", ("count", count.to_string()))
            }
            SufferedKind::CrystalLost(color) => {
                ("suffered.crystal", ("color", color_name(color, catalog)))
            }
            SufferedKind::CardDiscarded(card) => {
                ("suffered.discard", ("card", card_name(card, catalog)))
            }
            SufferedKind::CardStolen(card) => {
                ("suffered.stolen", ("card", card_name(card, catalog)))
            }
            SufferedKind::UnitSpent(unit) => (
                "suffered.unit",
                ("unit", catalog.text(unit.unit.label_key())),
            ),
        };
        lines.push(catalog.format(
            key,
            &[
                ("player", &display_name(view, effect.by, catalog)),
                ("source", &source_name(effect.source)),
                (detail.0, &detail.1),
            ],
        ));
    }
    (!lines.is_empty()).then(|| SufferedNote {
        title: catalog.text("suffered.title"),
        lines,
    })
}
