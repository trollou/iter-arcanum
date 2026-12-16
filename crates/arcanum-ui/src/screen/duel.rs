//! Spec #194 : l'écran du combat entre joueurs (C36 à C41), calculé depuis la vue seule
//! (`PlayerView::duel`) et les actions légales. Il prend la place du plateau de jeu, comme l'écran
//! de combat.

use super::*;
use arcanum_core::{
    DuelPhase, DuelRecord, DuelStep, DuelTarget, DuelUnitChange, DuelView, ElementPoints,
    ModifierSource, PlayerId, Resistance,
};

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
    /// Spec #252 (C5) : « Distance et siège › Mêlée › Issue », chacune faite, en cours ou à venir.
    pub phases: Vec<PhaseStep>,
    /// Spec #252 (C5) : « Léa a passé », tant que sa passe attend celle de l'autre.
    pub passed: Option<String>,
    /// Spec #252 (C1, C2, C7) : le bandeau d'action ; aucun une fois le combat fini.
    pub action: Option<DuelAction>,
    /// L'agresseur puis le défenseur.
    pub fighters: Vec<DuelFighter>,
    /// L'attaque en cours ou validée, par élément : « Attaque de feu 3 · Attaque 2 » (C38).
    pub attack: Option<String>,
    /// Les cartes et unités de l'attaque ou de la parade en cours.
    pub cards: Vec<String>,
    /// Spec #252 (C10) : « Votre parade 2 compte pour 1 : l'attaque passe de 3 à 2. », pour le
    /// pareur pendant la parade.
    pub reduction: Option<String>,
    /// Spec #252 (C11) : ce que l'autre pourra faire des dégâts restants, une ou deux lignes.
    pub block_outcome: Vec<String>,
    /// « Dégâts à assigner : 3 », à l'assignation (C39).
    pub damage_left: Option<String>,
    /// Spec #252 (C12 à C14) : la liste fixe des cibles, une ligne par cible.
    pub targets: Vec<DuelTargetRow>,
    /// Spec #252 (C16) : « Voir le plateau », ou « Retour au combat » quand le plateau est montré.
    pub board_toggle: Button,
    /// Le plateau est montré à la place de l'écran du combat (C16).
    pub viewing_board: bool,
    /// Les cases où repousser, en évidence sur le plateau sans être cliquables (C16).
    pub push_hexes: Vec<Hex>,
    /// Spec #228 (C28) : une case par unité de l'autre qu'un effet peut viser, avec son armure.
    pub effect_targets: Vec<DiscardToggle>,
    /// Spec #228 (C30) : « Arbalétriers d'Utem : attaque annulée (−2) ».
    pub cancelled: Vec<String>,
    /// Spec #252 (C20 à C24) : l'historique par phase, une phrase par enregistrement.
    pub history: Vec<HistorySection>,
    /// « Léa l'emporte, +5 gloire » ou « Nul : … », une fois fini (C41).
    pub outcome: Option<String>,
    /// « Assommé : 5 Blessures reçues dans ce combat. », pour le joueur de l'écran.
    pub knocked_out: Option<String>,
    /// Spec #252 (C25) : le panneau de résultat, à la place de l'échange, une fois fini.
    pub result: Option<DuelResult>,
}

/// Spec #252 (C25) : « Léa l'emporte » ou « Nul », une ligne par conséquence, et « Continuer ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuelResult {
    pub title: String,
    pub lines: Vec<String>,
}

/// Spec #252 (C20) : une section de l'historique, « Attaques de mêlée » et ses phrases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistorySection {
    pub title: String,
    pub lines: Vec<String>,
}

/// Spec #252 : le bandeau d'action, qui dit qui agit et quoi faire, avec le bouton de l'étape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuelAction {
    /// « Sam : attaquez à distance ou de siège, ou passez. » (C1).
    pub text: String,
    /// Spec #284 (C1, C7) : le bouton principal de la barre, le même type que contre les monstres ;
    /// Entrée le déclenche s'il porte une touche. Aucun si le joueur de l'écran n'agit pas (C8).
    pub primary: Option<PrimaryButton>,
    /// L'étape a changé sans changer de joueur : le bandeau clignote (C7).
    pub same_player: bool,
}

/// Spec #252 (C12 à C14) : une cible des dégâts, à sa place dans la liste fixe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuelTargetRow {
    /// « Léa (héros) : 1 Blessure · 2 » (C13).
    pub label: String,
    /// « 2 dégâts par Blessure (armure 2). », à droite du bouton et en infobulle (C14).
    pub effect: String,
    /// Aucune si la cible n'est pas abordable, ou déjà prise dans l'échange.
    pub command: Option<Command>,
    /// Prise dans l'échange : grisée, avec « fait » (C12).
    pub done: Option<String>,
    /// La carte de l'artefact, montrée au survol (C14).
    pub card: Option<CardId>,
    /// Son dessin, comme dans les offres.
    pub card_view: Option<OfferCardView>,
}

/// Une colonne : le joueur, son armure et ses unités.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuelFighter {
    /// Spec #252 (C6) : le joueur qui agit, colonne encadrée.
    pub acting: bool,
    pub portrait: HeroPortrait,
    /// « Léa · Arythea ».
    pub title: String,
    /// « [[armor]]Armure 2 ».
    pub armor: String,
    /// Spec #252 (C17) : « Agresseur », ou la défense choisie : « Défense complète ».
    pub role: String,
    /// « Blessures reçues : 1 », dans ce combat (C17).
    pub wounds: String,
    /// « Main : 3 » (C17).
    pub hand: String,
    /// « [[fame]]Gloire 1 · niveau 1 » (C17).
    pub fame: String,
    /// « Golems gardiens · [[armor]]Armure 3 · Blessée (1) ».
    pub units: Vec<String>,
}

/// Le choix de défense, pour le défenseur qui doit choisir (C36).
pub(super) fn attendance_window(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<AttendanceWindow> {
    let duel = view.duel.as_ref()?;
    if duel.step != DuelStep::Attendance || duel.defender != view.player {
        return None;
    }
    let command = |wanted: &Action| {
        legal_actions
            .iter()
            .position(|action| action == wanted)
            .map(Command::Play)
    };
    let option = |full: bool, label: &str, hint: &str| {
        let command = command(&Action::AttendDuel { full });
        AttendanceOption {
            label: catalog.text(label),
            hint: catalog.text(hint),
            refused: (full && command.is_none()).then(|| catalog.text("duel.full_refused")),
            command,
        }
    };
    Some(AttendanceWindow {
        title: catalog.format(
            "duel.attacked",
            &[("name", &display_name(view, duel.aggressor, catalog))],
        ),
        plunder: plunder_button(legal_actions, catalog),
        options: vec![
            option(true, "duel.full", "duel.full_hint"),
            option(false, "duel.partial", "duel.partial_hint"),
        ],
    })
}

/// Les actions légales de l'écran : la position d'une action.
struct Actions<'a> {
    legal: &'a [Action],
}

impl Actions<'_> {
    fn position(&self, wanted: &Action) -> Option<usize> {
        self.legal.iter().position(|action| action == wanted)
    }
}

/// Le joueur qui pare : l'adversaire de l'attaquant.
fn blocker_of(duel: &DuelView) -> PlayerId {
    opponent_of(duel, duel.attacker)
}

/// Spec #252 (C2) : l'action du bouton principal du bandeau, et si Entrée la joue : valider
/// l'attaque ou passer, valider la parade ou ne pas parer, « Terminer » à l'assignation, que
/// la souris seule choisit tant qu'une cible reste abordable.
pub(crate) fn duel_main_action(duel: &DuelView, legal: &[Action]) -> Option<(Action, bool)> {
    if duel.outcome.is_some() {
        return None;
    }
    let legal_one = |action: Action| legal.contains(&action).then_some(action);
    match duel.step {
        DuelStep::Attack => legal_one(Action::DeclareDuelAttack)
            .or_else(|| legal_one(Action::PassDuelAttack))
            .map(|action| (action, true)),
        DuelStep::Block => legal_one(Action::DeclareDuelBlock).map(|action| (action, true)),
        DuelStep::Damage => legal_one(Action::EndDuelDamage).map(|action| {
            let affordable = duel.targets.iter().any(|target| target.affordable);
            (action, !affordable)
        }),
        DuelStep::Attendance => None,
    }
}

/// Le bouton principal du bandeau (C2, C4).
fn main_button(duel: &DuelView, actions: &Actions, catalog: &Catalog) -> Option<PrimaryButton> {
    let (action, enter) = duel_main_action(duel, actions.legal)?;
    let label = match action {
        Action::DeclareDuelAttack => catalog.text("combat.resolve_attack"),
        // C4 : la seconde passe de suite finit la phase à distance, ou le combat en mêlée.
        Action::PassDuelAttack => catalog.text(match (duel.passes, duel.phase) {
            (1, DuelPhase::Ranged) => "duel.pass_end_ranged",
            (1, DuelPhase::Melee) => "duel.pass_end_melee",
            _ => "duel.pass",
        }),
        Action::DeclareDuelBlock => {
            let blocking = duel.block_in_progress.is_some_and(|block| block.total > 0);
            catalog.text(if blocking {
                "combat.resolve_block"
            } else {
                "duel.no_block"
            })
        }
        _ => catalog.format("duel.end_damage", &[("left", &duel.damage.to_string())]),
    };
    Some(PrimaryButton {
        label,
        command: Some(Command::Play(actions.position(&action)?)),
        shortcut: enter
            .then(|| shortcut_label(Shortcut::Confirm, catalog))
            .flatten(),
        emphasized: false,
        tooltip: None,
    })
}

/// Spec #252 (C3, C25) : l'écran du combat entre joueurs est affiché pour le joueur de la vue,
/// panneau de résultat compris ; la session retire de la vue le combat fini déjà vu (C30).
pub(crate) fn duel_screen_shown(view: &PlayerView) -> bool {
    view.duel
        .as_ref()
        .is_some_and(|duel| duel.step != DuelStep::Attendance && involves(duel, view.player))
}

/// Le joueur qui agit : le pareur à la parade, sinon l'attaquant de l'échange.
fn acting_player(duel: &DuelView) -> PlayerId {
    if duel.step == DuelStep::Block {
        blocker_of(duel)
    } else {
        duel.attacker
    }
}

/// Spec #252 (C7) : le joueur du dernier enregistrement de l'historique ; les dégâts sont de
/// l'attaquant de l'échange, les effets sur une unité de l'adversaire de son propriétaire.
fn last_author(duel: &DuelView) -> Option<PlayerId> {
    let mut attacker = duel.defender;
    let mut author = None;
    for record in &duel.history {
        author = match *record {
            DuelRecord::Attended { player, .. } => Some(player),
            DuelRecord::Attack { attacker: who, .. } => {
                attacker = who;
                Some(who)
            }
            DuelRecord::Pass { player } => {
                attacker = opponent_of(duel, player);
                Some(player)
            }
            DuelRecord::Block { blocker, .. } => Some(blocker),
            DuelRecord::Damage { .. } | DuelRecord::DamageLost { .. } => Some(attacker),
            DuelRecord::UnitAffected { owner, .. }
            | DuelRecord::ContributionCancelled { owner, .. } => Some(opponent_of(duel, owner)),
            DuelRecord::Ended { .. } => None,
        };
    }
    author
}

/// L'attaque en cours ou validée, par élément (C38).
fn attack_line(duel: &DuelView, catalog: &Catalog) -> Option<String> {
    match duel.step {
        DuelStep::Attack => duel.attack_in_progress,
        _ => duel.attack,
    }
    .filter(|points| ELEMENTS.iter().any(|&element| points.get(element) > 0))
    .map(|points| attack_text(points, duel.phase, duel.siege_only, catalog))
}

/// Spec #252 (C10) : la parade en cours du joueur de l'écran, s'il pare, et l'attaque validée.
fn own_block(view: &PlayerView, duel: &DuelView) -> Option<(u32, u32, u32)> {
    if duel.step != DuelStep::Block || duel.outcome.is_some() || blocker_of(duel) != view.player {
        return None;
    }
    let (block, reduction) = duel
        .block_in_progress
        .map_or((0, 0), |block| (block.total, block.reduction));
    Some((block, reduction, duel.attack.map_or(0, total)))
}

/// Spec #252 (C10) : « Votre parade 2 compte pour 1 : l'attaque passe de 3 à 2. ».
fn reduction_line(view: &PlayerView, duel: &DuelView, catalog: &Catalog) -> Option<String> {
    let (block, reduction, attack) = own_block(view, duel).filter(|(block, ..)| *block > 0)?;
    let left = attack.saturating_sub(reduction);
    let key = if left == 0 {
        "duel.block.full"
    } else if reduction < block {
        "duel.block.reduced"
    } else {
        "duel.block.plain"
    };
    Some(catalog.format(
        key,
        &[
            ("block", &block.to_string()),
            ("reduction", &reduction.to_string()),
            ("attack", &attack.to_string()),
            ("left", &left.to_string()),
        ],
    ))
}

/// Spec #252 (C11) : ce que l'attaquant pourra faire des dégâts restants ; Blessures = dégâts ÷
/// armure, arrondi en dessous (MKUE p. 12, 5).
fn block_outcome(view: &PlayerView, duel: &DuelView, catalog: &Catalog) -> Vec<String> {
    let Some((_, reduction, attack)) = own_block(view, duel) else {
        return Vec::new();
    };
    let left = attack.saturating_sub(reduction);
    if left == 0 {
        return vec![catalog.text("duel.block.no_damage")];
    }
    let name = display_name(view, duel.attacker, catalog);
    let armor = u32::from(view.armor).max(1);
    let units = if view.units.is_empty() {
        String::new()
    } else {
        catalog.text("duel.block.outcome_units")
    };
    let mut lines = vec![catalog.format(
        "duel.block.outcome",
        &[
            ("damage", &left.to_string()),
            ("name", &name),
            ("wounds", &(left / armor).to_string()),
            ("armor", &armor.to_string()),
            ("units", &units),
        ],
    )];
    if duel.phase == DuelPhase::Melee {
        lines.push(catalog.format("duel.block.outcome_melee", &[("name", &name)]));
    }
    lines
}

/// Spec #252 (C12) : les cibles prises dans l'échange en cours (unités blessées, artefacts
/// volés), lues dans l'historique depuis sa parade, avec leur coût.
fn taken_targets(duel: &DuelView) -> Vec<(DuelTarget, u32)> {
    let since = duel
        .history
        .iter()
        .rposition(|record| matches!(record, DuelRecord::Block { .. }))
        .map_or(0, |index| index + 1);
    duel.history[since..]
        .iter()
        .filter_map(|record| match *record {
            DuelRecord::Damage {
                target: target @ (DuelTarget::Unit(_) | DuelTarget::Artifact(_)),
                cost,
            } => Some((target, cost)),
            _ => None,
        })
        .collect()
}

/// Spec #252 (C12 à C14) : la liste fixe des cibles, héros, unités, artefacts puis repousser ;
/// une cible prise dans l'échange reste à sa place, grisée, avec « fait ».
fn target_rows(
    view: &PlayerView,
    duel: &DuelView,
    actions: &Actions,
    catalog: &Catalog,
) -> Vec<DuelTargetRow> {
    let blocker = blocker_of(duel);
    let mut all: Vec<(DuelTarget, u32, Option<bool>)> = duel
        .targets
        .iter()
        .map(|target| (target.target, target.cost, Some(target.affordable)))
        .collect();
    for (target, cost) in taken_targets(duel) {
        if !all.iter().any(|(seen, ..)| *seen == target) {
            all.push((target, cost, None));
        }
    }
    // Les unités dans l'ordre de leur zone, les autres cibles dans l'ordre du moteur.
    all.sort_by_key(|(target, ..)| match target {
        DuelTarget::Hero => (0, 0),
        DuelTarget::Unit(unit) => (
            1,
            duel.units
                .iter()
                .position(|seen| seen.owner == blocker && seen.unit == *unit)
                .unwrap_or(usize::MAX),
        ),
        DuelTarget::Artifact(_) => (2, 0),
        DuelTarget::PushBack(_) => (3, 0),
    });
    all.into_iter()
        .map(|(target, cost, affordable)| DuelTargetRow {
            label: target_label(view, blocker, target, cost, catalog),
            effect: target_effect(view, duel, target, cost, catalog),
            command: actions
                .position(&Action::AssignDuelDamage { target })
                .filter(|_| affordable == Some(true))
                .map(Command::Play),
            done: affordable
                .is_none()
                .then(|| catalog.text("duel.target.done")),
            card: match target {
                DuelTarget::Artifact(card) => Some(card),
                _ => None,
            },
            card_view: match target {
                DuelTarget::Artifact(card) => Some(super::hand::window_card(card, catalog)),
                _ => None,
            },
        })
        .collect()
}

/// Spec #252 (C14, C15) : l'effet d'une cible, à droite de son bouton et en infobulle.
fn target_effect(
    view: &PlayerView,
    duel: &DuelView,
    target: DuelTarget,
    cost: u32,
    catalog: &Catalog,
) -> String {
    let blocker = blocker_of(duel);
    match target {
        DuelTarget::Hero => catalog.format(
            "duel.target.hero_tip",
            &[
                ("cost", &cost.to_string()),
                ("armor", &hero_armor(view, blocker).to_string()),
            ],
        ),
        DuelTarget::Unit(unit) => {
            let armor = duel
                .units
                .iter()
                .find(|seen| seen.owner == blocker && seen.unit == unit)
                .map_or_else(
                    || u32::from(unit.unit.definition().armor),
                    |seen| seen.armor,
                );
            // MKUE p. 13, 2.c : le coût double quand l'unité résiste à l'élément de l'attaque.
            catalog.format(
                if cost > armor {
                    "duel.target.unit_resist_tip"
                } else {
                    "duel.target.unit_tip"
                },
                &[("armor", &armor.to_string())],
            )
        }
        DuelTarget::Artifact(_) => catalog.text("duel.target.artifact_tip"),
        DuelTarget::PushBack(hex) => catalog.format(
            "duel.target.push_tip",
            &[
                ("name", &display_name(view, blocker, catalog)),
                ("place", &place_name(view, hex, catalog)),
                ("fame", &duel.win_fame.to_string()),
            ],
        ),
    }
}

/// L'armure du héros d'un joueur : celle de la vue pour le joueur de l'écran, celle de son
/// niveau pour l'autre.
fn hero_armor(view: &PlayerView, player: PlayerId) -> u32 {
    if player == view.player {
        return u32::from(view.armor);
    }
    view.opponents
        .iter()
        .find(|other| other.player == player)
        .map_or(0, |other| u32::from(level_token(other.level).armor))
}

/// Les cartes et unités jouées dans l'attaque ou la parade en cours.
fn played_names(own: Option<&arcanum_core::Combat>, catalog: &Catalog) -> Vec<String> {
    own.map(|combat| {
        combat
            .played
            .iter()
            .map(|card| card_name(*card, catalog))
            .chain(
                combat
                    .played_units
                    .iter()
                    .map(|unit| catalog.text(unit.unit.label_key())),
            )
            .collect()
    })
    .unwrap_or_default()
}

/// La fenêtre du combat entre joueurs, pour l'un des deux joueurs, la défense choisie (C37 à C41).
pub(crate) fn duel_screen(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<DuelScreen> {
    let duel = view.duel.as_ref()?;
    if duel.step == DuelStep::Attendance || !involves(duel, view.player) {
        return None;
    }
    let actions = Actions {
        legal: legal_actions,
    };
    let opponent = opponent_of(duel, view.player);
    let assigning = duel.step == DuelStep::Damage && duel.outcome.is_none();
    let own = view.combat.as_ref().filter(|combat| combat.duel.is_some());
    Some(DuelScreen {
        title: catalog.format(
            "duel.title",
            &[("name", &display_name(view, opponent, catalog))],
        ),
        phases: phase_bar(view, duel, &actions, catalog),
        passed: passed_line(view, duel, catalog),
        action: action_banner(view, duel, &actions, catalog),
        fighters: [duel.aggressor, duel.defender]
            .into_iter()
            .filter_map(|player| {
                let acting = duel.outcome.is_none() && acting_player(duel) == player;
                fighter(view, player, acting, catalog)
            })
            .collect(),
        attack: attack_line(duel, catalog),
        cards: played_names(own, catalog),
        reduction: reduction_line(view, duel, catalog),
        block_outcome: block_outcome(view, duel, catalog),
        damage_left: assigning
            .then(|| catalog.format("duel.damage_left", &[("damage", &duel.damage.to_string())])),
        targets: if assigning {
            target_rows(view, duel, &actions, catalog)
        } else {
            Vec::new()
        },
        board_toggle: Button {
            label: catalog.text("combat.show_board"),
            command: Command::ToggleCombatBoard,
            shortcut: None,
        },
        viewing_board: false,
        push_hexes: duel
            .targets
            .iter()
            .filter_map(|target| match target.target {
                DuelTarget::PushBack(hex) => Some(hex),
                _ => None,
            })
            .collect(),
        effect_targets: duel_effect_targets(view, legal_actions, &[], catalog),
        cancelled: cancelled_lines(duel, catalog),
        history: history_sections(view, duel, catalog),
        outcome: duel
            .outcome
            .map(|winner| outcome_line(view, duel, winner, catalog)),
        result: result_panel(view, duel, catalog),
        knocked_out: own.filter(|combat| combat.knocked_out).map(|_| {
            catalog.format(
                "combat.knocked_out",
                &[("limit", &view.hand_limit.to_string())],
            )
        }),
    })
}

/// Spec #252 (C5) : la barre des phases, « Distance et siège › Mêlée › Issue ». Spec #284 (C4,
/// C5) : l'étape suivante a la commande de la passe qui finit la phase, ou une infobulle qui dit
/// pourquoi elle est verrouillée.
fn phase_bar(
    view: &PlayerView,
    duel: &DuelView,
    actions: &Actions,
    catalog: &Catalog,
) -> Vec<PhaseStep> {
    let current = match (duel.outcome, duel.phase) {
        (Some(_), _) => 2,
        (None, DuelPhase::Ranged) => 0,
        (None, DuelPhase::Melee) => 1,
    };
    // La passe qui finit la phase : l'autre vient de passer et la passe est le bouton principal.
    let finishing = (duel.outcome.is_none() && duel.passes == 1)
        .then(|| duel_main_action(duel, actions.legal))
        .flatten()
        .filter(|(action, _)| *action == Action::PassDuelAttack)
        .and_then(|(action, _)| actions.position(&action))
        .map(Command::Play);
    let passer = || {
        duel.history
            .iter()
            .rev()
            .find_map(|record| match record {
                DuelRecord::Pass { player } => Some(*player),
                _ => None,
            })
            .map(|player| display_name(view, player, catalog))
            .unwrap_or_default()
    };
    let tooltip = |index: usize| -> Option<String> {
        if duel.outcome.is_some() || index != current + 1 {
            return None;
        }
        if finishing.is_some() {
            let key = if index == 1 {
                "duel.next.end_ranged"
            } else {
                "duel.next.end_melee"
            };
            return Some(catalog.format(key, &[("name", &passer())]));
        }
        if duel
            .attack_in_progress
            .is_some_and(|points| total(points) > 0)
        {
            return Some(catalog.text("duel.next.locked_attack"));
        }
        Some(catalog.text(if index == 1 {
            "duel.next.melee"
        } else {
            "duel.next.outcome"
        }))
    };
    [
        "duel.phase.short_ranged",
        "duel.phase.short_melee",
        "duel.phase.outcome",
    ]
    .iter()
    .enumerate()
    .map(|(index, key)| PhaseStep {
        label: catalog.text(key),
        command: finishing.filter(|_| index == current + 1),
        tooltip: tooltip(index),
        state: match index.cmp(&current) {
            std::cmp::Ordering::Less => StepState::Done,
            std::cmp::Ordering::Equal => StepState::Current,
            std::cmp::Ordering::Greater => StepState::Upcoming,
        },
    })
    .collect()
}

/// Spec #252 (C5) : « Léa a passé », tant que sa passe attend celle de l'autre.
fn passed_line(view: &PlayerView, duel: &DuelView, catalog: &Catalog) -> Option<String> {
    if duel.passes != 1 || duel.outcome.is_some() {
        return None;
    }
    let player = duel.history.iter().rev().find_map(|record| match record {
        DuelRecord::Pass { player } => Some(*player),
        _ => None,
    })?;
    Some(catalog.format(
        "duel.passed",
        &[("name", &display_name(view, player, catalog))],
    ))
}

/// Spec #252 (C1, C2, C4, C7, L1) : « Sam : attaquez à distance ou de siège, ou passez. », le
/// bouton de l'étape s'il est au joueur de l'écran ; aucun bandeau une fois le combat fini.
fn action_banner(
    view: &PlayerView,
    duel: &DuelView,
    actions: &Actions,
    catalog: &Catalog,
) -> Option<DuelAction> {
    // Spec #284 (C7) : le combat fini, la consigne est l'issue et « Continuer » le bouton principal.
    if let Some(winner) = duel.outcome {
        return Some(DuelAction {
            text: outcome_line(view, duel, winner, catalog),
            primary: Some(PrimaryButton {
                label: catalog.text("duel.result.continue"),
                command: Some(Command::CloseDuelResult),
                shortcut: shortcut_label(Shortcut::Confirm, catalog),
                emphasized: true,
                tooltip: None,
            }),
            same_player: false,
        });
    }
    let action = step_instruction(view, duel, catalog)?;
    let acting = acting_player(duel);
    Some(DuelAction {
        text: catalog.format(
            "duel.action.named",
            &[
                ("name", &display_name(view, acting, catalog)),
                ("action", &action),
            ],
        ),
        primary: main_button(duel, actions, catalog),
        same_player: last_author(duel) == Some(acting),
    })
}

/// La consigne de l'étape, sans le nom du joueur : « attaquez à distance ou de siège, ou
/// passez. » ; rien au choix de la défense ni le combat fini.
fn step_instruction(view: &PlayerView, duel: &DuelView, catalog: &Catalog) -> Option<String> {
    if duel.outcome.is_some() {
        return None;
    }
    let acting = acting_player(duel);
    let other = display_name(view, opponent_of(duel, acting), catalog);
    let damage = duel.damage.to_string();
    let attack = attack_line(duel, catalog).unwrap_or_default();
    let (key, args): (&str, Vec<(&str, &str)>) = match (duel.step, duel.phase) {
        (DuelStep::Attendance, _) => return None,
        (DuelStep::Attack, DuelPhase::Melee) => ("duel.action.attack_melee", Vec::new()),
        (DuelStep::Attack, DuelPhase::Ranged) if duel.siege_only => {
            ("duel.action.attack_siege", vec![("other", &other)])
        }
        (DuelStep::Attack, DuelPhase::Ranged) => ("duel.action.attack_ranged", Vec::new()),
        (DuelStep::Block, _) => (
            "duel.action.block",
            vec![("other", &other), ("attack", &attack)],
        ),
        (DuelStep::Damage, DuelPhase::Ranged) => (
            "duel.action.damage_ranged",
            vec![("damage", &damage), ("other", &other)],
        ),
        (DuelStep::Damage, DuelPhase::Melee) => {
            ("duel.action.damage_melee", vec![("damage", &damage)])
        }
    };
    Some(catalog.format(key, &args))
}

/// Spec #252 (C35) : la situation de `player` dans le combat, pour le bandeau de passage :
/// attaqué, la consigne de son étape, ou le combat fini ; rien hors d'un combat qui le concerne.
pub(crate) fn hand_over_situation(
    view: &PlayerView,
    player: PlayerId,
    catalog: &Catalog,
) -> Option<String> {
    let duel = view.duel.as_ref().filter(|duel| involves(duel, player))?;
    let other = display_name(view, opponent_of(duel, player), catalog);
    if duel.outcome.is_some() {
        return Some(catalog.format("hand_over.duel_over", &[("name", &other)]));
    }
    if duel.step == DuelStep::Attendance {
        return Some(catalog.format("hand_over.duel_attacked", &[("name", &other)]));
    }
    let action = step_instruction(view, duel, catalog)?;
    Some(catalog.format("hand_over.duel", &[("name", &other), ("action", &action)]))
}

const ELEMENTS: [Element; 4] = [
    Element::Physical,
    Element::Fire,
    Element::Ice,
    Element::ColdFire,
];

fn involves(duel: &DuelView, player: PlayerId) -> bool {
    player == duel.aggressor || player == duel.defender
}

/// « Attaque de feu 3 · Attaque 2 » : à distance, les attaques à distance (de siège si l'attaquant
/// n'a que le siège), en mêlée les attaques.
fn attack_text(points: ElementPoints, phase: DuelPhase, siege: bool, catalog: &Catalog) -> String {
    ELEMENTS
        .iter()
        .filter(|&&element| points.get(element) > 0)
        .map(|&element| {
            let suffix = match element {
                Element::Physical => "attack",
                Element::Fire => "fire_attack",
                Element::Ice => "ice_attack",
                Element::ColdFire => "cold_fire_attack",
            };
            let prefix = match (phase, siege) {
                (DuelPhase::Melee, _) => "",
                (DuelPhase::Ranged, false) => "ranged_",
                (DuelPhase::Ranged, true) => "siege_",
            };
            catalog.format(
                &format!("effect.{prefix}{suffix}"),
                &[("amount", &points.get(element).to_string())],
            )
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn total(points: ElementPoints) -> u32 {
    ELEMENTS.iter().map(|&element| points.get(element)).sum()
}

/// Spec #252 (C13) : le libellé d'une cible des dégâts.
fn target_label(
    view: &PlayerView,
    blocker: PlayerId,
    target: DuelTarget,
    cost: u32,
    catalog: &Catalog,
) -> String {
    let cost = cost.to_string();
    match target {
        DuelTarget::Hero => catalog.format(
            "duel.target.hero",
            &[
                ("name", &display_name(view, blocker, catalog)),
                ("cost", &cost),
            ],
        ),
        DuelTarget::Unit(unit) => catalog.format(
            "duel.target.unit",
            &[
                ("unit", &catalog.text(unit.unit.label_key())),
                ("cost", &cost),
            ],
        ),
        DuelTarget::Artifact(card) => catalog.format(
            "duel.target.artifact",
            &[("artifact", &card_name(card, catalog))],
        ),
        DuelTarget::PushBack(hex) => catalog.format(
            "duel.target.push",
            &[("place", &place_name(view, hex, catalog)), ("cost", &cost)],
        ),
    }
}

/// Le site ou le terrain d'une case.
fn place_name(view: &PlayerView, hex: Hex, catalog: &Catalog) -> String {
    view.map.space(hex).map_or_else(String::new, |space| {
        catalog.text(match space.feature {
            Some(feature) => crate::board::feature_key(feature),
            None => crate::board::terrain_key(space.terrain),
        })
    })
}

/// Spec #252 (C20) : les sections de l'historique, dans l'ordre du combat.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HistoryPart {
    Ranged,
    Melee,
    Outcome,
}

impl HistoryPart {
    fn title_key(self) -> &'static str {
        match self {
            Self::Ranged => "duel.phase.ranged",
            Self::Melee => "duel.phase.melee",
            Self::Outcome => "duel.phase.outcome",
        }
    }
}

/// Spec #252 (C20 à C24) : l'historique par phase, une phrase par enregistrement.
fn history_sections(view: &PlayerView, duel: &DuelView, catalog: &Catalog) -> Vec<HistorySection> {
    let mut parts: Vec<(HistoryPart, HistorySection)> = Vec::new();
    for entry in history_entries(view, duel, catalog).0 {
        push_line(&mut parts, entry.part, entry.line, catalog);
    }
    parts.into_iter().map(|(_, section)| section).collect()
}

/// Spec #252 (C36) : les phrases d'historique des enregistrements faits après le dernier de
/// `player`, dans l'ordre.
pub(crate) fn history_since(
    view: &PlayerView,
    duel: &DuelView,
    player: PlayerId,
    catalog: &Catalog,
) -> Vec<String> {
    let (entries, authors) = history_entries(view, duel, catalog);
    let last = authors.iter().rposition(|author| *author == Some(player));
    entries
        .into_iter()
        .filter(|entry| last.is_none_or(|last| entry.record > last))
        .map(|entry| entry.line)
        .collect()
}

/// Une phrase d'historique, sa phase et l'enregistrement le plus récent qu'elle dit.
struct HistoryEntry {
    part: HistoryPart,
    line: String,
    record: usize,
}

/// Les phrases d'historique, et l'auteur de chaque enregistrement. La phase se déduit des passes
/// (deux de suite à distance ouvrent la mêlée, MKUE p. 13, 1.a) ; l'attaquant de chaque échange
/// inflige les dégâts à l'autre.
fn history_entries(
    view: &PlayerView,
    duel: &DuelView,
    catalog: &Catalog,
) -> (Vec<HistoryEntry>, Vec<Option<PlayerId>>) {
    let name = |player: PlayerId| display_name(view, player, catalog);
    let mut entries: Vec<HistoryEntry> = Vec::new();
    let mut authors = Vec::with_capacity(duel.history.len());
    let mut phase = HistoryPart::Ranged;
    let mut attacker = duel.defender;
    // La passe qui attend celle de l'autre : son joueur et sa phrase.
    let mut first_pass: Option<(PlayerId, usize)> = None;
    for (index, record) in duel.history.iter().enumerate() {
        authors.push(match *record {
            DuelRecord::Attended { player, .. } | DuelRecord::Pass { player } => Some(player),
            DuelRecord::Attack { attacker: who, .. } => Some(who),
            DuelRecord::Block { blocker, .. } => Some(blocker),
            DuelRecord::Damage { .. } | DuelRecord::DamageLost { .. } => Some(attacker),
            _ => None,
        });
        let (part, line) = match *record {
            DuelRecord::Attended { player, full } => {
                let key = if full {
                    "duel.history.attended_full"
                } else {
                    "duel.history.attended_partial"
                };
                (phase, catalog.format(key, &[("name", &name(player))]))
            }
            DuelRecord::Attack {
                attacker: who,
                phase: attack_phase,
                points,
            } => {
                attacker = who;
                first_pass = None;
                let key = match attack_phase {
                    DuelPhase::Ranged => "duel.history.attack_ranged",
                    DuelPhase::Melee => {
                        phase = HistoryPart::Melee;
                        "duel.history.attack_melee"
                    }
                };
                let points = history_points(points, catalog);
                (
                    phase,
                    catalog.format(key, &[("name", &name(who)), ("points", &points)]),
                )
            }
            DuelRecord::Pass { player } => {
                attacker = opponent_of(duel, player);
                if let Some((first, at)) = first_pass.take() {
                    // C23 : deux passes de suite, une seule phrase.
                    let key = match phase {
                        HistoryPart::Ranged => "duel.history.double_pass_ranged",
                        _ => "duel.history.double_pass_melee",
                    };
                    entries[at].line =
                        catalog.format(key, &[("first", &name(first)), ("second", &name(player))]);
                    entries[at].record = index;
                    if phase == HistoryPart::Ranged {
                        phase = HistoryPart::Melee;
                    }
                    continue;
                }
                first_pass = Some((player, entries.len()));
                (
                    phase,
                    catalog.format("duel.history.pass", &[("name", &name(player))]),
                )
            }
            DuelRecord::Block {
                blocker,
                total,
                reduction,
                damage,
            } => (
                phase,
                block_sentence(&name(blocker), total, reduction, damage, catalog),
            ),
            DuelRecord::Damage { target, cost } => (
                phase,
                damage_sentence(view, duel, attacker, target, cost, catalog),
            ),
            DuelRecord::DamageLost { lost } => (
                phase,
                catalog.format("duel.history.lost", &[("lost", &lost.to_string())]),
            ),
            DuelRecord::UnitAffected { .. } | DuelRecord::ContributionCancelled { .. } => {
                match unit_record_line(record, catalog) {
                    Some(line) => (phase, line),
                    None => continue,
                }
            }
            DuelRecord::Ended { winner, .. } => (
                HistoryPart::Outcome,
                outcome_line(view, duel, winner, catalog),
            ),
        };
        entries.push(HistoryEntry {
            part,
            line,
            record: index,
        });
    }
    (entries, authors)
}

/// Ajoute `line` à la section `part`, ouverte par sa première ligne (C20).
fn push_line(
    parts: &mut Vec<(HistoryPart, HistorySection)>,
    part: HistoryPart,
    line: String,
    catalog: &Catalog,
) {
    match parts.last_mut() {
        Some((last, section)) if *last == part => section.lines.push(line),
        _ => parts.push((
            part,
            HistorySection {
                title: catalog.text(part.title_key()),
                lines: vec![line],
            },
        )),
    }
}

/// Les points d'une attaque, par élément : « 3 », « 2 de feu · 1 ».
fn history_points(points: ElementPoints, catalog: &Catalog) -> String {
    let parts: Vec<String> = ELEMENTS
        .iter()
        .filter(|&&element| points.get(element) > 0)
        .map(|&element| {
            let key = match element {
                Element::Physical => "duel.history.points.physical",
                Element::Fire => "duel.history.points.fire",
                Element::Ice => "duel.history.points.ice",
                Element::ColdFire => "duel.history.points.cold_fire",
            };
            catalog.format(key, &[("amount", &points.get(element).to_string())])
        })
        .collect();
    if parts.is_empty() {
        "0".to_string()
    } else {
        parts.join(" · ")
    }
}

/// C21 : la phrase d'une parade, selon qu'elle est nulle, réduite (à distance, MKUE p. 13, 1.d)
/// et entière.
fn block_sentence(
    blocker: &str,
    total: u32,
    reduction: u32,
    damage: u32,
    catalog: &Catalog,
) -> String {
    let key = match (total, damage, reduction < total) {
        (0, _, _) => "duel.history.no_block",
        (_, 0, true) => "duel.history.block_full_reduced",
        (_, 0, false) => "duel.history.block_full",
        (_, _, true) => "duel.history.block_reduced",
        (_, _, false) => "duel.history.block_plain",
    };
    catalog.format(
        key,
        &[
            ("name", blocker),
            ("total", &total.to_string()),
            ("reduction", &reduction.to_string()),
            ("damage", &damage.to_string()),
        ],
    )
}

/// C21 : la phrase d'un dégât assigné par `attacker` à l'autre (MKUE p. 12, 5 ; p. 13, 2).
fn damage_sentence(
    view: &PlayerView,
    duel: &DuelView,
    attacker: PlayerId,
    target: DuelTarget,
    cost: u32,
    catalog: &Catalog,
) -> String {
    let name = display_name(view, attacker, catalog);
    let other = display_name(view, opponent_of(duel, attacker), catalog);
    let cost = cost.to_string();
    let mut args: Vec<(&str, &str)> = vec![("name", &name), ("other", &other), ("cost", &cost)];
    let detail;
    let key = match target {
        DuelTarget::Hero => "duel.history.wound_hero",
        DuelTarget::Unit(unit) => {
            detail = catalog.text(unit.unit.label_key());
            args.push(("unit", &detail));
            "duel.history.wound_unit"
        }
        DuelTarget::Artifact(card) => {
            detail = card_name(card, catalog);
            args.push(("artifact", &detail));
            "duel.history.steal"
        }
        DuelTarget::PushBack(hex) => {
            detail = place_name(view, hex, catalog);
            args.push(("place", &detail));
            "duel.history.push"
        }
    };
    catalog.format(key, &args)
}

/// « Léa l'emporte, +5 gloire » ou « Nul : Léa revient sur sa case de départ » (C41) ; « Nul :
/// Léa reste sur la case, retraite forcée à la fin du tour » si elle n'a pas pu revenir (#252, C24).
fn outcome_line(
    view: &PlayerView,
    duel: &DuelView,
    winner: Option<PlayerId>,
    catalog: &Catalog,
) -> String {
    match winner {
        Some(winner) => catalog.format(
            "duel.outcome.win",
            &[
                ("name", &display_name(view, winner, catalog)),
                ("fame", &won_fame(duel).to_string()),
            ],
        ),
        // C24 : l'agresseur est revenu sur sa case de départ, ou reste sur la case du combat.
        None => catalog.format(
            if aggressor_stays(view, duel) {
                "duel.outcome.stay"
            } else {
                "duel.outcome.draw"
            },
            &[("name", &display_name(view, duel.aggressor, catalog))],
        ),
    }
}

/// La Gloire du vainqueur, lue dans l'historique (MKUE p. 13, *Combat Outcome* 1).
fn won_fame(duel: &DuelView) -> u32 {
    duel.history
        .iter()
        .find_map(|record| match record {
            DuelRecord::Ended { fame, .. } => Some(*fame),
            _ => None,
        })
        .unwrap_or(0)
}

/// Après un nul, l'agresseur est encore sur la case du combat (MKUE p. 13, 2.a).
fn aggressor_stays(view: &PlayerView, duel: &DuelView) -> bool {
    let figure = if duel.aggressor == view.player {
        view.figure
    } else {
        view.opponents
            .iter()
            .find(|opponent| opponent.player == duel.aggressor)
            .and_then(|opponent| opponent.figure)
    };
    figure == Some(duel.hex)
}

/// Les dégâts assignés de l'historique, chacun avec l'attaquant de son échange.
fn damages(duel: &DuelView) -> Vec<(PlayerId, DuelTarget)> {
    let mut attacker = duel.defender;
    duel.history
        .iter()
        .filter_map(|record| match *record {
            DuelRecord::Attack { attacker: who, .. } => {
                attacker = who;
                None
            }
            DuelRecord::Pass { player } => {
                attacker = opponent_of(duel, player);
                None
            }
            DuelRecord::Damage { target, .. } => Some((attacker, target)),
            _ => None,
        })
        .collect()
}

/// Spec #252 (C17) : les Blessures reçues par le héros de `player` dans ce combat, comptées dans
/// l'historique : l'attaquant de chaque échange blesse l'autre.
fn hero_wounds(duel: &DuelView, player: PlayerId) -> usize {
    damages(duel)
        .into_iter()
        .filter(|&(attacker, target)| {
            target == DuelTarget::Hero && opponent_of(duel, attacker) == player
        })
        .count()
}

/// Spec #252 (C25) : le panneau de résultat, le combat fini (MKUE p. 13, *Combat Outcome*).
fn result_panel(view: &PlayerView, duel: &DuelView, catalog: &Catalog) -> Option<DuelResult> {
    let winner = duel.outcome?;
    let name = |player: PlayerId| display_name(view, player, catalog);
    let mut lines = Vec::new();
    let fame = won_fame(duel);
    if let Some(winner) = winner.filter(|_| fame > 0) {
        lines.push(catalog.format(
            "duel.result.fame",
            &[("name", &name(winner)), ("fame", &fame.to_string())],
        ));
    }
    for player in [duel.aggressor, duel.defender] {
        let count = hero_wounds(duel, player);
        let key = match count {
            0 => "duel.result.wounds_none",
            1 => "duel.result.wounds_one",
            _ => "duel.result.wounds_many",
        };
        lines.push(catalog.format(
            key,
            &[("name", &name(player)), ("count", &count.to_string())],
        ));
    }
    let damages = damages(duel);
    let mut stolen = Vec::new();
    let mut moved = Vec::new();
    for (attacker, target) in damages {
        match target {
            DuelTarget::Hero => {}
            DuelTarget::Unit(unit) => lines.push(catalog.format(
                "duel.result.unit",
                &[
                    ("unit", &catalog.text(unit.unit.label_key())),
                    ("name", &name(opponent_of(duel, attacker))),
                ],
            )),
            DuelTarget::Artifact(card) => stolen.push(catalog.format(
                "duel.result.steal",
                &[
                    ("name", &name(attacker)),
                    ("artifact", &card_name(card, catalog)),
                ],
            )),
            DuelTarget::PushBack(hex) => moved.push(catalog.format(
                "duel.result.push",
                &[
                    ("name", &name(opponent_of(duel, attacker))),
                    ("place", &place_name(view, hex, catalog)),
                ],
            )),
        }
    }
    lines.append(&mut stolen);
    if winner.is_none() {
        let key = if aggressor_stays(view, duel) {
            "duel.result.stay"
        } else {
            "duel.result.back"
        };
        moved.push(catalog.format(key, &[("name", &name(duel.aggressor))]));
    }
    lines.append(&mut moved);
    // Compendium, *PvP* S6 : l'agresseur qui repousse le défenseur de sa forteresse la prend.
    let keep = view.map.space(duel.hex).is_some_and(|space| {
        space.feature == Some(arcanum_core::Feature::Site(arcanum_core::Site::Keep))
    });
    if keep
        && winner == Some(duel.aggressor)
        && view.shields.get(&duel.hex) == Some(&duel.aggressor)
    {
        lines.push(catalog.format(
            "duel.result.keep",
            &[
                ("name", &name(duel.aggressor)),
                ("other", &name(duel.defender)),
            ],
        ));
    }
    Some(DuelResult {
        title: match winner {
            Some(winner) => catalog.format("duel.result.win", &[("name", &name(winner))]),
            None => catalog.text("duel.result.draw"),
        },
        lines,
    })
}

/// Spec #252 (C31) : le défenseur en défense complète, le combat fini, finit son tour (MKUE p. 12,
/// 3.a) : « Défense finie : vos soins et effets spéciaux, puis Finir le tour ».
pub(crate) fn duel_aftermath(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<String> {
    let duel = view.duel.as_ref()?;
    let full = matches!(duel.attendance, Some(arcanum_core::Attendance::Full));
    (duel.outcome.is_some() && full && duel.defender == view.player && !legal_actions.is_empty())
        .then(|| catalog.text("duel.aftermath"))
}

/// La colonne d'un joueur : portrait, « Léa · Arythea », armure, état public et unités.
fn fighter(
    view: &PlayerView,
    player: PlayerId,
    acting: bool,
    catalog: &Catalog,
) -> Option<DuelFighter> {
    let hero = hero_of(view, player)?;
    let duel = view.duel.as_ref()?;
    let (armor, units, hand, fame, level) = if player == view.player {
        (
            view.armor,
            view.units.as_slice(),
            view.hand.len(),
            view.fame,
            view.level,
        )
    } else {
        let other = view.opponents.iter().find(|other| other.player == player)?;
        (
            level_token(other.level).armor,
            other.units.as_slice(),
            other.hand_size,
            other.fame,
            other.level,
        )
    };
    // Spec #252 (C17) : tout ce qui est public.
    let role = if player == duel.aggressor {
        "duel.fighter.aggressor"
    } else if duel.attendance == Some(arcanum_core::Attendance::Partial) {
        "duel.partial"
    } else {
        "duel.full"
    };
    Some(DuelFighter {
        acting,
        portrait: HeroPortrait {
            image: hero_figure_image(hero),
            fallback: hero_color(hero),
            name: catalog.text(hero.label_key()),
        },
        title: name_and_hero(view, player, hero, catalog),
        armor: catalog.format("unit.armor", &[("armor", &armor.to_string())]),
        role: catalog.text(role),
        wounds: catalog.format(
            "duel.fighter.wounds",
            &[("count", &hero_wounds(duel, player).to_string())],
        ),
        hand: catalog.format("duel.fighter.hand", &[("count", &hand.to_string())]),
        fame: catalog.format(
            "duel.fighter.fame",
            &[("fame", &fame.to_string()), ("level", &level.to_string())],
        ),
        units: units
            .iter()
            .map(|owned| {
                let seen = duel
                    .units
                    .iter()
                    .find(|seen| seen.owner == player && seen.unit == owned.card);
                let mut parts = vec![catalog.text(owned.card.unit.label_key())];
                parts.extend(unit_state(owned.card, seen, catalog));
                if owned.wounds > 0 {
                    parts.push(
                        catalog.format("units.wounded", &[("wounds", &owned.wounds.to_string())]),
                    );
                }
                parts.join(" · ")
            })
            .collect(),
    })
}

/// Spec #228 (C28) : une case par unité de l'autre que vise au moins une action légale, avec son
/// armure, cochée si elle est dans `selected`.
pub fn duel_effect_targets(
    view: &PlayerView,
    legal_actions: &[Action],
    selected: &[UnitCard],
    catalog: &Catalog,
) -> Vec<DiscardToggle> {
    let Some(duel) = view.duel.as_ref() else {
        return Vec::new();
    };
    let mut units: Vec<UnitCard> = Vec::new();
    for action in legal_actions {
        if let Action::OnDuelUnits { units: aimed, .. } = action {
            for unit in aimed {
                if !units.contains(unit) {
                    units.push(*unit);
                }
            }
        }
    }
    let other = opponent_of(duel, view.player);
    duel.units
        .iter()
        .filter(|seen| seen.owner == other && units.contains(&seen.unit))
        .map(|seen| DiscardToggle {
            label: catalog.format(
                "duel.effect_target",
                &[
                    ("unit", &catalog.text(seen.unit.unit.label_key())),
                    ("name", &display_name(view, other, catalog)),
                    ("armor", &seen.armor.to_string()),
                ],
            ),
            checked: selected.contains(&seen.unit),
            command: Command::ToggleDuelTarget(seen.unit),
        })
        .collect()
}

/// Issue #239 : « Cochez une unité de Sam dans Cibler » quand une action légale joue cette option
/// de `card` contre des unités de l'autre, mais qu'aucune n'est cochée : la raison du grisé.
pub(super) fn duel_target_reason(
    view: &PlayerView,
    legal_actions: &[Action],
    card: CardId,
    strong: bool,
    option: u8,
    catalog: &Catalog,
) -> Option<String> {
    let duel = view.duel.as_ref()?;
    let aimed = legal_actions.iter().any(|action| {
        matches!(action, Action::OnDuelUnits { action, .. } if matches!(
            **action,
            Action::PlayCard { card: played, play: CardPlay::Cast { option: chosen, black, .. } }
                if played == card && chosen == option && black.is_some() == strong))
    });
    aimed.then(|| {
        let other = display_name(view, opponent_of(duel, view.player), catalog);
        catalog.format("duel.choose_target", &[("name", &other)])
    })
}

/// Spec #228 (C28) : les actions dont l'écran se construit, aux mêmes places que `legal_actions` :
/// une action contre exactement les unités cochées devient l'action qu'elle enveloppe, pour que
/// la main, les unités et les compétences la proposent ; `Command::Play` garde sa place.
pub fn duel_shown_actions(legal_actions: &[Action], selected: &[UnitCard]) -> Vec<Action> {
    legal_actions
        .iter()
        .map(|action| match action {
            Action::OnDuelUnits { action, units }
                if !selected.is_empty()
                    && units.len() == selected.len()
                    && units.iter().all(|unit| selected.contains(unit)) =>
            {
                (**action).clone()
            }
            _ => action.clone(),
        })
        .collect()
}

/// L'adversaire de `player` dans le combat.
fn opponent_of(duel: &DuelView, player: PlayerId) -> PlayerId {
    if player == duel.aggressor {
        duel.defender
    } else {
        duel.aggressor
    }
}

/// Spec #228 (C30) : « Arbalétriers d'Utem : attaque annulée (−2) », par part annulée.
fn cancelled_lines(duel: &DuelView, catalog: &Catalog) -> Vec<String> {
    duel.contributions
        .iter()
        .filter(|contribution| contribution.cancelled)
        .map(|contribution| {
            catalog.format(
                "duel.cancelled",
                &[
                    ("unit", &catalog.text(contribution.unit.unit.label_key())),
                    ("points", &total(contribution.points).to_string()),
                ],
            )
        })
        .collect()
}

/// Spec #228 (C31) : le nom de l'effet source, renforcé s'il l'a été (Tornade, Frisson fatal).
fn source_name(source: ModifierSource, strong: bool, catalog: &Catalog) -> String {
    match source {
        ModifierSource::Card(card) => super::spells::spell_name(card, strong, catalog),
        ModifierSource::Unit(unit) => catalog.text(unit.unit.label_key()),
        ModifierSource::Skill(skill) => catalog.text(&skill.label_key()),
    }
}

/// Spec #228 (C29) : le texte d'une résistance perdue.
fn lost_resistance(resistance: Resistance, catalog: &Catalog) -> String {
    catalog.text(match resistance {
        Resistance::Fire => "combat.enemy.no_fire_resistance",
        Resistance::Physical => "duel.unit.no_physical_resistance",
        Resistance::Ice => "combat.enemy.no_resistances",
    })
}

/// Spec #228 (C31) : la ligne d'historique d'un effet sur une unité.
fn unit_record_line(record: &DuelRecord, catalog: &Catalog) -> Option<String> {
    match *record {
        DuelRecord::UnitAffected {
            unit,
            change,
            source,
            strong,
            armor,
            ..
        } => {
            let (key, extra) = match change {
                DuelUnitChange::ArmorReduced(_) => ("duel.history.unit_armor", armor.to_string()),
                DuelUnitChange::ResistancesLost => ("duel.history.unit_resistances", String::new()),
                DuelUnitChange::ResistanceLost(resistance) => (
                    "duel.history.unit_change",
                    lost_resistance(resistance, catalog),
                ),
                DuelUnitChange::FortificationLost => (
                    "duel.history.unit_change",
                    catalog.text("combat.enemy.no_fortification"),
                ),
                DuelUnitChange::Wounded => ("duel.history.unit_wounded", String::new()),
            };
            Some(catalog.format(
                key,
                &[
                    ("card", &source_name(source, strong, catalog)),
                    ("unit", &catalog.text(unit.unit.label_key())),
                    ("armor", &extra),
                    ("change", &extra),
                ],
            ))
        }
        DuelRecord::ContributionCancelled {
            unit,
            points,
            source,
            strong,
            ..
        } => Some(catalog.format(
            "duel.history.unit_cancelled",
            &[
                ("card", &source_name(source, strong, catalog)),
                ("unit", &catalog.text(unit.unit.label_key())),
                ("points", &total(points).to_string()),
            ],
        )),
        _ => None,
    }
}

/// Spec #228 (C29) : l'armure d'une unité, réduite « Armure 1 (au lieu de 4) », puis ses
/// résistances et sa fortification perdues dans le combat.
fn unit_state(
    unit: UnitCard,
    seen: Option<&arcanum_core::DuelUnitView>,
    catalog: &Catalog,
) -> Vec<String> {
    let Some(seen) = seen else {
        return vec![catalog.format(
            "unit.armor",
            &[("armor", &unit.unit.definition().armor.to_string())],
        )];
    };
    let mut parts = vec![if seen.armor < seen.printed_armor {
        catalog.format(
            "combat.enemy.armor_reduced",
            &[
                ("armor", &seen.armor.to_string()),
                ("printed", &seen.printed_armor.to_string()),
            ],
        )
    } else {
        catalog.format("unit.armor", &[("armor", &seen.armor.to_string())])
    }];
    // Spec #252 (C17) : les résistances qui comptent.
    if !seen.resistances.is_empty() {
        let list: Vec<String> = seen
            .resistances
            .iter()
            .map(|&resistance| catalog.text(crate::enemy_text::resistance_key(resistance)))
            .collect();
        parts.push(catalog.format("enemy.resistances", &[("list", &list.join(", "))]));
    }
    if let Some(changes) = &seen.changes {
        if changes.resistances_lost {
            parts.push(catalog.text("combat.enemy.no_resistances"));
        } else {
            parts.extend(
                changes
                    .lost
                    .iter()
                    .map(|&resistance| lost_resistance(resistance, catalog)),
            );
        }
        if changes.fortification_lost {
            parts.push(catalog.text("combat.enemy.no_fortification"));
        }
    }
    parts
}
