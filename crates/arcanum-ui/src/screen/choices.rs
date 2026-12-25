//! Fenêtres de choix (spec #20, spec #369) : la carte d'une récompense (spec 041, 043, 045), du
//! niveau pair, d'un effet « gagner » (spec 055, 056) ou de Préparation (spec 060). Un clic
//! encadre une carte, « Valider » la prend.

use arcanum_core::{CommonCard, Offer};

use super::*;

/// La fenêtre de choix qui s'ouvre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChoiceKind {
    Artifact,
    Spell,
    /// Niveau pair : compétence et action avancée ensemble.
    Level,
    AdvancedAction,
    Unit,
    Gain,
    Preparation,
}

/// Le choix de carte en attente, sans libellé : lu par l'écran, par les touches et par l'encadré
/// de la session, pour que les trois comptent les mêmes places.
pub(crate) struct OpenChoice {
    pub(crate) kind: ChoiceKind,
    /// Les cartes montrées, dans l'ordre, et ce que « Valider » jouerait pour chacune ; `None` :
    /// refusée pour l'instant.
    pub(crate) cards: Vec<(CommonCard, Option<Command>)>,
    /// Ce que « Valider » joue sans carte : la compétence seule, offre d'actions avancées vide.
    pub(crate) alone: Option<Command>,
}

impl OpenChoice {
    /// Ce que « Valider » jouerait pour la carte de cette place.
    pub(crate) fn command_of(&self, place: usize) -> Option<Command> {
        self.cards.get(place).and_then(|(_, command)| *command)
    }

    /// Ce que joue « Valider », la carte de cette place encadrée.
    pub(crate) fn validates(&self, framed: Option<usize>) -> Option<Command> {
        framed
            .and_then(|place| self.command_of(place))
            .or(self.alone)
    }

    /// Issue #377 : la place de l'unité de récompense pour laquelle on choisit qui renvoyer.
    pub(crate) fn disbanding_place(&self, mode: &ScreenMode) -> Option<usize> {
        let ScreenMode::Disbanding(unit) = *mode else {
            return None;
        };
        self.cards
            .iter()
            .position(|(_, command)| *command == Some(Command::ChooseDisband(unit)))
    }
}

/// La fenêtre de choix qui attend : l'artefact, le sort, le niveau pair, puis l'action avancée et
/// l'unité d'une récompense (MKUE p. 11, 5 et 6.b ; spec 045, C41), l'effet « gagner » et
/// Préparation.
fn choice_kind(
    view: &PlayerView,
    legal_actions: &[Action],
    mode: &ScreenMode,
) -> Option<ChoiceKind> {
    let kind = if !view.drawn_artifacts.is_empty() {
        ChoiceKind::Artifact
    } else if view.spell_choices > 0 {
        ChoiceKind::Spell
    } else if !view.skill_choice.is_empty()
        || (view.advanced_action_choices > 0 && super::offers::choosing_level(view).is_some())
    {
        ChoiceKind::Level
    } else if view.advanced_action_choices > 0 {
        ChoiceKind::AdvancedAction
    } else if view.unit_choices > 0 {
        ChoiceKind::Unit
    } else if super::gain::choosing_offer_card(mode, legal_actions) {
        ChoiceKind::Gain
    } else if !view.preparation_choice.is_empty() {
        ChoiceKind::Preparation
    } else {
        return None;
    };
    Some(kind)
}

/// Le choix de carte en attente, ses cartes et leurs commandes.
pub(crate) fn open_choice(
    view: &PlayerView,
    legal_actions: &[Action],
    mode: &ScreenMode,
) -> Option<OpenChoice> {
    let kind = choice_kind(view, legal_actions, mode)?;
    let play = |wanted: Action| {
        legal_actions
            .iter()
            .position(|action| *action == wanted)
            .map(Command::Play)
    };
    let advanced_actions = || {
        offer_of(view, Offer::AdvancedActions)
            .iter()
            .filter_map(|card| card.deed())
    };
    let deeds = |cards: Vec<(CardId, Option<Command>)>| {
        cards
            .into_iter()
            .map(|(card, command)| (CommonCard::Deed(card), command))
            .collect()
    };
    let cards: Vec<(CommonCard, Option<Command>)> = match kind {
        ChoiceKind::Artifact => deeds(
            view.drawn_artifacts
                .iter()
                .map(|&card| (card, play(Action::TakeArtifact { card })))
                .collect(),
        ),
        ChoiceKind::Spell => deeds(
            super::sites::offered_spells(view)
                .into_iter()
                .map(|card| (card, play(Action::TakeSpell { card })))
                .collect(),
        ),
        // Spec #20, C5 : la compétence encadrée se joue avec la carte ; déjà prise, la carte seule.
        ChoiceKind::Level if !view.skill_choice.is_empty() => {
            let allowed = super::skills::framed_skill(view, mode);
            deeds(
                advanced_actions()
                    .map(|card| {
                        let command = allowed
                            .filter(|(_, cards)| cards.contains(&card))
                            .map(|_| Command::TakeLevelReward(card));
                        (card, command)
                    })
                    .collect(),
            )
        }
        ChoiceKind::Level | ChoiceKind::AdvancedAction => deeds(
            advanced_actions()
                .map(|card| (card, play(Action::GainAdvancedAction { card })))
                .collect(),
        ),
        // Spec #20, C13 : les unités seulement, pas une action avancée de monastère.
        ChoiceKind::Unit => offer_of(view, Offer::Units)
            .iter()
            .filter_map(|&card| match card {
                CommonCard::Unit(unit) => Some((
                    card,
                    super::offers::unit_reward_command(unit, legal_actions),
                )),
                CommonCard::Deed(_) => None,
            })
            .collect(),
        // Seulement les cartes prenables des offres (spec #20, C14 à C16).
        ChoiceKind::Gain => deeds(
            [Offer::AdvancedActions, Offer::Spells, Offer::Units]
                .into_iter()
                .flat_map(|offer| offer_of(view, offer))
                .filter_map(|card| card.deed())
                .filter_map(|card| {
                    let command = super::gain::gain_take(card, view, legal_actions, mode)?;
                    Some((card, Some(command)))
                })
                .collect(),
        ),
        // Une carte par sorte (actions légales).
        ChoiceKind::Preparation => deeds(
            view.preparation_choice
                .iter()
                .filter_map(|&card| Some((card, Some(play(Action::PrepareCard { card })?))))
                .collect(),
        ),
    };
    let alone = match super::skills::framed_skill(view, mode) {
        Some(&(skill, _)) if kind == ChoiceKind::Level && cards.is_empty() => {
            play(Action::ChooseSkill { skill })
        }
        _ => None,
    };
    Some(OpenChoice { kind, cards, alone })
}

/// Les cartes du choix, aucune encadrée ; `refused` : l'infobulle d'une carte refusée.
pub(super) fn choice_cards(
    choice: &OpenChoice,
    refused: Option<&String>,
    catalog: &Catalog,
) -> Vec<ChoiceCard> {
    choice
        .cards
        .iter()
        .enumerate()
        .map(|(place, (card, command))| ChoiceCard {
            card: super::offers::common_card(*card, catalog),
            selected: false,
            select: command.map(|_| Command::SelectCard(place)),
            tooltip: refused.filter(|_| command.is_none()).cloned(),
        })
        .collect()
}

/// « Valider » (Entrée), grisé sans commande.
pub(super) fn validate_button(command: Option<Command>, catalog: &Catalog) -> PurchaseButton {
    PurchaseButton {
        primary: false,
        card: None,
        label: catalog.text("choice.validate"),
        command,
        tooltip: None,
        shortcut: shortcut_label(Shortcut::Confirm, catalog),
    }
}

/// La fenêtre de choix de ce genre, si c'est elle qui attend ; celle du niveau pair est à part
/// (`level_choice_window`).
pub(super) fn card_choice_window(
    choice: Option<&OpenChoice>,
    kind: ChoiceKind,
    legal_actions: &[Action],
    mode: &ScreenMode,
    catalog: &Catalog,
) -> Option<CardChoiceWindow> {
    let choice = choice.filter(|choice| choice.kind == kind)?;
    let title = match (kind, mode) {
        (ChoiceKind::Artifact, _) => catalog.text("reward.choose_artifact"),
        (ChoiceKind::Spell, _) => catalog.text("reward.choose_spell"),
        (ChoiceKind::AdvancedAction, _) => catalog.text("reward.choose_advanced_action"),
        (ChoiceKind::Unit, _) => catalog.text("reward.choose_unit"),
        (ChoiceKind::Preparation, _) => catalog.text("tactic.preparation_prompt"),
        (ChoiceKind::Gain, ScreenMode::ChoosingGain(gain)) => catalog.format(
            "gain_choice.title",
            &[("card", &card_name(gain.card, catalog))],
        ),
        (ChoiceKind::Gain | ChoiceKind::Level, _) => return None,
    };
    let close = match kind {
        // Sans jeton de commandement libre (spec 045, Q4).
        ChoiceKind::Unit => legal_actions
            .iter()
            .position(|action| *action == Action::DeclineUnitReward)
            .map(|index| Button {
                label: catalog.text("reward.decline_unit"),
                command: Command::Play(index),
                shortcut: None,
            }),
        ChoiceKind::Gain => Some(Button {
            label: catalog.text("discard_choice.cancel"),
            command: Command::CancelChoice,
            shortcut: shortcut_label(Shortcut::Cancel, catalog),
        }),
        _ => None,
    };
    let mut cards = choice_cards(choice, None, catalog);
    // Issue #377 : pendant le choix de l'unité à renvoyer, celle qu'on prend reste encadrée.
    let disbanding = choice.disbanding_place(mode);
    if let Some(card) = disbanding.and_then(|place| cards.get_mut(place)) {
        card.selected = true;
    }
    Some(CardChoiceWindow {
        title,
        cards,
        validate: disbanding
            .is_none()
            .then(|| validate_button(choice.alone, catalog)),
        prompt: disbanding.map(|_| super::units::disband_instruction(catalog)),
        close,
    })
}

fn offer_of(view: &PlayerView, offer: Offer) -> &[CommonCard] {
    view.offers.get(&offer).map_or(&[][..], Vec::as_slice)
}
