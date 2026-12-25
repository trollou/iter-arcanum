use crate::{Action, PlayerView, Simulator};

/// Un joueur, quel qu'il soit (humain, règles, MCTS, LLM).
/// Non bloquant : la boucle demande, puis interroge jusqu'à obtenir un choix.
pub trait Player {
    /// Une décision attend ce joueur.
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]);

    /// `Some(index)` dans la liste des actions légales quand le choix est fait.
    fn poll(&mut self) -> Option<usize>;

    /// Spec #201 (ADR 0011) : vrai si le joueur veut un simulateur avec chaque demande. Seuls
    /// ceux-là coûtent une copie de l'état au runner.
    fn simulates(&self) -> bool {
        false
    }

    /// Spec #201 : la demande, avec le simulateur de cette décision ; sans simulation, `request`.
    fn request_with_simulator(
        &mut self,
        view: &PlayerView,
        legal_actions: &[Action],
        simulator: Simulator,
    ) {
        let _ = simulator;
        self.request(view, legal_actions);
    }

    /// Spec #303 (C8) : la demande en cours n'a plus cours (retour en arrière). Un joueur qui réfléchit
    /// longtemps s'arrête là ; les autres n'ont rien à faire.
    fn cancel(&mut self) {}
}
