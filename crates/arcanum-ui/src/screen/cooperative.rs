//! Spec #197 : l'assaut coopératif de cité à l'écran. Bandeau d'action (proposer, répondre,
//! entrer ou renoncer), fenêtre de proposition, panneau de droite, bandeaux de passage et ligne
//! de la part en tête du combat. Tout vient de la vue : l'assaut est public.

use super::*;
use arcanum_core::{CooperativeAssaultOffer, PlayerId};

/// Le bandeau d'action de l'assaut coopératif : ses lignes et ses boutons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CooperativeBanner {
    pub lines: Vec<String>,
    pub buttons: Vec<PurchaseButton>,
}

/// La répartition en cours de composition dans la fenêtre de proposition : un état de l'écran.
/// Ligne 0 : l'initiateur ; puis les partenaires dans l'ordre de l'offre.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CooperativeDraft {
    pub invited: Vec<bool>,
    pub counts: Vec<u8>,
}

impl CooperativeDraft {
    /// Par défaut, tous les partenaires invités, les ennemis répartis le plus également
    /// possible, l'initiateur d'abord.
    pub fn new(_offer: &CooperativeAssaultOffer) -> Self {
        CooperativeDraft::default()
    }

    /// Invite ou retire le partenaire de la ligne `row`.
    pub fn toggle(&mut self, _row: usize) {}

    /// Un ennemi de plus ou de moins pour la ligne `row`.
    pub fn change(&mut self, _row: usize, _more: bool) {}
}

/// La case « Inviter » d'un partenaire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CooperativeInvite {
    pub label: String,
    pub checked: bool,
    pub command: Command,
}

/// Une ligne de la fenêtre de proposition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalRow {
    pub name: String,
    pub invite: Option<CooperativeInvite>,
    /// « Ennemis ».
    pub enemies: String,
    pub count: u8,
    pub minus: Option<Command>,
    pub plus: Option<Command>,
}

/// La fenêtre de proposition (C32).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalWindow {
    pub title: String,
    pub defenders: String,
    pub rows: Vec<ProposalRow>,
    pub total_hint: Option<String>,
    pub rules_hint: String,
    pub send: PurchaseButton,
    pub cancel: Button,
}

/// Le panneau de droite pendant l'assaut (C38).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CooperativePanel {
    pub title: String,
    pub lines: Vec<String>,
}

pub(super) fn cooperative_banner(
    _view: &PlayerView,
    _legal_actions: &[Action],
    _catalog: &Catalog,
) -> Option<CooperativeBanner> {
    None
}

pub(super) fn proposal_window(
    _view: &PlayerView,
    _legal_actions: &[Action],
    _mode: &ScreenMode,
    _catalog: &Catalog,
) -> Option<ProposalWindow> {
    None
}

pub(super) fn cooperative_panel(
    _view: &PlayerView,
    _catalog: &Catalog,
) -> Option<CooperativePanel> {
    None
}

/// La ligne de la part du joueur, en tête de son combat (C37).
pub(crate) fn share_line(_view: &PlayerView, _catalog: &Catalog) -> Option<String> {
    None
}

/// La consigne du bandeau de passage pendant l'assaut coopératif (C33, C36).
pub fn cooperative_hand_over(
    _view: &PlayerView,
    _player: PlayerId,
    _catalog: &Catalog,
) -> Option<String> {
    None
}
