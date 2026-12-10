//! Table des effets sonores (spec 081) : quel événement filtré donne quel effet.

use arcanum_core::{CardPlay, PlayerEvent, PlayerId, TimeOfDay};

use crate::{Cue, Outcome, SoundSituation};

/// Qui écoute : le joueur de l'écran (spec #192, C22), et s'il partage l'écran avec d'autres
/// humains (spec #252, C34).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hearing {
    pub listener: PlayerId,
    pub shared: bool,
}

/// L'effet d'un événement entendu par le joueur de l'écran (`listener`, spec #192, C22), s'il en a un, et combien de fois il compte
/// (une fois, sauf les cartes retournées par le fantôme, spec #21, C13). `situation` porte l'issue
/// de la partie pour le jingle de fin (C29), `combat` celle du combat (issue #209).
pub(crate) fn cue_of(
    event: &PlayerEvent,
    situation: SoundSituation,
    combat: Outcome,
    hearing: Hearing,
) -> Option<(Cue, usize)> {
    use PlayerEvent as E;
    let listener = hearing.listener;
    if let E::DummyTurnPlayed { cards } = event {
        return (!cards.is_empty()).then_some((Cue::CardSlide, cards.len()));
    }
    // Le joueur concerné ; `None` pour un événement de la table ou de toute la partie.
    let (player, cue) = match event {
        E::RoundStarted { time_of_day, .. } => (
            None,
            match time_of_day {
                TimeOfDay::Day => Cue::Rooster,
                TimeOfDay::Night => Cue::Owl,
            },
        ),
        // Le premier jour n'a pas de `RoundStarted` : son coq vient du début de la partie.
        E::GameStarted { .. } => (None, Cue::Rooster),
        E::HeroMoved { player, .. } => (Some(*player), Cue::Footstep),
        E::TileRevealed { .. } => (None, Cue::TileRevealed),
        E::CombatStarted { player, .. } => (Some(*player), Cue::CombatStart),
        E::EnemyBlocked { player, .. } => (Some(*player), Cue::Block),
        E::AttackFailed { player } | E::BlockFailed { player } => (Some(*player), Cue::Miss),
        E::WoundsTaken { player, .. }
        | E::WoundFromCard { player, .. }
        | E::UnitWounded { player, .. } => (Some(*player), Cue::Wound),
        E::EnemiesDefeated { player, .. } | E::EnemyDestroyed { player, .. } => {
            (Some(*player), Cue::EnemyDefeated)
        }
        E::CombatEnded { player } => (
            Some(*player),
            match combat {
                Outcome::Victory => Cue::CombatEnd,
                Outcome::Defeat => Cue::CombatLost,
            },
        ),
        // Spec #252 (C33, décision Q3) : à l'écran partagé, victoire s'il y a un vainqueur ; un
        // seul humain, victoire s'il a gagné ; échec sinon, et pour un nul.
        E::DuelEnded { winner } => (
            None,
            match winner {
                Some(winner) if hearing.shared || *winner == listener => Cue::CombatEnd,
                _ => Cue::CombatLost,
            },
        ),
        // Un sort joué de côté n'est pas lancé.
        E::CardPlayed {
            player, card, play, ..
        } if card.card().is_spell()
            && !matches!(play, CardPlay::Sideways(_) | CardPlay::SidewaysSkill { .. }) =>
        {
            (Some(*player), Cue::Spell)
        }
        E::SiteConquered { player, .. } => (Some(*player), Cue::Conquest),
        E::CityConquered { leader, .. } => (Some(*leader), Cue::Conquest),
        E::LevelGained { player, .. } => (Some(*player), Cue::LevelUp),
        // Tout achat avec de l'influence sonne comme un recrutement (spec #17, Q6).
        E::UnitRecruited { player, .. }
        | E::AdvancedActionBought { player, .. }
        | E::SpellBought { player, .. }
        | E::ArtifactBought { player, .. } => (Some(*player), Cue::Recruit),
        E::TurnEnded { player } => (Some(*player), Cue::TurnEnd),
        E::WoundsHealed { player, .. } | E::UnitHealed { player, .. } => (Some(*player), Cue::Heal),
        E::MonasteryBurned { player, .. } | E::VillagePlundered { player } => {
            (Some(*player), Cue::Burn)
        }
        E::KnockedOut { player, .. } => (Some(*player), Cue::KnockedOut),
        E::LastTurnAnnounced { player } => (Some(*player), Cue::LastTurn),
        E::GameEnded { .. } => (
            None,
            match situation {
                SoundSituation::GameOver(_, Outcome::Victory) => Cue::Victory,
                _ => Cue::Defeat,
            },
        ),
        _ => return None,
    };
    player
        .is_none_or(|player| player == listener)
        .then_some((cue, 1))
}
