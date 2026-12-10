//! Spec #194 : l'écran du combat entre joueurs (C36 à C41), calculé depuis la vue seule
//! (`PlayerView::duel`) et les actions légales. Il prend la place du plateau de jeu, comme l'écran
//! de combat.

use super::*;

/// Le choix de défense du défenseur (C36) : « Léa vous attaque », le pillage s'il est légal, et
/// les deux défenses avec leur aide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttendanceWindow {
    pub title: String,
    pub plunder: Option<Button>,
    pub options: Vec<AttendanceOption>,
}

/// Une défense : son nom, son aide, et sa commande ; grisée, la raison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttendanceOption {
    pub label: String,
    pub hint: String,
    pub command: Option<Command>,
    pub refused: Option<String>,
}

/// La fenêtre du combat entre joueurs, déjà traduite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuelScreen {
    /// « Combat contre Léa ».
    pub title: String,
    /// « Attaques à distance et de siège » ou « Attaques de mêlée ».
    pub phase: String,
    /// « Léa attaque », « Sam pare », « Léa assigne les dégâts ».
    pub step: String,
    /// « Fortifié : seulement des attaques de siège » (C40).
    pub siege_only: Option<String>,
    /// L'agresseur puis le défenseur.
    pub fighters: Vec<DuelFighter>,
    /// L'attaque en cours ou validée, par élément : « Attaque de feu 3 · Attaque 2 » (C38).
    pub attack: Option<String>,
    /// Les cartes et unités de l'attaque ou de la parade en cours.
    pub cards: Vec<String>,
    /// « Parade 5 ÷ 2 = 2 » à distance, « Parade 5 = 5 » en mêlée (C38).
    pub reduction: Option<String>,
    /// « Dégâts à assigner : 3 », à l'assignation (C39).
    pub damage_left: Option<String>,
    /// Un bouton par cible, avec son coût ; grisé s'il dépasse les dégâts restants (C39).
    pub targets: Vec<ActionButton>,
    /// « Terminer (2 perdu(s)) » (C39).
    pub end_damage: Option<Button>,
    /// « Valider l'attaque », « Passer », « Valider la parade » ou « Ne pas parer ».
    pub resolve: Option<Button>,
    /// L'historique, une ligne par attaque, passe, parade et dégât (C41).
    pub history: Vec<String>,
    /// « Léa l'emporte, +5 gloire » ou « Nul : … », une fois fini (C41).
    pub outcome: Option<String>,
    /// « Assommé : 5 Blessures reçues dans ce combat. », pour le joueur de l'écran.
    pub knocked_out: Option<String>,
}

/// Une colonne : le joueur, son armure et ses unités.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuelFighter {
    pub portrait: HeroPortrait,
    /// « Léa · Arythea ».
    pub title: String,
    /// « [[armor]]Armure 2 ».
    pub armor: String,
    /// « Golems gardiens · [[armor]]Armure 3 · Blessée (1) ».
    pub units: Vec<String>,
}

/// Le choix de défense, pour le défenseur qui doit choisir (C36).
pub(super) fn attendance_window(
    _view: &PlayerView,
    _legal_actions: &[Action],
    _catalog: &Catalog,
) -> Option<AttendanceWindow> {
    None
}

/// La fenêtre du combat entre joueurs, pour l'un des deux joueurs, la défense choisie (C37 à C41).
pub(super) fn duel_screen(
    _view: &PlayerView,
    _legal_actions: &[Action],
    _catalog: &Catalog,
) -> Option<DuelScreen> {
    None
}
