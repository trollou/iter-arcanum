//! Le passage d'écran entre joueurs (spec #192, #194) : qui voit l'écran, le bandeau « à vous de
//! jouer » et ce qu'il bloque.

use super::*;

impl GameSession {
    /// Spec #192 (C17, D5, L6) : pendant le bandeau de passage, seuls « Voir ma main » et le Menu
    /// agissent (sauvegarder, charger, nouvelle partie, quitter, préférences, plateau), et, issue
    /// #322, les fenêtres de défausse et de tour précédent des autres joueurs, publiques.
    pub(super) fn blocked_by_hand_over(&self, command: Command) -> bool {
        self.hand_over().is_some()
            && !matches!(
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
            )
    }

    /// Spec #192 : le joueur dont l'écran montre la vue, celui dont c'est le tour ou le choix ; la
    /// partie finie, celui du dernier tour (L5) ; en solo, `PlayerId::SOLO`.
    pub fn screen_player(&self) -> PlayerId {
        // Spec #252 (C26) : le joueur du coup final voit le résultat avant de passer l'écran.
        if let Some(player) = self.first_result_viewer() {
            return player;
        }
        if let Some(decision) = pending_decision(self.runner.state())
            && (!self.has_ai() || self.is_human(decision.player))
        {
            return decision.player;
        }
        // Spec #200 (C11, L6) : pendant une décision de l'ordinateur, partie finie comprise, le
        // dernier humain montré.
        if self.has_ai() {
            return self.last_human;
        }
        self.runner
            .log()
            .entries()
            .iter()
            .rev()
            .find_map(|entry| match entry.event {
                Event::TurnStarted { player, .. } => Some(player),
                _ => None,
            })
            .unwrap_or(PlayerId::SOLO)
    }

    /// Spec #194, #197 : « Sam passe son tour (défense complète ou assaut coopératif) », pendant le tour qui suit un tour
    /// passé (`RoundOrderTokenFlippedBack` juste avant le dernier `TurnStarted`).
    pub(super) fn skipped_turn(&self, catalog: &Catalog) -> Option<String> {
        let entries = self.runner.log().entries();
        let started = entries
            .iter()
            .rposition(|entry| matches!(entry.event, Event::TurnStarted { .. }))?;
        let player = entries[..started]
            .iter()
            .rev()
            .take_while(|entry| !matches!(entry.event, Event::TurnEnded { .. }))
            .find_map(|entry| match entry.event {
                Event::RoundOrderTokenFlippedBack { player } => Some(player),
                _ => None,
            })?;
        // Bug #276 : la raison du retournement, pas toujours la défense complète.
        let key = match self.runner.state().last_round_order_flip(player) {
            Some(arcanum_core::RoundOrderFlip::CooperativeAssault) => "turn.skipped_assault",
            _ => "turn.skipped",
        };
        Some(catalog.format(
            key,
            &[("name", &display_name(&self.view(), player, catalog))],
        ))
    }

    /// Spec #192 (C17, C20, L5) : à plusieurs, partie en cours, le joueur de l'écran tant qu'il n'a
    /// pas demandé sa main.
    pub fn hand_over(&self) -> Option<PlayerId> {
        let player = self.screen_player();
        let shown = self.human_count() > 1
            && self.phase == Phase::Playing
            && pending_decision(self.runner.state()).is_some()
            && self.deciding_ai().is_none()
            && self.revealed != Some(player);
        shown.then_some(player)
    }

    /// Spec #206 (C63) : `player` a déjà joué dans son tour en cours.
    pub(super) fn acted_this_turn(&self, player: PlayerId) -> bool {
        let entries = self.runner.log().entries();
        let started = entries.iter().rev().find_map(|entry| match entry.event {
            Event::TurnStarted { player, .. } => Some((player, entry.decision)),
            _ => None,
        });
        started.is_some_and(|(turn, decision)| {
            turn == player && entries.last().is_some_and(|last| last.decision > decision)
        })
    }

    /// Spec #206 (C63) : un humain seul contre des ordinateurs lit les effets subis au début de son
    /// tour, jusqu'à sa première action ; à plusieurs humains, dans le bandeau de passage.
    pub(super) fn suffered_at_turn_start(
        &self,
        view: &PlayerView,
        catalog: &Catalog,
    ) -> Option<crate::SufferedNote> {
        let player = self.screen_player();
        let starting = self.human_count() == 1
            && self.phase == Phase::Playing
            && self.ai_pause.is_none()
            && self.runner.state().active_player() == player
            && !self.acted_this_turn(player);
        starting
            .then(|| crate::screen::suffered_note(view, catalog))
            .flatten()
    }

    /// Spec #206 (C62) : le lanceur a des mains montrées à voir, sans rien à répondre.
    pub(super) fn shown_hands_open(&self) -> bool {
        let state = self.runner.state();
        let player = self.screen_player();
        state.rival_effect().is_none()
            && state.shown_hands().len() > self.hands_seen
            && state.shown_hands().iter().any(|hand| hand.by == player)
    }

    /// Spec #206 (C62) : le choix de la carte volée montre déjà les mains ; elles se cachent à la
    /// fin du tour du lanceur.
    pub(super) fn note_shown_hands(&mut self) {
        let state = self.runner.state();
        let shown = state.shown_hands().len();
        let stealing = state
            .rival_effect()
            .is_some_and(|effect| matches!(effect.stage, arcanum_core::RivalStage::Steal { .. }));
        self.hands_seen = if stealing {
            shown
        } else {
            self.hands_seen.min(shown)
        };
    }
}

/// Spec #192 (C17, D3) : « Sam, à vous de jouer », et « Voir ma main » (Entrée). Spec #252 (C35,
/// C36) : dans un combat entre joueurs, `duel` est la vue qui le montre (le résultat pas encore vu
/// s'il y en a un) : la consigne situe le joueur, le résumé dit ce qui s'est passé depuis son
/// dernier coup. `mid_turn` : le joueur a déjà joué dans son tour (spec #206, C63).
pub(super) fn hand_over_screen(
    view: &PlayerView,
    duel: Option<&PlayerView>,
    player: PlayerId,
    mid_turn: bool,
    catalog: &Catalog,
) -> crate::HandOver {
    let situation = duel.and_then(|seen| {
        let hint = crate::screen::hand_over_situation(seen, player, catalog)?;
        let since = seen.duel.as_ref().map_or_else(Vec::new, |shown| {
            crate::screen::history_since(seen, shown, player, catalog)
        });
        Some((hint, since))
    });
    // Spec #197 (C33, C36) : l'invitation, puis chaque passage de l'assaut coopératif.
    let situation = situation.or_else(|| {
        crate::screen::cooperative_hand_over(view, player, catalog).map(|hint| (hint, Vec::new()))
    });
    // Spec #206 (C61) : la carte à défausser pour le sort d'un autre.
    let situation = situation.or_else(|| {
        crate::screen::discard_title(view, player, catalog).map(|hint| (hint, Vec::new()))
    });
    let (hint, mut since) =
        situation.unwrap_or_else(|| (catalog.text("hand_over.hint"), Vec::new()));
    // Spec #206 (C63) : ce que les autres lui ont fait, déjà lu une fois son tour entamé.
    if !mid_turn && let Some(note) = crate::screen::suffered_note(view, catalog) {
        since.push(note.title);
        since.extend(note.lines);
    }
    crate::HandOver {
        player,
        hero: hero_of(view, player),
        title: catalog.format(
            "hand_over.title",
            &[("name", &display_name(view, player, catalog))],
        ),
        hint,
        since,
        reveal: Button {
            label: catalog.text("hand_over.reveal"),
            command: Command::RevealHand,
            shortcut: crate::shortcut_label(Shortcut::Confirm, catalog),
        },
        turn_over: None,
    }
}
