//! Spec #355 : la liste ouverte des unités recrutables d'un lieu.

use super::*;
use crate::screen::recruit::marked_places;

impl GameSession {
    /// Clic sur la pastille de `hex` : ouvre sa liste (celle d'un autre lieu se ferme), ou la
    /// ferme ; sans effet sur un lieu sans unité (C10, C11, C17).
    pub(super) fn toggle_recruit_place(&mut self, hex: Hex) {
        let wanted = (self.screen_player(), hex);
        self.recruit_open =
            (self.recruit_open != Some(wanted) && self.lists_units(hex)).then_some(wanted);
    }

    /// Le lieu de la liste ouverte par le joueur de l'écran, si `listed` le garde.
    pub(super) fn open_recruit_place(&self, listed: impl Fn(Hex) -> bool) -> Option<Hex> {
        self.recruit_open
            .filter(|&(player, hex)| player == self.screen_player() && listed(hex))
            .map(|(_, hex)| hex)
    }

    /// C19 : la liste se ferme pour de bon avec sa pastille, à 0 ou au changement de joueur.
    pub(super) fn close_lost_recruit_list(&mut self) {
        if self.recruit_open.is_some()
            && self
                .open_recruit_place(|hex| self.lists_units(hex))
                .is_none()
        {
            self.recruit_open = None;
        }
    }

    /// Ce lieu a une pastille à l'écran, et au moins une unité.
    fn lists_units(&self, hex: Hex) -> bool {
        let mut view = self.view();
        if self.duel_on_screen(&view) {
            return false;
        }
        view.duel = None;
        marked_places(&view, &self.shown_actions(), &self.mode)
            .get(&hex)
            .is_some_and(|units| !units.is_empty())
    }
}
