//! La fiche d'une unité (issue #417) : la même partout, offre, recrutement, « i » et cartes jouées,
//! en icônes plutôt qu'en lignes de texte.

use arcanum_core::{ManaColor, UnitCard};
use arcanum_i18n::Catalog;

use super::{EffectCondition, EffectFace};
use crate::{IconValue, ImageId};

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

pub(super) fn unit_face(_card: UnitCard, _catalog: &Catalog) -> UnitFace {
    todo!()
}
