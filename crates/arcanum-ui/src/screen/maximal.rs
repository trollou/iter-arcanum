//! Effet maximum (spec #6) : la fenêtre de répétition de l'Effet maximum en cours, un bouton par
//! répétition légale, et la ligne de la zone de jeu qui liste l'effet de chaque répétition.

use super::*;
use arcanum_core::Repetition;

/// La fenêtre, présente tant que la vue a un Effet maximum en cours (`PlayerView::maximal_effect`)
/// et qu'une répétition est légale : un choix en attente ouvert par une répétition (jetons de
/// Rituel de sang renforcé) passe avant, dans sa propre fenêtre.
pub(super) fn repetition_window(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<RepetitionWindow> {
    let maximal = view.maximal_effect.as_ref()?;
    let mut buttons: Vec<Button> = Vec::new();
    for (index, action) in legal_actions.iter().enumerate() {
        let Action::PlayRepetition { play, unit } = action else {
            continue;
        };
        let label = repetition_label(view, maximal.target, play, *unit, catalog);
        let label = with_payment_wounds(label, view, paid_color(maximal.target, play), catalog);
        // Deux paiements d'une même source (deux jetons) se lisent pareil : un seul bouton.
        if !buttons.iter().any(|button| button.label == label) {
            buttons.push(Button {
                label,
                command: Command::Play(index),
                shortcut: None,
            });
        }
    }
    if buttons.is_empty() {
        return None;
    }
    Some(RepetitionWindow {
        title: repetition_title(maximal, catalog),
        buttons,
    })
}

/// « Instinct : répétition 1 sur 2 ».
fn repetition_title(maximal: &arcanum_core::MaximalEffect, catalog: &Catalog) -> String {
    catalog.format(
        "maximal.title",
        &[
            ("card", &card_name(maximal.target, catalog)),
            ("current", &maximal.current().to_string()),
            ("total", &maximal.total.to_string()),
        ],
    )
}

/// Le bouton d'une répétition : l'effet de l'option, comme sur la carte en main, puis ses
/// compléments (« Mouvement 3 · Défausser Marche ») ; avec Concentration, `concentration.button`
/// avec la carte renforcée.
fn repetition_label(
    view: &PlayerView,
    target: CardId,
    play: &CardPlay,
    unit: Option<UnitCard>,
    catalog: &Catalog,
) -> String {
    let mut parts = Vec::new();
    match *play {
        CardPlay::Basic {
            option,
            discard,
            mana,
            gain,
            die,
            ..
        } => {
            parts.push(option_label(target, option, false, view, catalog));
            parts.extend(discard.map(|card| discard_label(target, false, card, catalog)));
            parts.extend(
                mana.map(|mana| option_payment(view, target, option, false, mana, catalog)),
            );
            parts.extend(gain.map(|card| card_name(card, catalog)));
            parts.extend(die.map(|die| die_label(view, die, catalog)));
        }
        CardPlay::Boosted {
            option,
            discard,
            set_dice,
            with,
            extra_mana,
            gain,
        } => {
            match with {
                Some(boosted) => {
                    let bonus = match option_effect_of(target, option, true) {
                        Some(Effect::Boost(bonus)) => bonus,
                        _ => 0,
                    };
                    let effect = option_effect_of(boosted.card, boosted.option, true)
                        .map(|effect| {
                            card_option_label(
                                boosted.card,
                                effect.with_bonus(bonus),
                                true,
                                Some(view),
                                catalog,
                            )
                        })
                        .unwrap_or_default();
                    parts.push(catalog.format(
                        "concentration.button",
                        &[
                            ("card", &card_name(boosted.card, catalog)),
                            ("effect", &effect),
                        ],
                    ));
                    parts.extend(
                        boosted
                            .discard
                            .map(|card| discard_label(boosted.card, true, card, catalog)),
                    );
                    parts.extend(setting_labels(&boosted.set_dice, catalog));
                }
                None => parts.push(option_label(target, option, true, view, catalog)),
            }
            parts.extend(discard.map(|card| discard_label(target, true, card, catalog)));
            parts.extend(setting_labels(&set_dice, catalog));
            parts.extend(
                extra_mana.map(|mana| option_payment(view, target, option, true, mana, catalog)),
            );
            parts.extend(gain.map(|card| card_name(card, catalog)));
        }
        _ => {}
    }
    parts.extend(unit.map(|unit| catalog.text(unit.unit.label_key())));
    parts.join(" · ")
}

/// L'effet de l'option, nommé comme sur la carte en main.
fn option_label(
    card: CardId,
    option: u8,
    strong: bool,
    view: &PlayerView,
    catalog: &Catalog,
) -> String {
    option_effect_of(card, option, strong)
        .map(|effect| card_option_label(card, effect, strong, Some(view), catalog))
        .unwrap_or_default()
}

/// « Défausser Marche », ou « Détruire Marche » (Décomposition, Entraînement).
fn discard_label(card: CardId, strong: bool, discarded: CardId, catalog: &Catalog) -> String {
    format!(
        "{} {}",
        pick_label(card, strong, catalog),
        card_name(discarded, catalog)
    )
}

/// Le mana payé pour l'option : de la couleur qu'elle demande, sinon de celle de la carte.
fn option_payment(
    view: &PlayerView,
    card: CardId,
    option: u8,
    strong: bool,
    mana: ManaPayment,
    catalog: &Catalog,
) -> String {
    match option_color(card, option, strong) {
        Some(color) => payment_label(view, mana, ManaColor::Basic(color), catalog),
        None => String::new(),
    }
}

/// La couleur du mana de l'option : celle qu'elle demande, sinon celle de la carte.
fn option_color(card: CardId, option: u8, strong: bool) -> Option<BasicColor> {
    card.card().definition().and_then(|definition| {
        let effect = if strong {
            definition.strong
        } else {
            definition.basic
        };
        effect.option_mana(option).or(Some(definition.color))
    })
}

/// La couleur que paie une répétition, s'il y en a une (spec #206, C59).
fn paid_color(target: CardId, play: &CardPlay) -> Option<ManaColor> {
    let (option, strong) = match *play {
        CardPlay::Basic {
            option,
            mana: Some(_),
            ..
        } => (option, false),
        CardPlay::Boosted {
            option,
            extra_mana: Some(_),
            ..
        } => (option, true),
        _ => return None,
    };
    option_color(target, option, strong).map(ManaColor::Basic)
}

/// Le dé de la Source choisi (Tempête de mana) : « dé rouge ».
fn die_label(view: &PlayerView, die: u8, catalog: &Catalog) -> String {
    view.source
        .get(usize::from(die))
        .map(|face| catalog.format("mana_choice.die", &[("color", &mana_name(*face, catalog))]))
        .unwrap_or_default()
}

/// Les dés mis sur une couleur, par la couleur choisie (Source de mana, Attraction du mana).
fn setting_labels(settings: &[Option<DieSetting>; 2], catalog: &Catalog) -> Vec<String> {
    settings
        .iter()
        .flatten()
        .map(|setting| {
            catalog.format(
                "mana_choice.die",
                &[(
                    "color",
                    &mana_name(ManaColor::Basic(setting.color), catalog),
                )],
            )
        })
        .collect()
}

/// L'effet d'une répétition ; avec Concentration, la carte renforcée et son effet
/// (« Marche : Mouvement 6 », issue #168).
fn repetition_text(
    maximal: &arcanum_core::MaximalEffect,
    repetition: &Repetition,
    catalog: &Catalog,
) -> String {
    match repetition.boosted {
        Some(boosted) => catalog.format(
            "play_area.line",
            &[
                ("card", &card_name(boosted, catalog)),
                (
                    "effect",
                    &card_option_label(boosted, repetition.effect, true, None, catalog),
                ),
            ],
        ),
        None => card_option_label(
            maximal.target,
            repetition.effect,
            maximal.strong,
            None,
            catalog,
        ),
    }
}

/// Effet maximum dans la zone de jeu (spec #6 C29, issue privée 235) : « Instinct 2 fois
/// (Mouvement 4, Influence 4), détruite », puis les répétitions perdues (C14) ; `None` pour toute
/// autre carte.
pub(super) fn repeated_text(card: CardId, view: &PlayerView, catalog: &Catalog) -> Option<String> {
    let maximal = view
        .maximal_effects
        .iter()
        .find(|maximal| maximal.card == card)?;
    let effects: Vec<String> = maximal
        .effects
        .iter()
        .map(|repetition| repetition_text(maximal, repetition, catalog))
        .collect();
    // Pendant les répétitions : la répétition en cours, puis les effets déjà obtenus.
    if maximal.in_progress() {
        let title = repetition_title(maximal, catalog);
        return Some(if effects.is_empty() {
            title
        } else {
            format!("{title} · {}", effects.join(", "))
        });
    }
    let line = catalog.format(
        "play_area.repeated",
        &[
            ("target", &card_name(maximal.target, catalog)),
            ("times", &maximal.played().to_string()),
            ("effect", &effects.join(", ")),
        ],
    );
    Some(if maximal.lost > 0 {
        format!(
            "{line} · {}",
            catalog.format("maximal.lost", &[("count", &maximal.lost.to_string())])
        )
    } else {
        line
    })
}
