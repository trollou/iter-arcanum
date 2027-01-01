//! Sauvegarde et chargement de la partie (specs 024 et #74).

use super::*;

impl GameSession {
    /// Écrit une sauvegarde ordinaire, comme Ctrl+S, sans message : son nom, ou l'erreur.
    pub fn save_copy(&self) -> Result<String, SaveError> {
        let dir = self
            .saves_dir
            .clone()
            .ok_or_else(|| SaveError::Io("aucun dossier des sauvegardes".to_string()))?;
        let stem = save_stem(&(self.clock)());
        self.write(&dir, |dir, game| save(dir, &stem, game))
            .map(|path| file_stem(&path))
    }

    /// Sauvegarde automatique au début de chaque tour (spec 024, Q5) : le dernier point de
    /// non-retour a fermé le tour et rien n'a été joué depuis.
    pub(super) fn autosave(&mut self) {
        if self.runner.undo_status() != UndoStatus::NothingSinceTurnStart {
            return;
        }
        let len = self.runner.log().len();
        if self.autosaved_len == Some(len) {
            return;
        }
        self.autosaved_len = Some(len);
        let Some(dir) = self.saves_dir.clone() else {
            return;
        };
        match self.write(&dir, save_auto) {
            Ok(_) => {
                if self.notice == Some(Notice::AutosaveFailed) {
                    self.notice = None;
                }
            }
            Err(error) => {
                log::error!("sauvegarde automatique impossible : {error}");
                self.notice = Some(Notice::AutosaveFailed);
            }
        }
    }

    /// Crée le dossier s'il manque, puis écrit la partie avec `writer`.
    fn write(
        &self,
        dir: &Path,
        writer: impl Fn(&Path, &SaveGame) -> Result<PathBuf, SaveError>,
    ) -> Result<PathBuf, SaveError> {
        fs::create_dir_all(dir).map_err(|error| SaveError::Io(error.to_string()))?;
        let game = SaveGame::from_runner(&self.runner, &saved_at(&(self.clock)()))?
            .with_game(self.game_id.clone(), self.played_seconds())
            .with_tutorial(self.tutorial().map(|step| step.id.to_string()))
            .with_explained(
                self.explanations
                    .as_ref()
                    .map(|seen| seen.iter().map(|id| id.to_string()).collect()),
            );
        writer(dir, &game)
    }

    pub(super) fn save_game(&mut self) {
        self.notice = Some(match self.save_copy() {
            Ok(name) => Notice::Saved(name),
            Err(error) => {
                log::error!("sauvegarde impossible : {error}");
                Notice::SaveFailed
            }
        });
    }

    pub(super) fn load_game(&mut self, index: usize) {
        let Some(entry) = self
            .load_entries
            .take()
            .and_then(|entries| entries.into_iter().nth(index))
        else {
            return;
        };
        match resume(&entry.path) {
            Ok(resumed) => {
                log::info!("partie chargée : {}", entry.path.display());
                self.autosaved_len = Some(resumed.runner.log().len());
                self.runner = resumed.runner;
                self.log_epoch += 1;
                self.loads += 1;
                self.seats = resumed.seats;
                self.ai_gate = resumed.gate;
                self.ai_hold = Duration::ZERO;
                self.hurried = None;
                // Spec #313 (C13) : la partie chargée reprend sans pause.
                self.ai_pause = None;
                self.ai_pause_scanned = self.runner.log().len();
                self.ai_before = None;
                self.ai_move = None;
                self.revealed = None;
                self.game_id = resumed.game_id;
                self.played = Duration::from_secs(resumed.played_seconds);
                // Spec #156, L2 : le tutoriel suit sa partie.
                self.tutorial = resumed.tutorial;
                self.tutorial_played = false;
                self.stop_explanations();
                self.score_recorded = false;
                self.phase = Phase::Playing;
                self.mode = ScreenMode::Normal;
                self.notice = None;
                self.score_closed = false;
                self.offers_open = false;
                self.recruit_open = None;
                self.walk = None;
                self.walk_log_from = None;
                self.departure = DepartureTracker::from_log_len(self.runner.log().len());
                self.dummy_turn = DummyTurnTracker::from_log_len(self.runner.log().len());
                self.last_human = PlayerId::SOLO;
                self.note_screen_human();
                self.resume_duel_results();
                if let Some(seen) = resumed.explained {
                    self.start_explanations(seen);
                }
            }
            Err(error) => {
                log::error!(
                    "chargement impossible de {} : {error}",
                    entry.path.display()
                );
                self.notice = Some(Notice::LoadFailed);
            }
        }
    }
}

/// Une partie reprise d'une sauvegarde, avec son identifiant et son temps de jeu (spec #74).
pub(super) struct Resumed {
    pub(super) runner: GameRunner,
    pub(super) seats: Vec<SeatHandle>,
    pub(super) gate: std::rc::Rc<AiGate>,
    pub(super) game_id: GameId,
    pub(super) played_seconds: u64,
    pub(super) tutorial: Option<usize>,
    /// Spec #157 : les explications comprises, identifiants inconnus écartés (C13).
    pub(super) explained: Option<Vec<&'static str>>,
}

pub(super) fn resume(path: &Path) -> Result<Resumed, LoadError> {
    let game = load(path)?;
    // Spec #192, #200 : un joueur par héros de la partie sauvegardée, humain ou ordinateur ;
    // l'ordinateur reprend graine par la taille du journal (C6).
    let config = game.events.first().and_then(|saved| match &saved.event {
        Event::GameStarted { config } => Some(config.clone()),
        _ => None,
    });
    let (players, seats, gate) = ai::seats_for(config.as_ref(), game.events.len() as u64);
    let game_id = game.game_id();
    let played_seconds = game.played_seconds;
    let tutorial = game
        .tutorial_step
        .as_ref()
        .and_then(|id| TUTORIAL_SCRIPT.iter().position(|step| step.id == id));
    // Spec #472 : un tutoriel dont l'étape n'existe plus continue en partie libre, expliquée.
    let was_tutorial = game.tutorial.is_some() || game.tutorial_step.is_some();
    let explained = match &game.explained {
        Some(ids) => Some(
            ids.iter()
                .filter_map(|id| crate::explanation::explanation(id).map(|known| known.id))
                .collect(),
        ),
        None => (was_tutorial && tutorial.is_none()).then(Vec::new),
    };
    let runner = game.resume(players)?;
    Ok(Resumed {
        runner,
        seats,
        gate,
        game_id,
        played_seconds,
        tutorial,
        explained,
    })
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}
