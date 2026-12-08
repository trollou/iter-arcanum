//! Spec #5 : la disparition des ennemis vaincus, relevée dans le journal par la session comme le
//! glissement de la figurine (spec 075, C35). Rien de caché : seulement des ennemis que le plateau
//! montrait avant le combat et que le joueur a vaincus.

use std::collections::{BTreeMap, BTreeSet};

use arcanum_core::{EnemyColor, EnemyToken, Event, Hex, LoggedEvent, PlayerId, PlayerView};

use crate::DepartingEnemy;

/// Les ennemis que le plateau montre, d'après la vue : jetons face visible et défenseurs face
/// cachée.
#[derive(Clone, Debug, Default)]
struct BoardEnemies {
    tokens: BTreeMap<Hex, Vec<EnemyToken>>,
    /// La couleur de chaque défenseur face cachée, dans l'ordre de la vue (spec #28).
    face_down: BTreeMap<Hex, Vec<EnemyColor>>,
}

impl BoardEnemies {
    fn of(view: &PlayerView) -> Self {
        Self {
            tokens: view.enemy_tokens.clone(),
            face_down: view.face_down_defenders.clone(),
        }
    }

    /// Les places des ennemis vaincus `defeated` (chacun avec sa case) sur le plateau d'avant le
    /// combat, s'ils y étaient.
    fn departures(
        &self,
        defeated: impl IntoIterator<Item = (Hex, EnemyToken)>,
    ) -> Vec<DepartingEnemy> {
        // Spec #28, C8 : les brouillards déjà pris par un autre vaincu du même combat.
        let mut taken: BTreeSet<(Hex, usize)> = BTreeSet::new();
        defeated
            .into_iter()
            .filter_map(|(hex, token)| {
                let (place, of) = self.place_of(hex, token, &taken)?;
                taken.insert((hex, place));
                Some(DepartingEnemy {
                    hex,
                    token,
                    place,
                    of,
                })
            })
            .collect()
    }

    /// La place de `token` parmi les ennemis de `hex`, et leur nombre. Face cachée, le premier
    /// brouillard de sa couleur encore libre : les brouillards d'une couleur se ressemblent, il
    /// s'efface sous l'un d'eux (spec #5, Q ; spec #28, C8).
    fn place_of(
        &self,
        hex: Hex,
        token: EnemyToken,
        taken: &BTreeSet<(Hex, usize)>,
    ) -> Option<(usize, usize)> {
        let tokens = self.tokens.get(&hex).map_or(&[][..], Vec::as_slice);
        if let Some(place) = tokens.iter().position(|shown| *shown == token) {
            return Some((place, tokens.len()));
        }
        let colors = self.face_down.get(&hex)?;
        let place = (0..colors.len())
            .find(|&place| colors[place] == token.color() && !taken.contains(&(hex, place)))?;
        Some((place, colors.len()))
    }
}

/// Suit le journal de la partie pour en tirer la dernière disparition.
#[derive(Debug, Default)]
pub(crate) struct DepartureTracker {
    /// Le plateau hors combat, et la taille du journal quand il a été relevé.
    board: Option<(usize, BoardEnemies)>,
    /// Le combat en cours : l'indice de son `CombatStarted` et le plateau d'avant.
    combat: Option<(usize, BoardEnemies)>,
    /// Entrées du journal déjà lues.
    scanned: usize,
    count: u64,
    last: Option<(u64, Vec<DepartingEnemy>)>,
}

impl DepartureTracker {
    /// Un suivi qui commence à la fin d'un journal de `len` entrées (partie neuve ou chargée).
    pub(crate) fn from_log_len(len: usize) -> Self {
        Self {
            scanned: len,
            ..Self::default()
        }
    }

    pub(crate) fn last(&self) -> Option<(u64, &[DepartingEnemy])> {
        self.last
            .as_ref()
            .map(|(id, enemies)| (*id, enemies.as_slice()))
    }

    /// Relève le plateau avant une image, hors combat et seulement si le journal a changé.
    pub(crate) fn note_board(&mut self, len: usize, view: impl FnOnce() -> PlayerView) {
        if self.board.as_ref().is_some_and(|(known, _)| *known == len) {
            return;
        }
        let view = view();
        if view.combat.is_none() {
            self.board = Some((len, BoardEnemies::of(&view)));
        }
    }

    /// Lit les entrées nouvelles du journal : un combat qui commence garde le plateau d'avant ; un
    /// combat qui finit donne la disparition (C1 à C6).
    pub(crate) fn scan(&mut self, entries: &[LoggedEvent], fighter: PlayerId) {
        for index in self.scanned..entries.len() {
            match &entries[index].event {
                Event::CombatStarted { player, .. } if *player == fighter => {
                    self.combat = self.board.as_ref().map(|(_, board)| (index, board.clone()));
                }
                Event::CombatEnded { player } if *player == fighter => {
                    self.finish(&entries[..index], fighter);
                }
                _ => {}
            }
        }
        self.scanned = entries.len();
    }

    fn finish(&mut self, entries: &[LoggedEvent], fighter: PlayerId) {
        self.last = None;
        let Some((start, board)) = self.combat.take() else {
            return;
        };
        let Event::CombatStarted {
            enemies: fought, ..
        } = &entries[start].event
        else {
            return;
        };
        let defeated = entries[start..]
            .iter()
            .flat_map(|entry| match &entry.event {
                Event::EnemiesDefeated {
                    player, enemies, ..
                } if *player == fighter => enemies.clone(),
                Event::EnemyDestroyed { player, enemy } if *player == fighter => {
                    vec![*enemy]
                }
                _ => Vec::new(),
            });
        let departing = board.departures(defeated.filter_map(|token| {
            let (hex, _) = fought.iter().find(|(_, fought)| *fought == token)?;
            Some((*hex, token))
        }));
        if !departing.is_empty() {
            self.count += 1;
            self.last = Some((self.count, departing));
        }
    }

    /// Après un retour en arrière (C7) : plus de disparition ; le combat en cours reste suivi s'il
    /// a commencé avant le point de retour.
    pub(crate) fn undone(&mut self, len: usize) {
        self.last = None;
        self.board = None;
        self.scanned = self.scanned.min(len);
        if self.combat.as_ref().is_some_and(|(start, _)| *start >= len) {
            self.combat = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use arcanum_core::Enemy;

    use super::*;

    /// La cité bleue niveau 5 de l'arène (spec #28).
    const CITY: Hex = Hex::new(4, -5);

    fn ice_mages() -> EnemyToken {
        EnemyToken::new(Enemy::IceMages, 1)
    }

    fn fire_mages() -> EnemyToken {
        EnemyToken::new(Enemy::FireMages, 1)
    }

    fn freezers() -> EnemyToken {
        EnemyToken::new(Enemy::Freezers, 1)
    }

    fn places(board: &BoardEnemies, defeated: &[EnemyToken]) -> Vec<(usize, usize)> {
        board
            .departures(defeated.iter().map(|&token| (CITY, token)))
            .iter()
            .map(|enemy| (enemy.place, enemy.of))
            .collect()
    }

    // Spec #28, C7 — Défenseurs retournés : les Glaceurs vaincus partent de leur place, 2 sur 3.
    #[test]
    fn revealed_city_defender_departs_from_its_place() {
        let board = BoardEnemies {
            tokens: BTreeMap::from([(CITY, vec![ice_mages(), fire_mages(), freezers()])]),
            face_down: BTreeMap::new(),
        };
        assert_eq!(places(&board, &[freezers()]), [(2, 3)]);
    }

    // Spec #28, C8 — Face cachée avant le combat : chacun prend le premier brouillard de sa couleur
    // qu'aucun autre vaincu n'a pris.
    #[test]
    fn face_down_city_defenders_depart_from_their_fog() {
        let board = BoardEnemies {
            tokens: BTreeMap::new(),
            face_down: BTreeMap::from([(
                CITY,
                vec![EnemyColor::Violet, EnemyColor::Violet, EnemyColor::White],
            )]),
        };
        assert_eq!(
            places(&board, &[ice_mages(), fire_mages()]),
            [(0, 3), (1, 3)]
        );
        assert_eq!(places(&board, &[freezers()]), [(2, 3)]);
    }
}
