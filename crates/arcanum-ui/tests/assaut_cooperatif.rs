//! Spec #197 (assaut coopératif de cité) côté affichage, sans fenêtre (C31 à C38). État posé
//! partagé avec les tests d'arcanum-core : Coopération totale à 2 (Léa, Sam) ou à 3 (Léa, Max,
//! le fantôme, Sam), cité bleue de niveau 5 aux trois défenseurs.

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
#[path = "../../arcanum-core/tests/cooperatif/mod.rs"]
mod cooperatif;
mod support;

use arcanum_core::{
    Action, BasicColor, GameState, Hex, PlayerId, Scenario, UndoStatus, free_positions_touching,
    legal_actions, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    BoardCamera, BoardScreen, CombatChoice, Command, CooperativeDraft, GameScreen, ScreenMode,
    ScreenPhase, board_screen, combat_screen, cooperative_entry_city, cooperative_hand_over,
    game_screen, hex_center, proposing_cooperative_assault, repository_assets_dir, token_names,
};

use eframe::egui::{Pos2, Rect, pos2, vec2};

use arene::{CITY, NEAR_CITY};
use cooperatif::*;

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("catalogue du dépôt")
}

/// L'écran de `player` dans l'état posé, avec ses actions légales, dans le mode `mode`.
fn screen_in(state: &GameState, player: PlayerId, mode: &ScreenMode) -> GameScreen {
    let legal = legal_actions(state, player);
    game_screen(
        &view(state, player),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        mode,
        &french(),
    )
}

fn screen_of(state: &GameState, player: PlayerId) -> GameScreen {
    screen_in(state, player, &ScreenMode::Normal)
}

/// La commande qui joue `wanted` pour `player`.
fn command_of(state: &GameState, player: PlayerId, wanted: &Action) -> Command {
    let index = legal_actions(state, player)
        .iter()
        .position(|action| action == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} doit être légale"));
    Command::Play(index)
}

fn labels(screen: &GameScreen) -> Vec<String> {
    screen.cooperative.as_ref().map_or_else(Vec::new, |banner| {
        banner
            .buttons
            .iter()
            .map(|button| button.label.clone())
            .collect()
    })
}

fn lines(screen: &GameScreen) -> Vec<String> {
    screen
        .cooperative
        .as_ref()
        .map_or_else(Vec::new, |banner| banner.lines.clone())
}

// --- Proposer (C31, C32) ---

// C31 — le bouton dans le bandeau d'action quand l'offre est là ; rien sinon.
#[test]
fn propose_button_when_offered() {
    let state = three();
    let screen = screen_of(&state, MAX);
    let banner = screen.cooperative.expect("bandeau de l'assaut coopératif");
    assert_eq!(banner.buttons.len(), 1);
    assert_eq!(banner.buttons[0].label, "Proposer un assaut coopératif");
    assert_eq!(
        banner.buttons[0].command,
        Some(Command::OpenCooperativeProposal(CITY))
    );
    // Léa n'a pas la main : pas d'offre, pas de bouton.
    assert!(screen_of(&state, LEA).cooperative.is_none());
    // Une proposition faite, le bouton n'est plus là.
    let state = act(&state, propose(&[(MAX, 1), (SAM, 1), (LEA, 1)]));
    assert!(!labels(&screen_of(&state, MAX)).contains(&"Proposer un assaut coopératif".into()));
}

// C16 de la spec #274 — le bouton en Conquête éclair avec l'option ; rien sans elle.
#[test]
fn propose_button_in_competitive_game() {
    let state = conquest(Scenario::blitz_conquest().with_cooperative_assault(), 2, 3);
    let banner = screen_of(&state, LEA)
        .cooperative
        .expect("bandeau de l'assaut coopératif");
    assert_eq!(banner.buttons[0].label, "Proposer un assaut coopératif");
    assert_eq!(
        banner.buttons[0].command,
        Some(Command::OpenCooperativeProposal(CITY))
    );
    let state = conquest(Scenario::blitz_conquest(), 2, 3);
    assert!(screen_of(&state, LEA).cooperative.is_none());
}

// C32 — la fenêtre : « Vous », puis les partenaires avec « Inviter » ; un compteur chacun ;
// « Proposer » grisé tant que la répartition ne va pas ; sinon, il joue l'action qui correspond.
#[test]
fn proposal_window_builds_the_action() {
    let state = three();
    let offer = view(&state, MAX).cooperative_assault_offers.remove(0);
    let window_of = |draft: &CooperativeDraft| {
        screen_in(
            &state,
            MAX,
            &ScreenMode::ProposingCooperativeAssault {
                city: CITY,
                draft: draft.clone(),
            },
        )
        .cooperative_proposal
        .expect("fenêtre de proposition")
    };
    let mut draft = CooperativeDraft::new(&offer);
    let window = window_of(&draft);
    assert_eq!(window.title, "Assaut coopératif : Cité bleue, niveau 5");
    assert_eq!(window.defenders, "Défenseurs à répartir : 3");
    let names: Vec<_> = window.rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Vous", "Sam", "Léa"]);
    assert!(window.rows[0].invite.is_none());
    let invite = window.rows[2].invite.as_ref().expect("case Inviter");
    assert_eq!(invite.label, "Inviter");
    assert!(invite.checked);
    assert_eq!(invite.command, Command::ToggleCooperativeInvite(2));
    let counts: Vec<u8> = window.rows.iter().map(|row| row.count).collect();
    assert_eq!(counts, [1, 1, 1]);
    assert_eq!(window.rows[0].enemies, "Ennemis");
    assert_eq!(
        window.rows[1].plus,
        Some(Command::ChangeCooperativeCount { row: 1, more: true })
    );
    assert_eq!(window.total_hint, None);
    assert_eq!(window.send.label, "Proposer");
    assert_eq!(
        window.send.command,
        Some(command_of(
            &state,
            MAX,
            &propose(&[(MAX, 1), (SAM, 1), (LEA, 1)])
        ))
    );
    assert_eq!(window.cancel.label, "Annuler");
    assert_eq!(window.cancel.command, Command::CancelChoice);
    assert_eq!(window.rules_hint, french().text("cooperative.rules_hint"));
    // Léa plus invitée : le total ne fait plus 3.
    draft.toggle(2);
    let window = window_of(&draft);
    assert!(!window.rows[2].invite.as_ref().expect("case").checked);
    assert_eq!(window.rows[2].plus, None);
    assert_eq!(window.send.command, None);
    assert_eq!(
        window.total_hint.as_deref(),
        Some("Donnez au moins un ennemi à chacun, 3 en tout.")
    );
    draft.change(0, true);
    assert_eq!(
        window_of(&draft).send.command,
        Some(command_of(&state, MAX, &propose(&[(MAX, 2), (SAM, 1)])))
    );
    // Un invité à 0 ennemi : grisé.
    draft.change(1, false);
    draft.change(0, true);
    let window = window_of(&draft);
    assert_eq!(window.rows[1].count, 0);
    assert_eq!(window.send.command, None);
    assert!(window.total_hint.is_some());
}

// --- Répondre (C33, C34) ---

// C33 — l'invité qui doit répondre : bandeau de passage, puis la proposition et « Accepter » et
// « Refuser » dans le bandeau d'action.
#[test]
fn invitee_answers_in_action_banner() {
    let catalog = french();
    let state = proposed_by_max();
    assert_eq!(
        cooperative_hand_over(&view(&state, SAM), SAM, &catalog).as_deref(),
        Some("Max vous invite à un assaut coopératif : acceptez ou refusez.")
    );
    let screen = screen_of(&state, SAM);
    assert_eq!(
        lines(&screen),
        [
            "Max propose un assaut coopératif de : Cité bleue, niveau 5.".to_string(),
            "Max : 1 ennemi".into(),
            "Sam : 1 ennemi".into(),
            "Léa : 1 ennemi".into(),
            catalog.text("cooperative.accept_hint"),
        ]
    );
    let banner = screen.cooperative.expect("bandeau");
    let buttons: Vec<_> = banner
        .buttons
        .iter()
        .map(|button| (button.label.as_str(), button.command))
        .collect();
    assert_eq!(
        buttons,
        [
            ("Accepter", Some(command_of(&state, SAM, &ACCEPT))),
            ("Refuser", Some(command_of(&state, SAM, &REFUSE))),
        ]
    );
    // Max attend : rien à répondre.
    assert!(labels(&screen_of(&state, MAX)).is_empty());
    // Plusieurs ennemis : « 2 ennemis ».
    let state = act(&two(), propose(&[(LEA, 2), (SAM, 1)]));
    assert!(lines(&screen_of(&state, SAM)).contains(&"Léa : 2 ennemis".to_string()));
}

// C34 — après un refus, le bandeau de l'initiateur le dit.
#[test]
fn initiator_sees_refusal() {
    let state = act(&proposed_by_max(), REFUSE);
    let screen = screen_of(&state, MAX);
    assert_eq!(lines(&screen), ["Sam refuse l'assaut coopératif."]);
    assert_eq!(labels(&screen), ["Proposer un assaut coopératif"]);
}

// --- Assaut (C35 à C38) ---

// C35 — l'encart d'un invité : « Assaut coopératif : passe son prochain tour ».
#[test]
fn turn_order_card_shows_assault_token() {
    let state = act(&act(&proposed_by_max(), ACCEPT), ACCEPT);
    let section = screen_of(&state, MAX).turn_order.expect("ordre du tour");
    let flipped = |player| {
        section
            .cards
            .iter()
            .find(|card| card.player == Some(player))
            .and_then(|card| card.flipped.clone())
    };
    let assault = Some("Assaut coopératif : passe son prochain tour".to_string());
    assert_eq!(flipped(SAM), assault);
    assert_eq!(flipped(LEA), assault);
    assert_eq!(flipped(MAX), None);
}

// C36 — bandeaux de passage de l'assaut, puis des fins de tour ; « entrez dans la cité » et
// « Renoncer à l'assaut » tant que le participant n'est pas entré.
#[test]
fn assault_hand_overs_and_hint() {
    let catalog = french();
    let turn = Some("Assaut coopératif de Léa : à vous d'attaquer.".to_string());
    let state = accepted_two();
    assert_eq!(
        cooperative_hand_over(&view(&state, LEA), LEA, &catalog),
        turn
    );
    let screen = screen_of(&state, LEA);
    assert_eq!(
        lines(&screen),
        ["Assaut coopératif : entrez dans la cité, aucun autre déplacement ni action."]
    );
    let banner = screen.cooperative.expect("bandeau");
    let give_up = &banner.buttons[0];
    assert_eq!(give_up.label, "Renoncer à l'assaut");
    assert_eq!(
        give_up.tooltip.as_deref(),
        Some("Vos ennemis restent invaincus : la cité ne pourra pas tomber cette fois.")
    );
    assert_eq!(
        give_up.command,
        Some(command_of(&state, LEA, &Action::GiveUpCooperativeAssault))
    );
    // Entrée dans la cité : plus de consigne.
    assert!(screen_of(&enter(&state), LEA).cooperative.is_none());
    let state = sam_to_attack();
    assert_eq!(
        cooperative_hand_over(&view(&state, SAM), SAM, &catalog),
        turn
    );
    let (_, state) = fight_all(&state);
    let over = Some("Assaut coopératif fini : soins et fin de votre tour.".to_string());
    assert_eq!(
        cooperative_hand_over(&view(&state, LEA), LEA, &catalog),
        over
    );
    let (_, state) = end_turn_events(&state);
    assert_eq!(
        cooperative_hand_over(&view(&state, SAM), SAM, &catalog),
        over
    );
    // Hors assaut : rien de propre.
    let (_, state) = end_turn_events(&state);
    let next = arcanum_core::pending_decision(&state)
        .expect("décision")
        .player;
    assert_eq!(
        cooperative_hand_over(&view(&state, next), next, &catalog),
        None
    );
}

// C37 — l'historique du combat de chaque participant commence par sa part.
#[test]
fn combat_history_starts_with_share() {
    let catalog = french();
    let state = act(&enter(&accepted_two()), Action::StartCombat);
    let legal = legal_actions(&state, LEA);
    let screen = combat_screen(
        &view(&state, LEA),
        &legal,
        &CombatChoice::default(),
        UndoStatus::Possible,
        &catalog,
    )
    .expect("écran de combat");
    let names = token_names(share_of(&state, LEA), &catalog);
    assert_eq!(
        screen.cooperative_share,
        Some(format!("Assaut coopératif : votre part, {names}"))
    );
}

// C38 — le panneau de droite : une ligne par participant, en cours, fini, à venir, a renoncé.
#[test]
fn cooperative_assault_panel() {
    let panel_of = |state: &GameState, player| {
        screen_of(state, player)
            .cooperative_panel
            .map(|panel| (panel.title, panel.lines))
    };
    assert_eq!(
        panel_of(&act(&two(), propose(&[(LEA, 2), (SAM, 1)])), SAM),
        None
    );
    let title = "Assaut coopératif : Cité bleue".to_string();
    let state = accepted_two();
    for player in [LEA, SAM] {
        assert_eq!(
            panel_of(&state, player),
            Some((
                title.clone(),
                vec!["Léa : 2, en cours".into(), "Sam : 1, à venir".into()]
            ))
        );
    }
    let state = sam_to_attack();
    assert_eq!(
        panel_of(&state, SAM),
        Some((
            title.clone(),
            vec!["Léa : 2, fini".into(), "Sam : 1, en cours".into()]
        ))
    );
    let state = act(&state, Action::GiveUpCooperativeAssault);
    assert_eq!(
        panel_of(&state, LEA),
        Some((
            title,
            vec!["Léa : 2, fini".into(), "Sam : 1, a renoncé".into()]
        ))
    );
}

// --- Proposer de loin (spec #273) ---

/// La fenêtre de proposition de `player` pour la cité `city`, sa répartition par défaut.
fn window_of(state: &GameState, player: PlayerId, city: Hex) -> arcanum_ui::ProposalWindow {
    let mode = proposing_cooperative_assault(&view(state, player), city).expect("offre");
    screen_in(state, player, &mode)
        .cooperative_proposal
        .expect("fenêtre de proposition")
}

// C19 — le bouton est là de loin ; la fenêtre dit que Léa entrera par le sort, seulement de loin.
#[test]
fn proposal_window_names_the_spell() {
    let state = remote();
    let screen = screen_of(&state, LEA);
    assert_eq!(labels(&screen), ["Proposer un assaut coopératif"]);
    assert_eq!(
        window_of(&state, LEA, CITY).by_spell.as_deref(),
        Some("Vous n'êtes pas à côté de la cité : vous y entrerez avec Attaque souterraine.")
    );
    let near = placed(&state, LEA, NEAR_CITY);
    assert_eq!(window_of(&near, LEA, CITY).by_spell, None);
}

// C20 — deux offres : un bouton par cité, à son nom, qui ouvre la fenêtre de la sienne.
#[test]
fn one_proposal_button_per_city() {
    let state = two_cities();
    let banner = screen_of(&state, LEA).cooperative.expect("bandeau");
    let buttons: Vec<_> = banner
        .buttons
        .iter()
        .map(|button| (button.label.as_str(), button.command))
        .collect();
    assert_eq!(
        buttons,
        [
            (
                "Proposer un assaut coopératif : Cité bleue",
                Some(Command::OpenCooperativeProposal(CITY))
            ),
            (
                "Proposer un assaut coopératif : Cité rouge",
                Some(Command::OpenCooperativeProposal(OTHER_CITY))
            ),
        ]
    );
    let window = window_of(&state, LEA, OTHER_CITY);
    assert_eq!(window.title, "Assaut coopératif : Cité rouge, niveau 5");
    assert!(window.send.command.is_some());
    assert_eq!(
        window_of(&state, LEA, CITY).title,
        "Assaut coopératif : Cité bleue, niveau 5"
    );
}

// C21 — l'invité lit sous l'invitation que Léa entrera par le sort.
#[test]
fn invitation_names_the_spell() {
    let line = "Léa n'est pas à côté de la cité et y entrera avec Attaque souterraine.";
    let shares = propose(&[(LEA, 2), (SAM, 1)]);
    let read = lines(&screen_of(&act(&remote(), shares.clone()), SAM));
    assert_eq!(read[1], line);
    let near = placed(&remote(), LEA, NEAR_CITY);
    let read = lines(&screen_of(&act(&near, shares), SAM));
    assert!(!read.contains(&line.to_string()));
}

// C22 — avant d'entrer, Léa venue de loin est invitée à lancer le sort ; Sam, ensuite, à entrer.
#[test]
fn remote_initiator_is_told_to_cast() {
    let state = remote_accepted();
    assert_eq!(
        lines(&screen_of(&state, LEA)),
        [
            "Assaut coopératif : entrez dans la cité avec Attaque souterraine, aucun autre déplacement ni action."
        ]
    );
    let state = act(&enter_by_spell(&state), Action::StartCombat);
    let phase = arcanum_core::CombatPhase::Attack;
    let attack = arcanum_core::Event::CombatPhaseStarted { player: LEA, phase };
    let state = act(&arcanum_core::apply(state, &attack), Action::EndCombat);
    assert_eq!(picker(&state), SAM);
    assert_eq!(
        lines(&screen_of(&state, SAM)),
        ["Assaut coopératif : entrez dans la cité, aucun autre déplacement ni action."]
    );
}

/// Le plateau de `player`, la souris sur `cursor`.
fn board(state: &GameState, player: PlayerId, cursor: Hex) -> BoardScreen {
    let seen = view(state, player);
    let legal = legal_actions(state, player);
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
    let camera = BoardCamera {
        center: Pos2::ZERO,
        zoom: 30.0,
    };
    let cursor = camera.to_screen(area, hex_center(cursor));
    board_screen(
        &support::board_input(&seen, &legal, camera, area, Some(cursor)),
        &french(),
    )
}

fn marked(screen: &BoardScreen) -> Vec<Hex> {
    screen.move_marks.iter().map(|mark| mark.hex).collect()
}

/// Une voisine de `player`, hors la cité, qui a une pastille dans `state`.
fn other_neighbor(state: &GameState, player: PlayerId) -> Hex {
    let figure = view(state, player).figure.expect("figurine posée");
    *marked(&board(state, player, CITY))
        .iter()
        .find(|hex| **hex != CITY && figure.is_adjacent(**hex))
        .expect("une autre voisine")
}

fn says_cost(screen: &BoardScreen) -> bool {
    screen
        .hover_lines
        .iter()
        .any(|line| line.contains("Coût") || line.contains("point(s)"))
}

// Issue #450 — un participant voisin : la pastille et l'infobulle de coût de la cité seules.
#[test]
fn adjacent_participant_sees_only_the_city_cost() {
    let elsewhere = other_neighbor(&two(), LEA);
    let state = accepted_two();
    assert_eq!(marked(&board(&state, LEA, CITY)), [CITY]);
    assert!(says_cost(&board(&state, LEA, CITY)));
    let walking = board(&move_points(&state, 5), LEA, CITY);
    assert_eq!(walking.route.len(), 2);
    assert!(!says_cost(&board(&state, LEA, elsewhere)));
}

// Issue #450 — ni emplacement à explorer ni son coût, même d'une case qui en touche un.
#[test]
fn entry_awaited_hides_exploration() {
    let state = sam_to_attack();
    let seen = view(&state, SAM);
    let figure = seen.figure.expect("figurine posée");
    let free = free_positions_touching(&seen.map, figure)[0];
    let screen = board(&state, SAM, free.center());
    assert!(screen.explore_ghosts.is_empty());
    assert_eq!(
        screen.hover_lines,
        [french().text("board.hover.free_position")]
    );
}

// Issue #450 — venu de loin, l'initiateur n'entre que par le sort : aucun coût affiché.
#[test]
fn remote_initiator_sees_no_movement_cost() {
    let elsewhere = other_neighbor(&move_points(&remote(), 3), LEA);
    let state = move_points(&remote_accepted(), 3);
    let screen = board(&state, LEA, CITY);
    assert_eq!(marked(&screen), []);
    assert!(!says_cost(&screen));
    let screen = board(&state, LEA, elsewhere);
    assert!(!says_cost(&screen));
    assert!(screen.route.is_empty());
}

// Issue #450 — Distorsion spatiale met la cité à un pas (spec #273, C6) : on y entre en marchant,
// son coût et son trajet restent.
#[test]
fn space_bending_keeps_the_city_cost() {
    let state = holding(
        with_crystal(
            placed(&two_by_night(), LEA, REMOTE_VILLAGE),
            LEA,
            BasicColor::Blue,
        ),
        LEA,
        &[spell(arcanum_core::Spell::SpaceBending)],
    );
    let state = act(&bend_space(&state), propose(&[(LEA, 2), (SAM, 1)]));
    let state = move_points(&act(&state, ACCEPT), 3);
    let screen = board(&state, LEA, CITY);
    assert!(says_cost(&screen));
    assert_eq!(screen.route.len(), 2);
}

// Issue #450 — une autre cible d'assaut, interdite elle aussi, ne l'annonce plus.
#[test]
fn entry_awaited_hides_the_other_assault_warning() {
    let state = two_cities();
    let assault = french().text("board.hover.assault");
    let proposal = proposals(&state, LEA)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ProposeCooperativeAssault { city, .. } if *city == CITY)
        })
        .expect("assaut de la cité voisine");
    let state = act(&state, proposal);
    let state = act(&state, ACCEPT);
    let screen = board(&state, picker(&state), OTHER_CITY);
    assert!(!screen.hover_lines.contains(&assault));
}

// Issue #450 — l'invité qui attend son tour d'assaut garde un plateau ordinaire.
#[test]
fn only_the_current_participant_is_restricted() {
    let state = accepted_two();
    assert_eq!(cooperative_entry_city(&view(&state, LEA)), Some(CITY));
    assert_eq!(cooperative_entry_city(&view(&state, SAM)), None);
}
