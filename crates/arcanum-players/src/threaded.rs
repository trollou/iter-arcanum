use arcanum_core::{Action, Player, PlayerView};

/// Spec #200 (C7) : fait réfléchir le joueur enveloppé dans un fil d'exécution à lui ; `poll` ne
/// bloque jamais. Le fil s'arrête quand l'adaptateur est détruit.
pub struct Threaded {
    _inner: Option<Box<dyn Player + Send>>,
}

impl Threaded {
    pub fn new(inner: Box<dyn Player + Send>) -> Self {
        Self {
            _inner: Some(inner),
        }
    }
}

impl Player for Threaded {
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {}

    fn poll(&mut self) -> Option<usize> {
        None
    }
}
