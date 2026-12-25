use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use arcanum_core::{Action, Interrupt, Player, PlayerView, Simulator};

/// Une demande numérotée : une réponse à une demande dépassée (retour en arrière, nouvelle
/// demande) est ignorée.
struct Request {
    id: u64,
    view: PlayerView,
    legal_actions: Vec<Action>,
    /// Spec #201 : le simulateur de la décision, pour un joueur qui simule.
    simulator: Option<Simulator>,
}

/// Spec #200 (C7) : fait réfléchir le joueur enveloppé dans un fil d'exécution à lui, pour que la
/// réflexion ne tourne jamais dans le fil de l'écran ; `poll` ne bloque jamais. Le fil s'arrête
/// quand l'adaptateur est détruit.
pub struct Threaded {
    requests: Option<Sender<Request>>,
    answers: Receiver<(u64, usize)>,
    next_id: u64,
    thread: Option<JoinHandle<()>>,
    /// Spec #303 (C8) : arrête la réflexion de la dernière demande.
    interrupt: Interrupt,
    /// Le joueur enveloppé simule (spec #201) : su avant qu'il parte dans son fil.
    simulates: bool,
}

/// Attente entre deux `poll` du joueur enveloppé, dans son fil.
const POLL_PAUSE: Duration = Duration::from_millis(1);

impl Threaded {
    pub fn new(mut inner: Box<dyn Player + Send>) -> Self {
        let simulates = inner.simulates();
        let (requests, inbox) = channel::<Request>();
        let (outbox, answers) = channel();
        let thread = std::thread::spawn(move || {
            let mut current = inbox.recv().ok();
            while let Some(mut request) = current.take() {
                match request.simulator.take() {
                    Some(simulator) => inner.request_with_simulator(
                        &request.view,
                        &request.legal_actions,
                        simulator,
                    ),
                    None => inner.request(&request.view, &request.legal_actions),
                }
                current = loop {
                    match inbox.try_recv() {
                        // Une demande plus récente remplace celle-ci.
                        Ok(newer) => break Some(newer),
                        Err(TryRecvError::Disconnected) => return,
                        Err(TryRecvError::Empty) => {}
                    }
                    if let Some(choice) = inner.poll() {
                        if outbox.send((request.id, choice)).is_err() {
                            return;
                        }
                        break inbox.recv().ok();
                    }
                    std::thread::sleep(POLL_PAUSE);
                };
            }
        });
        Self {
            requests: Some(requests),
            answers,
            next_id: 0,
            interrupt: Interrupt::default(),
            thread: Some(thread),
            simulates,
        }
    }
}

impl Threaded {
    fn send(&mut self, view: &PlayerView, legal_actions: &[Action], simulator: Option<Simulator>) {
        self.cancel();
        self.interrupt = Interrupt::default();
        let simulator = simulator.map(|simulator| simulator.with_interrupt(self.interrupt.clone()));
        if let Some(requests) = &self.requests {
            // Le fil arrêté (joueur en panique) : la demande reste sans réponse, comme un humain absent.
            let _ = requests.send(Request {
                id: self.next_id,
                view: view.clone(),
                legal_actions: legal_actions.to_vec(),
                simulator,
            });
        }
    }
}

impl Player for Threaded {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        self.send(view, legal_actions, None);
    }

    fn simulates(&self) -> bool {
        self.simulates
    }

    fn request_with_simulator(
        &mut self,
        view: &PlayerView,
        legal_actions: &[Action],
        simulator: Simulator,
    ) {
        self.send(view, legal_actions, Some(simulator));
    }

    fn poll(&mut self) -> Option<usize> {
        while let Ok((id, choice)) = self.answers.try_recv() {
            if id == self.next_id {
                return Some(choice);
            }
        }
        None
    }

    fn cancel(&mut self) {
        self.interrupt.raise();
        // La réponse d'une demande sans cours est ignorée.
        self.next_id += 1;
    }
}

impl Drop for Threaded {
    fn drop(&mut self) {
        // Fermer le canal des demandes arrête le fil à sa prochaine vérification ; le signal, un calcul
        // en cours.
        self.interrupt.raise();
        self.requests = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
