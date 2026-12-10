//! Spec #194 (combat entre joueurs) côté affichage, sans fenêtre (C35 à C44). État posé partagé
//! avec les tests d'arcanum-core : Conquête éclair à 2, Léa (A, Arythea) puis Sam (B, Norowas).

mod support;

use arcanum_core::{
    Action, BasicAction, BasicColor, CardId, CardPlay, DeedCard, DuelTarget, Enemy, EnemyToken,
    Event, EventLog, GameRngs, GameRunner, GameState, RngPositions, Scenario, SidewaysEffect,
    UndoStatus, Unit, UnitCard, apply, decide, legal_actions, new_game, pending_decision, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    CombatChoice, Command, GameScreen, GameSession, ScreenMode, ScreenPhase, Shortcut,
    combat_screen, game_screen, human_player, repository_assets_dir,
};

// L'état posé des tests d'arcanum-core, partagé plutôt que recopié.
#[path = "../../arcanum-core/tests/duel/mod.rs"]
mod duel;

use duel::*;
use support::play;

fn catalog(language: &str) -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language(language.into()),
    )
    .expect("catalogue du dépôt")
}

fn french() -> Catalog {
    catalog("fr")
}

/// L'écran de `player` dans l'état posé, avec ses actions légales.
fn screen_of(state: &GameState, player: arcanum_core::PlayerId) -> GameScreen {
    let legal = legal_actions(state, player);
    game_screen(
        &view(state, player),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        &ScreenMode::Normal,
        &french(),
    )
}

fn duel_of(state: &GameState, player: arcanum_core::PlayerId) -> arcanum_ui::DuelScreen {
    screen_of(state, player)
        .duel
        .expect("fenêtre du combat entre joueurs")
}

/// La commande qui joue `wanted` pour `player`.
fn command_of(state: &GameState, player: arcanum_core::PlayerId, wanted: &Action) -> Command {
    let index = legal_actions(state, player)
        .iter()
        .position(|action| action == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} doit être légale"));
    Command::Play(index)
}

// --- Bouton d'attaque et choix de défense ---

// C35 — MKUE p. 6, 6.b : sur la case d'un autre, « Attaquer Sam » à la place de « Finir le tour ».
#[test]
fn attack_button_on_player_space() {
    let state = a_on_b();
    let screen = screen_of(&state, A);
    let end_turn = french().text("end_turn.button");
    assert!(
        !screen
            .bottom_buttons
            .iter()
            .any(|button| button.label == end_turn)
    );
    let attack = screen.bottom_buttons.last().expect("boutons du bas");
    assert_eq!(attack.label, "Attaquer Sam");
    assert_eq!(attack.command, Some(command_of(&state, A, &attack_b())));
}

// C36, L7 — MKUE p. 12, 3 : le choix de défense, l'aide de chaque option ; la défense complète
// grisée sans carte autre qu'une Blessure.
#[test]
fn attendance_choice_shows_options() {
    let catalog = french();
    let state = attacked_on(VILLAGE);
    assert!(screen_of(&state, A).attendance.is_none());
    let window = screen_of(&state, B).attendance.expect("choix de défense");
    assert_eq!(window.title, "Léa vous attaque");
    assert_eq!(
        window.plunder.map(|button| button.command),
        Some(command_of(&state, B, &Action::PlunderVillage))
    );
    let labels: Vec<_> = window.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Défense complète", "Défense partielle"]);
    assert_eq!(window.options[0].hint, catalog.text("duel.full_hint"));
    assert_eq!(window.options[1].hint, catalog.text("duel.partial_hint"));
    assert_eq!(
        window.options[0].command,
        Some(command_of(&state, B, &attend(true)))
    );
    assert_eq!(window.options[0].refused, None);
    assert_eq!(
        window.options[1].command,
        Some(command_of(&state, B, &attend(false)))
    );
    // Une main de Blessures seulement.
    let state = attacked_on(PLAIN);
    let hand = state.hand(B).to_vec();
    let state = hand.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDiscarded { player: B, card })
    });
    let state = apply(
        state,
        &Event::WoundsTaken {
            player: B,
            enemy: EnemyToken::new(Enemy::Prowlers, 1),
            wounds: vec![CardId::new(DeedCard::Wound, 1)],
        },
    );
    let window = screen_of(&state, B).attendance.expect("choix de défense");
    assert_eq!(window.plunder, None);
    assert_eq!(window.options[0].command, None);
    assert_eq!(
        window.options[0].refused.as_deref(),
        Some("Il faut une carte autre qu'une Blessure en main.")
    );
    assert!(window.options[1].command.is_some());
    // Choisie, la défense ne se propose plus.
    assert!(screen_of(&duel_on(PLAIN, true), B).attendance.is_none());
}

// --- Fenêtre du combat ---

// C37 — la fenêtre « Combat contre … », sa phase et son étape, à la place de l'écran de combat.
#[test]
fn duel_window_title_and_step() {
    let state = duel_on(PLAIN, true);
    assert!(screen_of(&attacked_on(PLAIN), B).duel.is_none());
    let duel = duel_of(&state, B);
    assert_eq!(duel.title, "Combat contre Léa");
    assert_eq!(duel.phase, "Attaques à distance et de siège");
    assert_eq!(duel.step, "Sam attaque");
    assert_eq!(duel.fighters.len(), 2);
    assert_eq!(duel.fighters[0].title, "Léa · Arythea");
    assert_eq!(duel.fighters[1].title, "Sam · Norowas");
    assert_eq!(duel_of(&state, A).title, "Combat contre Sam");
    let legal = legal_actions(&state, B);
    assert_eq!(
        combat_screen(
            &view(&state, B),
            &legal,
            &CombatChoice::default(),
            UndoStatus::Possible,
            &french(),
        ),
        None
    );
    assert_eq!(duel_of(&b_ranged_three(), A).step, "Léa pare");
    assert_eq!(duel_of(&b_hits_a(true), B).step, "Sam assigne les dégâts");
    let melee = melee(state);
    let duel = duel_of(&melee, A);
    assert_eq!(duel.phase, "Attaques de mêlée");
    assert_eq!(duel.step, "Léa attaque");
}

// C38 — MKUE p. 12, 4.c ; p. 13, 1.d : l'attaque par élément, la parade et sa réduction.
#[test]
fn duel_window_shows_reduction() {
    let state = duel_on(PLAIN, true);
    let duel = duel_of(&state, B);
    assert_eq!(duel.attack, None);
    let pass = duel.resolve.expect("Passer");
    assert_eq!(pass.label, "Passer");
    assert_eq!(pass.command, command_of(&state, B, &Action::PassDuelAttack));
    // À distance : Attaque à distance 3, Parade 2 ÷ 2 = 1.
    let state = b_ranged_three();
    let duel = duel_of(&state, A);
    assert_eq!(duel.attack.as_deref(), Some("Attaque à distance 3"));
    assert_eq!(
        duel.resolve.map(|button| button.label).as_deref(),
        Some("Ne pas parer")
    );
    let (state, determination) = given(&state, A, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    let duel = duel_of(&state, A);
    assert_eq!(duel.reduction.as_deref(), Some("Parade 2 ÷ 2 = 1"));
    assert_eq!(duel.cards, ["Détermination"]);
    let resolve = duel.resolve.expect("Valider la parade");
    assert_eq!(resolve.label, "Valider la parade");
    assert_eq!(
        resolve.command,
        command_of(&state, A, &Action::DeclareDuelBlock)
    );
    // En mêlée : Attaque 4 (Rage renforcée), Parade 2 = 2.
    let state = token(&melee(duel_on(PLAIN, true)), A, BasicColor::Red);
    let (state, rage) = given(&state, A, BasicAction::Rage);
    let state = played(&state, rage, true, 0);
    let duel = duel_of(&state, A);
    assert_eq!(duel.attack.as_deref(), Some("Attaque 4"));
    assert_eq!(
        duel.resolve.map(|button| button.label).as_deref(),
        Some("Valider l'attaque")
    );
    let state = act(&state, Action::DeclareDuelAttack);
    let (state, determination) = given(&state, B, BasicAction::Determination);
    let state = played(&state, determination, false, 1);
    assert_eq!(
        duel_of(&state, B).reduction.as_deref(),
        Some("Parade 2 = 2")
    );
}

fn target_labels(duel: &arcanum_ui::DuelScreen) -> Vec<(String, bool)> {
    duel.targets
        .iter()
        .map(|target| (target.label.clone(), target.command.is_some()))
        .collect()
}

// C39 — MKUE p. 12, 5 ; p. 13, 2 : un bouton par cible avec son coût, grisé au-delà des dégâts
// restants ; « Terminer (n perdu(s)) ».
#[test]
fn duel_damage_buttons_with_cost() {
    let state = b_hits_a(false);
    let duel = duel_of(&state, B);
    assert_eq!(duel.damage_left.as_deref(), Some("Dégâts à assigner : 3"));
    assert_eq!(
        target_labels(&duel),
        [("Blesser Léa (2)".to_string(), true)]
    );
    assert_eq!(
        duel.targets[0].command,
        Some(command_of(&state, B, &assign(DuelTarget::Hero)))
    );
    let end = duel.end_damage.expect("Terminer");
    assert_eq!(end.label, "Terminer (3 perdu(s))");
    assert_eq!(end.command, command_of(&state, B, &Action::EndDuelDamage));
    let state = act(&state, assign(DuelTarget::Hero));
    let duel = duel_of(&state, B);
    assert_eq!(
        target_labels(&duel),
        [("Blesser Léa (2)".to_string(), false)]
    );
    assert_eq!(
        duel.end_damage.map(|button| button.label).as_deref(),
        Some("Terminer (1 perdu(s))")
    );
    // En mêlée : unité résistante, vol d'un artefact, repousser.
    let golems = UnitCard::new(Unit::GuardianGolems, 1);
    let state = a_melee_eight(recruited(&duel_on(PLAIN, true), B, golems));
    let labels = target_labels(&duel_of(&state, A));
    assert!(labels.contains(&("Blesser Sam (2)".to_string(), true)));
    assert!(labels.contains(&("Blesser Golems gardiens (6)".to_string(), true)));
    assert!(labels.contains(&("Repousser : Forêt (3)".to_string(), true)));
    let (_, state) = b_with_artifacts();
    let labels = target_labels(&duel_of(&state, A));
    assert!(labels.contains(&("Voler Anneau de rubis (5)".to_string(), true)));
}

// C40 — MKUE p. 12, 3.a : contre le défenseur fortifié, la ligne du siège seul.
#[test]
fn duel_siege_only_line() {
    let state = duel_on(KEEP, true);
    assert_eq!(duel_of(&state, B).siege_only, None);
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(
        duel_of(&state, A).siege_only.as_deref(),
        Some("Fortifié : seulement des attaques de siège")
    );
}

// C41 — l'historique nomme chaque attaque, passe, parade, dégât, vol, repousser, et l'issue.
#[test]
fn duel_history_lines() {
    let state = act(&b_hits_a(true), assign(DuelTarget::Hero));
    assert_eq!(
        duel_of(&state, A).history,
        [
            "Sam : Attaque à distance 3, 3",
            "Léa pare : 2, reste 2",
            "Léa : 1 Blessure",
        ]
    );
    let state = act(&duel_on(PLAIN, true), Action::PassDuelAttack);
    assert_eq!(duel_of(&state, A).history, ["Sam passe"]);
    let (_, state) = b_with_artifacts();
    let state = act(&state, assign(DuelTarget::Artifact(ruby_ring())));
    assert!(
        duel_of(&state, A)
            .history
            .contains(&"Léa vole Anneau de rubis".to_string())
    );
    // Sam (niveau 3) repoussé par Léa (niveau 1) : 5 Gloire.
    let state = a_melee_eight(progressed(&duel_on(PLAIN, true), B, 10, 3));
    let state = act(&state, assign(DuelTarget::PushBack(PORTAL)));
    let duel = duel_of(&state, A);
    assert_eq!(
        duel.history.last().map(String::as_str),
        Some("Repoussé : Sam")
    );
    assert_eq!(duel.outcome.as_deref(), Some("Léa l'emporte, +5 gloire"));
    // Deux passes en mêlée : nul.
    let state = act(&melee(duel_on(PLAIN, true)), Action::PassDuelAttack);
    let state = act(&state, Action::PassDuelAttack);
    assert_eq!(
        duel_of(&state, A).outcome.as_deref(),
        Some("Nul : Léa revient sur sa case de départ")
    );
}

// --- Ordre du tour, bandeau, fiches ---

fn flipped_line(
    state: &GameState,
    seen_by: arcanum_core::PlayerId,
    of: arcanum_core::PlayerId,
) -> Option<String> {
    screen_of(state, seen_by)
        .turn_order
        .expect("ordre du tour")
        .cards
        .into_iter()
        .find(|card| card.player == Some(of))
        .and_then(|card| card.flipped)
}

// C42 — MKUE p. 12, 3.a : l'encart du joueur au jeton retourné.
#[test]
fn turn_order_card_shows_flipped_token() {
    let state = duel_on(PLAIN, true);
    let line = Some("Jeton retourné : passe son prochain tour".to_string());
    assert_eq!(flipped_line(&state, A, B), line);
    assert_eq!(flipped_line(&state, B, B), line);
    assert_eq!(flipped_line(&state, A, A), None);
    assert_eq!(flipped_line(&duel_on(PLAIN, false), A, B), None);
}

/// Un journal posé : la partie de `duel::start`, événement par événement.
struct Script {
    events: Vec<arcanum_core::Event>,
    state: GameState,
}

impl Script {
    fn new() -> Self {
        let config = config(Scenario::blitz_conquest());
        let events = new_game(&config, &mut config.rngs());
        let state = events.iter().fold(GameState::default(), apply);
        Script { events, state }
    }

    fn pose(&mut self, event: Event) {
        self.state = apply(self.state.clone(), &event);
        self.events.push(event);
    }

    fn act(&mut self, action: Action) {
        let player = pending_decision(&self.state).expect("une décision").player;
        let events = decide(&self.state, player, &action, &mut GameRngs::new(0))
            .unwrap_or_else(|error| panic!("{action:?} : {error:?}"));
        for event in events {
            self.pose(event);
        }
    }
}

/// Léa a rejoint Sam sur la plaine : la session à l'écran partagé.
fn session_on_b() -> GameSession {
    let mut script = Script::new();
    let target = choose_tactics(&script.state);
    while script.state.tactic(A).is_none() || script.state.tactic(B).is_none() {
        let player = pending_decision(&script.state).expect("tactique").player;
        let tactic = target.tactic(player).expect("tactique posée").tactic;
        script.act(Action::ChooseTactic { tactic });
    }
    let from = script.state.figure(B).expect("figurine");
    script.pose(Event::HeroMoved {
        player: B,
        from,
        to: PLAIN,
        cost: 0,
    });
    let plays: Vec<Action> = legal_actions(&script.state, A)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: arcanum_core::CardPlay::Sideways(arcanum_core::SidewaysEffect::Move),
                    ..
                }
            )
        })
        .collect();
    for action in plays.into_iter().take(2) {
        script.act(action);
    }
    script.act(Action::MoveHero { to: PLAIN });
    let mut log = EventLog::default();
    for event in script.events {
        log.push(0, event);
    }
    let (seats, humans): (Vec<_>, Vec<_>) = (0..2)
        .map(|_| {
            let (player, human) = human_player();
            (Box::new(player) as Box<dyn arcanum_core::Player>, human)
        })
        .unzip();
    let runner = GameRunner::resume(log, RngPositions::new(), seats).expect("journal valide");
    let mut session = GameSession::with_runner_players(runner, humans);
    session.run_frame();
    session
}

fn reveal(session: &mut GameSession) {
    session.command(Command::RevealHand);
    session.run_frame();
}

fn end_turn(session: &mut GameSession) {
    let action = session
        .legal_actions()
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    play(session, &action);
}

// C43 — spec #192 : le bandeau de passage à chaque changement de joueur pendant le combat ; puis
// le tour passé de Sam annoncé à Léa.
#[test]
fn hand_over_between_duel_steps() {
    let mut session = session_on_b();
    reveal(&mut session);
    play(&mut session, &attack_b());
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    play(&mut session, &attend(true));
    assert_eq!(session.hand_over(), None);
    play(&mut session, &Action::PassDuelAttack);
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    play(&mut session, &Action::PassDuelAttack);
    // La mêlée : Léa attaque de côté et valide par Entrée.
    assert_eq!(session.hand_over(), None);
    let sideways = session
        .legal_actions()
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: CardPlay::Sideways(SidewaysEffect::Attack),
                    ..
                }
            )
        })
        .expect("une carte de côté");
    play(&mut session, &sideways);
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    // Sam ne pare pas, par Entrée ; Léa laisse le dégât, puis Sam passe et Léa aussi : nul.
    session.shortcut(Shortcut::Confirm);
    session.run_frame();
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    play(&mut session, &Action::EndDuelDamage);
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    play(&mut session, &Action::PassDuelAttack);
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    play(&mut session, &Action::PassDuelAttack);
    // Sam (défense complète) finit son tour, puis Léa.
    assert_eq!(session.hand_over(), Some(B));
    reveal(&mut session);
    end_turn(&mut session);
    assert_eq!(session.hand_over(), Some(A));
    reveal(&mut session);
    end_turn(&mut session);
    // Le tour de Sam est passé : Léa rejoue.
    assert_eq!(session.screen_player(), A);
    let screen = session.screen(&french());
    assert_eq!(
        screen
            .turn_order
            .and_then(|section| section.skipped)
            .as_deref(),
        Some("Sam passe son tour (défense complète)")
    );
}

// C44 — MKUE p. 19 : la fiche des deux conquêtes énonce la règle du combat entre joueurs.
#[test]
fn conquest_sheets_state_player_combat() {
    for (language, line) in [
        (
            "fr",
            "Finir sur la case d'un autre, hors cité et portail, oblige à l'attaquer.",
        ),
        (
            "en",
            "Ending on another player's space, outside cities and the portal, means attacking them.",
        ),
    ] {
        let catalog = catalog(language);
        for key in [
            "scenario.blitz_conquest.special_rules",
            "scenario.full_conquest.special_rules",
        ] {
            assert_eq!(
                catalog.text(key).lines().last(),
                Some(line),
                "{language} : {key}"
            );
        }
    }
}
