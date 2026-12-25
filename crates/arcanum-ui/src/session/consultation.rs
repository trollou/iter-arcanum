//! Les moments où l'on ne fait que consulter : les commandes de jeu sont bloquées, et ce fichier
//! dit ce qui agit encore (issue #365).

use super::Command;

#[derive(Clone, Copy, Debug)]
pub(super) enum Moment {
    /// Le bandeau de passage (spec #192).
    HandOver,
    /// La pause de fin de tour de l'ordinateur (spec #313).
    AiPause,
    /// Une explication du tutoriel (spec #157).
    Explanation,
    /// Le résultat d'un combat entre joueurs (spec #252).
    DuelResult,
}

/// Le Menu, la fenêtre et les sauvegardes : à tous les moments. Hors sauvegardes, `ClientSession`
/// les traite avant la partie.
fn menu(command: Command) -> bool {
    matches!(
        command,
        Command::Save
            | Command::OpenLoad
            | Command::Load(_)
            | Command::CloseLoad
            | Command::OpenNewGame
            | Command::OpenAbout
            | Command::CloseAbout
            | Command::OpenPreferences
            | Command::ClosePreferences
            | Command::OpenScores
            | Command::CloseScores
            | Command::Quit
            | Command::Recenter
            | Command::ToggleFullscreen
    )
}

/// Ce qui se consulte sur l'écran de partie, et que le résultat d'un combat remplace.
fn board_consultation(command: Command) -> bool {
    matches!(
        command,
        Command::ToggleRecruitPlace(_)
            | Command::CloseRecruitPlace
            | Command::CloseDiscard
            | Command::OpenOffers
            | Command::CloseOffers
    )
}

impl Moment {
    /// Une consultation nouvelle s'ajoute à `menu` ou à `board_consultation` ; ici, seulement ce
    /// qui est propre à un moment.
    pub(super) fn allows(self, command: Command) -> bool {
        if menu(command) {
            return true;
        }
        match self {
            Moment::HandOver => {
                board_consultation(command)
                    || matches!(
                        command,
                        Command::RevealHand
                            | Command::OpenPlayerDiscard(_)
                            | Command::OpenPreviousTurn(_)
                            | Command::ClosePreviousTurn
                            | Command::OpenDummyDiscard
                    )
            }
            Moment::AiPause => {
                board_consultation(command)
                    || matches!(
                        command,
                        Command::EndAiPause
                            | Command::OpenDiscard
                            | Command::RevealHand
                            | Command::OpenPlayerDiscard(_)
                            | Command::OpenPreviousTurn(_)
                            | Command::ClosePreviousTurn
                            | Command::OpenDummyDiscard
                    )
            }
            Moment::Explanation => {
                board_consultation(command)
                    || matches!(
                        command,
                        Command::TutorialNext
                            | Command::QuitTutorial
                            | Command::OpenDiscard
                            | Command::ToggleCombatBoard
                            | Command::CloseScore
                    )
            }
            Moment::DuelResult => matches!(
                command,
                Command::CloseDuelResult
                    | Command::ToggleCombatBoard
                    | Command::Undo
                    | Command::RevealHand
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{Hex, PlayerId};

    const HEX: Hex = Hex::new(0, 0);
    const OTHER: PlayerId = PlayerId(1);

    /// Les commandes que la partie traite : sauvegardes, consultation, moments et quelques
    /// commandes de jeu.
    const GAME: [Command; 31] = [
        Command::Save,
        Command::OpenLoad,
        Command::Load(0),
        Command::CloseLoad,
        Command::ToggleRecruitPlace(HEX),
        Command::CloseRecruitPlace,
        Command::CloseDiscard,
        Command::OpenPlayerDiscard(OTHER),
        Command::OpenPreviousTurn(OTHER),
        Command::ClosePreviousTurn,
        Command::OpenOffers,
        Command::CloseOffers,
        Command::OpenDiscard,
        Command::OpenDummyDiscard,
        Command::ToggleCombatBoard,
        Command::CloseScore,
        Command::ReopenScore,
        Command::RevealHand,
        Command::EndAiPause,
        Command::TutorialNext,
        Command::QuitTutorial,
        Command::CloseDuelResult,
        Command::Undo,
        Command::Play(0),
        Command::OpenEndTurn,
        Command::ConfirmEndTurn,
        Command::HurryAi,
        Command::CloseShownHands,
        Command::ToggleSiteMenu,
        Command::CancelChoice,
        Command::OpenAnnounce,
    ];

    const WINDOW: [Command; 10] = [
        Command::OpenNewGame,
        Command::OpenAbout,
        Command::CloseAbout,
        Command::OpenPreferences,
        Command::ClosePreferences,
        Command::OpenScores,
        Command::CloseScores,
        Command::Quit,
        Command::Recenter,
        Command::ToggleFullscreen,
    ];

    #[test]
    fn window_commands_are_allowed_at_every_moment() {
        for moment in [
            Moment::HandOver,
            Moment::AiPause,
            Moment::Explanation,
            Moment::DuelResult,
        ] {
            assert!(WINDOW.into_iter().all(|command| moment.allows(command)));
        }
    }

    fn allowed(moment: Moment) -> Vec<Command> {
        GAME.into_iter()
            .filter(|command| moment.allows(*command))
            .collect()
    }

    // Spec #192, C17 ; spec #355, C20 ; issue #386.
    #[test]
    fn hand_over_allows() {
        assert_eq!(
            allowed(Moment::HandOver),
            [
                Command::Save,
                Command::OpenLoad,
                Command::Load(0),
                Command::CloseLoad,
                Command::ToggleRecruitPlace(HEX),
                Command::CloseRecruitPlace,
                Command::CloseDiscard,
                Command::OpenPlayerDiscard(OTHER),
                Command::OpenPreviousTurn(OTHER),
                Command::ClosePreviousTurn,
                Command::OpenOffers,
                Command::CloseOffers,
                Command::OpenDiscard,
                Command::OpenDummyDiscard,
                Command::RevealHand,
            ]
        );
    }

    // Spec #313, C10 ; issue #386.
    #[test]
    fn ai_pause_allows() {
        assert_eq!(
            allowed(Moment::AiPause),
            [
                Command::Save,
                Command::OpenLoad,
                Command::Load(0),
                Command::CloseLoad,
                Command::ToggleRecruitPlace(HEX),
                Command::CloseRecruitPlace,
                Command::CloseDiscard,
                Command::OpenPlayerDiscard(OTHER),
                Command::OpenPreviousTurn(OTHER),
                Command::ClosePreviousTurn,
                Command::OpenOffers,
                Command::CloseOffers,
                Command::OpenDiscard,
                Command::OpenDummyDiscard,
                Command::RevealHand,
                Command::EndAiPause,
            ]
        );
    }

    // Spec #157, C6.
    #[test]
    fn explanation_allows() {
        assert_eq!(
            allowed(Moment::Explanation),
            [
                Command::Save,
                Command::OpenLoad,
                Command::Load(0),
                Command::CloseLoad,
                Command::ToggleRecruitPlace(HEX),
                Command::CloseRecruitPlace,
                Command::CloseDiscard,
                Command::OpenOffers,
                Command::CloseOffers,
                Command::OpenDiscard,
                Command::ToggleCombatBoard,
                Command::CloseScore,
                Command::TutorialNext,
                Command::QuitTutorial,
            ]
        );
    }

    // Spec #252, L4.
    #[test]
    fn duel_result_allows() {
        assert_eq!(
            allowed(Moment::DuelResult),
            [
                Command::Save,
                Command::OpenLoad,
                Command::Load(0),
                Command::CloseLoad,
                Command::ToggleCombatBoard,
                Command::RevealHand,
                Command::CloseDuelResult,
                Command::Undo,
            ]
        );
    }
}
