//! Tutoriel guidé (spec #156) : la partie imposée et le script des étapes, côté client. Le
//! moteur n'en sait rien : la session filtre les actions légales et lit la vue.

use arcanum_core::{Action, GameConfig, Hero, PlayerView, Scenario};

/// Q2 : graine choisie par l'essai de faisabilité (Paysans dans l'offre, Chevaucheurs de loups à
/// côté du village).
pub const TUTORIAL_SEED: u64 = 4;
pub const TUTORIAL_HERO: Hero = Hero::Tovak;

/// La partie du tutoriel : Première reconnaissance, Tovak, graine 4, sans joueur fantôme.
pub fn tutorial_config() -> GameConfig {
    GameConfig {
        seed: TUTORIAL_SEED,
        scenario: Scenario::first_reconnaissance().without_dummy(),
        hero: TUTORIAL_HERO,
        dummy_hero: Default::default(),
    }
}

/// Ce que demande une étape (spec #156, Le script).
#[derive(Clone, Copy, Debug)]
pub enum StepKind {
    /// Bulle d'explication : « Suivant », aucune action de jeu permise.
    Next,
    /// Action attendue : seules les actions légales qu'accepte `accepts` sont permises. L'étape
    /// finit quand `done` est vrai, ou, sans `done`, après une action acceptée.
    Action {
        accepts: fn(&PlayerView, &Action) -> bool,
        done: Option<fn(&PlayerView) -> bool>,
    },
    /// Dernière bulle (E1) : « Terminer le tutoriel ».
    Finish,
}

/// Une étape du script : son identifiant (`tutorial.step.<id>`) et ce qu'elle demande.
#[derive(Clone, Copy, Debug)]
pub struct TutorialStep {
    pub id: &'static str,
    pub kind: StepKind,
}

const fn next(id: &'static str) -> TutorialStep {
    TutorialStep {
        id,
        kind: StepKind::Next,
    }
}

const fn act(
    id: &'static str,
    accepts: fn(&PlayerView, &Action) -> bool,
    done: Option<fn(&PlayerView) -> bool>,
) -> TutorialStep {
    TutorialStep {
        id,
        kind: StepKind::Action { accepts, done },
    }
}

fn any(_: &PlayerView, _: &Action) -> bool {
    true
}

/// Le script du tutoriel, dans l'ordre (spec #156, tableau « Le script »).
pub const TUTORIAL_SCRIPT: [TutorialStep; 35] = [
    next("b1"),
    act("t1", any, None),
    next("1_1"),
    next("1_2"),
    act("1_3", any, None),
    next("1_4"),
    act("1_5", any, None),
    act("1_6", any, None),
    act("1_7", any, None),
    act("1_8", any, None),
    act("1_9", any, None),
    act("1_10", any, None),
    next("2_1"),
    act("2_2", any, None),
    next("2_3"),
    act("2_4", any, None),
    act("2_5", any, None),
    act("2_6", any, None),
    act("2_7", any, None),
    act("2_8", any, None),
    act("2_9", any, None),
    act("2_10", any, None),
    act("2_11", any, None),
    act("2_12", any, None),
    act("2_13", any, None),
    act("2_14", any, None),
    act("2_15", any, None),
    act("2_16", any, None),
    act("2_17", any, None),
    act("3_1", any, None),
    act("3_2", any, None),
    next("3_3"),
    act("3_4", any, None),
    act("3_5", any, None),
    TutorialStep {
        id: "e1",
        kind: StepKind::Finish,
    },
];
