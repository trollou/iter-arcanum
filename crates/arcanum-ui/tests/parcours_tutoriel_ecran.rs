//! Issue #183 (bilan de la spec #156) : le tutoriel joué de B1 à E1 par les seules commandes que
//! l'écran propose (main, fenêtres, plateau, combat, unités), comme un joueur qui suit les bulles.
//! Les tests de `tutoriel.rs` jouent les actions du moteur : ils n'auraient pas vu un écran construit
//! sur les actions non filtrées (PR #165).

use arcanum_core::{BasicColor, CardId, Hex, Unit};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    BoardCamera, Command, GameScreen, GameSession, StepKind, TUTORIAL_SCRIPT, TutorialTarget,
    board_screen, hex_center, repository_assets_dir, tutorial_config,
};
use eframe::egui::{Rect, pos2, vec2};

mod support;

use support::board_input;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fichier de langue du dépôt")
}

/// Où l'écran montre une commande, pour la rapprocher des cibles de la bulle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Card(CardId),
    Hex(Hex),
    Unit(Unit),
    LevelSkills,
    LevelOffer,
    Combat,
    /// Fenêtres et boutons hors main : mana, fin du tour, tactique, site, bas de l'écran.
    Elsewhere,
}

/// Les commandes de jeu actives de l'écran principal, de la fenêtre du combat et des boutons du
/// plateau. Les retours (« Annuler ») et les commandes sans effet sur la partie n'y sont pas.
fn offered(session: &GameSession, catalog: &Catalog) -> Vec<(Spot, Command)> {
    let screen: GameScreen = session.screen(catalog);
    let mut found = Vec::new();
    for card in &screen.hand {
        let at = Spot::Card(card.card);
        let commands = card
            .plays
            .iter()
            .map(|button| Some(button.command))
            .chain(card.basic_effects.iter().map(|effect| effect.command))
            .chain(card.strong_effects.iter().map(|effect| effect.command))
            .chain(card.sideways.iter().map(|button| Some(button.command)))
            .chain(
                card.strong_plays
                    .iter()
                    .chain(&card.paid_plays)
                    .map(|button| button.enabled.then_some(button.command)),
            )
            .chain(card.unit_plays.iter().map(|button| Some(button.command)));
        found.extend(commands.flatten().map(|command| (at, command)));
    }
    let elsewhere = screen
        .mana_prompt
        .iter()
        .flat_map(|prompt| prompt.payments.iter().map(|button| Some(button.command)))
        .chain(
            screen
                .end_turn_prompt
                .iter()
                .map(|prompt| prompt.confirm_enabled.then_some(prompt.confirm.command)),
        )
        .chain(screen.tactic_choice.iter().flat_map(|window| {
            window
                .slots
                .iter()
                .flatten()
                .map(|slot| slot.select)
                .chain(window.take.iter().map(|take| take.command))
        }))
        .chain(screen.interact.iter().map(|button| Some(button.command)))
        .chain(
            screen
                .recruit
                .iter()
                .chain(&screen.purchases)
                .chain(&screen.bottom_buttons)
                .map(|button| button.command),
        );
    found.extend(
        elsewhere
            .flatten()
            .map(|command| (Spot::Elsewhere, command)),
    );
    for action in &screen.board_actions {
        found.extend(
            action
                .command
                .map(|command| (Spot::Hex(action.hex), command)),
        );
    }
    for unit in &screen.units.units {
        found.extend(
            unit.abilities
                .iter()
                .filter_map(|ability| ability.command)
                .map(|command| (Spot::Unit(unit.card.unit), command)),
        );
    }
    if let Some(level) = &screen.level_choice {
        for skill in level.revealed.iter().chain(&level.common) {
            found.extend(skill.select.map(|command| (Spot::LevelSkills, command)));
        }
        for card in &level.advanced_actions {
            found.extend(card.select.map(|command| (Spot::LevelOffer, command)));
        }
        // Spec #369, C24 (test modifié) : « Valider » prend la compétence et la carte encadrées.
        let validate = level.validate.iter().filter_map(|button| button.command);
        found.extend(validate.map(|command| (Spot::Elsewhere, command)));
    }
    if let Some(combat) = session.combat_screen(catalog) {
        // Spec #277 : le bouton principal, les étapes, l'annulation et les cartes d'ennemi.
        let commands = combat
            .primary
            .iter()
            .map(|button| button.command)
            .chain(combat.phases.iter().map(|step| step.command))
            .chain(combat.cancel.iter().map(|button| Some(button.command)))
            .chain(combat.enemies.iter().flat_map(|enemy| {
                enemy
                    .block
                    .iter()
                    .map(|button| Some(button.command))
                    .chain(enemy.target.iter().map(|toggle| Some(toggle.command)))
                    .chain(enemy.toggle.iter().map(|toggle| toggle.command))
            }))
            .chain(
                combat
                    .damage
                    .iter()
                    .flat_map(|group| group.buttons.iter().map(|button| Some(button.command))),
            );
        found.extend(commands.flatten().map(|command| (Spot::Combat, command)));
    }
    found
}

/// Ce qu'enverrait un clic au centre de la case `hex` du plateau, comme dans l'application : rien
/// quand le plateau ne montre pas les déplacements (combat, fin du tour).
fn board_click(session: &GameSession, hex: Hex, catalog: &Catalog) -> Option<Command> {
    if !session.board_shows_moves() {
        return None;
    }
    let view = session.view();
    let legal = session.legal_actions();
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
    let camera = BoardCamera {
        center: hex_center(hex),
        zoom: 30.0,
    };
    let input = board_input(&view, &legal, camera, area, Some(area.center()));
    board_screen(&input, catalog).click
}

/// La commande de l'écran montrée par une cible de la bulle.
fn matches(target: &TutorialTarget, spot: Spot, command: Command) -> bool {
    match *target {
        TutorialTarget::Hand => matches!(spot, Spot::Card(_)),
        TutorialTarget::Card(card) => spot == Spot::Card(card),
        TutorialTarget::Hex(hex) => spot == Spot::Hex(hex),
        TutorialTarget::Unit(unit) => spot == Spot::Unit(unit),
        TutorialTarget::LevelSkills => spot == Spot::LevelSkills,
        TutorialTarget::LevelOffer => spot == Spot::LevelOffer,
        TutorialTarget::CombatPhases => spot == Spot::Combat,
        TutorialTarget::Button(wanted) => command == wanted,
        _ => false,
    }
}

/// Un clic du joueur qui suit la bulle : « Suivant », ou la première commande de l'écran que
/// montre une de ses cibles (plateau compris). Panique si l'écran n'en propose aucune.
fn click(session: &mut GameSession, catalog: &Catalog) -> Command {
    let bubble = session.tutorial_bubble(catalog).expect("bulle");
    click_on(session, catalog, &bubble.targets)
}

/// Le même clic, sur les seules cibles `targets` de la bulle.
fn click_on(session: &mut GameSession, catalog: &Catalog, targets: &[TutorialTarget]) -> Command {
    let step = session.tutorial().expect("étape du tutoriel");
    let bubble = session.tutorial_bubble(catalog).expect("bulle");
    let command = match step.kind {
        StepKind::Next | StepKind::Finish => bubble.next.expect("« Suivant »").command,
        StepKind::Action { .. } => {
            let mut offered = offered(session, catalog);
            for target in targets {
                if let TutorialTarget::Hex(hex) = *target
                    && let Some(command) = board_click(session, hex, catalog)
                {
                    offered.push((Spot::Hex(hex), command));
                }
            }
            offered
                .iter()
                .find(|(spot, command)| {
                    targets
                        .iter()
                        .any(|target| matches(target, *spot, *command))
                })
                .map(|(_, command)| *command)
                .unwrap_or_else(|| {
                    panic!(
                        "étape {} : rien à l'écran pour {:?} parmi {offered:?}",
                        step.id, targets
                    )
                })
        }
    };
    session.command(command);
    session.run_frame();
    command
}

/// Le tutoriel entier par l'écran : chaque étape propose à l'écran la commande que montre sa bulle,
/// chaque clic change l'écran, et chaque étape finit en quelques clics ; on arrive à E1 sur la
/// mine, avec ce que promet le walkthrough (MKUE p. 18, First Reconnaissance ; spec #156, C1).
#[test]
fn tutorial_played_through_the_screen_reaches_the_end() {
    let catalog = french();
    let mut session = GameSession::new(tutorial_config()).with_tutorial();
    session.run_frame();
    let mut steps = Vec::new();
    while let Some(step) = session.tutorial() {
        steps.push(step.id);
        if step.id == "e1" {
            break;
        }
        let mut clicks = Vec::new();
        while session.tutorial().map(|now| now.id) == Some(step.id) {
            assert!(
                clicks.len() < 8,
                "étape {} sans fin après {clicks:?}",
                step.id
            );
            let before = (session.screen(&catalog), session.combat_screen(&catalog));
            let command = click(&mut session, &catalog);
            clicks.push(command);
            let after = (session.screen(&catalog), session.combat_screen(&catalog));
            let advanced = session.tutorial().map(|now| now.id) != Some(step.id);
            assert!(
                advanced || after != before,
                "étape {} : {command:?} ne change rien",
                step.id
            );
        }
    }
    // « Valider » dans la fenêtre du niveau pair envoie la compétence puis l'action avancée d'un
    // même clic : une seule étape 2.16 (issue #248), donc tout le script est montré.
    let expected: Vec<&str> = TUTORIAL_SCRIPT.iter().map(|step| step.id).collect();
    assert_eq!(steps, expected);

    let view = session.view();
    assert_eq!(view.figure, Some(Hex::new(4, -4)), "sur la mine");
    assert_eq!(view.inventory.crystals(BasicColor::White), 1);
    assert_eq!((view.fame, view.level, view.turn), (4, 2, 4));
    assert!(
        view.units
            .iter()
            .any(|unit| unit.card.unit == Unit::Peasants)
    );

    // « Compris » rend la partie libre.
    click(&mut session, &catalog);
    assert_eq!(session.tutorial_step(), None);
}

/// Spec #472, C5 : la première cible, que pointe la flèche, est l'élément à cliquer : un bouton, une
/// case, ou une zone de la fenêtre du niveau 2 où tout choix est permis, jamais une carte entière.
#[test]
fn first_target_is_the_one_to_click() {
    let catalog = french();
    let mut session = GameSession::new(tutorial_config()).with_tutorial();
    session.run_frame();
    for _ in 0..200 {
        let step = session.tutorial().expect("étape du tutoriel");
        if step.id == "e1" {
            return;
        }
        let bubble = session.tutorial_bubble(&catalog).expect("bulle");
        let first: Vec<TutorialTarget> = bubble.targets.into_iter().take(1).collect();
        if matches!(step.kind, StepKind::Action { .. }) {
            assert!(
                matches!(
                    first[..],
                    [TutorialTarget::Button(_)
                        | TutorialTarget::Hex(_)
                        | TutorialTarget::LevelSkills
                        | TutorialTarget::LevelOffer]
                ),
                "{} : {first:?}",
                step.id
            );
        }
        click_on(&mut session, &catalog, &first);
    }
    panic!("E1 jamais atteinte");
}

/// Spec #472, C11 : suivi à l'écran, l'avancement compte chaque bulle, fenêtres comprises, de 1/67 à
/// 67/67, sans trou ni retour.
#[test]
fn progress_counts_every_bubble() {
    let catalog = french();
    let mut session = GameSession::new(tutorial_config()).with_tutorial();
    session.run_frame();
    let mut shown: Vec<String> = Vec::new();
    while let Some(step) = session.tutorial() {
        let progress = session.tutorial_bubble(&catalog).expect("bulle").progress;
        if shown.last() != Some(&progress) {
            shown.push(progress);
        }
        if step.id == "e1" {
            break;
        }
        click(&mut session, &catalog);
    }
    let expected: Vec<String> = (1..=67).map(|n| format!("Tutoriel : {n}/67")).collect();
    assert_eq!(shown, expected);
}
