//! Suivi du trajet que vient de jouer la figurine (spec 075, C35).

use super::*;

impl GameSession {
    /// Relève les pas de la figurine joués depuis le dernier `Play` (spec 075, C35).
    pub(super) fn record_walk(&mut self, walker: PlayerId) {
        let Some(from) = self.walk_log_from else {
            return;
        };
        let entries = self.runner.log().entries();
        if entries.len() <= from {
            return;
        }
        self.walk_log_from = None;
        let mut path: Vec<Hex> = Vec::new();
        for entry in &entries[from..] {
            if let Event::HeroMoved {
                player, from, to, ..
            } = entry.event
                && player == walker
            {
                if path.is_empty() {
                    path.push(from);
                }
                path.push(to);
            }
        }
        if !path.is_empty() {
            self.walk_count += 1;
            self.walk = Some((self.walk_count, path));
        }
    }

    /// Le dernier déplacement de la figurine, que le plateau anime (spec 075, C35) : un numéro qui
    /// change à chaque déplacement, et les cases du trajet, de départ à arrivée. Absent après un
    /// retour en arrière ou un chargement (L6).
    pub fn last_walk(&self) -> Option<(u64, &[Hex])> {
        self.walk.as_ref().map(|(id, path)| (*id, path.as_slice()))
    }
}
