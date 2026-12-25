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

impl Moment {
    pub(super) fn allows(self, command: Command) -> bool {
        match self {
            Moment::HandOver => matches!(
                command,
                Command::RevealHand
                    | Command::Save
                    | Command::OpenLoad
                    | Command::Load(_)
                    | Command::CloseLoad
                    | Command::OpenNewGame
                    | Command::OpenAbout
                    | Command::OpenPreferences
                    | Command::OpenScores
                    | Command::Quit
                    | Command::OpenPlayerDiscard(_)
                    | Command::CloseDiscard
                    | Command::OpenPreviousTurn(_)
                    | Command::ClosePreviousTurn
                    | Command::ToggleRecruitPlace(_)
                    | Command::CloseRecruitPlace
                    | Command::Recenter
                    | Command::ToggleFullscreen
            ),
            Moment::AiPause => matches!(
                command,
                Command::EndAiPause
                    | Command::RevealHand
                    | Command::Save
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
                    | Command::OpenOffers
                    | Command::ToggleRecruitPlace(_)
                    | Command::CloseRecruitPlace
                    | Command::CloseOffers
                    | Command::CloseDiscard
                    | Command::OpenPlayerDiscard(_)
                    | Command::OpenPreviousTurn(_)
                    | Command::ClosePreviousTurn
            ),
            Moment::Explanation => matches!(
                command,
                Command::TutorialNext
                    | Command::QuitTutorial
                    | Command::Save
                    | Command::OpenLoad
                    | Command::Load(_)
                    | Command::CloseLoad
                    | Command::OpenOffers
                    | Command::ToggleRecruitPlace(_)
                    | Command::CloseRecruitPlace
                    | Command::CloseOffers
                    | Command::OpenDiscard
                    | Command::CloseDiscard
                    | Command::ToggleCombatBoard
                    | Command::CloseScore
            ),
            Moment::DuelResult => matches!(
                command,
                Command::CloseDuelResult
                    | Command::ToggleCombatBoard
                    | Command::Undo
                    | Command::RevealHand
                    | Command::Save
                    | Command::OpenLoad
                    | Command::Load(_)
                    | Command::CloseLoad
                    | Command::OpenNewGame
                    | Command::OpenAbout
                    | Command::OpenPreferences
                    | Command::OpenScores
                    | Command::Quit
                    | Command::Recenter
                    | Command::ToggleFullscreen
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

    fn allowed(moment: Moment) -> Vec<Command> {
        GAME.into_iter()
            .filter(|command| moment.allows(*command))
            .collect()
    }

    // Spec #192, C17 ; spec #355, C20.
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
                Command::RevealHand,
            ]
        );
    }

    // Spec #313, C10.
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
