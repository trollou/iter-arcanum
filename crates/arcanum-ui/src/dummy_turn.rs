//! Spec #21 : le dernier tour du joueur fantôme, relevé dans le journal par la session comme la
//! disparition des ennemis (spec #5), pour le retournement animé de ses cartes.

use arcanum_core::{Event, LoggedEvent};

/// Suit le journal de la partie pour en tirer le dernier tour du fantôme.
#[derive(Debug, Default)]
pub(crate) struct DummyTurnTracker {
    /// Entrées du journal déjà lues.
    scanned: usize,
    count: u64,
    /// Le numéro du dernier tour relevé et le nombre de cartes retournées.
    last: Option<(u64, usize)>,
}

impl DummyTurnTracker {
    /// Un suivi qui commence à la fin d'un journal de `len` entrées (partie neuve ou chargée).
    pub(crate) fn from_log_len(len: usize) -> Self {
        Self {
            scanned: len,
            ..Self::default()
        }
    }

    pub(crate) fn last(&self) -> Option<(u64, usize)> {
        self.last
    }

    /// Lit les entrées nouvelles du journal (C8) ; l'annonce de la fin de la manche ne retourne
    /// rien (C12).
    pub(crate) fn scan(&mut self, entries: &[LoggedEvent]) {
        for entry in entries.iter().skip(self.scanned) {
            if let Event::DummyTurnPlayed { cards } = &entry.event {
                self.count += 1;
                self.last = Some((self.count, cards.len()));
            }
        }
        self.scanned = self.scanned.max(entries.len());
    }

    /// Après un retour en arrière (C9) : plus de retournement en cours.
    pub(crate) fn undone(&mut self, len: usize) {
        self.last = None;
        self.scanned = len;
    }
}
