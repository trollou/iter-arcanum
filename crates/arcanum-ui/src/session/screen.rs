//! L'assemblage de l'écran de la partie (`GameSession::screen`) : l'écran de base de
//! `game_screen`, puis ce que la session y pose (duel, fin, bandeau de passage).

use super::*;

impl GameSession {
    pub fn screen(&self, catalog: &Catalog) -> GameScreen {
        // Spec #156 : l'écran se construit sur les actions filtrées par le tutoriel.
        let legal = self.shown_actions();
        let phase = match self.phase {
            Phase::Playing => ScreenPhase::Playing {
                legal_actions: &legal,
            },
            Phase::Finished => ScreenPhase::Finished,
            Phase::Stopped => ScreenPhase::Stopped,
        };
        let mut view = self.view();
        // Spec #252 (C25, C30, C31) : le résultat pas encore vu, ou le plateau une fois vu.
        let aftermath = self.duel_screen_view(&mut view, &legal, catalog);
        let mut screen = game_screen(&view, phase, &self.mode, catalog);
        screen.duel_aftermath = aftermath;
        if let Some(result) = self.shown_result() {
            screen.duel = crate::screen::duel_screen(&result.view, &[], catalog);
        }
        // Spec #228 (C28) : les cibles cochées des effets.
        if let Some(duel) = &mut screen.duel {
            // Spec #252 (C16) : « Voir le plateau », comme l'écran de combat (spec 031).
            duel.viewing_board = self.combat.viewing_board;
            if duel.viewing_board {
                duel.board_toggle.label = catalog.text("combat.back");
            }
            duel.effect_targets = crate::duel_effect_targets(
                &view,
                &self.legal_actions(),
                &self.duel_targets,
                catalog,
            );
        }
        // Spec 063 : fermée, la fenêtre de fin laisse le bouton qui la rouvre.
        if self.score_closed && screen.score_window.take().is_some() {
            screen.reopen_score = Some(reopen_score_button(catalog));
        }
        if let Some(menu) = &mut screen.site_menu {
            menu.open = !self.site_menu_folded;
        }
        // Spec #194 : le tour passé d'un joueur au jeton retourné, annoncé à celui qui joue.
        if let Some(section) = &mut screen.turn_order {
            section.skipped = self.skipped_turn(catalog);
        }
        // Spec #200 (C12) : pendant son tour, le côté de l'ordinateur.
        if let Some(ai) = self.ai_on_turn() {
            crate::screen::show_side(&mut screen, &view, ai, catalog);
        }
        // Spec #200 (C20, C22) : « réfléchit… » et « Accélérer ».
        screen.ai_banner = self.ai_banner(&view, catalog);
        // Spec #200 (C21) : aucune fenêtre de choix n'attend l'ordinateur.
        if self.deciding_ai().is_some() {
            screen.tactic_choice = None;
            screen.attendance = None;
            screen.cooperative = None;
            screen.cooperative_proposal = None;
        }
        // Spec #192 (C17) : le bandeau cache la main du joueur qui arrive.
        if let Some(player) = self.hand_over() {
            screen.hand.clear();
            // C19 : le choix de la tactique attend « Voir ma main ».
            screen.tactic_choice = None;
            screen.attendance = None;
            // Spec #197 (C33) : la réponse attend aussi « Voir ma main ».
            screen.cooperative = None;
            screen.cooperative_proposal = None;
            // Spec #252 (C35, C36) : le combat tel que le joueur le verra, résultat compris.
            let view = self.view();
            let duel = self.shown_result().map(|result| &result.view);
            screen.hand_over = Some(hand_over_screen(
                &view,
                Some(duel.unwrap_or(&view)),
                player,
                catalog,
            ));
        }
        screen
    }
}
