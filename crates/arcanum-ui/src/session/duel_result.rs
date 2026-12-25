//! Spec #252 (C26 à C31, L2 à L4) : le résultat d'un combat entre joueurs, vu une fois par
//! chacun. La mémoire vit dans la session, jamais dans la sauvegarde.

use super::*;

/// Un résultat que `player` n'a pas encore vu : le combat tel qu'il a fini, dans sa vue.
#[derive(Clone, Debug)]
pub(super) struct PendingResult {
    pub player: PlayerId,
    pub view: PlayerView,
    /// Le joueur du coup final voit le résultat aussitôt, sans bandeau de passage (C26).
    pub first: bool,
}

/// Le combat de la vue est fini et concerne son joueur.
fn finished_duel(view: &PlayerView) -> bool {
    view.duel.as_ref().is_some_and(|duel| {
        duel.outcome.is_some() && (duel.aggressor == view.player || duel.defender == view.player)
    })
}

impl GameSession {
    /// C26 : le joueur du coup final, tant qu'il n'a pas vu le résultat.
    pub(super) fn first_result_viewer(&self) -> Option<PlayerId> {
        self.duel_results
            .iter()
            .find(|result| result.first)
            .map(|result| result.player)
    }

    /// Le résultat que le joueur de l'écran n'a pas encore vu (C27, C28).
    pub(super) fn shown_result(&self) -> Option<&PendingResult> {
        let player = self.screen_player();
        self.duel_results
            .iter()
            .find(|result| result.player == player)
    }

    /// Les combats finis depuis `from` dans le journal : un résultat à voir pour chacun des deux
    /// joueurs humains, d'abord pour `last_mover` (C26).
    pub(super) fn note_duel_results(&mut self, last_mover: PlayerId) {
        let entries = self.runner.log().entries();
        let from = self.duel_scanned.min(entries.len());
        // L2 : `DuelEnded` est un point de non-retour, aucun retour en arrière ne le reprend.
        let ended = entries[from..]
            .iter()
            .filter(|entry| matches!(entry.event, Event::DuelEnded { .. }))
            .count();
        self.duel_scanned = entries.len();
        let state = self.runner.state();
        for _ in 0..ended {
            let Some(duel) = view(state, last_mover).duel else {
                continue;
            };
            for player in [duel.aggressor, duel.defender] {
                // Spec #200 (C24) : jamais de résultat à voir pour un ordinateur.
                if !self.is_human(player) {
                    continue;
                }
                self.duel_results.push(PendingResult {
                    player,
                    view: view(state, player),
                    first: player == last_mover,
                });
            }
        }
    }

    /// L3 : une partie reprise avec le combat fini dans la vue le remontre au joueur de l'écran.
    pub(super) fn resume_duel_results(&mut self) {
        let len = self.runner.log().len();
        self.duel_results.clear();
        self.duel_scanned = len;
        let player = self.screen_player();
        let shown = view(self.runner.state(), player);
        if finished_duel(&shown) {
            self.duel_results.push(PendingResult {
                player,
                view: shown,
                first: false,
            });
        }
    }

    /// C26 : « Continuer » ; le joueur de l'écran a vu le résultat.
    pub(super) fn close_duel_result(&mut self) {
        let player = self.screen_player();
        if let Some(index) = self
            .duel_results
            .iter()
            .position(|result| result.player == player)
        {
            self.duel_results.remove(index);
            self.combat.viewing_board = false;
        }
    }

    /// L4 : pendant le panneau, seuls « Continuer », « Voir le plateau », le retour en arrière
    /// et les commandes du Menu agissent.
    pub(super) fn blocked_by_duel_result(&self, command: Command) -> bool {
        self.shown_result().is_some()
            && !matches!(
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
            )
    }

    /// Spec #252 (C34) : plusieurs humains devant le même écran.
    pub fn shared_screen(&self) -> bool {
        self.human_count() > 1
    }

    /// Spec #252 (C32) : l'écran du combat entre joueurs est affiché, panneau de résultat et
    /// bandeau de passage compris.
    pub fn duel_screen_shown(&self) -> bool {
        let view = self.view();
        self.shown_result().is_some()
            || (crate::screen::duel_screen_shown(&view)
                && view
                    .duel
                    .as_ref()
                    .is_some_and(|duel| duel.outcome.is_none()))
    }

    /// C25, C30, C31 : l'écran du combat montre le résultat pas encore vu, tel que le combat a
    /// fini ; vu, le combat fini quitte l'écran, et le défenseur en défense complète est guidé.
    pub(super) fn duel_screen_view(
        &self,
        view: &mut PlayerView,
        legal: &[Action],
        catalog: &Catalog,
    ) -> Option<String> {
        match self.shown_result() {
            Some(result) => {
                view.duel.clone_from(&result.view.duel);
                None
            }
            None if finished_duel(view) => {
                let aftermath = crate::screen::duel_aftermath(view, legal, catalog);
                view.duel = None;
                aftermath
            }
            None => None,
        }
    }

    /// Spec #355 : l'écran montre un combat entre joueurs, résultat compris ; pas celui, fini, dont
    /// il ne reste que les suites (`duel_screen_view`).
    pub(super) fn duel_on_screen(&self, view: &PlayerView) -> bool {
        self.shown_result().is_some() || (view.duel.is_some() && !finished_duel(view))
    }
}
