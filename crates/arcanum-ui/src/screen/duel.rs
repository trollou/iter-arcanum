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
    /// « Attaques à distance et de siège » ou « Attaques de mêlée ».
    pub phase: String,
    /// « Léa attaque », « Sam pare », « Léa assigne les dégâts » ; vide une fois fini.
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
    /// Spec #228 (C28) : une case par unité de l'autre qu'un effet peut viser, avec son armure.
    pub effect_targets: Vec<DiscardToggle>,
    /// Spec #228 (C30) : « Arbalétriers d'Utem : attaque annulée (−2) ».
    pub cancelled: Vec<String>,
    /// L'historique, une ligne par attaque, passe, parade et dégât (C41).
    pub history: Vec<String>,
    /// « Léa l'emporte, +5 gloire » ou « Nul : … », une fois fini (C41).
    pub outcome: Option<String>,
    /// « Assommé : 5 Blessures reçues dans ce combat. », pour le joueur de l'écran.
    pub knocked_out: Option<String>,
    /// MAQUETTE #252 (jamais fusionnée) : le nouvel écran, textes en dur.
    pub mock: DuelMock,
}

/// MAQUETTE #252 : ce que dessine le nouvel écran.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DuelMock {
    pub phases: Vec<super::combat::PhaseStep>,
    pub passed: Option<String>,
    pub action: String,
    pub button: Option<Button>,
    /// 0 : agresseur, 1 : défenseur.
    pub acting: Option<usize>,
    pub fighter_lines: Vec<Vec<String>>,
    pub block_lines: Vec<String>,
    /// Libellé, infobulle, commande, fait.
    pub rows: Vec<(String, String, Option<Command>, bool)>,
    pub history: Vec<(String, Vec<String>)>,
    pub result: Option<(String, Vec<String>)>,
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

/// Les actions légales de l'écran : la position d'une action, et un bouton de confirmation.
struct Actions<'a> {
    legal: &'a [Action],
    catalog: &'a Catalog,
}

impl Actions<'_> {
    fn position(&self, wanted: &Action) -> Option<usize> {
        self.legal.iter().position(|action| action == wanted)
    }

    fn button(&self, wanted: Action, label: String) -> Option<Button> {
        self.position(&wanted).map(|index| Button {
            label,
            command: Command::Play(index),
            shortcut: shortcut_label(Shortcut::Confirm, self.catalog),
        })
    }
}

/// Le joueur qui pare : l'adversaire de l'attaquant.
fn blocker_of(duel: &DuelView) -> PlayerId {
    opponent_of(duel, duel.attacker)
}

/// Le bouton qui valide l'étape : attaque ou passe, parade ou « ne pas parer ».
fn resolve_button(duel: &DuelView, actions: &Actions, catalog: &Catalog) -> Option<Button> {
    match duel.step {
        DuelStep::Attack => actions
            .button(
                Action::DeclareDuelAttack,
                catalog.text("combat.resolve_attack"),
            )
            .or_else(|| actions.button(Action::PassDuelAttack, catalog.text("duel.pass"))),
        DuelStep::Block => {
            let blocking = duel.block_in_progress.filter(|block| block.total > 0);
            actions.button(
                Action::DeclareDuelBlock,
                catalog.text(if blocking.is_some() {
                    "combat.resolve_block"
                } else {
                    "duel.no_block"
                }),
            )
        }
        DuelStep::Attendance | DuelStep::Damage => None,
    }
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

/// « Parade 5 ÷ 2 = 2 » à distance, « Parade 5 = 5 » en mêlée (C38).
fn reduction_line(duel: &DuelView, catalog: &Catalog) -> Option<String> {
    match duel.step {
        DuelStep::Block => duel
            .block_in_progress
            .filter(|block| block.total > 0)
            .map(|block| (block.total, block.reduction)),
        DuelStep::Damage => duel
            .block
            .filter(|block| block.total > 0)
            .map(|block| (block.total, block.reduction)),
        DuelStep::Attendance | DuelStep::Attack => None,
    }
    .map(|(block, reduction)| {
        catalog.format(
            match duel.phase {
                DuelPhase::Ranged => "duel.reduction_ranged",
                DuelPhase::Melee => "duel.reduction_melee",
            },
            &[
                ("block", &block.to_string()),
                ("reduction", &reduction.to_string()),
            ],
        )
    })
}

/// Un bouton par cible des dégâts (C39).
fn target_buttons(
    view: &PlayerView,
    duel: &DuelView,
    actions: &Actions,
    catalog: &Catalog,
) -> Vec<ActionButton> {
    let blocker = blocker_of(duel);
    duel.targets
        .iter()
        .map(|target| ActionButton {
            label: target_label(view, blocker, target.target, target.cost, catalog),
            command: actions
                .position(&Action::AssignDuelDamage {
                    target: target.target,
                })
                .filter(|_| target.affordable)
                .map(Command::Play),
        })
        .collect()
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

/// « Léa attaque », « Sam pare »… ; vide une fois fini, l'issue la remplace.
fn step_line(view: &PlayerView, duel: &DuelView, catalog: &Catalog) -> String {
    if duel.outcome.is_some() {
        return String::new();
    }
    let acting = if duel.step == DuelStep::Block {
        blocker_of(duel)
    } else {
        duel.attacker
    };
    catalog.format(
        match duel.step {
            DuelStep::Block => "duel.step.block",
            DuelStep::Damage => "duel.step.damage",
            DuelStep::Attendance | DuelStep::Attack => "duel.step.attack",
        },
        &[("name", &display_name(view, acting, catalog))],
    )
}

/// La fenêtre du combat entre joueurs, pour l'un des deux joueurs, la défense choisie (C37 à C41).
pub(super) fn duel_screen(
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
        catalog,
    };
    let opponent = opponent_of(duel, view.player);
    let assigning = duel.step == DuelStep::Damage && duel.outcome.is_none();
    let own = view.combat.as_ref().filter(|combat| combat.duel.is_some());
    Some(DuelScreen {
        title: catalog.format(
            "duel.title",
            &[("name", &display_name(view, opponent, catalog))],
        ),
        phase: catalog.text(match duel.phase {
            DuelPhase::Ranged => "duel.phase.ranged",
            DuelPhase::Melee => "duel.phase.melee",
        }),
        step: step_line(view, duel, catalog),
        siege_only: duel.siege_only.then(|| catalog.text("duel.siege_only")),
        fighters: [duel.aggressor, duel.defender]
            .into_iter()
            .filter_map(|player| fighter(view, player, catalog))
            .collect(),
        attack: attack_line(duel, catalog),
        cards: played_names(own, catalog),
        reduction: reduction_line(duel, catalog),
        damage_left: assigning
            .then(|| catalog.format("duel.damage_left", &[("damage", &duel.damage.to_string())])),
        targets: if assigning {
            target_buttons(view, duel, &actions, catalog)
        } else {
            Vec::new()
        },
        end_damage: actions
            .position(&Action::EndDuelDamage)
            .filter(|_| assigning)
            .map(|index| Button {
                label: catalog.format("duel.end_damage", &[("left", &duel.damage.to_string())]),
                command: Command::Play(index),
                shortcut: None,
            }),
        resolve: resolve_button(duel, &actions, catalog),
        effect_targets: duel_effect_targets(view, legal_actions, &[], catalog),
        cancelled: cancelled_lines(duel, catalog),
        history: history_lines(view, duel, catalog),
        outcome: duel
            .outcome
            .map(|winner| outcome_line(view, duel, winner, catalog)),
        knocked_out: own.filter(|combat| combat.knocked_out).map(|_| {
            catalog.format(
                "combat.knocked_out",
                &[("limit", &view.hand_limit.to_string())],
            )
        }),
        mock: mock(view, duel, legal_actions, catalog),
    })
}

// ------------------------------------------------------------------ MAQUETTE #252

fn mock(view: &PlayerView, duel: &DuelView, legal: &[Action], catalog: &Catalog) -> DuelMock {
    use super::combat::{PhaseStep, StepState};
    let name = |player: PlayerId| display_name(view, player, catalog);
    let actions = Actions { legal, catalog };
    let ended = duel.outcome.is_some();
    let blocker = blocker_of(duel);
    let acting = if duel.step == DuelStep::Block {
        blocker
    } else {
        duel.attacker
    };
    let other = opponent_of(duel, acting);
    let state = |index: usize| {
        let current = if ended {
            2
        } else if duel.phase == DuelPhase::Ranged {
            0
        } else {
            1
        };
        match index.cmp(&current) {
            std::cmp::Ordering::Less => StepState::Done,
            std::cmp::Ordering::Equal => StepState::Current,
            std::cmp::Ordering::Greater => StepState::Upcoming,
        }
    };
    let phases = ["Distance et siège", "Mêlée", "Issue"]
        .iter()
        .enumerate()
        .map(|(index, label)| PhaseStep {
            label: (*label).to_string(),
            state: state(index),
        })
        .collect();
    let last_pass = duel.history.iter().rev().find_map(|record| match record {
        DuelRecord::Pass { player } => Some(*player),
        _ => None,
    });
    let passed = (duel.passes == 1 && !ended)
        .then(|| last_pass.map(|player| format!("{} a passé", name(player))))
        .flatten();
    let attack_now = duel.attack.map(total).unwrap_or(0);
    let action = if ended {
        String::new()
    } else {
        let text = match duel.step {
            DuelStep::Attack if duel.phase == DuelPhase::Melee => {
                "attaquez, ou passez.".to_string()
            }
            DuelStep::Attack if duel.siege_only => format!(
                "attaquez de siège seulement ({} est fortifié), ou passez.",
                name(other)
            ),
            DuelStep::Attack => "attaquez à distance ou de siège, ou passez.".to_string(),
            DuelStep::Block => format!(
                "parez l'attaque de {} ({}), ou ne parez pas.",
                name(other),
                attack_line(duel, catalog).unwrap_or_default()
            ),
            DuelStep::Damage if duel.phase == DuelPhase::Melee => format!(
                "assignez {} dégât(s) : blessures, vol d'un artefact ou repousser.",
                duel.damage
            ),
            DuelStep::Damage => format!(
                "assignez {} dégât(s) à {} ou à ses unités.",
                duel.damage,
                name(other)
            ),
            DuelStep::Attendance => String::new(),
        };
        format!("{} : {text}", name(acting))
    };
    let button = if duel.step == DuelStep::Damage && !ended {
        actions
            .position(&Action::EndDuelDamage)
            .map(|index| Button {
                label: catalog.format("duel.end_damage", &[("left", &duel.damage.to_string())]),
                command: Command::Play(index),
                shortcut: None,
            })
    } else {
        resolve_button(duel, &actions, catalog).map(|mut button| {
            if duel.passes == 1 && button.label == catalog.text("duel.pass") {
                button.label = match duel.phase {
                    DuelPhase::Ranged => "Passer (fin des attaques à distance)".to_string(),
                    DuelPhase::Melee => "Passer (fin du combat : nul)".to_string(),
                };
            }
            button
        })
    };
    // Blessures reçues par joueur.
    let mut wounds = [0u32; 2];
    let mut exchange_attacker = duel.defender;
    for record in &duel.history {
        match *record {
            DuelRecord::Attack { attacker, .. } => exchange_attacker = attacker,
            DuelRecord::Pass { player } => exchange_attacker = opponent_of(duel, player),
            DuelRecord::Damage {
                target: DuelTarget::Hero,
                ..
            } => {
                let hit = opponent_of(duel, exchange_attacker);
                wounds[usize::from(hit == duel.defender)] += 1;
            }
            _ => {}
        }
    }
    let fighter_lines = [duel.aggressor, duel.defender]
        .into_iter()
        .enumerate()
        .map(|(index, player)| {
            let mut lines = Vec::new();
            if player == duel.defender {
                lines.push(catalog.text(match duel.attendance {
                    Some(arcanum_core::Attendance::Partial) => "duel.partial",
                    _ => "duel.full",
                }));
            } else {
                lines.push("Agresseur".to_string());
            }
            let (fame, level, hand) = if player == view.player {
                (view.fame, view.level, view.hand.len())
            } else {
                view.opponents
                    .iter()
                    .find(|other| other.player == player)
                    .map_or((0, 0, 0), |other| {
                        (other.fame, other.level, other.hand_size)
                    })
            };
            lines.push(format!("Gloire {fame} · niveau {level}"));
            lines.push(format!("Main : {hand}"));
            lines.push(format!("Blessures reçues : {}", wounds[index]));
            lines
        })
        .collect();
    // Parade.
    let mut block_lines = Vec::new();
    if duel.step == DuelStep::Block && !ended {
        let (block, reduction) = duel
            .block_in_progress
            .map_or((0, 0), |block| (block.total, block.reduction));
        let left = attack_now.saturating_sub(reduction);
        if block > 0 {
            block_lines.push(if left == 0 {
                format!("Votre parade {block} : attaque entièrement parée.")
            } else if reduction < block {
                format!(
                    "Votre parade {block} compte pour {reduction} : l'attaque passe de {attack_now} à {left}."
                )
            } else {
                format!("Votre parade {block} : l'attaque passe de {attack_now} à {left}.")
            });
        }
        if left == 0 {
            block_lines.push("Si vous validez : aucun dégât.".to_string());
        } else {
            let armor = u32::from(view.armor).max(1);
            let units = if view.units.is_empty() {
                ""
            } else {
                ", ou blesser une de vos unités"
            };
            block_lines.push(format!(
                "Si vous validez : {left} dégât(s) ; {} pourra vous infliger jusqu'à {} Blessure(s) (armure {armor}){units}.",
                name(other),
                left / armor
            ));
            if duel.phase == DuelPhase::Melee {
                block_lines.push(format!(
                    "En mêlée, {} pourra aussi vous repousser ou voler un de vos artefacts (5).",
                    name(other)
                ));
            }
        }
    }
    // Cibles en liste fixe.
    let mut rows = Vec::new();
    if duel.step == DuelStep::Damage && !ended {
        let armor = duel
            .targets
            .iter()
            .find(|target| target.target == DuelTarget::Hero)
            .map_or(0, |target| target.cost);
        // Les cibles prises dans l'échange, lues dans l'historique depuis la dernière parade.
        let since = duel
            .history
            .iter()
            .rposition(|record| matches!(record, DuelRecord::Block { .. }))
            .map_or(0, |index| index + 1);
        let done: Vec<DuelTarget> = duel.history[since..]
            .iter()
            .filter_map(|record| match record {
                DuelRecord::Damage { target, .. } => Some(*target),
                _ => None,
            })
            .filter(|target| *target != DuelTarget::Hero)
            .collect();
        let mut all: Vec<(DuelTarget, u32, bool)> = duel
            .targets
            .iter()
            .map(|target| (target.target, target.cost, target.affordable))
            .collect();
        for target in done {
            let cost = match target {
                DuelTarget::Unit(unit) => u32::from(unit.unit.definition().armor),
                _ => 5,
            };
            all.push((target, cost, false));
        }
        all.sort_by_key(|(target, ..)| match target {
            DuelTarget::Hero => 0,
            DuelTarget::Unit(_) => 1,
            DuelTarget::Artifact(_) => 2,
            DuelTarget::PushBack(_) => 3,
        });
        for (target, cost, affordable) in all {
            let taken = !duel.targets.iter().any(|seen| seen.target == target);
            let (label, tip) = match target {
                DuelTarget::Hero => (
                    format!("{} (héros) : 1 Blessure · {cost}", name(blocker)),
                    format!("{armor} dégâts par Blessure (armure {armor})."),
                ),
                DuelTarget::Unit(unit) => (
                    format!(
                        "{} : 1 Blessure · {cost}",
                        catalog.text(unit.unit.label_key())
                    ),
                    format!("Armure {}.", unit.unit.definition().armor),
                ),
                DuelTarget::Artifact(card) => (
                    format!("{} : voler · 5", card_name(card, catalog)),
                    "La carte de l'artefact au survol.".to_string(),
                ),
                DuelTarget::PushBack(hex) => (
                    format!("Repousser : {} · {cost}", place_name(view, hex, catalog)),
                    format!(
                        "{} va sur la case voisine : {}. Le combat finit : vous l'emportez, +{} gloire.",
                        name(blocker),
                        place_name(view, hex, catalog),
                        0
                    ),
                ),
            };
            let command = actions
                .position(&Action::AssignDuelDamage { target })
                .filter(|_| affordable && !taken)
                .map(Command::Play);
            rows.push((label, tip, command, taken));
        }
    }
    DuelMock {
        phases,
        passed,
        action,
        button,
        acting: (!ended).then_some(usize::from(acting == duel.defender)),
        fighter_lines,
        block_lines,
        rows,
        history: mock_history(view, duel, catalog),
        result: duel
            .outcome
            .map(|winner| mock_result(view, duel, winner, &wounds, catalog)),
    }
}

fn mock_points(points: ElementPoints) -> String {
    ELEMENTS
        .iter()
        .filter(|&&element| points.get(element) > 0)
        .map(|&element| {
            let amount = points.get(element);
            match element {
                Element::Physical => format!("{amount}"),
                Element::Fire => format!("{amount} de feu"),
                Element::Ice => format!("{amount} de glace"),
                Element::ColdFire => format!("{amount} de feu glacial"),
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn mock_history(
    view: &PlayerView,
    duel: &DuelView,
    catalog: &Catalog,
) -> Vec<(String, Vec<String>)> {
    let name = |player: PlayerId| display_name(view, player, catalog);
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    let mut opening = Vec::new();
    let mut phase = DuelPhase::Ranged;
    let mut attacker = duel.defender;
    let mut pending_pass: Option<PlayerId> = None;
    let push = |sections: &mut Vec<(String, Vec<String>)>, title: &str, line: String| {
        if sections.last().is_none_or(|(last, _)| last != title) {
            sections.push((title.to_string(), Vec::new()));
        }
        if let Some((_, lines)) = sections.last_mut() {
            lines.push(line);
        }
    };
    let title_of = |phase: DuelPhase| match phase {
        DuelPhase::Ranged => "Attaques à distance et de siège",
        DuelPhase::Melee => "Attaques de mêlée",
    };
    for record in &duel.history {
        if !matches!(record, DuelRecord::Pass { .. })
            && let Some(player) = pending_pass.take()
        {
            push(
                &mut sections,
                title_of(phase),
                format!("{} passe", name(player)),
            );
        }
        match *record {
            DuelRecord::Attended { player, full } => opening.push(format!(
                "{} choisit la défense {}",
                name(player),
                if full { "complète" } else { "partielle" }
            )),
            DuelRecord::Attack {
                attacker: who,
                phase: at,
                points,
            } => {
                attacker = who;
                let line = match at {
                    DuelPhase::Ranged => {
                        format!("{} attaque à distance : {}", name(who), mock_points(points))
                    }
                    DuelPhase::Melee => format!("{} attaque : {}", name(who), mock_points(points)),
                };
                push(&mut sections, title_of(phase), line);
            }
            DuelRecord::Pass { player } => {
                attacker = opponent_of(duel, player);
                if let Some(first) = pending_pass.take() {
                    let line = match phase {
                        DuelPhase::Ranged => format!(
                            "{} et {} passent : fin des attaques à distance",
                            name(first),
                            name(player)
                        ),
                        DuelPhase::Melee => format!(
                            "{} et {} passent : fin du combat, nul",
                            name(first),
                            name(player)
                        ),
                    };
                    push(&mut sections, title_of(phase), line);
                    phase = DuelPhase::Melee;
                } else {
                    pending_pass = Some(player);
                }
            }
            DuelRecord::Block {
                blocker,
                total,
                reduction,
                damage,
            } => {
                let who = name(blocker);
                let line = if total == 0 {
                    format!("{who} ne pare pas : {damage} dégât(s)")
                } else if damage == 0 && reduction < total {
                    format!(
                        "{who} pare {total}, qui compte pour {reduction} : attaque entièrement parée"
                    )
                } else if damage == 0 {
                    format!("{who} pare {total} : attaque entièrement parée")
                } else if reduction < total {
                    format!("{who} pare {total}, qui compte pour {reduction} : reste {damage}")
                } else {
                    format!("{who} pare {total} : reste {damage}")
                };
                push(&mut sections, title_of(phase), line);
            }
            DuelRecord::Damage { target, cost } => {
                let hit = opponent_of(duel, attacker);
                let line = match target {
                    DuelTarget::Hero => format!(
                        "{} blesse {} ({cost} dégâts) : 1 Blessure",
                        name(attacker),
                        name(hit)
                    ),
                    DuelTarget::Unit(unit) => format!(
                        "{} blesse une unité de {} : {} ({cost} dégâts)",
                        name(attacker),
                        name(hit),
                        catalog.text(unit.unit.label_key())
                    ),
                    DuelTarget::Artifact(card) => format!(
                        "{} vole un artefact à {} : {} (5 dégâts)",
                        name(attacker),
                        name(hit),
                        card_name(card, catalog)
                    ),
                    DuelTarget::PushBack(hex) => format!(
                        "{} repousse {} : {} ({cost} dégâts)",
                        name(attacker),
                        name(hit),
                        place_name(view, hex, catalog)
                    ),
                };
                push(&mut sections, title_of(phase), line);
            }
            DuelRecord::DamageLost { lost } => {
                push(
                    &mut sections,
                    title_of(phase),
                    format!("{lost} dégât(s) perdu(s)"),
                );
            }
            DuelRecord::UnitAffected { .. } | DuelRecord::ContributionCancelled { .. } => {
                if let Some(line) = unit_record_line(record, catalog) {
                    push(&mut sections, title_of(phase), line);
                }
            }
            DuelRecord::Ended { winner, .. } => {
                let line = match winner {
                    Some(_) => outcome_line(view, duel, winner, catalog),
                    None => outcome_line(view, duel, None, catalog),
                };
                push(&mut sections, "Issue", line);
            }
        }
    }
    if let Some(player) = pending_pass {
        push(
            &mut sections,
            title_of(phase),
            format!("{} passe", name(player)),
        );
    }
    if !opening.is_empty() {
        sections.insert(0, (String::new(), opening));
    }
    sections
}

fn mock_result(
    view: &PlayerView,
    duel: &DuelView,
    winner: Option<PlayerId>,
    wounds: &[u32; 2],
    catalog: &Catalog,
) -> (String, Vec<String>) {
    let name = |player: PlayerId| display_name(view, player, catalog);
    let title = winner.map_or("Nul".to_string(), |winner| {
        format!("{} l'emporte", name(winner))
    });
    let mut lines = Vec::new();
    let fame = duel.history.iter().find_map(|record| match record {
        DuelRecord::Ended { fame, .. } => Some(*fame),
        _ => None,
    });
    if let (Some(winner), Some(fame)) = (winner, fame) {
        lines.push(format!("{} : +{fame} gloire", name(winner)));
    }
    for (index, player) in [duel.aggressor, duel.defender].into_iter().enumerate() {
        lines.push(match wounds[index] {
            0 => format!("{} : aucune Blessure", name(player)),
            count => format!("{} : {count} Blessure(s) reçue(s)", name(player)),
        });
    }
    let mut attacker = duel.defender;
    for record in &duel.history {
        match *record {
            DuelRecord::Attack { attacker: who, .. } => attacker = who,
            DuelRecord::Pass { player } => attacker = opponent_of(duel, player),
            DuelRecord::Damage { target, .. } => {
                let hit = opponent_of(duel, attacker);
                match target {
                    DuelTarget::Unit(unit) => lines.push(format!(
                        "Unité blessée : {} ({})",
                        catalog.text(unit.unit.label_key()),
                        name(hit)
                    )),
                    DuelTarget::Artifact(card) => lines.push(format!(
                        "Artefact volé par {} : {}",
                        name(attacker),
                        card_name(card, catalog)
                    )),
                    DuelTarget::PushBack(hex) => lines.push(format!(
                        "{} part sur la case voisine : {}",
                        name(hit),
                        place_name(view, hex, catalog)
                    )),
                    DuelTarget::Hero => {}
                }
            }
            _ => {}
        }
    }
    if winner.is_none() {
        lines.push(format!(
            "{} revient sur sa case de départ",
            name(duel.aggressor)
        ));
    }
    (title, lines)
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

/// Le bouton d'une cible des dégâts (C39).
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
            "duel.target_hero",
            &[
                ("name", &display_name(view, blocker, catalog)),
                ("cost", &cost),
            ],
        ),
        DuelTarget::Unit(unit) => catalog.format(
            "duel.target_unit",
            &[
                ("unit", &catalog.text(unit.unit.label_key())),
                ("cost", &cost),
            ],
        ),
        DuelTarget::Artifact(card) => {
            catalog.format("duel.steal", &[("artifact", &card_name(card, catalog))])
        }
        DuelTarget::PushBack(hex) => catalog.format(
            "duel.push",
            &[
                ("terrain", &place_name(view, hex, catalog)),
                ("cost", &cost),
            ],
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

/// L'historique du combat (C41) : l'attaquant de chaque échange nomme les vols, le pareur les
/// Blessures et le repousser.
fn history_lines(view: &PlayerView, duel: &DuelView, catalog: &Catalog) -> Vec<String> {
    let name = |player: PlayerId| display_name(view, player, catalog);
    let other = |player: PlayerId| opponent_of(duel, player);
    let mut attacker = duel.defender;
    duel.history
        .iter()
        .filter_map(|record| match *record {
            DuelRecord::Attack {
                attacker: who,
                phase,
                points,
            } => {
                attacker = who;
                Some(catalog.format(
                    "duel.history.attack",
                    &[
                        ("name", &name(who)),
                        ("cards", &attack_text(points, phase, false, catalog)),
                        ("total", &total(points).to_string()),
                    ],
                ))
            }
            DuelRecord::Pass { player } => {
                attacker = other(player);
                Some(catalog.format("duel.history.pass", &[("name", &name(player))]))
            }
            DuelRecord::Block {
                blocker,
                total,
                damage,
                ..
            } => Some(catalog.format(
                "duel.history.block",
                &[
                    ("name", &name(blocker)),
                    ("total", &total.to_string()),
                    ("damage", &damage.to_string()),
                ],
            )),
            DuelRecord::Damage { target, .. } => Some(match target {
                DuelTarget::Hero => {
                    catalog.format("duel.history.wound", &[("target", &name(other(attacker)))])
                }
                DuelTarget::Unit(unit) => catalog.format(
                    "duel.history.wound",
                    &[("target", &catalog.text(unit.unit.label_key()))],
                ),
                DuelTarget::Artifact(card) => catalog.format(
                    "duel.history.steal",
                    &[
                        ("name", &name(attacker)),
                        ("artifact", &card_name(card, catalog)),
                    ],
                ),
                DuelTarget::PushBack(_) => {
                    catalog.format("duel.history.push", &[("name", &name(other(attacker)))])
                }
            }),
            DuelRecord::UnitAffected { .. } | DuelRecord::ContributionCancelled { .. } => {
                unit_record_line(record, catalog)
            }
            DuelRecord::Attended { .. }
            | DuelRecord::DamageLost { .. }
            | DuelRecord::Ended { .. } => None,
        })
        .collect()
}

/// « Léa l'emporte, +5 gloire » ou « Nul : Léa revient sur sa case de départ » (C41).
fn outcome_line(
    view: &PlayerView,
    duel: &DuelView,
    winner: Option<PlayerId>,
    catalog: &Catalog,
) -> String {
    match winner {
        Some(winner) => {
            let fame = duel
                .history
                .iter()
                .find_map(|record| match record {
                    DuelRecord::Ended { fame, .. } => Some(*fame),
                    _ => None,
                })
                .unwrap_or(0);
            catalog.format(
                "duel.outcome.win",
                &[
                    ("name", &display_name(view, winner, catalog)),
                    ("fame", &fame.to_string()),
                ],
            )
        }
        None => catalog.format(
            "duel.outcome.draw",
            &[("name", &display_name(view, duel.aggressor, catalog))],
        ),
    }
}

/// La colonne d'un joueur : portrait, « Léa · Arythea », armure et unités.
fn fighter(view: &PlayerView, player: PlayerId, catalog: &Catalog) -> Option<DuelFighter> {
    let hero = hero_of(view, player)?;
    let (armor, units) = if player == view.player {
        (view.armor, view.units.as_slice())
    } else {
        let other = view.opponents.iter().find(|other| other.player == player)?;
        (level_token(other.level).armor, other.units.as_slice())
    };
    Some(DuelFighter {
        portrait: HeroPortrait {
            image: hero_figure_image(hero),
            fallback: hero_color(hero),
            name: catalog.text(hero.label_key()),
        },
        title: name_and_hero(view, player, hero, catalog),
        armor: catalog.format("unit.armor", &[("armor", &armor.to_string())]),
        units: units
            .iter()
            .map(|owned| {
                let seen = view.duel.as_ref().and_then(|duel| {
                    duel.units
                        .iter()
                        .find(|seen| seen.owner == player && seen.unit == owned.card)
                });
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
