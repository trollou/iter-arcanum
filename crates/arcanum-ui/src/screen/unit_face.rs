//! La fiche d'une unité (issue #417) : la même partout, offre, recrutement, « i » et cartes jouées,
//! en icônes plutôt qu'en lignes de texte.

use arcanum_core::{Effect, ManaColor, RecruitSite, UnitAbility, UnitCard, UnitRank};
use arcanum_i18n::Catalog;

use super::effects::{effect_condition, effect_face, without_mana};
use super::offers::roman;
use super::{EffectCondition, EffectFace};
use crate::{Icon, IconValue, ImageId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitFace {
    /// Une unité d'élite a son nom en doré.
    pub elite: bool,
    /// « Élite » ou « Régulière », en infobulle du nom.
    pub rank: String,
    /// Niveau en chiffres romains.
    pub level: String,
    pub cost: IconValue,
    pub armor: IconValue,
    pub resistances: Vec<IconValue>,
    /// Les lieux de recrutement, chacun par l'image du site et son nom en infobulle.
    pub sites: Vec<(ImageId, String)>,
    pub rows: Vec<UnitRow>,
}

/// Une capacité, ou les options d'une capacité qui se paient pareil.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitRow {
    /// Les façons de payer, au choix : « bleu » ou « rouge » ; une seule de deux manas pour
    /// « bleu et rouge » ; aucune sans mana.
    pub mana: Vec<Vec<ManaColor>>,
    /// Les valeurs, séparées par « / ».
    pub chips: Vec<UnitChip>,
    /// Ce que les icônes ne disent pas.
    pub text: Option<String>,
    /// La capacité blesse l'unité.
    pub wounding: bool,
    /// Le texte écrit de la capacité, en infobulle.
    pub tooltip: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnitChip {
    Effect {
        face: EffectFace,
        condition: Option<EffectCondition>,
    },
    /// Des jetons de couleur libre (Mages d'Altem).
    AnyTokens(u8),
}

pub(super) fn unit_face(card: UnitCard, catalog: &Catalog) -> UnitFace {
    let definition = card.unit.definition();
    let value = |icon: Icon, value: String, key: &str| IconValue {
        icon,
        value,
        tooltip: catalog.text(key),
        rule: None,
    };
    UnitFace {
        elite: definition.rank == UnitRank::Elite,
        rank: catalog.text(match definition.rank {
            UnitRank::Regular => "unit.regular",
            UnitRank::Elite => "unit.elite",
        }),
        level: roman(definition.level).to_owned(),
        cost: value(
            Icon::Influence,
            definition.influence.to_string(),
            "unit.cost_hint",
        ),
        armor: value(Icon::Armor, definition.armor.to_string(), "icon.armor"),
        resistances: definition
            .resistances
            .iter()
            .map(|&resistance| {
                let icon = Icon::Resistance(resistance);
                value(icon, String::new(), icon.name_key())
            })
            .collect(),
        sites: definition
            .recruit
            .iter()
            .map(|&site| (site_art(site), catalog.text(site.label_key())))
            .collect(),
        rows: definition
            .abilities
            .iter()
            .enumerate()
            .flat_map(|(index, printed)| rows(card, index, printed, catalog))
            .collect(),
    }
}

fn site_art(site: RecruitSite) -> ImageId {
    let stem = match site {
        RecruitSite::Village => "village",
        RecruitSite::Monastery => "monastery",
        RecruitSite::Keep => "keep",
        RecruitSite::MageTower => "mage_tower",
        // Une cité de n'importe quelle couleur : l'image d'une seule.
        RecruitSite::City => "city_blue",
    };
    ImageId::new("site", stem)
}

/// Vrai pour la capacité « deux jetons de n'importe quelles couleurs » : une option par paire.
pub(super) fn gains_any_tokens(printed: &UnitAbility) -> bool {
    let options = printed.options();
    options.len() > 1
        && options
            .iter()
            .all(|option| matches!(option.effect, Effect::GainTokens(..)))
}

/// Les lignes d'une capacité : une par coût, les coûts qui donnent la même chose réunis.
fn rows(card: UnitCard, index: usize, printed: &UnitAbility, catalog: &Catalog) -> Vec<UnitRow> {
    let written = catalog.text(&card.unit.ability_key(index));
    let base: Vec<ManaColor> = printed.mana.into_iter().collect();
    let row = |mana: Vec<ManaColor>, chips: Vec<UnitChip>, text: Option<String>| UnitRow {
        mana: if mana.is_empty() {
            Vec::new()
        } else {
            vec![mana]
        },
        chips,
        text,
        wounding: printed.wounds_unit(),
        tooltip: written.clone(),
    };
    let text = || Some(without_mana(written.clone(), printed));
    if gains_any_tokens(printed) {
        let words = Some(catalog.text("units.any_tokens"));
        return vec![row(base, vec![UnitChip::AnyTokens(2)], words)];
    }
    // Non codée, ou sans aucun point (Illusionnistes, Mages d'Altem au mana noir) : son texte.
    if !printed.is_supported()
        || printed
            .options()
            .iter()
            .all(|option| option.effect == Effect::Nothing)
    {
        return vec![row(base, Vec::new(), text())];
    }
    let mut rows: Vec<UnitRow> = Vec::new();
    // Les options qui paient le même mana en plus vont sur une ligne.
    for group in printed
        .options()
        .chunk_by(|a, b| a.extra_mana == b.extra_mana)
    {
        let mana = base
            .iter()
            .copied()
            .chain(
                group[0]
                    .extra_mana
                    .iter()
                    .map(|&color| ManaColor::Basic(color)),
            )
            .collect();
        let chips = group
            .iter()
            .map(|option| UnitChip::Effect {
                face: effect_face(option.effect, catalog),
                condition: effect_condition(option.effect, catalog),
            })
            .collect();
        // Ce que les points ne disent pas : les terrains des Bûcherons.
        let modifiers: Vec<String> = group
            .iter()
            .flat_map(|option| &option.modifiers)
            .map(|&kind| super::play_area::modifier_text(kind, catalog))
            .collect();
        let words = (!modifiers.is_empty()).then(|| modifiers.join(", "));
        let new = row(mana, chips, words);
        match rows
            .last_mut()
            .filter(|last| last.chips == new.chips && !new.mana.is_empty())
        {
            Some(last) => last.mana.extend(new.mana),
            None => rows.push(new),
        }
    }
    rows
}
