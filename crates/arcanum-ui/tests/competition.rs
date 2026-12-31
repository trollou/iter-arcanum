//! Scénarios de la spec #206 côté écran (C57 à C66) : l'option de la nouvelle partie, les effets en
//! place, les paiements punis, les fenêtres de la victime et du lanceur, les effets subis.

use arcanum_core::{
    Action, BasicAction, BasicColor, CardId, CardPlay, Event, EventLog, GameConfig, GameRngs,
    GameState, Hero, Hex, PlayerId, RivalSource, Scenario, ScenarioId, Seat, Skill, Spell,
    TurnFact, Unit, apply, legal_actions, new_game, view,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    ClientSession, Command, EffectButton, EffectFace, GameScreen, GameSession, ManaChoice,
    NewGameSheet, NewGameStep, OfferCardView, OptionsSheet, ScreenMode, ScreenPhase, SkillLine,
    form_config, form_of, game_screen, repository_assets_dir,
};

// L'état posé des tests d'arcanum-core, partagé plutôt que recopié.
#[path = "../../arcanum-core/tests/rivaux/mod.rs"]
mod rivaux;
use rivaux::*;

mod support;
use support::play;

const COMPETITIVE: [ScenarioId; 3] = [
    ScenarioId::FirstReconnaissance,
    ScenarioId::BlitzConquest,
    ScenarioId::FullConquest,
];

fn catalog(language: &str) -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language(language.into()),
    )
    .expect("fichier de langue du dépôt")
}

fn french() -> Catalog {
    catalog("fr")
}

/// Le texte sans ses balises de couleur.
fn plain(text: &str) -> String {
    arcanum_ui::plain_text(text, &french())
}

/// Léa, Sam, Max et Zoé : les noms de A, B, C et D.
fn named(state: &GameState, viewer: PlayerId) -> arcanum_core::PlayerView {
    let mut shown = view(state, viewer);
    shown.player_names = ["Léa", "Sam", "Max", "Zoé"].map(String::from).to_vec();
    shown
}

fn screen_in(state: &GameState, player: PlayerId, mode: &ScreenMode) -> GameScreen {
    let legal = legal_actions(state, player);
    game_screen(
        &named(state, player),
        ScreenPhase::Playing {
            legal_actions: &legal,
        },
        mode,
        &french(),
    )
}

/// L'écran de `player`, hors de tout mode.
fn screen(state: &GameState, player: PlayerId) -> GameScreen {
    screen_in(state, player, &ScreenMode::Normal)
}

#[track_caller]
fn index_of(state: &GameState, wanted: &Action) -> usize {
    legal(state)
        .iter()
        .position(|action| action == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} doit être légale : {:?}", legal(state)))
}

#[track_caller]
fn skill_line(screen: &GameScreen, skill: Skill) -> SkillLine {
    screen
        .skills
        .as_ref()
        .expect("la section Compétences")
        .skills
        .iter()
        .find(|line| line.skill == skill)
        .cloned()
        .unwrap_or_else(|| panic!("{skill:?} dans la section"))
}

/// Les boutons d'une compétence : leur texte et ce qu'ils jouent.
fn faces(line: &SkillLine) -> Vec<(String, Option<Command>)> {
    line.options
        .iter()
        .map(|button| (plain(&button.fallback_text()), button.command))
        .collect()
}

/// Les cartes d'une fenêtre et ce que joue leur bouton.
fn picks(cards: &[OfferCardView]) -> Vec<(String, Option<Command>)> {
    cards
        .iter()
        .map(|card| {
            (
                card.name.clone(),
                card.take.as_ref().map(|take| take.command),
            )
        })
        .collect()
}

fn march() -> CardId {
    basic(BasicAction::March, 1)
}

fn stamina() -> CardId {
    basic(BasicAction::Stamina, 1)
}

fn determination() -> CardId {
    basic(BasicAction::Determination, 1)
}

fn mind(state: &GameState, steal: bool) -> GameState {
    cast(state, Spell::MindRead, steal, option_of(BasicColor::Blue)).1
}

// --- C57 : l'option ---

fn options_client(scenario: ScenarioId, count: usize) -> ClientSession {
    let mut client = ClientSession::launch(None);
    client.command(Command::ToggleTutorial);
    client.command(Command::ChooseScenario(scenario));
    client.command(Command::SetPlayerCount(count));
    client.command(Command::ChooseStep(NewGameStep::Options));
    client
}

fn options(client: &ClientSession) -> OptionsSheet {
    let screen = client.new_game_screen(&french()).expect("nouvelle partie");
    match screen.sheet {
        NewGameSheet::Options(options) => options,
        _ => panic!("étape Options attendue"),
    }
}

// C57 (D1) — MKUE p. 16, *No Interactive Skills*, *No Interactive Spells*.
#[test]
fn competitive_options_offer_interactions() {
    for scenario in COMPETITIVE {
        for count in 2..=4 {
            let case = options(&options_client(scenario, count))
                .interactions
                .unwrap_or_else(|| panic!("la case de {scenario:?} à {count}"));
            assert_eq!(case.label, "Compétences et sorts contre les autres joueurs");
            assert!(case.checked);
            assert_eq!(case.command, Command::ToggleInteractions);
            assert!(
                case.help
                    .starts_with("Chaque héros a une compétence de plus")
            );
        }
    }
    for (scenario, count) in [
        (ScenarioId::FirstReconnaissance, 1),
        (ScenarioId::SoloConquest, 1),
        (ScenarioId::FullCooperation, 2),
        (ScenarioId::BlitzCooperation, 3),
    ] {
        let client = options_client(scenario, count);
        assert_eq!(options(&client).interactions, None, "{scenario:?}");
        let form = client.form().expect("formulaire");
        assert!(!form_config(form, 7).scenario.interactions());
    }
}

// C57 — la configuration suit la case, et « Rejouer » la reprend ; une partie qui n'a pas ce choix
// garde le défaut.
#[test]
fn interactions_option_reaches_the_config_and_the_next_game() {
    let mut client = options_client(ScenarioId::BlitzConquest, 2);
    let with = form_config(client.form().expect("formulaire"), 7);
    assert!(with.scenario.interactions());
    assert!(form_of(&with).interactions);
    client.command(Command::ToggleInteractions);
    assert!(!options(&client).interactions.expect("la case").checked);
    let without = form_config(client.form().expect("formulaire"), 7);
    assert!(!without.scenario.interactions());
    assert!(!form_of(&without).interactions);
    let solo = GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea);
    assert!(form_of(&solo).interactions);
}

// --- C58 : les effets en place ---

fn rival_lines(screen: &GameScreen) -> Vec<(String, String)> {
    screen
        .skills
        .as_ref()
        .and_then(|section| section.rivals.as_ref())
        .map(|rivals| {
            rivals
                .lines
                .iter()
                .map(|line| (line.text.clone(), plain(&line.effect)))
                .collect()
        })
        .unwrap_or_default()
}

// C58 — les compétences adverses au centre et la Malédiction de mana ; rien au lanceur.
#[test]
fn screen_lists_effects_against_the_player() {
    let state = [Skill::SourceFreeze, Skill::PrayerOfWeather]
        .into_iter()
        .fold(exploiting(&night(2), RED), |state, skill| {
            using(&state, skill, None)
        });
    let state = tokens(&source(&state, &[BLUE; 5]), A, &[BLACK]);
    let (_, state) = cast(&state, Spell::ManaClaim, true, 0);
    let shown = screen(&state, B);
    assert_eq!(
        rival_lines(&shown),
        [
            (
                "Mana imposé de Léa".to_string(),
                "Une Blessure par autre couleur que rouge".to_string()
            ),
            (
                "Source gelée de Léa".to_string(),
                "Dé habituel de la Source interdit".to_string()
            ),
            (
                "Danse de la pluie de Léa".to_string(),
                "Terrains +1 (5 au plus)".to_string()
            ),
            (
                "Malédiction de mana de Léa".to_string(),
                "Une Blessure par tour pour du mana bleu".to_string()
            ),
        ]
    );
    let section = shown.skills.expect("la section Compétences");
    assert_eq!(section.offered, None, "rien n'est offert par un adversaire");
    let rivals = section.rivals.expect("les effets");
    assert_eq!(rivals.title, "Effets contre vous");
    assert!(rivals.lines[1].tooltip.contains("posez la compétence"));
    let own = screen(&state, A);
    assert_eq!(rival_lines(&own), []);
    assert_eq!(
        skill_line(&own, Skill::PrayerOfWeather).state.as_deref(),
        Some("Agit jusqu'à votre prochain tour")
    );
}

// C58 (C9) — la Source gelée d'un autre grise les dés de la barre.
#[test]
fn frozen_source_greys_the_dice() {
    let state = source(
        &pass(&using(&day(2), Skill::SourceFreeze, None)),
        &[BLUE, RED, RED, RED, RED],
    );
    assert_eq!(picker(&state), B);
    assert!(
        screen(&state, B)
            .source
            .dice
            .iter()
            .all(|die| die.forbidden)
    );
}

// --- C59 : le paiement puni ---

// C59 — le choix du mana, et le bouton de la carte qui le paie aussitôt.
#[test]
fn payment_button_warns_of_a_wound() {
    let state = with_hand(&pass(&exploiting(&day(2), RED)), B, &[stamina(), march()]);
    let state = source(&state, &[BLACK; 5]);
    let state = crystals(&tokens(&state, B, &[BLUE]), B, &[BasicColor::Blue]);
    let choice = ManaChoice {
        card: stamina(),
        option: 0,
        discard: None,
    };
    let prompt = screen_in(&state, B, &ScreenMode::ChoosingMana(choice))
        .mana_prompt
        .expect("le choix du mana");
    let labels: Vec<String> = prompt.payments.iter().map(|b| plain(&b.label)).collect();
    assert_eq!(labels.len(), 2);
    assert!(
        labels
            .iter()
            .all(|label| label.ends_with(" · 1 Blessure(s)")),
        "{labels:?}"
    );
    let marked = |state: &GameState, card: CardId| {
        let shown = screen(state, B);
        let hand = shown.hand.iter().find(|c| c.card == card).expect("en main");
        hand.strong_effects[0].mark.clone()
    };
    assert_eq!(
        marked(&state, stamina()).as_deref(),
        Some("· 1 Blessure(s)")
    );
    // La couleur choisie ne coûte rien ; ni une couleur déjà punie.
    let red = basic(BasicAction::Rage, 1);
    let state = tokens(&with_hand(&state, B, &[stamina(), red]), B, &[RED]);
    assert_eq!(marked(&state, red), None);
    let punished = apply(state, &exploit_wound(B, BLUE));
    assert_eq!(marked(&punished, stamina()), None);
}

// C59 — deux effets s'ajoutent, une fois par couleur dans le même paiement.
#[test]
fn payment_button_counts_every_effect() {
    let state = exploiting(&night(2), RED);
    let state = armed(&with_hand(&pass(&state), B, &[march()]), Spell::ManaClaim);
    let mode = |state: &GameState| {
        screen(state, B)
            .hand
            .iter()
            .find(|card| card.card == spell(Spell::ManaClaim))
            .expect("le sort")
            .strong_effects[0]
            .mark
            .clone()
    };
    // Bleu et noir : deux couleurs autres que rouge.
    assert_eq!(mode(&state).as_deref(), Some("· 2 Blessure(s)"));
}

// --- C60 : le Rituel de souffrance ---

fn ritual_state(wounds: u16, b: i32, c: i32) -> GameState {
    let state = owning(&day(3), A, Skill::HealingRitual);
    let hand: Vec<CardId> = (1..=wounds).map(wound).chain([march()]).collect();
    let state = with_hand(&state, A, &hand);
    let state = placed(&state, A, Hex::new(0, 0));
    placed(&placed(&state, B, Hex::new(b, 0)), C, Hex::new(c, 0))
}

// C60 — un bouton par choix, chacun joue son action.
#[test]
fn healing_ritual_buttons_name_the_hero() {
    let shown = |state: &GameState| faces(&skill_line(&screen(state, A), Skill::HealingRitual));
    let texts = |state: &GameState| -> Vec<String> {
        shown(state).into_iter().map(|(text, _)| text).collect()
    };
    let state = ritual_state(2, 3, -3);
    assert_eq!(
        texts(&state),
        [
            "Une Blessure à la pile",
            "Une Blessure à Sam",
            "Une Blessure à Max",
            "Deux Blessures : une à la pile, une à Sam",
            "Deux Blessures : une à la pile, une à Max",
        ]
    );
    let played: Vec<Action> = shown(&state)
        .into_iter()
        .map(|(_, command)| match command {
            Some(Command::Play(index)) => legal(&state)[index].clone(),
            other => panic!("un bouton qui joue : {other:?}"),
        })
        .collect();
    assert_eq!(played, skill_uses(&state, Skill::HealingRitual));
    assert_eq!(
        texts(&ritual_state(1, 1, 4)),
        ["Une Blessure à la pile", "Une Blessure à Sam"]
    );
    // Sans Blessure en main : un seul bouton, grisé.
    assert_eq!(
        shown(&ritual_state(0, 1, 4)),
        [("Une Blessure à la pile".to_string(), None)]
    );
}

// --- C61, C62 : les fenêtres ---

// C61 (D2) — les cartes de la couleur, sans fermeture ; les autres attendent.
#[test]
fn mind_read_victim_has_a_window() {
    let hand = [stamina(), march(), determination()];
    let state = mind(&with_hand(&day(2), B, &hand), false);
    let window = screen(&state, B).rival_window.expect("la fenêtre de Sam");
    assert_eq!(
        window.title,
        "Lecture d'esprit de Léa : défaussez une carte"
    );
    let discard = |card| {
        Some(Command::Play(index_of(
            &state,
            &Action::DiscardForRival { card },
        )))
    };
    assert_eq!(
        picks(&window.cards),
        [
            ("Endurance".to_string(), discard(stamina())),
            ("Détermination".to_string(), discard(determination())),
        ]
    );
    assert_eq!(
        window.cards[0].take.as_ref().map(|b| b.label.as_str()),
        Some("Défausser")
    );
    assert_eq!(window.decline, None);
    let waiting = screen(&state, A);
    assert_eq!(waiting.rival_window, None);
    assert_eq!(
        waiting.rival_waiting.as_deref(),
        Some("Sam choisit une carte à défausser")
    );
}

// C62 — les mains montrées, puis la carte volée ou « Aucun ».
#[test]
fn caster_window_shows_the_follow_up() {
    let state = with_hand(&night(3), B, &[determination()]);
    let state = with_hand(&state, C, &[march(), wound(1)]);
    let state = mind(&state, true);
    let window = screen(&state, A).rival_window.expect("la fenêtre de Léa");
    assert_eq!(window.title, "Voler une carte défaussée");
    assert_eq!(window.hands.len(), 1);
    assert_eq!(
        window.hands[0].text,
        "Max n'a pas cette couleur et montre sa main."
    );
    let names: Vec<&str> = window.hands[0]
        .cards
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Marche", "Blessure"]);
    let steal = Action::StealCard {
        from: B,
        card: determination(),
    };
    assert_eq!(
        picks(&window.cards),
        [(
            "Détermination".to_string(),
            Some(Command::Play(index_of(&state, &steal)))
        )]
    );
    assert_eq!(window.cards[0].mark.as_deref(), Some("Sam"));
    let decline = window.decline.expect("« Aucun »");
    assert_eq!(decline.label, "Aucun");
    assert_eq!(
        decline.command,
        Command::Play(index_of(&state, &Action::DeclineInteraction))
    );
    // Rien à voler : les mains montrées, qui se ferment ; tous les lisent sur leur panneau.
    let state = mind(&with_hand(&day(2), B, &[march()]), false);
    let window = screen(&state, A).rival_window.expect("la main de Sam");
    assert_eq!(window.title, "Lecture d'esprit");
    assert_eq!(window.hands.len(), 1);
    assert_eq!(
        window.decline.map(|button| button.command),
        Some(Command::CloseShownHands)
    );
    let line = "Sam n'a pas cette couleur et montre sa main. Marche";
    assert_eq!(screen(&state, A).shown_hands, [line]);
    assert_eq!(screen(&state, B).shown_hands, [line]);
    assert_eq!(screen(&state, B).rival_window, None);
}

// C62 — Fuite de mana : un bouton par couleur perdue.
#[test]
fn caster_window_offers_the_lost_crystals() {
    let state = crystals(&day(2), B, &[BasicColor::Red]);
    let (_, state) = cast(&state, Spell::ManaMeltdown, false, 0);
    let window = screen(&state, A).rival_window.expect("la fenêtre de Léa");
    assert_eq!(window.title, "Prendre un des cristaux perdus");
    let take = Action::TakeLostCrystal {
        color: BasicColor::Red,
    };
    let buttons: Vec<_> = window
        .crystals
        .iter()
        .map(|b| (b.color, b.command))
        .collect();
    assert_eq!(buttons, [(RED, Command::Play(index_of(&state, &take)))]);
    assert!(window.decline.is_some());
}

// C62 — Flux d'énergie : les unités d'un adversaire à la fois.
#[test]
fn caster_window_offers_the_rival_units() {
    let own = unit(Unit::Peasants, 1);
    let guards = unit(Unit::UtemGuardsmen, 1);
    let state = spent(&recruited(&day(2), A, own), A, own);
    let (_, state) = cast(&recruited(&state, B, guards), Spell::EnergyFlow, false, 0);
    let window = screen(&state, A).rival_window.expect("la fenêtre de Léa");
    assert_eq!(window.title, "Épuiser une unité de Sam");
    let spend = Action::SpendRivalUnit {
        owner: B,
        unit: guards,
    };
    assert_eq!(window.cards.len(), 1);
    let take = window.cards[0].take.as_ref().expect("« Épuiser »");
    assert_eq!(take.label, "Épuiser");
    assert_eq!(take.command, Command::Play(index_of(&state, &spend)));
}

// --- C64 : Source gelée ---

// C64 — le bouton de fin inactif dit quoi faire ; un bouton par couleur visible.
#[test]
fn end_turn_explains_the_frozen_crystal() {
    let state = until(&using(&day(2), Skill::SourceFreeze, None), A);
    let state = source(&state, &[BLUE, GREEN, GOLD, BLACK, BLACK]);
    let shown = screen(&state, A);
    let end = |shown: &GameScreen| {
        shown
            .bottom_buttons
            .iter()
            .find(|button| button.label.starts_with("Finir le tour"))
            .cloned()
            .expect("« Finir le tour »")
    };
    assert_eq!(end(&shown).command, None);
    assert_eq!(
        end(&shown).tooltip.as_deref(),
        Some("Prenez d'abord le cristal de Source gelée.")
    );
    let take = |color| {
        Some(Command::Play(index_of(
            &state,
            &Action::TakeFrozenCrystal { color },
        )))
    };
    let line = skill_line(&shown, Skill::SourceFreeze);
    assert_eq!(line.state, None);
    // Spec #473, C3 : un cristal, pas un jeton.
    let crystals: Vec<Option<BasicColor>> = line
        .options
        .iter()
        .map(|button| match button.face {
            EffectFace::Crystal { color, .. } => Some(color),
            _ => None,
        })
        .collect();
    assert_eq!(crystals, [Some(BasicColor::Blue), Some(BasicColor::Green)]);
    assert_eq!(
        faces(&line),
        [
            (
                "Prendre un cristal bleu".to_string(),
                take(BasicColor::Blue)
            ),
            (
                "Prendre un cristal vert".to_string(),
                take(BasicColor::Green)
            ),
        ]
    );
}

// --- C65, C66 : les textes ---

/// Les infobulles et les visages des effets de `card`, dans la main de `player`.
fn spell_texts(shown: &GameScreen, card: CardId) -> String {
    let card = shown.hand.iter().find(|c| c.card == card).expect("en main");
    card.basic_effects
        .iter()
        .map(|button| format!("{} {}", button.fallback_text(), button.tooltip))
        .collect()
}

// C65 — « rien en solo » seulement sans interactions.
#[test]
fn meltdown_text_is_not_solo_in_competition() {
    let meltdown = spell(Spell::ManaMeltdown);
    let state = armed(&day(2), Spell::ManaMeltdown);
    let shown = screen(&state, A);
    let text = spell_texts(&shown, meltdown);
    assert!(!text.contains("rien en solo"), "{text}");
    assert!(
        text.contains("Chaque autre joueur perd un cristal, ou prend une Blessure"),
        "{text}"
    );
    let (_, state) = cast(&day(2), Spell::ManaMeltdown, false, 0);
    let lines: Vec<String> = screen(&state, A)
        .play_area
        .iter()
        .map(|line| line.text.clone())
        .collect();
    assert!(
        lines.iter().all(|line| !line.contains("rien en solo")),
        "{lines:?}"
    );
    let friendly = armed(
        &with_tactics(set_up(Scenario::blitz_conquest(), 2)),
        Spell::ManaMeltdown,
    );
    assert!(spell_texts(&screen(&friendly, A), meltdown).contains("rien en solo"));
}

/// Les boutons de l'effet de base et de l'effet renforcé de `spell`, dans la main de A.
fn buttons_of(state: &GameState, of: Spell) -> [Vec<EffectButton>; 2] {
    let shown = screen(&armed(state, of), A);
    let card = shown.hand.iter().find(|c| c.card == spell(of));
    let card = card.expect("en main");
    [card.basic_effects.clone(), card.strong_effects.clone()]
}

fn labels_of(state: &GameState, of: Spell) -> [Vec<String>; 2] {
    buttons_of(state, of).map(|buttons| buttons.iter().map(|b| plain(&b.fallback_text())).collect())
}

/// La même partie sans interactions entre joueurs.
fn friendly() -> GameState {
    with_tactics(set_up(Scenario::blitz_conquest(), 2))
}

// C65, issue #480 — le bouton dit ce que le sort fait aux autres joueurs, sauf sans interactions.
#[test]
fn spell_buttons_tell_what_they_do_to_the_others() {
    let die = "Garder un dé de la Source : 3 jetons de sa couleur";
    let die_each_turn = "Garder un dé de la Source : 1 jeton de sa couleur par tour";
    let curse = "une Blessure par tour à tout autre joueur qui utilise cette couleur";
    assert_eq!(
        labels_of(&day(2), Spell::ManaClaim),
        [
            vec![die.to_string(), die_each_turn.to_string()],
            vec![
                format!("{die} ; {curse}"),
                format!("{die_each_turn} ; {curse}")
            ],
        ]
    );
    assert_eq!(
        labels_of(&friendly(), Spell::ManaClaim),
        [[die, die_each_turn]; 2].map(|labels| labels.map(String::from).to_vec())
    );

    let ready = "rendre disponible une unité épuisée";
    let healed = "rendre disponible une unité épuisée, et la soigner";
    let spend = |level| {
        format!("vous pouvez épuiser une unité de niveau {level} au plus chez chaque autre joueur")
    };
    assert_eq!(
        labels_of(&day(2), Spell::EnergyFlow),
        [
            vec![format!("{ready} ; {}", spend(2))],
            vec![format!("{healed} ; {}", spend(3))],
        ]
    );
    assert_eq!(
        labels_of(&friendly(), Spell::EnergyFlow),
        [vec![ready.to_string()], vec![healed.to_string()]]
    );

    let [basic, strong] = labels_of(&day(2), Spell::ManaMeltdown);
    assert_eq!(
        basic,
        [
            "Chaque autre joueur perd un cristal, ou prend une Blessure ; \
          vous pouvez prendre un des cristaux perdus"
        ]
    );
    assert_eq!(
        strong[0],
        "chaque joueur prend une Blessure par cristal rouge, puis vous gagnez deux cristaux rouge"
    );
    let [_, strong] = labels_of(&friendly(), Spell::ManaMeltdown);
    assert_eq!(
        strong[0],
        "une Blessure par cristal rouge, puis deux cristaux rouge"
    );
}

// C65, issue #480 — les cristaux de Lecture d'esprit ont une étoile : les autres défaussent.
#[test]
fn mind_read_crystals_are_starred_in_competition() {
    let discard = "★ chaque autre joueur défausse une carte de cette couleur, ou montre sa main";
    let steal = "★ vous pouvez voler une des cartes action défaussées";
    let [basic, strong] = buttons_of(&day(2), Spell::MindRead);
    assert_eq!((basic.len(), strong.len()), (4, 4));
    for button in &basic {
        assert_eq!(button.mark.as_deref(), Some("★"));
        assert!(button.tooltip.contains(discard), "{}", button.tooltip);
        assert!(!button.tooltip.contains(steal), "{}", button.tooltip);
    }
    for button in &strong {
        assert_eq!(button.mark.as_deref(), Some("★"));
        assert!(button.tooltip.contains(discard), "{}", button.tooltip);
        assert!(button.tooltip.contains(steal), "{}", button.tooltip);
    }
    // Spec 073 : les étoiles, puis la raison du grisé (de jour, pas de mana noir).
    assert_eq!(
        plain(&strong[0].tooltip),
        format!("Renforcer : Cristal rouge\n{discard}\n{steal}\nRenforcé : mana noir, de nuit")
    );
    for button in buttons_of(&friendly(), Spell::MindRead).concat() {
        assert_eq!(button.mark, None);
        assert!(!button.tooltip.contains('★'), "{}", button.tooltip);
    }
}

// C66 — les libellés du tableau de la spec, dans les deux langues, avec les mêmes paramètres.
#[test]
fn interaction_texts_exist_in_both_languages() {
    let keys = [
        "effect.give_wound",
        "effect.wound_to_pile",
        "effect.wounds_to_pile_and_hero",
        "effect.others_lose_crystal",
        "competition.freeze",
        "competition.weather",
        "competition.exploit",
        "competition.curse",
        "competition.payment_wound",
        "competition.take_crystal",
        "competition.freeze_first",
        "competition.discard_title",
        "competition.hand_shown",
        "competition.steal_title",
        "competition.crystal_title",
        "competition.unit_title",
        "competition.decline",
        "competition.waiting",
        "suffered.title",
        "suffered.wound",
        "suffered.crystal",
        "suffered.discard",
        "suffered.stolen",
        "suffered.unit",
        "turn_fact.wound_given",
        "turn_fact.crystal_lost",
        "turn_fact.card_discarded",
        "turn_fact.card_stolen",
        "turn_fact.unit_spent",
    ];
    let (french, english) = (catalog("fr"), catalog("en"));
    for key in keys {
        let parameters = french.parameters(key);
        assert!(parameters.is_some(), "{key} en français");
        assert_eq!(english.parameters(key), parameters, "{key} en anglais");
    }
}

// C66 (C25 de la spec #200) — un ordinateur sans nom saisi se lit « Ordinateur 2 ».
#[test]
fn turn_facts_name_an_unnamed_computer() {
    let state = crystals(&day(2), B, &[BasicColor::Red]);
    let (_, state) = cast(&state, Spell::ManaMeltdown, false, 0);
    let mut shown = view(&state, A);
    assert!(
        shown
            .turn_facts
            .iter()
            .any(|fact| matches!(fact, TurnFact::CrystalLost { .. }))
    );
    shown.player_names = vec!["Léa".into(), String::new()];
    let facts = game_screen(
        &shown,
        ScreenPhase::Playing { legal_actions: &[] },
        &ScreenMode::Normal,
        &french(),
    )
    .turn_facts;
    assert!(
        facts
            .iter()
            .any(|line| plain(line) == "Joueur 2 : cristal rouge perdu"),
        "{facts:?}"
    );
}

// --- C61, C63 : la session ---

/// Une partie jouée en gardant son journal : Léa (Arythea) puis Sam (Norowas), Conquête éclair avec
/// interactions, au tour de Léa.
struct Table {
    log: EventLog,
    state: GameState,
    rngs: GameRngs,
    decision: u64,
}

impl Table {
    fn new(seats: Vec<Seat>) -> Table {
        let config = GameConfig {
            player_names: vec!["Léa".into(), "Sam".into()],
            seats,
            ..config(blitz(), 2)
        };
        let mut rngs = config.rngs();
        let events = new_game(&config, &mut rngs);
        let mut table = Table {
            log: EventLog::default(),
            state: GameState::default(),
            rngs,
            decision: 0,
        };
        table.pose(events);
        for _ in 0..2 {
            let tactic = if picker(&table.state) == A {
                arcanum_core::Tactic::EarlyBird
            } else {
                arcanum_core::Tactic::Planning
            };
            table.act(&Action::ChooseTactic { tactic });
        }
        table
    }

    fn pose(&mut self, events: impl IntoIterator<Item = Event>) {
        for event in events {
            self.state = apply(std::mem::take(&mut self.state), &event);
            self.log.push(self.decision, event);
        }
    }

    fn act(&mut self, action: &Action) {
        let events = arcanum_core::decide(&self.state, picker(&self.state), action, &mut self.rngs)
            .unwrap_or_else(|error| panic!("{action:?} : {error:?}"));
        self.decision += 1;
        self.pose(events);
    }

    /// La main de `player` devient `cards`.
    fn hand(&mut self, player: PlayerId, cards: &[CardId]) {
        let held = self.state.hand(player).to_vec();
        self.pose(
            held.into_iter()
                .map(|card| Event::CardDiscarded { player, card }),
        );
        self.pose(cards.iter().map(|&card| Event::CardDrawn { player, card }));
    }

    /// Le joueur en cours joue une carte de côté et finit son tour.
    fn pass(&mut self) {
        for wanted in [
            |action: &Action| {
                matches!(
                    action,
                    Action::PlayCard {
                        play: CardPlay::Sideways(_),
                        ..
                    }
                )
            },
            |action: &Action| matches!(action, Action::EndTurn { .. }),
        ] {
            let action = legal(&self.state)
                .into_iter()
                .find(wanted)
                .expect("une carte de côté, puis la fin du tour");
            self.act(&action);
        }
    }

    fn session(self) -> GameSession {
        let positions = self.rngs.positions();
        let mut session = GameSession::from_log(self.log, positions).expect("journal valide");
        session.run_frame();
        session
    }
}

fn reveal(session: &mut GameSession) {
    session.command(Command::RevealHand);
    session.run_frame();
}

fn wound_given(from: PlayerId, to: PlayerId) -> Event {
    Event::WoundGiven {
        from,
        to,
        source: RivalSource::Skill(Skill::HealingRitual),
        payment: None,
    }
}

// C61 — l'écran passe à la victime, qui défausse, puis revient au lanceur.
#[test]
fn mind_read_passes_the_screen_to_the_victim() {
    let mut table = Table::new(Vec::new());
    table.hand(B, &[stamina(), determination(), march()]);
    table.hand(A, &[spell(Spell::MindRead), march()]);
    table.pose([Event::ManaTokenGained {
        player: A,
        color: WHITE,
    }]);
    let mut session = table.session();
    reveal(&mut session);
    let state = session.runner().state();
    let cast = cast_action(state, Spell::MindRead, false, option_of(BasicColor::Blue));
    play(&mut session, &cast);
    let catalog = french();
    assert_eq!(session.hand_over(), Some(B));
    let banner = session.screen(&catalog);
    assert_eq!(banner.rival_window, None, "rien sous le bandeau");
    let hint = banner.hand_over.expect("bandeau de Sam").hint;
    assert_eq!(hint, "Lecture d'esprit de Léa : défaussez une carte");
    reveal(&mut session);
    let window = session.screen(&catalog).rival_window.expect("la fenêtre");
    session.command(window.cards[1].take.clone().expect("« Défausser »").command);
    session.run_frame();
    assert_eq!(session.hand_over(), Some(A));
    assert!(
        session
            .runner()
            .state()
            .discard_pile(B)
            .contains(&determination())
    );
    reveal(&mut session);
    assert_eq!(session.screen(&catalog).rival_window, None);
}

// C62 — « Fermer » referme les mains montrées, qui restent écrites sur le panneau.
#[test]
fn shown_hands_window_closes() {
    let mut table = Table::new(Vec::new());
    table.hand(B, &[march()]);
    table.hand(A, &[spell(Spell::MindRead), march()]);
    table.pose([Event::ManaTokenGained {
        player: A,
        color: WHITE,
    }]);
    let mut session = table.session();
    reveal(&mut session);
    let state = session.runner().state();
    let cast = cast_action(state, Spell::MindRead, false, option_of(BasicColor::Blue));
    play(&mut session, &cast);
    let catalog = french();
    assert!(session.screen(&catalog).rival_window.is_some());
    session.command(Command::CloseShownHands);
    let closed = session.screen(&catalog);
    assert_eq!(closed.rival_window, None);
    assert_eq!(closed.shown_hands.len(), 1);
}

// C63 — à plusieurs humains, dans le bandeau de passage.
#[test]
fn suffered_effects_are_told_on_the_hand_over() {
    let mut table = Table::new(Vec::new());
    table.pose([
        wound_given(A, B),
        wound_given(A, B),
        Event::CrystalGained {
            player: B,
            color: BasicColor::Red,
        },
        Event::CrystalLost {
            by: A,
            spell: spell(Spell::ManaMeltdown),
            player: B,
            color: BasicColor::Red,
        },
    ]);
    table.pass();
    let mut session = table.session();
    let catalog = french();
    let shown = session.screen(&catalog);
    let since: Vec<String> = shown
        .hand_over
        .expect("bandeau de Sam")
        .since
        .iter()
        .map(|line| plain(line))
        .collect();
    assert_eq!(
        since,
        [
            "Depuis votre dernier tour",
            "Léa, Rituel de souffrance : 2 Blessure(s) reçue(s)",
            "Léa, Fuite de mana : cristal rouge perdu",
        ]
    );
    reveal(&mut session);
    assert_eq!(session.screen(&catalog).suffered, None, "déjà lu");
}

// C63 — un humain seul contre des ordinateurs : un encart, fermé par la première action.
#[test]
fn suffered_effects_are_told_at_turn_start() {
    let ai = Seat::Ai(arcanum_core::AiSeat {
        level: arcanum_core::AiLevel::Random,
        seed: 3,
    });
    let mut table = Table::new(vec![ai, Seat::Human]);
    table.pose([wound_given(A, B)]);
    table.pass();
    let mut session = table.session();
    let catalog = french();
    assert_eq!(session.hand_over(), None);
    let note = session.screen(&catalog).suffered.expect("l'encart");
    assert_eq!(note.title, "Depuis votre dernier tour");
    assert_eq!(
        note.lines,
        ["Léa, Rituel de souffrance : 1 Blessure(s) reçue(s)"]
    );
    let sideways = session
        .legal_actions()
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::PlayCard {
                    play: CardPlay::Sideways(_),
                    ..
                }
            )
        })
        .expect("une carte de côté");
    play(&mut session, &sideways);
    assert_eq!(session.screen(&catalog).suffered, None);
}

// C63 — sans effet subi, rien.
#[test]
fn nothing_suffered_shows_nothing() {
    let session = Table::new(vec![
        Seat::Human,
        Seat::Ai(arcanum_core::AiSeat {
            level: arcanum_core::AiLevel::Random,
            seed: 3,
        }),
    ])
    .session();
    assert_eq!(session.screen(&french()).suffered, None);
}
