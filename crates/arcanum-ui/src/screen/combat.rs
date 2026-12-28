//! Écran de combat (spec 031, Q11) : de « Engager le combat » à « Terminer le combat », il prend
//! la place du plateau de jeu.

use super::*;
use crate::enemy_icon_value;
use arcanum_core::{DamagePreview, HeroDamagePreview, UndamageableReason, UndoStatus};

/// Ce que l'écran retient du combat en cours, jamais le moteur : « Voir le plateau ». Spec #277
/// (C19) : plus de cibles cochées, la cible choisie est l'attaque déclarée du moteur.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CombatChoice {
    pub viewing_board: bool,
    /// Spec #277 (C29) : le rang, dans `Combat::history`, de la première ligne pas encore
    /// montrée en bilan des coups reçus, remis à jour à chaque commande du joueur.
    pub taken_from: Option<usize>,
}

/// Spec #277 (C17) : pendant ce délai après un changement de libellé du bouton principal, ni lui,
/// ni l'étape suivante, ni Entrée n'agissent (garde contre le double-clic), en secondes.
pub const PRIMARY_GUARD_SECONDS: f64 = 0.5;

/// Spec #277 (C17) : le bouton principal agit, `now` secondes, s'il a changé de sens à
/// `changed_at` (la même horloge).
pub fn primary_armed(changed_at: f64, now: f64) -> bool {
    now - changed_at >= PRIMARY_GUARD_SECONDS
}

/// Spec #277 (C15) : le bouton principal de la barre d'action, toujours à la même place, qui dit
/// ce qu'il fait ; sans commande, grisé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimaryButton {
    pub label: String,
    pub command: Option<Command>,
    /// « Entrée » (C16).
    pub shortcut: Option<String>,
    /// Spec #277 (C33) : mis en avant quand le dernier ennemi est tombé.
    pub emphasized: bool,
    /// Spec #277 (C35) : « Sans parade : 7 dégât(s), 4 Blessure(s) » sur « Ne pas parer ».
    pub tooltip: Option<String>,
}

/// L'écran de combat, déjà traduit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatScreen {
    /// « Combat ».
    pub title: String,
    /// Les quatre phases puis « Fin du combat », dans l'ordre (spec #277, C12).
    pub phases: Vec<PhaseStep>,
    /// La consigne de la barre d'action (spec #130 ; spec #277, C20), absente hors des quatre
    /// phases.
    pub hint: Option<String>,
    /// Le bouton principal de la barre d'action (spec #277, C15) ; aucun pendant l'assignation
    /// des dégâts.
    pub primary: Option<PrimaryButton>,
    /// « Annuler » l'attaque ou la parade insuffisante, à gauche du bouton principal (spec
    /// #277, C22).
    pub cancel: Option<Button>,
    /// « Voir le plateau », ou « Retour au combat » quand le plateau est montré.
    pub board_toggle: Button,
    /// Le plateau de jeu est montré à la place de l'écran de combat.
    pub viewing_board: bool,
    /// En phase d'attaque à distance, si un Invocateur est en jeu : sa créature sera tirée au
    /// début de la phase de parade, sans retour en arrière (spec 033, Q1).
    pub summon_warning: Option<String>,
    /// Une carte par ennemi, dans l'ordre du combat.
    pub enemies: Vec<EnemyCard>,
    /// L'attaque ou la parade en cours.
    pub in_progress: Option<InProgressPanel>,
    /// Le panneau de l'attaque ou de la parade qui s'ouvrirait, à 0 point (« 0 / 4 »), contre un
    /// seul ennemi (spec #369, C10 à C13).
    pub expected: Option<InProgressPanel>,
    /// Issue #419 : à plusieurs cibles, la conversion qui attend leur choix, grisée.
    pub awaiting_conversion: Option<AwaitingConversion>,
    /// « Assommé : 6 Blessures reçues dans ce combat. » (la limite de main du niveau), sous le titre de la phase (spec 034).
    pub knocked_out: Option<String>,
    /// En phase d'assignation des dégâts : un bloc par ennemi dont les dégâts sont à assigner
    /// (spec 042), dans la barre d'action (spec #277, C26).
    pub damage: Vec<DamageGroup>,
    /// Spec #277 (C27) : « Golems gardiens : déjà blessée », sous les boutons d'assignation.
    pub excluded_units: Vec<String>,
    /// Spec #277 (C29) : le bilan des coups reçus, une ligne par coup, jusqu'à la commande
    /// suivante du joueur.
    pub taken: Vec<String>,
    /// Spec #277 (C35) : « Sans parade : 7 dégât(s), 4 Blessure(s) », en phase de parade, à
    /// partir de deux ennemis qui attaquent sans être parés.
    pub no_block_cost: Option<String>,
    /// « Vos unités ne participent pas à ce combat », pendant l'incendie d'un monastère, à la
    /// place des capacités d'unités (spec 041).
    pub units_excluded: Option<String>,
    /// « Règles de Nuit : le mana or ne paie rien », au donjon et au tombeau (spec 044, C44).
    pub night_rules: Option<String>,
    /// Spec #197 (C37) : « Assaut coopératif : votre part, … », en tête du combat.
    pub cooperative_share: Option<String>,
}

/// « Rôdeurs : 4 dégâts à assigner », et un bouton par destination possible (spec 042).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DamageGroup {
    pub text: String,
    pub buttons: Vec<DamageButton>,
}

/// Spec #277 (C26, C28) : un bouton d'assignation, dont le libellé dit la conséquence, et
/// l'unité qu'il vise (`None` pour le héros).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DamageButton {
    pub label: String,
    pub command: Command,
    pub unit: Option<UnitCard>,
}

/// Une phase dans les étapes du haut de l'écran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseStep {
    pub label: String,
    pub state: StepState,
    /// Spec #277 (C13) : seule l'étape suivante en a une, celle du bouton principal.
    pub command: Option<Command>,
    /// Spec #277 (C13, C14) : ce qui vient ensuite, ou pourquoi l'étape est verrouillée.
    pub tooltip: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Done,
    Current,
    Upcoming,
}

/// Bouton qui peut être grisé : sans commande, il ne fait rien.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionButton {
    pub label: String,
    pub command: Option<Command>,
}

/// Une conversion montrée grisée : son libellé et, au survol, ce qu'il faut faire d'abord.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwaitingConversion {
    pub label: String,
    pub tooltip: String,
}

/// La carte d'un ennemi du combat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnemyCard {
    pub hex: Hex,
    pub token: EnemyToken,
    /// Sa figurine, la même que sur le plateau de jeu (spec 075, C20b), et sa couleur de repli.
    pub image: crate::ImageId,
    pub fallback: eframe::egui::Color32,
    /// Socle sous la figurine, à la couleur de sa catégorie (spec #14, C13).
    pub base: eframe::egui::Color32,
    /// « Rôdeurs », sans la famille (spec 070, C13).
    pub name: String,
    /// « orques maraudeurs » : l'infobulle du jeton (spec 070, C13).
    pub family: String,
    /// Armure, attaque à l'icône de son élément (ou « invocation »), Gloire (spec 071, C8 et C9).
    pub values: Vec<crate::ValuePiece>,
    /// Ses capacités, une icône chacune, sans valeur, avec leur règle (spec 033 ; spec #27, C3).
    pub abilities: Vec<crate::IconValue>,
    /// Ses résistances, une icône chacune, sans valeur (spec 032 ; spec 071, C10).
    pub resistances: Vec<crate::IconValue>,
    /// « paré » ou « vaincu », ou ce qui l'empêche d'être ciblé (« fortifié : siège seulement ») ;
    /// rien quand il n'y a rien à dire (spec 070, C14).
    pub status: Option<String>,
    /// Vaincu : la carte est grisée.
    pub defeated: bool,
    /// Visé par l'attaque ou la parade en cours.
    pub engaged: bool,
    /// Case « cible » d'un sort ou d'un artefact qui vise des ennemis (issue privée 258, spec 055).
    pub target: Option<DiscardToggle>,
    /// Spec #277 (C19) : cliquer la carte cible ou retire l'ennemi de l'attaque ; le libellé est
    /// l'infobulle (« Cibler Rôdeurs »), sans commande une fois une carte jouée.
    pub toggle: Option<ActionButton>,
    /// Spec #277 (C19) : une cible de l'attaque en cours.
    pub targeted: bool,
    /// Spec #277 (C34) : paré, bouclier et attaque barrée sur sa carte.
    pub blocked: bool,
    /// Spec #277 (C30) : il vient de frapper (bilan des coups), sa carte tremble.
    pub struck: bool,
    /// « Parer … », quand la parade est légale.
    pub block: Option<Button>,
    /// La créature invoquée par cet Invocateur, pendant la parade et les dégâts (spec 033).
    pub summoned: Option<SummonedCard>,
    /// « À parer : 14 (vif, 2 × 7) » ou « À vaincre : 3 », en évidence sur la carte (spec #369, C8,
    /// C9), avec l'icône de la phase.
    pub goal: Option<crate::IconValue>,
    /// « Si non paré : 7 dégâts, 4 blessure(s) », en phase de parade pour un ennemi qui attaque, ni
    /// paré ni vaincu (spec 033, Q4 ; spec 070, C16) ; vide sinon.
    pub stakes: Vec<String>,
    /// « Dans ce combat (2) », replié par défaut ; rien sans ligne (spec 070, C15).
    pub history_title: Option<String>,
    /// Ce qui lui est arrivé dans ce combat, dans l'ordre.
    pub history: Vec<String>,
}

/// La créature invoquée, dans la carte de son Invocateur (spec 033).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SummonedCard {
    pub token: EnemyToken,
    /// « Invoque : Minotaure ».
    pub title: String,
    /// Ses valeurs en icônes, comme celles de la carte d'ennemi (spec 071, C11).
    pub values: Vec<crate::ValuePiece>,
    /// Ses capacités en icônes, comme celles de la carte d'ennemi (spec #27, C7).
    pub abilities: Vec<crate::IconValue>,
    /// « retirée après les dégâts, sans gloire ».
    pub note: String,
}

/// L'attaque ou la parade en cours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InProgressPanel {
    /// Noms des cartes jouées, dans l'ordre, suivis de « ÷2 » quand elles comptent à moitié
    /// (spec 032).
    pub cards: Vec<String>,
    /// « Il faut la somme des armures : 3 + 3 = 6 », pour une attaque.
    pub needed: Option<String>,
    /// « Le groupe partage : résistance physique, des Cogneurs », pour une attaque dont une cible
    /// a une résistance, ou est fortifiée en phase d'attaque à distance (spec 032).
    pub shared: Option<String>,
    /// « Contre une attaque de glace, … », pour une parade contre une attaque élémentaire.
    pub block_rule: Option<String>,
    /// « Vif : il faut parer le double de son attaque, 2 × 7 = 14 » (spec 033).
    pub swift: Option<String>,
    /// « Divisées par deux : (2 + 1) ÷ 2 = 1 · Autres : 3 », s'il y a des points divisés.
    pub calculation: Option<String>,
    /// L'icône de la phase (arc, épée) ou la rondache, et « 3 / 6 » : le total qui compte sur ce
    /// qu'il faut (spec 071, C12).
    pub total: crate::IconValue,
    /// « Mouvement en Attaque (2 restant) » ou « Influence en Parade (4 restante) » : un point
    /// converti par clic, quand l'action est légale (spec 052, C28, C29, C31 ; Q4).
    pub conversion: Option<Button>,
    /// « Ajouter l'Attaque de feu 4 » : l'attaque différée du Bouclier ardent, quand l'action est
    /// légale (spec 054, C19).
    pub deferred_attack: Option<Button>,
}

/// L'écran de combat, tant qu'un combat est engagé et pas terminé ; calculé depuis la vue seule.
pub fn combat_screen(
    view: &PlayerView,
    legal_actions: &[Action],
    choice: &CombatChoice,
    undo: UndoStatus,
    catalog: &Catalog,
) -> Option<CombatScreen> {
    // Spec #194 : le combat entre joueurs a sa propre fenêtre (`duel_screen`).
    let combat = view
        .combat
        .as_ref()
        .filter(|combat| !combat.ended && combat.duel.is_none())?;
    // Spec 044 : le combat d'un donjon ou d'un tombeau, seul et sous les règles de Nuit.
    let night_site = view
        .adventure
        .and_then(|hex| site_at(view, hex))
        .is_some_and(is_night_site);
    let current = PHASES.iter().position(|phase| *phase == combat.phase);
    // Spec #277 (C33) : le dernier ennemi est tombé.
    let victory = combat.enemies.iter().all(|enemy| enemy.defeated);
    let primary = primary_choice(combat, legal_actions, undo).map(|(key, index)| PrimaryButton {
        label: catalog.text(key),
        command: index.map(Command::Play),
        shortcut: shortcut_label(Shortcut::Confirm, catalog),
        emphasized: victory && key == "combat.primary.end",
        // Spec #277 (C35) : ce que coûte de ne rien parer, même contre un seul ennemi.
        tooltip: (key == "combat.primary.no_block")
            .then(|| no_block_cost(view, combat, catalog))
            .flatten(),
    });
    let phases = phase_steps(
        view,
        combat,
        legal_actions,
        current,
        primary.as_ref(),
        catalog,
    );
    // Spec #277 (C19) : les ennemis qu'une attaque de cette phase peut viser ; à partir de deux,
    // leurs cartes se cliquent.
    let targetable = combat.attack_targets();
    // Spec #277 (C29, C30) : les lignes de l'historique apparues depuis la dernière commande.
    let taken_from = choice
        .taken_from
        .map_or(combat.history.len(), |from| from.min(combat.history.len()));
    let enemies = enemy_cards(
        view,
        combat,
        legal_actions,
        &targetable,
        taken_from,
        undo,
        catalog,
    );
    let damage = damage_groups(view, combat, legal_actions, catalog);
    Some(CombatScreen {
        title: catalog.text("combat.title"),
        phases,
        hint: if victory {
            Some(victory_line(combat, catalog))
        } else {
            current.map(|index| hint(combat, index, &targetable, catalog))
        },
        primary,
        cancel: cancel_command(combat, undo).map(|command| Button {
            label: catalog.text("combat.cancel"),
            command,
            shortcut: shortcut_label(Shortcut::Cancel, catalog),
        }),
        board_toggle: Button {
            label: catalog.text(if choice.viewing_board {
                "combat.back"
            } else {
                "combat.show_board"
            }),
            command: Command::ToggleCombatBoard,
            shortcut: None,
        },
        viewing_board: choice.viewing_board,
        summon_warning: summon_warning(combat, catalog),
        enemies,
        in_progress: in_progress_panel(combat, view, legal_actions, catalog),
        expected: opening(combat, &targetable)
            .and_then(|combat| in_progress_panel(&combat, view, legal_actions, catalog)),
        awaiting_conversion: awaiting_conversion(view, combat, legal_actions, catalog),
        // Spec 035 : le seuil est la limite de main du niveau.
        knocked_out: combat.knocked_out.then(|| {
            catalog.format(
                "combat.knocked_out",
                &[("limit", &view.hand_limit.to_string())],
            )
        }),
        excluded_units: if damage.is_empty() {
            Vec::new()
        } else {
            excluded_units(view, catalog)
        },
        damage,
        taken: combat.history[taken_from..]
            .iter()
            .filter_map(|record| taken_line(combat, record, catalog))
            .collect(),
        no_block_cost: (unblocked_attackers(combat).count() >= 2)
            .then(|| no_block_cost(view, combat, catalog))
            .flatten(),
        // Spec 041 : le combat d'un incendie se fait sans les unités.
        // Spec 041 et 044 : sans les unités pendant un incendie, au donjon et au tombeau.
        units_excluded: (view.burning.is_some() || night_site)
            .then(|| catalog.text("burn.no_units")),
        night_rules: night_site.then(|| catalog.text("combat.night_rules")),
        cooperative_share: super::share_line(view, catalog),
    })
}

/// Les cartes des ennemis du combat, avec ce que chacune montre de l'état en cours.
fn enemy_cards(
    view: &PlayerView,
    combat: &Combat,
    legal_actions: &[Action],
    targetable: &[EnemyToken],
    taken_from: usize,
    undo: UndoStatus,
    catalog: &Catalog,
) -> Vec<EnemyCard> {
    let toggles = targetable.len() >= 2;
    let blockable = legal_actions
        .iter()
        .filter(|action| matches!(action, Action::DeclareBlock { .. }))
        .count();
    let struck = struck_enemies(&combat.history[..taken_from], &combat.history);
    let engaged: Vec<EnemyToken> = match &combat.in_progress {
        Some(InProgress::Attack { targets, .. }) => targets.clone(),
        Some(InProgress::Block { target, .. }) => vec![*target],
        // Spec #194 : l'écran du combat entre joueurs viendra au fil 2.
        Some(InProgress::DuelBlock { .. }) | None => Vec::new(),
    };
    let context = EnemyContext {
        view,
        combat,
        legal_actions,
        undo,
        targetable,
        toggles,
        blockable,
        struck: &struck,
        engaged: &engaged,
    };
    let enemies: Vec<EnemyCard> = combat
        .enemies
        .iter()
        .map(|enemy| enemy_card(&context, enemy, catalog))
        .collect();
    enemies
}

/// Ce que `enemy_card` lit de l'état du combat, regroupé pour ne pas multiplier les paramètres.
struct EnemyContext<'a> {
    view: &'a PlayerView,
    combat: &'a Combat,
    legal_actions: &'a [Action],
    undo: UndoStatus,
    targetable: &'a [EnemyToken],
    toggles: bool,
    blockable: usize,
    struck: &'a [EnemyToken],
    engaged: &'a [EnemyToken],
}

/// La carte d'un ennemi à l'écran du combat.
fn enemy_card(context: &EnemyContext, enemy: &CombatEnemy, catalog: &Catalog) -> EnemyCard {
    let EnemyContext {
        view,
        combat,
        legal_actions,
        undo,
        targetable,
        toggles,
        blockable,
        struck,
        engaged,
    } = *context;
    let history: Vec<String> = combat
        .history
        .iter()
        .filter_map(|record| history_line(record, enemy.token, catalog))
        .collect();
    EnemyCard {
            hex: enemy.hex,
            token: enemy.token,
            image: crate::figure_image(enemy.token.enemy()),
            fallback: crate::enemy_color(enemy.token.color()),
            base: crate::enemy_color(enemy.token.color()),
            values: combat_enemy_values(enemy, catalog),
            abilities: enemy_abilities(enemy, catalog),
            resistances: resistance_icons(&enemy.effective_resistances(), catalog),
            status: status(enemy, combat.phase, catalog),
            defeated: enemy.defeated,
            engaged: engaged.contains(&enemy.token),
            target: None,
            toggle: (toggles && targetable.contains(&enemy.token))
                .then(|| target_toggle(combat, enemy.token, legal_actions, undo, catalog))
                .flatten(),
            targeted: matches!(&combat.in_progress,
                Some(InProgress::Attack { targets, .. }) if targets.contains(&enemy.token)),
            blocked: enemy.blocked,
            struck: struck.contains(&enemy.token),
            // Spec #277 (Interface) : « Parer » seulement quand plusieurs ennemis peuvent être
            // parés ; contre un seul, la première carte de Parade ouvre la parade (C4).
            block: legal_actions
                .iter()
                .position(|action| {
                    matches!(action, Action::DeclareBlock { target } if *target == enemy.token)
                })
                .filter(|_| blockable > 1)
                .map(|index| Button {
                    label: catalog.text("combat.block"),
                    command: Command::Play(index), shortcut: None,
                }),
            summoned: enemy.summoned.map(|token| SummonedCard {
                token,
                title: catalog.format(
                    "combat.enemy.summons",
                    &[("monster", &catalog.text(token.enemy().label_key()))],
                ),
                values: enemy_values(
                    token,
                    token.enemy().definition().armor,
                    attack_value(token),
                    catalog,
                ),
                abilities: token_ability_icons(token, catalog),
                note: catalog.text("combat.enemy.summoned_note"),
            }),
            goal: goal(combat, enemy, targetable, catalog),
            stakes: (combat.phase == CombatPhase::Block && !enemy.defeated && !enemy.blocked)
                .then(|| stakes(enemy, view.armor, catalog))
                .flatten()
                .unwrap_or_default(),
            history_title: (!history.is_empty()).then(|| {
                catalog.format(
                    "combat.history.count",
                    &[("count", &history.len().to_string())],
                )
            }),
            history,
            name: catalog.text(enemy.token.enemy().label_key()),
            family: catalog.text(enemy.token.enemy().definition().color.label_key()),
        }
}

/// Spec #277 (C15) : la clé du bouton principal et l'action légale qu'il joue (son rang dans
/// `legal_actions`) ; `None` pendant l'assignation des dégâts. Une attaque ou une parade qui ne
/// suffit pas et peut s'annuler ne se valide pas d'ici (spec 070) ; sans retour en arrière, elle se
/// valide (spec 070, L3).
fn primary_choice(
    combat: &Combat,
    legal_actions: &[Action],
    undo: UndoStatus,
) -> Option<(&'static str, Option<usize>)> {
    let position = |wanted: Action| legal_actions.iter().position(|action| *action == wanted);
    if legal_actions
        .iter()
        .any(|action| matches!(action, Action::AssignDamage { .. }))
    {
        return None;
    }
    let resolve =
        |wanted: Action| position(wanted).filter(|_| cancel_command(combat, undo).is_none());
    match &combat.in_progress {
        Some(InProgress::Attack { .. }) => {
            return Some(("combat.resolve_attack", resolve(Action::ResolveAttack)));
        }
        Some(InProgress::Block { .. }) => {
            return Some(("combat.resolve_block", resolve(Action::ResolveBlock)));
        }
        Some(InProgress::DuelBlock { .. }) => return None,
        None => {}
    }
    // Issue #8 : l'invocation attend le choix de la Bannière de terreur.
    if let Some(index) = position(Action::CallSummons) {
        return Some(("combat.call_summons", Some(index)));
    }
    // Spec 031, L4 : sans ennemi restant, « Fin du combat » saute les phases suivantes.
    if let Some(index) = position(Action::EndCombat) {
        return Some(("combat.primary.end", Some(index)));
    }
    let key = match combat.phase {
        CombatPhase::RangedAndSiege => "combat.primary.to_block",
        CombatPhase::Block if unblocked_attackers(combat).next().is_some() => {
            "combat.primary.no_block"
        }
        CombatPhase::Block | CombatPhase::AssignDamage => "combat.primary.to_attack",
        CombatPhase::Attack => "combat.primary.end",
    };
    Some((key, position(Action::NextCombatPhase)))
}

/// Spec #277 (C30) : les ennemis des lignes de dégâts apparues dans l'historique du combat
/// entre `before` et `now`, dans l'ordre, chacun une fois.
pub fn struck_enemies(before: &[CombatRecord], now: &[CombatRecord]) -> Vec<EnemyToken> {
    let mut struck = Vec::new();
    for record in now.iter().skip(before.len()) {
        let enemy = match record {
            CombatRecord::Damage { enemy, .. }
            | CombatRecord::UnitDamage { enemy, .. }
            | CombatRecord::UnitDestroyed { enemy, .. } => *enemy,
            _ => continue,
        };
        if !struck.contains(&enemy) {
            struck.push(enemy);
        }
    }
    struck
}

/// Spec #277 (C26) : la conséquence d'une assignation, tirée de son aperçu calculé par le moteur
/// (`PlayerView::damage_previews`) : « Paysans : 1 Blessure, le reste au héros : 1 Blessure(s) ».
fn damage_label(to: DamageTarget, preview: Option<&DamagePreview>, catalog: &Catalog) -> String {
    let hero_line = |hero: &HeroDamagePreview, key: &str| {
        let mut line = catalog.format(key, &[("wounds", &hero.wounds.to_string())]);
        if hero.poison > 0 {
            line.push_str(&catalog.format("damage.poison", &[("count", &hero.poison.to_string())]));
        }
        if hero.paralyzed {
            line.push_str(&catalog.text("damage.paralyze"));
        }
        if hero.knocked_out {
            line.push_str(&catalog.text("damage.knocked_out"));
        }
        line
    };
    match to {
        DamageTarget::Hero => {
            let hero = preview.and_then(|preview| preview.hero).unwrap_or_default();
            hero_line(&hero, "damage.hero")
        }
        DamageTarget::Unit(unit) => {
            let name = catalog.text(unit.unit.label_key());
            let Some(preview) = preview else {
                return name;
            };
            let mut line = if preview.unit_destroyed {
                catalog.format("damage.unit_destroyed", &[("name", &name)])
            } else {
                match preview.unit_wounds {
                    0 => catalog.format("damage.unit_no_wound", &[("name", &name)]),
                    1 => catalog.format("damage.unit_wound", &[("name", &name)]),
                    count => catalog.format(
                        "damage.unit_wounds",
                        &[("name", &name), ("count", &count.to_string())],
                    ),
                }
            };
            if let Some(hero) = &preview.hero {
                line.push_str(&hero_line(hero, "damage.rest_to_hero"));
            } else if preview.left > 0 {
                line.push_str(
                    &catalog.format("damage.left", &[("damage", &preview.left.to_string())]),
                );
            }
            line
        }
    }
}

/// Spec #277 (C27) : les unités qui ne peuvent pas recevoir de dégâts, avec leur raison.
fn excluded_units(view: &PlayerView, catalog: &Catalog) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for excluded in &view.undamageable_units {
        let name = catalog.text(excluded.unit.unit.label_key());
        let line = match excluded.reason {
            UndamageableReason::Wounded => {
                catalog.format("damage.excluded.wounded", &[("name", &name)])
            }
            UndamageableReason::Damaged => {
                catalog.format("damage.excluded.damaged", &[("name", &name)])
            }
            UndamageableReason::NoDamageThisTurn => catalog.text("damage.excluded.no_units"),
        };
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    lines
}

/// Le nom de l'ennemi qui frappe : la créature invoquée pour un Invocateur (spec 033).
fn striker_name(combat: &Combat, token: EnemyToken, catalog: &Catalog) -> String {
    let striker = combat
        .enemies
        .iter()
        .find(|enemy| enemy.token == token)
        .and_then(CombatEnemy::attacker)
        .unwrap_or(token);
    catalog.text(striker.enemy().label_key())
}

/// Spec #277 (C29) : la ligne du bilan des coups reçus de cet enregistrement, s'il en est un.
fn taken_line(combat: &Combat, record: &CombatRecord, catalog: &Catalog) -> Option<String> {
    let unit_name = |unit: &UnitCard| catalog.text(unit.unit.label_key());
    Some(match record {
        // Après une unité touchée, le héros ne reçoit que le reste : l'enregistrement garde les
        // dégâts de l'ennemi, pas ce reste.
        CombatRecord::Damage {
            enemy,
            attacker,
            wounds,
            ..
        } if combat.history.iter().any(
            |other| matches!(other, CombatRecord::UnitDamage { enemy: hit, .. } if hit == enemy),
        ) =>
        {
            catalog.format(
                "combat.taken.rest",
                &[
                    ("enemy", &catalog.text(attacker.enemy().label_key())),
                    ("wounds", &wounds.to_string()),
                ],
            )
        }
        CombatRecord::Damage {
            attacker,
            damage,
            wounds,
            ..
        } => catalog.format(
            "combat.taken.hero",
            &[
                ("enemy", &catalog.text(attacker.enemy().label_key())),
                ("damage", &damage.to_string()),
                ("wounds", &wounds.to_string()),
            ],
        ),
        CombatRecord::UnitDamage {
            enemy,
            unit,
            wounds,
        } => catalog.format(
            "combat.taken.unit",
            &[
                ("enemy", &striker_name(combat, *enemy, catalog)),
                ("unit", &unit_name(unit)),
                ("wounds", &wounds.to_string()),
            ],
        ),
        CombatRecord::UnitDestroyed { enemy, unit } => catalog.format(
            "combat.taken.unit_destroyed",
            &[
                ("enemy", &striker_name(combat, *enemy, catalog)),
                ("unit", &unit_name(unit)),
            ],
        ),
        CombatRecord::KnockedOut { cards, .. } => {
            catalog.format("combat.taken.knocked_out", &[("count", &cards.to_string())])
        }
        _ => return None,
    })
}

/// Spec #277 (C33) : « Tous les ennemis sont vaincus : +2 Gloire, Réputation +1 ».
fn victory_line(combat: &Combat, catalog: &Catalog) -> String {
    let mut line = catalog.format("combat.victory", &[("fame", &combat.fame.to_string())]);
    let reputation: i32 = combat
        .history
        .iter()
        .map(|record| match record {
            CombatRecord::Reputation { change, .. } => i32::from(*change),
            _ => 0,
        })
        .sum();
    if reputation != 0 {
        line.push_str(&catalog.format(
            "combat.victory_reputation",
            &[("change", &super::interaction::signed(reputation))],
        ));
    }
    line
}

/// Spec #277 (C16) : la commande du bouton principal du combat contre les monstres, pour Entrée.
pub(crate) fn primary_command(
    view: &PlayerView,
    legal_actions: &[Action],
    undo: UndoStatus,
) -> Option<Command> {
    let combat = view
        .combat
        .as_ref()
        .filter(|combat| !combat.ended && combat.duel.is_none())?;
    primary_choice(combat, legal_actions, undo)
        .and_then(|(_, index)| index)
        .map(Command::Play)
}

/// La commande « Passer à l'attaque », seulement quand c'est le bouton principal (tous les
/// ennemis qui attaquent sont parés) : elle enchaîne sur « Valider la parade ».
pub(crate) fn to_attack_command(
    view: &PlayerView,
    legal_actions: &[Action],
    undo: UndoStatus,
) -> Option<Command> {
    let combat = view
        .combat
        .as_ref()
        .filter(|combat| !combat.ended && combat.duel.is_none())?;
    match primary_choice(combat, legal_actions, undo)? {
        ("combat.primary.to_attack", Some(index)) => Some(Command::Play(index)),
        _ => None,
    }
}

/// Les ennemis qui attaquent et ne sont ni parés ni vaincus : leurs dégâts viendront (MKUE p. 9,
/// *Assign Damage Phase* 1).
fn unblocked_attackers(combat: &Combat) -> impl Iterator<Item = &CombatEnemy> {
    combat
        .enemies
        .iter()
        .filter(|enemy| !enemy.defeated && !enemy.blocked && enemy.damage().is_some())
        .filter(|enemy| !enemy.does_not_attack())
}

/// Les noms des ennemis, séparés par des virgules.
fn enemy_names<'a>(enemies: impl Iterator<Item = &'a CombatEnemy>, catalog: &Catalog) -> String {
    enemies
        .map(|enemy| catalog.text(enemy.token.enemy().label_key()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Spec #277 (C12 à C14) : les quatre phases puis « Fin du combat ». Seule l'étape suivante a une
/// commande, celle du bouton principal, et une infobulle qui dit la suite ; verrouillée pendant
/// une attaque ou une parade en cours.
fn phase_steps(
    view: &PlayerView,
    combat: &Combat,
    legal_actions: &[Action],
    current: Option<usize>,
    primary: Option<&PrimaryButton>,
    catalog: &Catalog,
) -> Vec<PhaseStep> {
    let ending = legal_actions.contains(&Action::EndCombat);
    let next = if ending {
        Some(PHASES.len())
    } else {
        current.map(|index| index + 1)
    };
    let moves_on = legal_actions
        .iter()
        .any(|action| matches!(action, Action::NextCombatPhase | Action::EndCombat));
    let locked = match combat.in_progress {
        Some(InProgress::Attack { .. }) => Some("combat.next.locked_attack"),
        Some(InProgress::Block { .. }) => Some("combat.next.locked_block"),
        _ => None,
    };
    let tooltip = |index: usize| -> Option<String> {
        if let Some(key) = locked {
            return Some(catalog.text(key));
        }
        let names = |enemies: Vec<&CombatEnemy>| {
            (!enemies.is_empty()).then(|| enemy_names(enemies.into_iter(), catalog))
        };
        match index {
            1 => names(
                combat
                    .enemies
                    .iter()
                    .filter(|enemy| !enemy.defeated && enemy.damage().is_some())
                    .filter(|enemy| !enemy.does_not_attack())
                    .collect(),
            )
            .map(|enemies| catalog.format("combat.next.attackers", &[("enemies", &enemies)])),
            2 => no_block_cost(view, combat, catalog),
            4 => names(
                combat
                    .enemies
                    .iter()
                    .filter(|enemy| !enemy.defeated)
                    .collect(),
            )
            .map(|enemies| catalog.format("combat.next.undefeated", &[("enemies", &enemies)])),
            _ => None,
        }
    };
    let labels = PHASES
        .iter()
        .map(|phase| phase_key(*phase))
        .chain(["combat.phase.end"]);
    labels
        .enumerate()
        .map(|(index, key)| {
            let is_next = Some(index) == next;
            PhaseStep {
                label: catalog.text(key),
                state: match current.map(|current| index.cmp(&current)) {
                    Some(std::cmp::Ordering::Less) => StepState::Done,
                    Some(std::cmp::Ordering::Equal) => StepState::Current,
                    _ => StepState::Upcoming,
                },
                command: (is_next && locked.is_none() && moves_on)
                    .then(|| primary.and_then(|button| button.command))
                    .flatten(),
                tooltip: is_next.then(|| tooltip(index)).flatten(),
            }
        })
        .collect()
}

/// Spec #277 (C13, C35) : « Sans parade : 7 dégât(s), 4 Blessure(s) », si tous les ennemis qui
/// attaquent sans être parés frappaient le héros, chacun compté à part (MKUE p. 9, *Assign Damage
/// Phase* 5.b ; Compendium, *Combat* S38).
fn no_block_cost(view: &PlayerView, combat: &Combat, catalog: &Catalog) -> Option<String> {
    if combat.phase != CombatPhase::Block {
        return None;
    }
    let (damage, wounds) = unblocked_attackers(combat).fold((0, 0), |(damage, wounds), enemy| {
        (
            damage + enemy.damage().unwrap_or(0),
            wounds + enemy.wounds_if_unblocked(view.armor).unwrap_or(0),
        )
    });
    (damage > 0).then(|| {
        catalog.format(
            "combat.no_block_cost",
            &[
                ("damage", &damage.to_string()),
                ("wounds", &wounds.to_string()),
            ],
        )
    })
}

/// Spec #369, C10 à C13 : le combat tel qu'à l'ouverture de la seule attaque ou parade possible, à
/// 0 point ; `None` s'il en reste plusieurs, aucune, ou s'il y en a une en cours.
fn opening(combat: &Combat, targetable: &[EnemyToken]) -> Option<Combat> {
    if combat.in_progress.is_some() {
        return None;
    }
    let points = arcanum_core::ElementPoints::default();
    let in_progress = match combat.phase {
        CombatPhase::Block => {
            let [target] = blockable(combat)[..] else {
                return None;
            };
            InProgress::Block { target, points }
        }
        CombatPhase::RangedAndSiege | CombatPhase::Attack => {
            let &[target] = targetable else {
                return None;
            };
            InProgress::Attack {
                targets: vec![target],
                points,
            }
        }
        CombatPhase::AssignDamage => return None,
    };
    Some(Combat {
        in_progress: Some(in_progress),
        ..combat.clone()
    })
}

/// Spec #369, C8, C9 : ce qu'il faut générer contre cet ennemi dans cette phase (MKUE p. 9, *Block
/// Phase* ; p. 10, *Attack Phase*).
fn goal(
    combat: &Combat,
    enemy: &CombatEnemy,
    targetable: &[EnemyToken],
    catalog: &Catalog,
) -> Option<crate::IconValue> {
    let attack = |kind, tooltip| {
        targetable.contains(&enemy.token).then(|| {
            let armor = enemy.effective_armor().to_string();
            (
                crate::attack_icon(kind, Element::Physical),
                tooltip,
                catalog.format("combat.enemy.armor_goal", &[("armor", &armor)]),
            )
        })
    };
    let (icon, tooltip, value) = match combat.phase {
        CombatPhase::Block => blockable(combat).contains(&enemy.token).then_some((
            crate::block_icon(Element::Physical),
            "icon.block.physical",
            block_goal(enemy, catalog)?,
        )),
        CombatPhase::RangedAndSiege => attack(AttackKind::Ranged, "icon.ranged_or_siege"),
        CombatPhase::Attack => attack(AttackKind::Melee, "icon.attack.physical"),
        CombatPhase::AssignDamage => None,
    }?;
    Some(crate::IconValue {
        icon,
        value,
        tooltip: catalog.text(tooltip),
        rule: None,
    })
}

/// Les ennemis qu'on peut encore parer : ils attaquent, ni parés, ni vaincus, ni parade échouée.
fn blockable(combat: &Combat) -> Vec<EnemyToken> {
    unblocked_attackers(combat)
        .filter(|enemy| !enemy.block_failed)
        .map(|enemy| enemy.token)
        .collect()
}

/// Spec #277 (C20) : la consigne de la barre ; contre un seul ennemi, elle le nomme.
fn hint(combat: &Combat, index: usize, targetable: &[EnemyToken], catalog: &Catalog) -> String {
    let only = |tokens: Vec<EnemyToken>| match tokens[..] {
        [token] => Some(catalog.text(token.enemy().label_key())),
        _ => None,
    };
    let one = match combat.phase {
        CombatPhase::RangedAndSiege => {
            only(targetable.to_vec()).map(|name| ("combat.hint.ranged_one", name))
        }
        CombatPhase::Block => only(blockable(combat)).map(|name| ("combat.hint.block_one", name)),
        CombatPhase::Attack => {
            only(targetable.to_vec()).map(|name| ("combat.hint.attack_one", name))
        }
        CombatPhase::AssignDamage => None,
    };
    match one {
        Some((key, name)) => catalog.format(key, &[("enemy", &name)]),
        None => catalog.text(PHASE_HINT_KEYS[index]),
    }
}

/// Spec #277 (C19) : la commande de la carte d'un ennemi ciblable. Sans attaque en cours, elle
/// déclare l'attaque contre lui ; une attaque déclarée sans rien dedans se refait avec ou sans lui
/// (retour en arrière, L4) ; une fois une carte jouée, plus de commande.
fn target_toggle(
    combat: &Combat,
    token: EnemyToken,
    legal_actions: &[Action],
    undo: UndoStatus,
    catalog: &Catalog,
) -> Option<ActionButton> {
    let name = catalog.text(token.enemy().label_key());
    let add = || catalog.format("combat.target_add", &[("enemy", &name)]);
    match &combat.in_progress {
        None => Some(ActionButton {
            label: add(),
            command: legal_actions
                .contains(&Action::DeclareAttack {
                    targets: vec![token],
                })
                .then_some(Command::ToggleTarget(token)),
        }),
        Some(InProgress::Attack { targets, .. }) => {
            let empty = combat.played.is_empty()
                && combat.played_units.is_empty()
                && combat.in_progress_total().unwrap_or(0) == 0;
            if !empty || undo != UndoStatus::Possible {
                return Some(ActionButton {
                    label: catalog.text("combat.target_locked"),
                    command: None,
                });
            }
            Some(ActionButton {
                label: if targets.contains(&token) {
                    catalog.format("combat.target_remove", &[("enemy", &name)])
                } else {
                    add()
                },
                command: Some(Command::ToggleTarget(token)),
            })
        }
        Some(InProgress::Block { .. } | InProgress::DuelBlock { .. }) => None,
    }
}

/// Les blocs de l'assignation des dégâts : un par ennemi qu'une action légale vise, dans l'ordre
/// du combat, avec ses dégâts restants et un bouton par destination (MKUE p. 9, *Assign Damage
/// Phase* ; spec 042).
fn damage_groups(
    view: &PlayerView,
    combat: &Combat,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Vec<DamageGroup> {
    combat
        .enemies
        .iter()
        .filter_map(|enemy| {
            let buttons: Vec<DamageButton> = legal_actions
                .iter()
                .enumerate()
                .filter_map(|(index, action)| {
                    let Action::AssignDamage { enemy: token, to } = action else {
                        return None;
                    };
                    if *token != enemy.token {
                        return None;
                    }
                    let preview = view
                        .damage_previews
                        .iter()
                        .find(|preview| preview.enemy == *token && preview.to == *to);
                    let label = damage_label(*to, preview, catalog);
                    Some(DamageButton {
                        label,
                        command: Command::Play(index),
                        unit: match to {
                            DamageTarget::Unit(unit) => Some(*unit),
                            DamageTarget::Hero => None,
                        },
                    })
                })
                .collect();
            if buttons.is_empty() {
                return None;
            }
            let remaining = combat.remaining_damage(enemy).unwrap_or(0);
            let name = enemy
                .attacker()
                .map_or_else(String::new, |token| catalog.text(token.enemy().label_key()));
            Some(DamageGroup {
                text: catalog.format(
                    "damage.remaining",
                    &[("enemy", &name), ("damage", &remaining.to_string())],
                ),
                buttons,
            })
        })
        .collect()
}

const PHASE_HINT_KEYS: [&str; 4] = [
    "combat.phase_hint.ranged",
    "combat.phase_hint.block",
    "combat.phase_hint.damage",
    "combat.phase_hint.attack",
];
const PHASES: [CombatPhase; 4] = [
    CombatPhase::RangedAndSiege,
    CombatPhase::Block,
    CombatPhase::AssignDamage,
    CombatPhase::Attack,
];

fn phase_key(phase: CombatPhase) -> &'static str {
    match phase {
        CombatPhase::RangedAndSiege => "combat.phase.ranged",
        CombatPhase::Block => "combat.phase.block",
        CombatPhase::AssignDamage => "combat.phase.damage",
        CombatPhase::Attack => "combat.phase.attack",
    }
}

/// Valeur de l'attaque imprimée sur un jeton, quel que soit l'élément ; 0 pour une invocation.
fn attack_value(token: EnemyToken) -> u32 {
    match token.enemy().definition().attack {
        EnemyAttack::Physical(value)
        | EnemyAttack::Fire(value)
        | EnemyAttack::Ice(value)
        | EnemyAttack::ColdFire(value) => u32::from(value),
        EnemyAttack::Summon => 0,
    }
}

fn has_ability(token: EnemyToken, ability: EnemyAbility) -> bool {
    token.enemy().definition().abilities.contains(&ability)
}

/// « Au début de la phase de parade, Invocateurs orques invoquent une créature… » (spec 033, Q1).
fn summon_warning(combat: &Combat, catalog: &Catalog) -> Option<String> {
    if combat.phase != CombatPhase::RangedAndSiege {
        return None;
    }
    let names: Vec<String> = combat
        .enemies
        .iter()
        .filter(|enemy| {
            // Spec 053 : un Invocateur qui n'attaque pas ne tire pas de créature.
            !enemy.defeated
                && !enemy.does_not_attack()
                && enemy.token.enemy().definition().attack == EnemyAttack::Summon
        })
        .map(|enemy| catalog.text(enemy.token.enemy().label_key()))
        .collect();
    (!names.is_empty())
        .then(|| catalog.format("combat.summon_warning", &[("enemies", &names.join(", "))]))
}

/// « À parer : 14 (vif, 2 × 7) » (spec 033, Q4) ; `None` pour un Invocateur sans créature.
///
/// Spec 062 : l'attaque et les capacités qui comptent, bonus de la cité compris.
fn block_goal(enemy: &CombatEnemy, catalog: &Catalog) -> Option<String> {
    let block = enemy.block_needed()?.to_string();
    let block = if enemy.has_ability(EnemyAbility::Swift) {
        let attack = enemy.effective_attack()?.to_string();
        catalog.format(
            "combat.enemy.swift_block",
            &[("attack", &attack), ("block", &block)],
        )
    } else {
        block
    };
    Some(catalog.format("combat.enemy.stakes_block", &[("block", &block)]))
}

/// « Si non paré : 8 (brutal, 2 × 4) dégâts, 4 blessure(s) » (spec 033, Q4 ; spec 070, C16) ;
/// `None` pour un Invocateur sans créature.
///
/// Spec 062 : l'attaque et les capacités qui comptent, bonus de la cité compris.
fn stakes(enemy: &CombatEnemy, armor: u8, catalog: &Catalog) -> Option<Vec<String>> {
    let damage = enemy.damage()?.to_string();
    let damage = if enemy.has_ability(EnemyAbility::Brutal) {
        let attack = enemy.effective_attack()?.to_string();
        catalog.format(
            "combat.enemy.brutal_damage",
            &[("attack", &attack), ("damage", &damage)],
        )
    } else {
        damage
    };
    Some(vec![catalog.format(
        "combat.enemy.stakes_damage",
        &[
            ("damage", &damage),
            ("wounds", &enemy.wounds_if_unblocked(armor)?.to_string()),
        ],
    )])
}

/// « paré » ou « vaincu », et ce qui l'empêche d'être ciblé ; `None` s'il n'y a rien à dire
/// (spec 070, C14).
fn status(enemy: &CombatEnemy, phase: CombatPhase, catalog: &Catalog) -> Option<String> {
    let mut parts = Vec::new();
    // Spec 054 : détruit par un sort, plutôt que vaincu.
    if enemy.destroyed {
        parts.push(catalog.text("combat.enemy.destroyed"));
    } else if enemy.defeated {
        parts.push(catalog.text("combat.enemy.defeated"));
    } else if enemy.blocked {
        parts.push(catalog.text("combat.enemy.blocked"));
    }
    if !enemy.defeated {
        // Spec 043, C39 : le défenseur d'un site fortifié ; deux fois fortifié, aucune attaque à
        // distance ne le vise (MKUE p. 9, 3.a ; Compendium, *Combat* S13).
        // Spec 054, C31 : Exposition lui retire ses fortifications.
        let lost = enemy.lost_fortifications();
        if lost && (enemy.site_fortified || enemy.is_fortified()) {
            parts.push(catalog.text("combat.enemy.no_fortification"));
        } else if enemy.fortification() >= 2 && phase == CombatPhase::RangedAndSiege {
            parts.push(catalog.text("combat.enemy.fortified_twice"));
        } else if enemy.site_fortified && !lost {
            parts.push(catalog.text("combat.enemy.site_fortified"));
        }
        // MKUE p. 9, *Ranged and Siege Attack Phase* 3 : fortifié, seul le siège l'atteint.
        if phase == CombatPhase::RangedAndSiege && enemy.fortification() == 1 {
            parts.push(catalog.text("combat.enemy.siege_only"));
        }
        // Spec 053, C37 : les modificateurs d'ennemi.
        let printed = enemy.token.enemy().definition().armor;
        if enemy.effective_armor() != printed {
            parts.push(catalog.format(
                "combat.enemy.armor_reduced",
                &[
                    ("armor", &enemy.effective_armor().to_string()),
                    ("printed", &printed.to_string()),
                ],
            ));
        }
        // Spec 062, C39 : l'attaque renforcée par la cité bleue, comme une armure modifiée.
        let printed_attack = enemy.attacker().and_then(|token| {
            u8::try_from(attack_value(token))
                .ok()
                .filter(|&value| value > 0)
        });
        if let (Some(attack), Some(printed)) = (enemy.effective_attack(), printed_attack)
            && attack != printed
        {
            parts.push(catalog.format(
                "combat.enemy.attack_increased",
                &[
                    ("attack", &attack.to_string()),
                    ("printed", &printed.to_string()),
                ],
            ));
        }
        if enemy.does_not_attack() {
            parts.push(catalog.text("combat.enemy.does_not_attack"));
        }
        // Spec 054, C31 : les résistances perdues (Exposition, Frisson).
        let printed = &enemy.token.enemy().definition().resistances;
        let lost_all = enemy
            .modifiers
            .iter()
            .any(|modifier| modifier.kind == arcanum_core::EnemyModifierKind::LosesResistances);
        if lost_all && !printed.is_empty() {
            parts.push(catalog.text("combat.enemy.no_resistances"));
        } else if printed.contains(&Resistance::Fire)
            && !enemy.effective_resistances().contains(&Resistance::Fire)
        {
            parts.push(catalog.text("combat.enemy.no_fire_resistance"));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Les noms des cartes jouées, puis des unités activées (spec 042), « — » s'il n'y en a pas.
fn card_names(cards: &[CardId], units: &[UnitCard], catalog: &Catalog) -> String {
    if cards.is_empty() && units.is_empty() {
        return "—".to_string();
    }
    cards
        .iter()
        .map(|card| card_name(*card, catalog))
        .chain(units.iter().map(|unit| catalog.text(unit.unit.label_key())))
        .collect::<Vec<_>>()
        .join(", ")
}

/// La ligne « Dans ce combat » de cet enregistrement, s'il concerne l'ennemi `hex` (son jeton).
fn history_line(record: &CombatRecord, hex: EnemyToken, catalog: &Catalog) -> Option<String> {
    let line = |phase: CombatPhase,
                cards: &[CardId],
                units: &[UnitCard],
                points: u32,
                needed: u32,
                success: bool| {
        catalog.format(
            "combat.history.attack",
            &[
                ("phase", &catalog.text(phase_key(phase))),
                ("cards", &card_names(cards, units, catalog)),
                ("total", &points.to_string()),
                ("needed", &needed.to_string()),
                (
                    "result",
                    &catalog.text(if success {
                        "combat.history.success"
                    } else {
                        "combat.history.failure"
                    }),
                ),
            ],
        )
    };
    match record {
        CombatRecord::Attack {
            phase,
            targets,
            cards,
            points,
            needed,
            success,
            units,
            ..
        } if targets.contains(&hex) => Some(line(*phase, cards, units, *points, *needed, *success)),
        CombatRecord::Block {
            target,
            cards,
            points,
            needed,
            success,
            units,
            ..
        } if *target == hex => Some(line(
            CombatPhase::Block,
            cards,
            units,
            *points,
            *needed,
            *success,
        )),
        CombatRecord::Damage {
            enemy,
            attacker,
            damage,
            wounds,
            poisoned,
            paralyzed,
        } if *enemy == hex => Some(damage_line(
            *attacker, *damage, *wounds, *poisoned, *paralyzed, catalog,
        )),
        // Spec 034 : après les dégâts de l'ennemi qui l'a provoqué.
        CombatRecord::KnockedOut { enemy, cards } if *enemy == hex => Some(catalog.format(
            "combat.history.knocked_out",
            &[("count", &cards.to_string())],
        )),
        // Spec 042 : les Blessures d'une unité, après celles du héros dans l'ordre du combat.
        CombatRecord::UnitDamage {
            enemy,
            unit,
            wounds,
        } if *enemy == hex => Some(catalog.format(
            "combat.history.unit_damage",
            &[
                ("name", &catalog.text(unit.unit.label_key())),
                ("wounds", &wounds.to_string()),
            ],
        )),
        CombatRecord::UnitDestroyed { enemy, unit } if *enemy == hex => Some(catalog.format(
            "combat.history.unit_destroyed",
            &[("name", &catalog.text(unit.unit.label_key()))],
        )),
        // Spec 040 : après la ligne de l'attaque qui a vaincu des ennemis errants.
        CombatRecord::Reputation { targets, change } if targets.contains(&hex) => {
            Some(catalog.format(
                "combat.history.reputation",
                &[("amount", &super::interaction::signed(i32::from(*change)))],
            ))
        }
        _ => None,
    }
}

/// « Dégâts : Cogneurs, brutal 2 × 4 = 8 : 4 blessure(s) », puis l'effet toxique ou paralysant
/// (spec 033).
fn damage_line(
    attacker: EnemyToken,
    damage: u32,
    wounds: u8,
    poisoned: u8,
    paralyzed: u8,
    catalog: &Catalog,
) -> String {
    let name = catalog.text(attacker.enemy().label_key());
    let shown = if has_ability(attacker, EnemyAbility::Brutal) {
        catalog.format(
            "combat.history.brutal",
            &[
                // Spec 062 : l'attaque qui a compté, bonus de la cité bleue compris.
                ("attack", &(damage / 2).to_string()),
                ("damage", &damage.to_string()),
            ],
        )
    } else {
        damage.to_string()
    };
    let mut line = catalog.format(
        "combat.history.damage_enemy",
        &[
            ("enemy", &name),
            ("damage", &shown),
            ("count", &wounds.to_string()),
        ],
    );
    if poisoned > 0 {
        line = format!(
            "{line}, {}",
            catalog.format("combat.history.poison", &[("count", &poisoned.to_string())])
        );
    }
    if paralyzed > 0 {
        line = format!(
            "{line}, {}",
            catalog.format(
                "combat.history.paralyze",
                &[("count", &paralyzed.to_string())]
            )
        );
    }
    line
}

/// « Annuler » l'attaque ou la parade en cours, quand elle n'atteint pas ce qu'il faut et que le
/// retour en arrière est possible (spec 070, C7, C19 ; L3, C21) : la valider ne ferait que perdre
/// les cartes jouées (MKUE p. 9, *Ranged and Siege Attack Phase* 6, *Block Phase* 6).
pub(crate) fn cancel_command(combat: &Combat, undo: UndoStatus) -> Option<Command> {
    if undo != UndoStatus::Possible {
        return None;
    }
    let (command, needed) = match combat.in_progress.as_ref()? {
        InProgress::Attack { targets, .. } => (
            Command::CancelAttack,
            combat
                .enemies
                .iter()
                .filter(|enemy| targets.contains(&enemy.token))
                .map(|enemy| u32::from(enemy.effective_armor()))
                .sum(),
        ),
        InProgress::Block { target, .. } => (
            Command::CancelBlock,
            combat.enemy(*target).and_then(CombatEnemy::block_needed)?,
        ),
        InProgress::DuelBlock { .. } => return None,
    };
    (combat.in_progress_total().unwrap_or(0) < needed).then_some(command)
}

/// « Ajouter l'Attaque de feu 4 » : l'attaque différée du Bouclier ardent, tant que l'action est
/// légale (spec 054, C19).
fn deferred_attack_button(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<Button> {
    let index = legal_actions
        .iter()
        .position(|action| *action == Action::UseDeferredAttack)?;
    let (amount, element) = view
        .modifiers
        .iter()
        .find_map(|modifier| match modifier.kind {
            ModifierKind::DeferredAttack { amount, element } => Some((amount, element)),
            _ => None,
        })?;
    let attack = effect_text(
        Effect::Attack {
            amount,
            element,
            kind: AttackKind::Melee,
        },
        catalog,
    );
    Some(Button {
        label: catalog.format("combat.use_deferred_attack", &[("attack", &attack)]),
        command: Command::Play(index),
        shortcut: None,
    })
}

/// Issue #419 : le libellé du bouton de conversion de l'attaque de cette phase.
fn move_as_attack_key(phase: CombatPhase) -> &'static str {
    if phase == CombatPhase::RangedAndSiege {
        "combat.move_as_ranged"
    } else {
        "combat.move_as_attack"
    }
}

/// Issue #419 : à plusieurs cibles (ou attaques à parer), aucune conversion n'est légale avant ce
/// choix (contre une seule, l'ouverture implicite de la spec #277 la rend légale) : on l'annonce si
/// l'une des déclarations légales la permettrait.
fn awaiting_conversion(
    view: &PlayerView,
    combat: &Combat,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<AwaitingConversion> {
    let converts = |action: &Action| {
        matches!(
            action,
            Action::SpendMoveAsAttack | Action::SpendInfluenceAsBlock
        )
    };
    if legal_actions.iter().any(converts)
        || !legal_actions
            .iter()
            .any(|action| view.conversion_after(action))
    {
        return None;
    }
    let (key, name, points, tooltip) = if combat.phase == CombatPhase::Block {
        (
            "combat.influence_as_block",
            "influence",
            view.influence_points.to_string(),
            "combat.choose_block_first",
        )
    } else {
        (
            move_as_attack_key(combat.phase),
            "move",
            view.move_points.to_string(),
            "combat.choose_targets_first",
        )
    };
    Some(AwaitingConversion {
        label: catalog.format(key, &[(name, &points)]),
        tooltip: catalog.text(tooltip),
    })
}

/// L'attaque ou la parade en cours : cartes, ce qu'il faut atteindre, total et « Valider », ou
/// « Annuler » si elle ne suffit pas (spec 070).
fn in_progress_panel(
    combat: &Combat,
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<InProgressPanel> {
    let play_area = &view.play_area;
    // Spec 052, Q4 : un clic convertit un point ; le bouton n'existe que si l'action est légale.
    let conversion = |wanted: Action, key: &str, name: &str, points: String| {
        legal_actions
            .iter()
            .position(|action| *action == wanted)
            .map(|index| Button {
                label: catalog.format(key, &[(name, &points)]),
                command: Command::Play(index),
                shortcut: None,
            })
    };
    let tokens = |targets: &[EnemyToken]| -> Vec<&CombatEnemy> {
        combat
            .enemies
            .iter()
            .filter(|enemy| targets.contains(&enemy.token))
            .collect()
    };
    // Spec 071, C12 : l'arc en phase d'attaque à distance, l'épée en phase d'attaque, la
    // rondache physique pour une parade ; « 3 / 7 ».
    let total = |icon: Icon, key: &str, points: u32, needed: u32| crate::IconValue {
        icon,
        value: format!("{points} / {needed}"),
        tooltip: catalog.text(key),
        rule: None,
    };
    let (cards, calculation) = played_summary(combat, play_area, catalog);
    let points = combat.in_progress_total().unwrap_or(0);
    match &combat.in_progress {
        Some(InProgress::Attack { targets, .. }) => {
            let targeted = tokens(targets);
            let (needed, needed_line) = needed_armor(&targeted, catalog);
            Some(InProgressPanel {
                deferred_attack: deferred_attack_button(view, legal_actions, catalog),
                cards,
                needed: Some(needed_line),
                shared: shared_line(combat, targets, catalog),
                block_rule: None,
                swift: None,
                calculation,
                total: if combat.phase == CombatPhase::RangedAndSiege {
                    total(
                        crate::attack_icon(AttackKind::Ranged, Element::Physical),
                        "icon.ranged_or_siege",
                        points,
                        needed,
                    )
                } else {
                    total(
                        crate::attack_icon(AttackKind::Melee, Element::Physical),
                        "icon.attack.physical",
                        points,
                        needed,
                    )
                },
                conversion: conversion(
                    Action::SpendMoveAsAttack,
                    move_as_attack_key(combat.phase),
                    "move",
                    view.move_points.to_string(),
                ),
            })
        }
        Some(InProgress::Block { target, .. }) => {
            // La créature invoquée pour un Invocateur (spec 033).
            let enemy = combat.enemy(*target);
            let token = enemy.and_then(CombatEnemy::attacker);
            let needed = enemy.and_then(CombatEnemy::block_needed).unwrap_or(0);
            let swift = swift_line(enemy, needed, catalog);
            let block_rule = block_rule_line(token, catalog);
            Some(InProgressPanel {
                deferred_attack: None,
                cards,
                needed: None,
                shared: None,
                block_rule,
                swift,
                calculation,
                total: total(
                    crate::block_icon(Element::Physical),
                    "icon.block.physical",
                    points,
                    needed,
                ),
                conversion: conversion(
                    Action::SpendInfluenceAsBlock,
                    "combat.influence_as_block",
                    "influence",
                    view.influence_points.to_string(),
                ),
            })
        }
        Some(InProgress::DuelBlock { .. }) | None => None,
    }
}

/// Les cartes et unités de l'attaque ou de la parade en cours, et le détail du calcul si des
/// points sont divisés.
fn played_summary(
    combat: &Combat,
    play_area: &[PlayedCard],
    catalog: &Catalog,
) -> (Vec<String>, Option<String>) {
    // L'effet joué par chaque carte de l'attaque ou de la parade en cours.
    let played: Vec<(CardId, Option<Effect>)> = combat
        .played
        .iter()
        .map(|card| {
            let effect = play_area
                .iter()
                .find(|played| played.card == *card)
                .map(|played| played.effect);
            (*card, effect)
        })
        .collect();
    let halved = |effect: Option<Effect>| {
        effect.and_then(|effect| combat.efficiency(effect)) == Some(Efficiency::Halved)
    };
    let cards = played
        .iter()
        .map(|&(card, effect)| {
            let name = card_name(card, catalog);
            if halved(effect) {
                format!("{name} {}", catalog.text("combat.mark.halved"))
            } else {
                name
            }
        })
        // Spec 042 : les unités activées pour l'attaque ou la parade, à la suite des cartes.
        .chain(
            combat
                .played_units
                .iter()
                .map(|unit| catalog.text(unit.unit.label_key())),
        )
        .collect();
    let calculation = calculation(combat, &played, &halved, catalog);
    (cards, calculation)
}

/// « Rapide : attaque 4, parade 8 » pour un ennemi Rapide (spec 033).
fn swift_line(enemy: Option<&CombatEnemy>, needed: u32, catalog: &Catalog) -> Option<String> {
    enemy
        .filter(|enemy| enemy.has_ability(EnemyAbility::Swift))
        .and_then(CombatEnemy::effective_attack)
        .map(|attack| {
            catalog.format(
                "combat.swift_line",
                &[
                    ("attack", &attack.to_string()),
                    ("block", &needed.to_string()),
                ],
            )
        })
}

/// La règle de parade efficace contre une attaque de feu, de glace ou de feu froid.
fn block_rule_line(token: Option<EnemyToken>, catalog: &Catalog) -> Option<String> {
    token
        .and_then(|token| token.enemy().definition().attack.element())
        .and_then(|element| match element {
            Element::Physical => None,
            Element::Fire => Some("combat.block_efficient.fire"),
            Element::Ice => Some("combat.block_efficient.ice"),
            Element::ColdFire => Some("combat.block_efficient.cold_fire"),
        })
        .map(|key| catalog.text(key))
}

/// L'armure à atteindre pour les cibles de l'attaque, et la ligne qui l'annonce (spec 053 : armure
/// effective ; spec #277, C21 : une seule cible, son armure).
fn needed_armor(targets: &[&CombatEnemy], catalog: &Catalog) -> (u32, String) {
    let armors: Vec<u32> = targets
        .iter()
        .map(|enemy| u32::from(enemy.effective_armor()))
        .collect();
    let needed: u32 = armors.iter().sum();
    let mut sum = armors
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" + ");
    if armors.len() > 1 {
        sum = format!("{sum} = {needed}");
    }
    let line = match targets {
        [enemy] => catalog.format(
            "combat.armor_one",
            &[
                ("enemy", &catalog.text(enemy.token.enemy().label_key())),
                ("armor", &needed.to_string()),
            ],
        ),
        _ => catalog.format("combat.needed_armor", &[("sum", &sum)]),
    };
    (needed, line)
}

/// Armure, attaque et Gloire d'un jeton (spec 071, C8 et C9) ; l'armure qui compte, réduite ou non
/// (spec 053, C37), et l'attaque qui compte, renforcée par la cité bleue (spec 062, C39).
fn enemy_values(
    token: EnemyToken,
    armor: u8,
    attack: u32,
    catalog: &Catalog,
) -> Vec<crate::ValuePiece> {
    use crate::ValuePiece;
    let definition = token.enemy().definition();
    let attack = match definition.attack.element() {
        Some(element) => ValuePiece::Icon(enemy_icon_value(
            crate::attack_icon(AttackKind::Melee, element),
            attack.to_string(),
            catalog,
        )),
        // Spec #27, C6 : l'icône Invocation, sans valeur, à la place du mot.
        None => ValuePiece::Icon(enemy_icon_value(Icon::Summon, "", catalog)),
    };
    vec![
        ValuePiece::Icon(icon_value(Icon::Armor, armor.to_string(), catalog)),
        attack,
        ValuePiece::Icon(icon_value(Icon::Fame, definition.fame.to_string(), catalog)),
    ]
}

/// Les valeurs d'un ennemi du combat : celles qui comptent, sauf l'attaque d'un Invocateur, dont
/// la créature a sa propre carte.
fn combat_enemy_values(enemy: &CombatEnemy, catalog: &Catalog) -> Vec<crate::ValuePiece> {
    let attack = enemy
        .effective_attack()
        .filter(|_| enemy.summoned.is_none())
        .map_or_else(|| attack_value(enemy.token), u32::from);
    enemy_values(enemy.token, enemy.effective_armor(), attack, catalog)
}

/// Les capacités d'un ennemi en icônes (spec #27, C3 et C8) : celles du jeton, puis celles gagnées
/// de sa cité (spec 062, C39), titrées « Brutal (cité) ».
fn enemy_abilities(enemy: &CombatEnemy, catalog: &Catalog) -> Vec<crate::IconValue> {
    let mut abilities = token_ability_icons(enemy.token, catalog);
    abilities.extend(enemy.city_abilities().into_iter().map(|ability| {
        let value = enemy_icon_value(Icon::Ability(ability), "", catalog);
        crate::IconValue {
            tooltip: catalog.format("combat.enemy.city_ability", &[("ability", &value.tooltip)]),
            ..value
        }
    }));
    abilities
}

/// Les capacités d'un jeton, dans l'ordre de `enemies.ron` (spec #27, C3 et C7).
fn token_ability_icons(token: EnemyToken, catalog: &Catalog) -> Vec<crate::IconValue> {
    token
        .enemy()
        .definition()
        .abilities
        .iter()
        .map(|&ability| enemy_icon_value(Icon::Ability(ability), "", catalog))
        .collect()
}

/// Une icône par résistance, sans valeur (spec 071, C10).
/// Spec 054 : les résistances qui comptent, sans celles perdues.
fn resistance_icons(resistances: &[Resistance], catalog: &Catalog) -> Vec<crate::IconValue> {
    resistances
        .iter()
        .map(|&resistance| enemy_icon_value(Icon::Resistance(resistance), "", catalog))
        .collect()
}

/// « Le groupe partage : … » : la fortification des cibles en phase d'attaque à distance, puis
/// chaque résistance, avec les ennemis qui l'apportent (MKUE p. 9, 3.a et 4.a ; Compendium,
/// *Combat* S12). `None` si le groupe ne partage rien.
fn shared_line(combat: &Combat, targets: &[EnemyToken], catalog: &Catalog) -> Option<String> {
    let enemies: Vec<&CombatEnemy> = combat
        .enemies
        .iter()
        .filter(|enemy| targets.contains(&enemy.token))
        .collect();
    let names = |keep: &dyn Fn(&CombatEnemy) -> bool| -> Option<String> {
        let names: Vec<String> = enemies
            .iter()
            .filter(|enemy| keep(enemy))
            .map(|enemy| catalog.text(enemy.token.enemy().label_key()))
            .collect();
        (!names.is_empty()).then(|| names.join(", "))
    };
    let mut items = Vec::new();
    if combat.phase == CombatPhase::RangedAndSiege
        // Spec 043 : fortifié une fois, par sa capacité ou par son site ; deux fois, il n'est
        // plus une cible à distance.
        && let Some(names) = names(&|enemy| enemy.fortification() == 1)
    {
        items.push(catalog.format("combat.shared.fortified", &[("enemies", &names)]));
    }
    for (resistance, key) in [
        (Resistance::Physical, "combat.shared.physical"),
        (Resistance::Fire, "combat.shared.fire"),
        (Resistance::Ice, "combat.shared.ice"),
    ] {
        // Spec 054 : les résistances qui comptent.
        let resists = |enemy: &CombatEnemy| enemy.effective_resistances().contains(&resistance);
        if let Some(names) = names(&resists) {
            items.push(catalog.format(key, &[("enemies", &names)]));
        }
    }
    (!items.is_empty()).then(|| {
        format!(
            "{} {}",
            catalog.text("combat.shared.title"),
            items.join(" ; ")
        )
    })
}

/// « Divisées par deux : (2 + 1) ÷ 2 = 1 · Autres : 3 », seulement s'il y a des points divisés
/// (MKUE p. 9, 4.a et *Block Phase* 5.b : une seule division).
fn calculation(
    combat: &Combat,
    played: &[(CardId, Option<Effect>)],
    halved: &dyn Fn(Option<Effect>) -> bool,
    catalog: &Catalog,
) -> Option<String> {
    let amounts: Vec<String> = played
        .iter()
        .filter(|(_, effect)| halved(*effect))
        .filter_map(|(_, effect)| effect.and_then(|effect| combat.counted_points(effect)))
        .map(|amount| amount.to_string())
        .collect();
    if amounts.is_empty() {
        return None;
    }
    let (halved_sum, full) = combat.in_progress_split()?;
    let listed = if amounts.len() > 1 {
        format!("({})", amounts.join(" + "))
    } else {
        amounts.join("")
    };
    Some(catalog.format(
        "combat.calculation",
        &[
            ("halved", &listed),
            ("halved_sum", &(halved_sum / 2).to_string()),
            ("full", &full.to_string()),
        ],
    ))
}

/// Largeur de carte (cadre non compris) mini et maxi, et cartes par rangée au plus (spec #130).
pub const MIN_CARD_WIDTH: f32 = 340.0;
pub const MAX_CARD_WIDTH: f32 = 520.0;
pub const MAX_PER_ROW: usize = 3;

/// Mise en page des cartes d'ennemis restants (spec #130) : cartes par rangée, largeur d'une
/// carte (cadre non compris) et taille de la figurine, pour `available` points de large.
/// `margin` : le cadre d'une carte, `gap` : l'espace entre deux cartes.
pub fn enemy_grid(available: f32, remaining: usize, margin: f32, gap: f32) -> (usize, f32, f32) {
    let fit = (((available + gap) / (MIN_CARD_WIDTH + margin + gap)).floor() as usize).max(1);
    let per_row = fit.min(MAX_PER_ROW).min(remaining.max(1));
    let width =
        ((available - gap * (per_row as f32 - 1.0)) / per_row as f32 - margin).min(MAX_CARD_WIDTH);
    let token = (width * 0.34).clamp(72.0, 150.0);
    (per_row, width, token)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Cadre et espacement de la maquette : 2 × 8 + 2 et 8.
    const MARGIN: f32 = 18.0;
    const GAP: f32 = 8.0;

    // Spec #130 C4
    #[test]
    fn five_enemies_fill_three_per_row() {
        let (per_row, width, token) = enemy_grid(1228.0, 5, MARGIN, GAP);
        assert_eq!(per_row, 3);
        assert!((width - 390.0).abs() < 10.0, "{width}");
        assert!((token - 130.0).abs() < 8.0, "{token}");
    }

    // Spec #130 C5
    #[test]
    fn two_enemies_share_the_row_up_to_the_cap() {
        let (per_row, width, token) = enemy_grid(1228.0, 2, MARGIN, GAP);
        assert_eq!(per_row, 2);
        assert_eq!(width, MAX_CARD_WIDTH);
        assert_eq!(token, 150.0);
    }

    // Spec #130 C6
    #[test]
    fn narrow_area_keeps_one_card_per_row() {
        let (per_row, _, token) = enemy_grid(700.0, 5, MARGIN, GAP);
        assert_eq!(per_row, 1);
        assert!(token >= 72.0);
    }

    // Spec #130 C7
    #[test]
    fn no_enemy_left_keeps_a_valid_layout() {
        let (per_row, width, token) = enemy_grid(1228.0, 0, MARGIN, GAP);
        assert_eq!(per_row, 1);
        assert!(width.is_finite() && token.is_finite());
    }
}
