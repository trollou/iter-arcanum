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
        let view = self.view();
        let mut screen = game_screen(&view, phase, &self.mode, catalog);
        // Spec #228 (C28) : les cibles cochées des effets.
        if let Some(duel) = &mut screen.duel {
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
        // Spec #192 (C17) : le bandeau cache la main du joueur qui arrive.
        if let Some(player) = self.hand_over() {
            screen.hand.clear();
            // C19 : le choix de la tactique attend « Voir ma main ».
            screen.tactic_choice = None;
            screen.attendance = None;
            screen.hand_over = Some(hand_over_screen(&self.view(), player, catalog));
        }
        screen
    }
}
