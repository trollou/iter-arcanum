//! Spec #267 côté affichage : compétences coopératives rendues par un allié (C16, C17). Parties
//! posées comme `assaut_cooperatif.rs` : Léa (Arythea), Max (Goldyx), fantôme, Sam (Tovak).

#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
#[path = "../../arcanum-core/tests/cooperatif/mod.rs"]
mod cooperatif;

use arcanum_core::{BasicColor, ManaColor};
use arcanum_core::{Event, GameState, PlayerId, Skill, apply, legal_actions, view};
use arcanum_i18n::Catalog;
use arcanum_ui::{Command, EffectFace, GameScreen, ScreenMode, ScreenPhase, game_screen};

use arene::wound;
use cooperatif::*;

fn french() -> Catalog {
    Catalog::load(
        &arcanum_ui::repository_assets_dir().join("i18n"),
        &arcanum_i18n::Language("fr".into()),
    )
    .expect("fichier de langue du dépôt")
}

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

fn centered(state: GameState, player: PlayerId, skill: Skill) -> GameState {
    [
        Event::SkillGained { player, skill },
        Event::SkillPlacedInCenter {
            player,
            skill,
            color: None,
        },
    ]
    .iter()
    .fold(state, apply)
}

fn with_wounds(state: GameState, player: PlayerId, copies: &[u16]) -> GameState {
    let wounds = copies.iter().map(|&copy| wound(copy)).collect();
    apply(state, &Event::DuelWoundsTaken { player, wounds })
}

/// Tour de Sam : le Rituel de Léa (posé à son tour) et l'Embrasure de Max (posée au sien) sont
/// au centre ; Sam a deux Blessures.
fn sam_with_two_skills() -> GameState {
    let state = centered(three_at_lea(), LEA, Skill::RitualOfPain);
    let mut state = end_turn(&state);
    assert_eq!(picker(&state), MAX);
    state = centered(state, MAX, Skill::SourceOpening);
    while picker(&state) != SAM {
        state = end_turn(&state);
    }
    with_wounds(state, SAM, &[1, 2])
}

const COOPERATIVE: [Skill; 4] = [
    Skill::RitualOfPain,
    Skill::SourceOpening,
    Skill::CalmingTheWeather,
    Skill::ManaOverload,
];

fn coop_text(skill: Skill) -> String {
    french().text(&skill.text_key().replace(".text", ".coop_text"))
}

fn coop_tooltip(skill: Skill) -> String {
    format!(
        "{}\n{}",
        french().text(&skill.label_key()),
        coop_text(skill)
    )
}

// C16 — Sam voit « Rituel de guérison de Léa » et « Embrasure de la Source de Max », chacune
// avec son bouton d'avantage, qui ouvre le choix de la carte ou du dé.
#[test]
fn ally_center_skill_buttons() {
    let state = sam_with_two_skills();
    let screen = screen_in(&state, SAM, &ScreenMode::Normal);
    let offered = screen
        .skills
        .expect("la section")
        .offered
        .expect("Offert par vos alliés");
    assert_eq!(offered.title, "Offert par vos alliés");
    let texts: Vec<&str> = offered.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        texts,
        ["Rituel de guérison de Léa", "Embrasure de la Source de Max"]
    );
    for (line, label) in offered.lines.iter().zip([
        "Avantage de Rituel de guérison",
        "Avantage d'Embrasure de la Source",
    ]) {
        let button = line.advantage.as_ref().expect("le bouton");
        // Issue #418 (test modifié : l'infobulle répétait `label`) : elle dit l'effet.
        assert_eq!(button.face, EffectFace::Text(label.into()));
        assert_eq!(button.tooltip, coop_tooltip(line.skill));
        assert!(matches!(
            button.command,
            Some(Command::ChooseSkillTarget(choice)) if choice.skill == line.skill
        ));
    }
}

// C16 — Le bouton du Rituel mène au choix de la Blessure, celui d'Embrasure au choix du dé.
#[test]
fn ally_button_opens_the_choice() {
    let state = sam_with_two_skills();
    let screen = screen_in(&state, SAM, &ScreenMode::Normal);
    let offered = screen.skills.unwrap().offered.unwrap();
    let choices: Vec<Command> = offered
        .lines
        .iter()
        .map(|l| l.advantage.as_ref().unwrap().command.unwrap())
        .collect();
    let Command::ChooseSkillTarget(ritual) = choices[0] else {
        panic!("choix de la carte");
    };
    let card = screen_in(&state, SAM, &ScreenMode::ChoosingSkillTarget(ritual));
    assert!(
        card.discard_prompt.is_some(),
        "bandeau du choix de la carte"
    );
    let Command::ChooseSkillTarget(source) = choices[1] else {
        panic!("choix du dé");
    };
    let die = screen_in(&state, SAM, &ScreenMode::ChoosingSkillTarget(source));
    let prompt = die.mana_prompt.expect("bandeau du dé");
    assert!(prompt.text.starts_with("Avantage d"), "{}", prompt.text);
    assert!(!die.source.dice.is_empty());
}

// C16 — Le propriétaire ne voit rien d'offert pour sa propre compétence, et sans compétence au
// centre la section n'a pas d'offre.
#[test]
fn owner_has_no_offer_for_own_skill() {
    let state = centered(three_at_lea(), LEA, Skill::RitualOfPain);
    let screen = screen_in(&state, LEA, &ScreenMode::Normal);
    assert!(
        screen
            .skills
            .is_none_or(|section| section.offered.is_none())
    );
    let none = screen_in(&three_at_lea(), SAM, &ScreenMode::Normal);
    assert!(none.skills.is_none());
}

// C16 — Hors de son tour, Sam voit l'offre mais sans bouton.
#[test]
fn offer_without_button_outside_own_turn() {
    let state = centered(three_at_lea(), LEA, Skill::RitualOfPain);
    let screen = screen_in(&state, SAM, &ScreenMode::Normal);
    let offered = screen.skills.unwrap().offered.unwrap();
    assert_eq!(offered.lines[0].text, "Rituel de guérison de Léa");
    assert!(offered.lines[0].advantage.is_none());
}

// C17 — La ligne du propriétaire dit qu'elle est offerte aux alliés.
#[test]
fn owner_sees_skill_waiting_for_ally() {
    let state = centered(three_at_lea(), LEA, Skill::RitualOfPain);
    let screen = screen_in(&state, LEA, &ScreenMode::Normal);
    let line = screen
        .skills
        .unwrap()
        .skills
        .into_iter()
        .find(|line| line.skill == Skill::RitualOfPain)
        .unwrap();
    assert_eq!(
        line.state.as_deref(),
        Some("Offerte à vos alliés jusqu'à votre prochain tour")
    );
}

// Issue #418 — En coopération, le texte d'une coopérative dit ce que l'allié obtient, à la place
// du « à votre tour suivant » du solo ; Surcharge de mana comprise, sans bouton.
#[test]
fn cooperative_tooltips_tell_the_ally_effect() {
    for skill in COOPERATIVE {
        let state = centered(three_at_lea(), LEA, skill);
        let owner = screen_in(&state, LEA, &ScreenMode::Normal)
            .skills
            .expect("la section");
        assert_eq!(owner.skills[0].tooltip, coop_tooltip(skill), "{skill:?}");
        let ally = screen_in(&state, SAM, &ScreenMode::Normal)
            .skills
            .expect("la section")
            .offered
            .expect("l'offre");
        assert_eq!(ally.lines[0].tooltip, coop_tooltip(skill), "{skill:?}");
        let text = coop_text(skill);
        assert!(text.contains("allié"), "{text}");
        assert!(!text.contains("À votre tour suivant"), "{text}");
    }
    // Spec #267 : un mana de la couleur, pas le jeton du propriétaire.
    let overload = coop_text(Skill::ManaOverload);
    assert!(
        overload.contains("avec un mana de cette couleur"),
        "{overload}"
    );
    // Spec #267, D3 : le cristal va au propriétaire, pas à l'allié qui prend le dé.
    let source = coop_text(Skill::SourceOpening);
    assert!(
        source.contains("son propriétaire gagne un cristal"),
        "{source}"
    );
}

// Issue #418 — La fenêtre du niveau pair donne le même texte.
#[test]
fn level_window_tells_the_ally_effect() {
    let state = apply(
        three_at_lea(),
        &Event::SkillsRevealed {
            player: LEA,
            skills: vec![Skill::SourceOpening, Skill::DarkPaths],
        },
    );
    let window = screen_in(&state, LEA, &ScreenMode::Normal)
        .level_choice
        .expect("la fenêtre du niveau pair");
    assert_eq!(window.revealed[0].text, coop_text(Skill::SourceOpening));
    assert_eq!(
        window.revealed[1].text,
        french().text(&Skill::DarkPaths.text_key())
    );
}

// Spec #267, *Interface* — La couleur de Surcharge de mana se lit chez l'allié (ligne offerte, et
// « Effets en cours » à son tour) ; son propriétaire, qui n'a pas l'avantage (C9), ne le voit pas.
#[test]
fn mana_overload_color_is_shown_to_allies_only() {
    let state = [
        Event::SkillGained {
            player: LEA,
            skill: Skill::ManaOverload,
        },
        Event::SkillPlacedInCenter {
            player: LEA,
            skill: Skill::ManaOverload,
            color: Some(ManaColor::Basic(BasicColor::Red)),
        },
    ]
    .iter()
    .fold(three_at_lea(), apply);
    let advantage = "Avantage de Surcharge de mana (<red>rouge</red>)".to_owned();
    let effects = |screen: &GameScreen| {
        screen
            .modifiers
            .as_ref()
            .map_or_else(Vec::new, |list| list.lines.clone())
    };
    let owner = screen_in(&state, LEA, &ScreenMode::Normal);
    assert!(!effects(&owner).contains(&advantage));

    let state = end_turn(&state);
    assert_eq!(picker(&state), MAX);
    let ally = screen_in(&state, MAX, &ScreenMode::Normal);
    assert!(effects(&ally).contains(&advantage), "{:?}", effects(&ally));
    let line = &ally
        .skills
        .as_ref()
        .unwrap()
        .offered
        .as_ref()
        .unwrap()
        .lines[0];
    assert_eq!(line.text, "Surcharge de mana (<red>rouge</red>) de Léa");
    // Hors de son tour, pas d'effet en cours chez l'allié.
    let waiting = screen_in(&state, SAM, &ScreenMode::Normal);
    assert!(!effects(&waiting).contains(&advantage));
}

// Spec #267, *Interface* — Les autres coopératives, au choix de l'allié, ont leur bouton et pas de
// ligne dans « Effets en cours » tant qu'il ne les a pas rendues.
#[test]
fn offered_ritual_is_not_an_effect_in_progress() {
    let state = centered(three_at_lea(), LEA, Skill::RitualOfPain);
    let state = with_wounds(end_turn(&state), MAX, &[1]);
    let screen = screen_in(&state, MAX, &ScreenMode::Normal);
    let advantage = "Avantage de Rituel de guérison".to_owned();
    assert!(
        screen
            .modifiers
            .is_none_or(|list| !list.lines.contains(&advantage))
    );
}
