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
                .chain([window.take.command])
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
            let take = skill.take.as_ref().map(|button| button.command);
            found.extend(
                [skill.select, take]
                    .into_iter()
                    .flatten()
                    .map(|command| (Spot::LevelSkills, command)),
            );
        }
        for card in &level.advanced_actions {
            found.extend(card.take.command.map(|command| (Spot::LevelOffer, command)));
        }
    }
    if let Some(combat) = session.combat_screen(catalog) {
        let commands = combat
            .phase_button
            .iter()
            .map(|button| Some(button.command))
            .chain(combat.attack.iter().map(|button| button.command))
            .chain(combat.enemies.iter().flat_map(|enemy| {
                enemy
                    .block
                    .iter()
                    .map(|button| Some(button.command))
                    .chain(enemy.target.iter().map(|toggle| Some(toggle.command)))
            }))
            .chain(
                combat
                    .in_progress
                    .iter()
                    .flat_map(|panel| panel.resolve.iter().map(|button| Some(button.command))),
            )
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
        TutorialTarget::TurnProgress | TutorialTarget::Source => false,
    }
}

/// Un clic du joueur qui suit la bulle : « Suivant », ou la première commande de l'écran que
/// montre une de ses cibles (plateau compris). Panique si l'écran n'en propose aucune.
fn click(session: &mut GameSession, catalog: &Catalog) -> Command {
    let step = session.tutorial().expect("étape du tutoriel");
    let bubble = session.tutorial_bubble(catalog).expect("bulle");
    let command = match step.kind {
        StepKind::Next | StepKind::Finish => bubble.next.expect("« Suivant »").command,
        StepKind::Action { .. } => {
            let mut offered = offered(session, catalog);
            for target in &bubble.targets {
                if let TutorialTarget::Hex(hex) = *target
                    && let Some(command) = board_click(session, hex, catalog)
                {
                    offered.push((Spot::Hex(hex), command));
                }
            }
            offered
                .iter()
                .find(|(spot, command)| {
                    bubble
                        .targets
                        .iter()
                        .any(|target| matches(target, *spot, *command))
                })
                .map(|(_, command)| *command)
                .unwrap_or_else(|| {
                    panic!(
                        "étape {} : rien à l'écran pour {:?} parmi {offered:?}",
                        step.id, bubble.targets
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
    // « Prendre » dans l'offre de la fenêtre du niveau pair envoie la compétence encadrée puis
    // l'action avancée : 2.16 et 2.17 passent du même clic, et la bulle de 2.17 n'est jamais
    // montrée (issue #248).
    let expected: Vec<&str> = TUTORIAL_SCRIPT
        .iter()
        .map(|step| step.id)
        .filter(|id| *id != "s2_17")
        .collect();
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

    // « Terminer le tutoriel » rend la partie libre.
    click(&mut session, &catalog);
    assert_eq!(session.tutorial_step(), None);
}
