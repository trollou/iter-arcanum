//! Situation sonore (spec 081) : ce que montre l'écran, pour choisir musique et ambiance. Lue dans
//! la vue et dans l'écran, jamais dans les événements : elle se rattrape d'elle-même après un
//! retour en arrière, un chargement ou une nouvelle partie.

use arcanum_audio::{Battle, Landscape, Outcome, SoundSituation};
use arcanum_core::{CombatPhase, EnemyToken, Feature, GameEndReason, PlayerView, ScenarioId, Site};

/// La situation d'une partie vue par le joueur ; `title` : écran de lancement ou de nouvelle
/// partie par-dessus.
/// Spec #252 (C32) : `duel`, l'écran du combat entre joueurs est affiché.
pub fn situation_of(view: Option<&PlayerView>, title: bool, duel: bool) -> SoundSituation {
    let Some(view) = view.filter(|_| !title) else {
        return SoundSituation::Title;
    };
    let time = view.time_of_day;
    // La case du héros : son paysage (spec #17, Q1) ; une cité pendant le combat, c'est l'assaut
    // (le héros y entre, spec 062).
    let space = view.figure.and_then(|hex| view.map.space(hex));
    let landscape = space.and_then(|space| Landscape::of(space.terrain));
    if let Some(reason) = view.game_end {
        let scenario = view.scenario.as_ref().map(|scenario| scenario.id());
        let human_won = view.final_scores.as_ref().is_some_and(|standings| {
            standings
                .winners
                .iter()
                .any(|&player| crate::screen::ai_level(view, player).is_none())
        });
        SoundSituation::GameOver(time, game_outcome(scenario, reason, human_won))
    // Un combat fini reste dans la vue jusqu'à la fin du tour (spec 031), l'écran est déjà
    // revenu au plateau (issue #18).
    // Spec #252 (C32) : l'écran du combat entre joueurs, jusqu'à « Continuer ».
    } else if duel || view.combat.as_ref().is_some_and(|combat| !combat.ended) {
        let battle = match space.and_then(|space| space.feature) {
            Some(Feature::Site(Site::City(_))) => Battle::CityAssault,
            _ => Battle::Field,
        };
        SoundSituation::Combat(time, landscape, battle)
    } else {
        SoundSituation::Exploration(time, landscape)
    }
}

/// Issue #209 : l'issue du combat de la vue, pour le jingle de fin de combat ; une victoire sans
/// combat ou sans ennemi (combat entre joueurs).
pub fn combat_outcome(view: Option<&PlayerView>) -> Outcome {
    let lost = view
        .and_then(|view| view.combat.as_ref())
        .is_some_and(|combat| combat.enemies.iter().any(|enemy| !enemy.defeated));
    if lost {
        Outcome::Defeat
    } else {
        Outcome::Victory
    }
}

/// Spec #277 (C32) : l'ennemi dont les dégâts attendent d'être assignés, pour le son de coup au
/// début de l'assignation de chacun ; `None` hors de la phase d'assignation.
pub fn damage_waiting(view: Option<&PlayerView>) -> Option<EnemyToken> {
    let combat = view?.combat.as_ref()?;
    if combat.ended || combat.phase != CombatPhase::AssignDamage {
        return None;
    }
    if let Some((token, _)) = combat.assigning {
        return Some(token);
    }
    combat
        .enemies
        .iter()
        .find(|enemy| enemy.has_pending_damage())
        .map(|enemy| enemy.token)
}

/// Spec #17 (Q4) : les boutons cliqués dans une image, lus dans les sorties d'egui. Ni les
/// raccourcis clavier, ni le survol, ni les cases du plateau, qui ne sont pas des boutons.
pub fn button_clicks(events: &[egui::output::OutputEvent]) -> usize {
    events
        .iter()
        .filter(|event| {
            matches!(event, egui::output::OutputEvent::Clicked(info) if info.role == egui::Role::Button)
        })
        .count()
}

/// Victoire ou défaite d'une partie finie, selon son scénario (table de la spec 081, C28) ; `human_won` :
/// un humain est parmi les vainqueurs.
pub fn game_outcome(
    scenario: Option<ScenarioId>,
    reason: GameEndReason,
    human_won: bool,
) -> Outcome {
    // Pas de cas par défaut sur le scénario (issue #534) : le compilateur réclame un choix à chaque
    // nouveau.
    let won = match scenario {
        // Q11 : le bac à sable n'a pas d'objectif, rien à perdre.
        Some(ScenarioId::Sandbox) | None => true,
        // Mission accomplie (MKUE p. 19, *Scoring*).
        Some(ScenarioId::SoloConquest) => reason == GameEndReason::AllCitiesConquered,
        // La cité trouvée est la mission (MKUE p. 18, *your task is to locate its Capital*).
        Some(ScenarioId::FirstReconnaissance) => reason == GameEndReason::CityRevealed,
        // À plusieurs, les vainqueurs du décompte ; en coopération, toute l'équipe si la mission
        // est accomplie, personne sinon (MKUE p. 20, *Scoring*) ; Un seul reviendra, qui est sur
        // le portail (spec #439, C40).
        Some(
            ScenarioId::BlitzConquest
            | ScenarioId::FullConquest
            | ScenarioId::BlitzCooperation
            | ScenarioId::FullCooperation
            | ScenarioId::OneToReturn,
        ) => human_won,
    };
    if won {
        Outcome::Victory
    } else {
        Outcome::Defeat
    }
}
