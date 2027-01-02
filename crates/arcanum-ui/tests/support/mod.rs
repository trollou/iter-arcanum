//! Outils partagés des tests d'arcanum-ui : entrée du plateau de jeu construite d'un bloc (issue privée 51),
//! plateau de démonstration de la spec 011, comparaison des boutons sur leur libellé et leur
//! commande (issue privée 157), et parties du bac à sable construites par événements (issue #120).

// Module inclus par plusieurs crates de test : chacune n'en utilise qu'une partie.
#![allow(dead_code)]

pub mod logs;
pub mod prepared;
pub mod scenarios;

use std::collections::BTreeMap;

use arcanum_core::{
    Action, BasicAction, CardId, CardPlay, DeedCard, EnemyColor, EnemyToken, Event, EventLog,
    GameConfig, GameRunner, GameState, Hero, Hex, Map, MapShape, PlayerId, PlayerView, PortalState,
    RngPositions, RuinToken, Scenario, SidewaysEffect, Tactic, TileId, TilePosition, apply, decide,
    legal_actions,
};
use arcanum_i18n::Catalog;
use arcanum_ui::{
    BoardActionButton, BoardActionKind, BoardCamera, BoardInput, BoardMovement, Button,
    CardChoiceWindow, ChoiceCard, Command, CrystalButton, GameScreen, GameSession, MenuBar,
    MenuState, PurchaseButton, controls_screen, human_player, menu_bar,
};
use eframe::egui::{Pos2, Rect};

/// La barre de menu d'une vue (spec 074), commandes de la partie comme au début d'un tour.
pub fn bar_of(view: &PlayerView, catalog: &Catalog) -> MenuBar {
    let controls = controls_screen(
        arcanum_core::UndoStatus::NothingSinceTurnStart,
        false,
        None,
        catalog,
    );
    menu_bar(view, &controls, MenuState::default(), catalog)
}

/// Une session humaine qui reprend le journal `events` (issue privée 203).
pub fn session_of(events: Vec<Event>) -> GameSession {
    let mut log = EventLog::default();
    for event in events {
        log.push(0, event);
    }
    let (player, human) = human_player();
    let runner = GameRunner::resume(log, RngPositions::new(), vec![Box::new(player)])
        .expect("journal valide");
    let mut session = GameSession::with_runner(runner, human);
    session.run_frame();
    session
}

/// Joue l'action légale `wanted` dans la session.
#[track_caller]
pub fn play(session: &mut GameSession, wanted: &Action) {
    let index = session
        .legal_actions()
        .iter()
        .position(|action| action == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} doit être légale"));
    session.command(Command::Play(index));
    session.run_frame();
}

/// Aucun jeton d'ennemi, pour un plateau hors partie.
static NO_ENEMY: BTreeMap<Hex, Vec<EnemyToken>> = BTreeMap::new();

/// Aucun jeton Bouclier, pour un plateau hors partie (spec 041).
static NO_SHIELD: BTreeMap<Hex, PlayerId> = BTreeMap::new();

/// Aucun défenseur face cachée, pour un plateau hors partie (spec 043).
static NO_DEFENDER: BTreeMap<Hex, Vec<EnemyColor>> = BTreeMap::new();
static NO_CITY: BTreeMap<Hex, arcanum_core::CityState> = BTreeMap::new();

/// Aucune ruine, pour un plateau hors partie (spec 045).
static NO_RUIN: BTreeMap<Hex, Option<RuinToken>> = BTreeMap::new();

/// Configuration des tests qui ne dépendent pas de l'écran de nouvelle partie (spec 065) :
/// Première reconnaissance et Arythea, l'ancienne configuration par défaut, pour garder leurs
/// graines.
pub fn first_reconnaissance_config(seed: u64) -> GameConfig {
    GameConfig {
        seed,
        scenario: Scenario::first_reconnaissance().without_dummy(),
        heroes: vec![Hero::Arythea],
        dummy_hero: Default::default(),
        player_names: Vec::new(),
        seats: Vec::new(),
    }
}

/// Spec 060 : prend la tactique sans effet si son choix attend (Lève-tôt, Au crépuscule, ou une fois
/// retirées Au bon moment, Appel du mana), pour les tests d'avant la spec ; rend vrai si elle l'a
/// prise.
pub fn past_tactic_choice(session: &mut GameSession) -> bool {
    let legal = session.legal_actions();
    let tactic = [
        Tactic::EarlyBird,
        Tactic::FromTheDusk,
        Tactic::TheRightMoment,
        Tactic::ManaSearch,
    ]
    .map(|tactic| Action::ChooseTactic { tactic })
    .into_iter()
    .find(|action| legal.contains(action));
    match tactic {
        Some(action) => {
            play(session, &action);
            true
        }
        None => false,
    }
}

/// Spec 060 : une partie de `config` dont la tactique sans effet est prise, pour les tests d'avant
/// la spec qui commencent au tour 1.
pub fn started_session(config: GameConfig) -> GameSession {
    let mut session = GameSession::new(config);
    session.run_frame();
    past_tactic_choice(&mut session);
    session
}

/// Entrée du plateau de jeu d'une partie, remplie comme l'application la remplit (`app/board.rs`) à
/// partir de la vue joueur et des actions légales. Un test ne change ensuite que ce qui le
/// concerne : `BoardInput { movement: None, ..board_input(…) }`. Un champ ajouté par une spec ne
/// se remplit donc qu'ici.
pub fn board_input<'a>(
    view: &'a PlayerView,
    legal_actions: &'a [Action],
    camera: BoardCamera,
    area: Rect,
    cursor: Option<Pos2>,
) -> BoardInput<'a> {
    BoardInput {
        map: &view.map,
        figure: view.figure,
        hero: view.hero,
        others: &[],
        viewer: view.player,
        shape: view
            .scenario
            .map_or(MapShape::Wedge, |scenario| scenario.shape()),
        camera,
        area,
        cursor,
        inventory: Some(view.inventory),
        movement: Some(board_movement(view, legal_actions)),
        enemy_tokens: &view.enemy_tokens,
        shields: &view.shields,
        face_down_defenders: &view.face_down_defenders,
        cities: &view.cities,
        ruins: &view.ruins,
        portal_closed: matches!(
            view.portal(),
            Some(PortalState::Free | PortalState::Held(_))
        ),
        actions: &[],
        site_anchor: None,
        recruit_places: &[],
        recruit_open: None,
        time: 0.0,
        walk: None,
        arrivals: &[],
        departure: None,
        animations: true,
        destinations: &[],
        site_call: None,
    }
}

/// Ce qu'il faut au déplacement, tiré de la vue joueur comme dans l'application.
pub fn board_movement<'a>(view: &'a PlayerView, legal_actions: &'a [Action]) -> BoardMovement<'a> {
    BoardMovement {
        move_rules: &view.move_rules,
        move_points: view.move_points,
        next_tile: view.next_tile,
        legal_actions,
        movement_ended: view.movement_ended,
        enemies_to_fight: &view.enemies_to_fight,
        entry_city: arcanum_ui::cooperative_entry_city(view),
    }
}

/// Entrée d'un plateau seul, hors partie : ni figurine, ni inventaire, ni déplacement, ni jeton.
pub fn map_input(
    map: &Map,
    camera: BoardCamera,
    area: Rect,
    cursor: Option<Pos2>,
) -> BoardInput<'_> {
    BoardInput {
        map,
        figure: None,
        hero: None,
        others: &[],
        viewer: PlayerId(0),
        shape: MapShape::Wedge,
        camera,
        area,
        cursor,
        inventory: None,
        movement: None,
        enemy_tokens: &NO_ENEMY,
        shields: &NO_SHIELD,
        face_down_defenders: &NO_DEFENDER,
        cities: &NO_CITY,
        ruins: &NO_RUIN,
        portal_closed: false,
        actions: &[],
        site_anchor: None,
        recruit_places: &[],
        recruit_open: None,
        time: 0.0,
        walk: None,
        arrivals: &[],
        departure: None,
        animations: true,
        destinations: &[],
        site_call: None,
    }
}

/// Plateau de démonstration de la spec 011. Depuis la spec 012, l'application affiche le plateau
/// de jeu de la partie : ce plateau ne sert plus qu'aux tests de la spec 011, qui gardent leur sens.
pub struct DemoBoard {
    pub map: Map,
    pub figure: Hex,
}

/// Tuile de départ A, puis campagne 1 à 11 et royaume 1 à 8, chacune à l'emplacement libre le
/// plus proche de l'origine, pour un plateau compact. Ce n'est pas une partie : aucune règle d'exploration.
pub fn demo_board() -> DemoBoard {
    let mut map = Map::new();
    let starting = map.place(TileId::StartingA, TilePosition::ORIGIN);
    debug_assert!(starting.is_ok(), "plateau vide");
    let order = (1..=11)
        .map(TileId::Countryside)
        .chain((1..=8).map(TileId::Core));
    for id in order {
        // Le plus proche de l'origine, le premier de la liste en cas d'égalité : `min_by_key`
        // garde le premier minimum.
        let nearest = map
            .free_neighbor_positions()
            .into_iter()
            .min_by_key(|position| distance_from_origin(position.center()));
        if let Some(position) = nearest {
            // Emplacement libre et tuile jamais posée : la pose ne peut pas échouer.
            let placed = map.place(id, position);
            debug_assert!(placed.is_ok(), "{id:?} en {position:?}");
        }
    }
    DemoBoard {
        map,
        figure: Hex::ORIGIN,
    }
}

/// Distance en nombre de cases depuis `(0, 0)`.
fn distance_from_origin(hex: Hex) -> i32 {
    (hex.q.abs() + hex.r.abs() + (hex.q + hex.r).abs()) / 2
}

/// Libellé et commande d'un bouton, ce que compare un test qui ne porte pas sur ses autres champs
/// (raccourci, infobulle…) : un champ ajouté au bouton ne touche alors que ses propres tests
/// (issue privée 157). Un test qui porte sur un autre champ le compare à part.
pub trait LabelAndCommand {
    type Command;
    fn label_and_command(&self) -> (&str, &Self::Command);
}

impl LabelAndCommand for Button {
    type Command = Command;
    fn label_and_command(&self) -> (&str, &Command) {
        (&self.label, &self.command)
    }
}

impl LabelAndCommand for arcanum_ui::DamageButton {
    type Command = Command;
    fn label_and_command(&self) -> (&str, &Command) {
        (&self.label, &self.command)
    }
}

impl LabelAndCommand for PurchaseButton {
    /// `None` pour un achat grisé (spec 041).
    type Command = Option<Command>;
    fn label_and_command(&self) -> (&str, &Option<Command>) {
        (&self.label, &self.command)
    }
}

impl LabelAndCommand for CrystalButton {
    /// `None` pour une couleur pleine (spec 044).
    type Command = Option<Command>;
    fn label_and_command(&self) -> (&str, &Option<Command>) {
        (&self.label, &self.command)
    }
}

/// Libellé et commande de chaque bouton, dans l'ordre.
pub fn labels_and_commands<B: LabelAndCommand>(buttons: &[B]) -> Vec<(&str, &B::Command)> {
    buttons.iter().map(B::label_and_command).collect()
}

/// « Finir le tour… » du bas du panneau quand il est actif hors du mode fin du tour, comme l'ancien
/// champ `GameScreen::end_turn`, que l'écran ne dessinait plus (issue privée 259).
pub fn end_turn_button(screen: &GameScreen) -> Option<&PurchaseButton> {
    screen
        .bottom_buttons
        .last()
        .filter(|button| button.command.is_some() && screen.end_turn_prompt.is_none())
}

/// « Finir la manche… » du bas du panneau, quand l'annonce est possible ; son infobulle porte le
/// texte de l'ancien bandeau (spec 073, C33 ; issue privée 259).
pub fn announce_button<'a>(
    screen: &'a GameScreen,
    catalog: &Catalog,
) -> Option<&'a PurchaseButton> {
    let label = catalog.text("round.announce.button_short");
    screen
        .bottom_buttons
        .iter()
        .find(|button| button.label == label)
}

/// Les boutons d'action du plateau d'un genre (spec 075, C24 à C29).
pub fn board_actions_of(screen: &GameScreen, kind: BoardActionKind) -> Vec<&BoardActionButton> {
    screen
        .board_actions
        .iter()
        .filter(|button| button.kind == kind)
        .collect()
}

/// « Défier … » et « Engager le combat », par la dernière ligne de l'infobulle des boutons du
/// plateau, qui ont remplacé les boutons de combat du panneau (spec 075, Q9 ; issue privée 259).
pub fn combat_buttons(screen: &GameScreen) -> Vec<&BoardActionButton> {
    screen
        .board_actions
        .iter()
        .filter(|button| {
            matches!(
                button.kind,
                BoardActionKind::Challenge | BoardActionKind::StartCombat
            )
        })
        .collect()
}

/// Les libellés d'avant de `combat_buttons` : la dernière ligne de leur infobulle.
pub fn combat_labels(screen: &GameScreen) -> Vec<String> {
    combat_buttons(screen)
        .into_iter()
        .filter_map(|button| button.tooltip.last().cloned())
        .collect()
}

/// « À combattre : … », l'ancien bandeau, en tête de l'infobulle d'« Engager le combat »
/// (spec 075 ; issue privée 259).
pub fn to_fight_banner(screen: &GameScreen) -> Option<String> {
    board_actions_of(screen, BoardActionKind::StartCombat)
        .first()
        .filter(|button| button.tooltip.len() > 1)
        .map(|button| button.tooltip[0].clone())
}

/// Libellé d'une touche avec modificateur sur le système de compilation : « Ctrl+Z », « Cmd+Z » sous
/// macOS (spec #7, C7).
pub fn ctrl(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    format!("{modifier}+{key}")
}

/// Configuration du bac à sable : graine 0, Arythea.
pub fn sandbox_config() -> GameConfig {
    GameConfig {
        seed: 0,
        scenario: Scenario::sandbox(),
        heroes: vec![Hero::Arythea],
        dummy_hero: Default::default(),
        player_names: Vec::new(),
        seats: Vec::new(),
    }
}

/// Partie du bac à sable dont la main est exactement `hand`, le deck d'Arythea derrière. Les
/// Blessures y sont mises par le deck : l'événement qui les donne arrive avec la phase
/// d'assignation des dégâts.
pub fn with_hand(hand: &[CardId]) -> GameState {
    let mut order = hand.to_vec();
    order.extend(
        Hero::Arythea
            .starting_deck()
            .into_iter()
            .filter(|card| !hand.contains(card)),
    );
    let mut events = vec![
        Event::GameStarted {
            config: sandbox_config(),
        },
        Event::DeckShuffled {
            player: PlayerId::SOLO,
            order,
        },
    ];
    events.extend(hand.iter().map(|&card| Event::CardDrawn {
        player: PlayerId::SOLO,
        card,
    }));
    events.iter().fold(GameState::default(), apply)
}

/// Tuiles du bac à sable à la mise en place : départ A, campagne 1 en B, campagne 2 en A.
pub fn sandbox_tiles() -> Vec<(TileId, TilePosition)> {
    vec![
        (TileId::StartingA, TilePosition::ORIGIN),
        (TileId::Countryside(1), TilePosition::from_lattice(0, 1)),
        (TileId::Countryside(2), TilePosition::from_lattice(1, 0)),
    ]
}

/// Partie construite par événements, figurine sur `figure`, `hand` en main, puis `played`
/// joués pour leur effet de base (ou de côté pour Mouvement s'ils n'en ont pas de jouable).
pub fn state_with(
    tiles: &[(TileId, TilePosition)],
    figure: Hex,
    hand: &[CardId],
    played: &[CardId],
) -> GameState {
    let mut order = hand.to_vec();
    order.extend(
        Hero::Arythea
            .starting_deck()
            .into_iter()
            .filter(|card| !hand.contains(card)),
    );
    let mut events = vec![Event::GameStarted {
        config: sandbox_config(),
    }];
    events.extend(
        tiles
            .iter()
            .map(|&(tile, position)| Event::TilePlaced { tile, position }),
    );
    events.extend([
        Event::HeroFigurePlaced {
            player: PlayerId::SOLO,
            hex: figure,
        },
        Event::DeckShuffled {
            player: PlayerId::SOLO,
            order,
        },
    ]);
    events.extend(hand.iter().map(|&card| Event::CardDrawn {
        player: PlayerId::SOLO,
        card,
    }));
    let mut state = events.iter().fold(GameState::default(), apply);
    for &card in played {
        let basic = Action::PlayCard {
            card,
            play: CardPlay::Basic {
                die: None,
                gain: None,
                with: None,
                option: 0,
                discard: None,
                mana: None,
            },
        };
        let sideways = Action::PlayCard {
            card,
            play: CardPlay::Sideways(SidewaysEffect::Move),
        };
        let action = if legal_actions(&state, PlayerId::SOLO).contains(&basic) {
            basic
        } else {
            sideways
        };
        state = decide(
            &state,
            PlayerId::SOLO,
            &action,
            &mut sandbox_config().rngs(),
        )
        .expect("action légale")
        .iter()
        .fold(state, apply);
    }
    state
}

/// Bac à sable, figurine sur le portail, Marche jouée : 2 points de mouvement.
pub fn two_points() -> GameState {
    let march = CardId::new(DeedCard::Basic(BasicAction::March), 1);
    state_with(&sandbox_tiles(), Hex::ORIGIN, &[march], &[march])
}

/// Spec #369 : la commande qui encadre chaque carte d'une fenêtre de choix, `None` pour une carte
/// refusée.
pub fn selects(cards: &[ChoiceCard]) -> Vec<Option<Command>> {
    cards.iter().map(|shown| shown.select).collect()
}

/// Spec #369 : la place des cartes encadrées.
pub fn framed_places(cards: &[ChoiceCard]) -> Vec<usize> {
    cards
        .iter()
        .enumerate()
        .filter(|(_, shown)| shown.selected)
        .map(|(place, _)| place)
        .collect()
}

/// Le libellé et la commande de « Valider » (spec #369).
#[track_caller]
pub fn validate_of(button: Option<&PurchaseButton>) -> (&str, Option<Command>) {
    let button = button.expect("« Valider »");
    assert_eq!(button.shortcut.as_deref(), Some("Entrée"));
    (&button.label, button.command)
}

/// Spec #369, C19 : dans la fenêtre de choix ouverte, rien n'est encadré ; un clic encadre la
/// première carte, un second déplace l'encadré sur la dernière, sans rien jouer ; « Valider »
/// prend la dernière.
#[track_caller]
pub fn frame_last_then_validate(
    session: &mut GameSession,
    window: fn(GameScreen) -> Option<CardChoiceWindow>,
    catalog: &Catalog,
) {
    let shown = |session: &GameSession| window(session.screen(catalog)).expect("fenêtre de choix");
    let before = session.runner().log().len();
    let opened = shown(session);
    let last = opened.cards.len() - 1;
    let all: Vec<_> = (0..=last)
        .map(|place| Some(Command::SelectCard(place)))
        .collect();
    assert_eq!(selects(&opened.cards), all);
    assert!(opened.cards.iter().all(|shown| shown.card.take.is_none()));
    assert_eq!(framed_places(&opened.cards), Vec::<usize>::new());
    assert_eq!(validate_of(opened.validate.as_ref()), ("Valider", None));
    for place in [0, last] {
        session.command(Command::SelectCard(place));
        session.run_frame();
        assert_eq!(framed_places(&shown(session).cards), [place]);
    }
    assert_eq!(session.runner().log().len(), before, "rien n'est joué");
    let framed = shown(session);
    let (_, command) = validate_of(framed.validate.as_ref());
    session.command(command.expect("« Valider » actif"));
    session.run_frame();
}
