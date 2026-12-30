//! L'assemblage de l'écran de la partie (`GameSession::screen`) : l'écran de base de
//! `game_screen`, puis ce que la session y pose (duel, fin, bandeau de passage).

use super::*;
use crate::screen::SideTurn;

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
        self.show_framed_card(&mut screen, &view, &legal);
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
            // Issue #367 : Échap ne fait que replier.
            if menu.open {
                crate::screen::show_fold_shortcut(&mut screen.board_actions, catalog);
            }
        }
        // Spec #355 : la liste ouverte, tant que son lieu a des unités.
        screen.recruit_open = self.open_recruit_place(|hex| {
            screen
                .recruit_places
                .iter()
                .any(|place| place.hex == hex && !place.units.is_empty())
        });
        // Spec #194 : le tour passé d'un joueur au jeton retourné, annoncé à celui qui joue.
        if let Some(section) = &mut screen.turn_order {
            section.skipped = self.skipped_turn(catalog);
        }
        // Spec #313 (C7) : pendant sa pause, le côté de l'ordinateur tel qu'à la fin de son tour ;
        // spec #200 (C12) : pendant son tour, son côté, sauf quand un humain décide.
        if let Some(ai) = self.ai_pause {
            crate::screen::show_side(&mut screen, &view, ai, SideTurn::Previous, catalog);
        } else if let Some(ai) = self.ai_playing() {
            crate::screen::show_side(&mut screen, &view, ai, SideTurn::Current, catalog);
        }
        // Spec #200 (C20, C22) : « réfléchit… » et « Accélérer », hors de la pause (spec #313,
        // C10).
        screen.ai_banner = self
            .ai_banner(&view, catalog)
            .filter(|_| self.ai_pause.is_none());
        // Spec #206 (C62) : « Fermer » referme les mains montrées, déjà vues.
        if view.rival_effect.is_none() && !self.shown_hands_open() {
            screen.rival_window = None;
        }
        screen.suffered = self.suffered_at_turn_start(&view, catalog);
        // Spec #313 (C10, C11) : aucune fenêtre de choix, ni la fenêtre de fin, pendant la pause.
        if self.ai_pause.is_some() {
            // Spec #369, L3 : le tour montré est celui de l'ordinateur.
            screen.round_last_turn = None;
            screen.last_turn = None;
            screen.tactic_choice = None;
            screen.attendance = None;
            screen.cooperative = None;
            screen.cooperative_proposal = None;
            screen.score_window = None;
            screen.reopen_score = None;
            screen.rival_window = None;
        }
        // Spec #200 (C21) : aucune fenêtre de choix n'attend l'ordinateur.
        if self.deciding_ai().is_some() {
            screen.tactic_choice = None;
            screen.attendance = None;
            screen.cooperative = None;
            screen.cooperative_proposal = None;
            screen.rival_window = None;
        }
        // Spec #192 (C17) : le bandeau cache la main du joueur qui arrive.
        if let Some(player) = self.hand_over() {
            screen.hand.clear();
            // Issue #421 : ni compte ni limite tant que la main est cachée.
            // La pause d'un ordinateur fondue avec le bandeau (spec #313, C12) montre son côté.
            if screen.hidden_hand.is_none() {
                screen.hand_title = catalog.text("hand.title");
                screen.hand_tooltip.clear();
            }
            // Spec #369, L3 : son tour commence à « Voir ma main ».
            screen.round_last_turn = None;
            screen.last_turn = None;
            // C19 : le choix de la tactique attend « Voir ma main ».
            screen.tactic_choice = None;
            screen.attendance = None;
            // Spec #197 (C33) : la réponse attend aussi « Voir ma main ».
            screen.cooperative = None;
            screen.cooperative_proposal = None;
            // Spec #206 (C61) : la défausse et le vol aussi.
            screen.rival_window = None;
            // Spec #252 (C35, C36) : le combat tel que le joueur le verra, résultat compris.
            let view = self.view();
            let duel = self.shown_result().map(|result| &result.view);
            screen.hand_over = Some(hand_over_screen(
                &view,
                Some(duel.unwrap_or(&view)),
                player,
                self.acted_this_turn(player),
                catalog,
            ));
        }
        // Spec #313 (C7, C12, QS1) : « Ordinateur 2 a fini son tour. », dans le bandeau de passage
        // s'il y en a un (« Voir ma main » termine alors la pause), sinon avec « Suivant ».
        if let Some(ai) = self.ai_pause {
            let text = catalog.format(
                "ai.turn_over",
                &[("name", &display_name(&view, ai, catalog))],
            );
            match &mut screen.hand_over {
                Some(hand_over) => hand_over.turn_over = Some(text),
                None => {
                    screen.ai_pause = Some(crate::AiPauseBanner {
                        text,
                        next: Button {
                            label: catalog.text("ai.next"),
                            command: Command::EndAiPause,
                            shortcut: shortcut_label(Shortcut::Confirm, catalog),
                        },
                    });
                }
            }
        }
        screen
    }

    /// Spec #369 : l'encadré de la carte choisie et ce que « Valider » joue, dans la fenêtre de
    /// choix ouverte.
    fn show_framed_card(&self, screen: &mut GameScreen, view: &PlayerView, legal: &[Action]) {
        let Some(place) = self.framed_card else {
            return;
        };
        let Some(choice) = open_choice(view, legal, &self.mode) else {
            return;
        };
        let Some(command) = choice.command_of(place) else {
            return;
        };
        let (cards, validate) = if let Some(window) = &mut screen.level_choice {
            (&mut window.advanced_actions, &mut window.validate)
        } else if let Some(window) = [
            &mut screen.artifact_choice,
            &mut screen.spell_choice,
            &mut screen.advanced_action_reward,
            &mut screen.unit_reward,
            &mut screen.gain_choice,
            &mut screen.preparation,
        ]
        .into_iter()
        .find_map(Option::as_mut)
        {
            (&mut window.cards, &mut window.validate)
        } else {
            return;
        };
        if let Some(card) = cards.get_mut(place) {
            card.selected = true;
        }
        if let Some(validate) = validate {
            validate.command = Some(command);
        }
    }
}
