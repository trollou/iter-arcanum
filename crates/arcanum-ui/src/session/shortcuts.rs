//! Les raccourcis clavier de la partie (specs 016, 031, 050) : aiguillage vers la fenêtre ouverte ou le plateau.

use super::*;

impl GameSession {
    /// Raccourci clavier, aiguillé vers la fenêtre ouverte : chargement, fin de partie, fenêtre de
    /// choix, défausse ou Offres, sinon le plateau.
    pub fn shortcut(&mut self, shortcut: Shortcut) {
        // La fenêtre de chargement passe avant tout : Échap la ferme, les autres touches attendent.
        if self.load_entries.is_some() {
            if shortcut == Shortcut::Cancel {
                self.command(Command::CloseLoad);
            }
            return;
        }
        // Spec #192 (C17, C18) : pendant le bandeau, Entrée montre la main ; seules les touches du
        // Menu agissent encore.
        if self.hand_over().is_some() {
            match shortcut {
                Shortcut::Confirm | Shortcut::RevealHand => self.command(Command::RevealHand),
                Shortcut::Save => self.command(Command::Save),
                Shortcut::OpenLoad => self.command(Command::OpenLoad),
                // Issue #322 : Échap ferme les fenêtres de consultation ouvertes.
                Shortcut::Cancel => {
                    self.close_window();
                }
                _ => {}
            }
            return;
        }
        // Spec #313 (C8, C10) : pendant la pause, Entrée vaut « Suivant » ; seules les touches du
        // Menu et Échap (fenêtres de consultation) agissent encore.
        if self.ai_pause.is_some() {
            match shortcut {
                Shortcut::Confirm => self.command(Command::EndAiPause),
                Shortcut::Save => self.command(Command::Save),
                Shortcut::OpenLoad => self.command(Command::OpenLoad),
                Shortcut::Cancel => {
                    self.close_window();
                }
                _ => {}
            }
            return;
        }
        // Spec #200 (C20) : Espace vaut « Accélérer » pendant le tour de l'ordinateur.
        if shortcut == Shortcut::RevealHand && self.ai_playing().is_some() {
            self.command(Command::HurryAi);
            return;
        }
        // Spec #252 (C25, L4) : pendant le panneau de résultat, Entrée vaut « Continuer ».
        if self.shown_result().is_some() {
            match shortcut {
                Shortcut::Confirm => self.command(Command::CloseDuelResult),
                Shortcut::Undo => self.command(Command::Undo),
                Shortcut::Save => self.command(Command::Save),
                Shortcut::OpenLoad => self.command(Command::OpenLoad),
                _ => {}
            }
            return;
        }
        // Spec 063 : Échap ferme la fenêtre de fin, comme « Voir le plateau ».
        if shortcut == Shortcut::Cancel && !self.score_closed && self.view().final_score.is_some() {
            self.command(Command::CloseScore);
            return;
        }
        // Spec #156 : Entrée vaut « Suivant » ou « Terminer le tutoriel » de la bulle.
        if shortcut == Shortcut::Confirm
            && (self.explanation.is_some()
                || matches!(
                    self.tutorial().map(|step| step.kind),
                    Some(StepKind::Next | StepKind::Finish)
                ))
        {
            self.command(Command::TutorialNext);
            return;
        }
        // Pendant une fenêtre de choix, Annuler, Enregistrer, Charger et Nouvelle partie gardent
        // leur effet ; les autres touches vont à la fenêtre.
        let global = matches!(
            shortcut,
            Shortcut::Undo | Shortcut::Save | Shortcut::OpenLoad | Shortcut::NewGame
        );
        if !global && self.choice_window_shortcut(shortcut) {
            return;
        }
        if shortcut == Shortcut::Cancel && self.close_window() {
            return;
        }
        self.board_shortcut(shortcut);
    }

    /// Donne la touche à la fenêtre de choix ouverte, la plus prioritaire d'abord ; `false` s'il
    /// n'y en a pas.
    pub(super) fn choice_window_shortcut(&mut self, shortcut: Shortcut) -> bool {
        if self.view().crystal_choices > 0 {
            self.crystal_shortcut(shortcut);
        } else if self.is_choosing_artifact() {
            // Spec 041 : 1 et 2 prennent un artefact tiré, dans l'ordre du tirage.
            if let Shortcut::Take(place) = shortcut {
                self.take_nth(place, |action| {
                    matches!(action, Action::TakeArtifact { .. })
                });
            }
        } else if self.is_choosing_spell() {
            // Spec 043 : 1, 2 et 3 prennent un sort de l'offre.
            if let Shortcut::Take(place) = shortcut {
                self.take_nth(place, |action| matches!(action, Action::TakeSpell { .. }));
            }
        } else if !self.view().skill_choice.is_empty() {
            // Spec #20 : la fenêtre du niveau pair.
            self.level_shortcut(shortcut);
        } else if self.is_choosing_advanced_action() {
            // Spec 050 : 1, 2 et 3 prennent une carte ; O, Échap, Fin et Entrée n'agissent pas.
            if let Shortcut::Take(place) = shortcut {
                self.take_nth(place, |action| {
                    matches!(action, Action::GainAdvancedAction { .. })
                });
            }
        } else if self.is_choosing_unit_reward() {
            self.unit_reward_shortcut(shortcut);
        } else if !self.view().tactic_choice.is_empty() {
            self.tactic_shortcut(shortcut);
        } else {
            return false;
        }
        true
    }

    /// Spec 044 : pendant le choix de la couleur du cristal, 1 à 4 choisissent rouge, bleu, blanc,
    /// vert ; les autres touches de jeu n'agissent pas.
    pub(super) fn crystal_shortcut(&mut self, shortcut: Shortcut) {
        if let Shortcut::Take(place) = shortcut
            && let Some(&color) = BasicColor::ALL.get(usize::from(place).wrapping_sub(1))
            && let Some(index) = self
                .legal_actions()
                .iter()
                .position(|action| *action == Action::ChooseCrystalColor { color })
        {
            self.command(Command::Play(index));
        }
    }

    /// Spec 045 : pendant le choix de l'unité de récompense, 1, 2 et 3 prennent une unité de
    /// l'offre (ou ouvrent le choix de l'unité à renvoyer) ; Échap quitte ce choix-là.
    pub(super) fn unit_reward_shortcut(&mut self, shortcut: Shortcut) {
        match shortcut {
            Shortcut::Take(place) => self.take_unit_reward(place),
            Shortcut::Cancel => self.command(Command::CancelChoice),
            _ => {}
        }
    }

    /// Échap ferme la fenêtre de la défausse (spec 073), puis celle des Offres (spec 050), avant
    /// tout mode ; `false` si aucune n'est ouverte.
    pub(super) fn close_window(&mut self) -> bool {
        if self.discard_open || self.dummy_discard_open || self.player_discard_open.is_some() {
            self.command(Command::CloseDiscard);
        } else if self.previous_turn_open.is_some() {
            self.command(Command::ClosePreviousTurn);
        } else if self.offers_open {
            self.offers_open = false;
        } else if self.shown_hands_open() {
            // Spec #206 (C62) : Échap vaut « Fermer » sur les mains montrées.
            self.command(Command::CloseShownHands);
        } else if self.recruit_open.is_some() {
            // Spec #355, C17 : après les fenêtres.
            self.recruit_open = None;
        } else {
            return false;
        }
        true
    }

    /// Une touche sur le plateau, sans fenêtre : Fin seulement hors des modes ; Entrée en mode fin
    /// du tour, ou hors des modes pour valider l'attaque ou la parade en cours.
    pub(super) fn board_shortcut(&mut self, shortcut: Shortcut) {
        match (shortcut, &self.mode) {
            (Shortcut::Offers, ScreenMode::Normal) => self.offers_open = !self.offers_open,
            // Spec 073 : D ouvre et ferme la fenêtre de la défausse, hors des modes.
            (Shortcut::Discard, ScreenMode::Normal) => {
                if self.discard_open || self.dummy_discard_open || self.player_discard_open.is_some()
                {
                    self.command(Command::CloseDiscard);
                } else {
                    self.command(Command::OpenDiscard);
                }
            }
            (Shortcut::EndTurn, ScreenMode::Normal) => self.command(Command::OpenEndTurn),
            // Spec 040 : I, quand le bouton « Interagir avec les habitants » est actif.
            (Shortcut::Interact, ScreenMode::Normal) => {
                if let Some(index) = self
                    .legal_actions()
                    .iter()
                    .position(|action| *action == Action::Interact)
                {
                    self.command(Command::Play(index));
                }
            }
            // Spec 044 : E, quand le bouton « Entrer dans » est actif ; sur un autel, l'offrande
            // (spec 045 : une ruine a l'un ou l'autre).
            (Shortcut::EnterSite, ScreenMode::Normal) => {
                self.command(Command::OpenAdventure);
                self.command(Command::OpenAltar);
            }
            // Spec 045 : 1 à 9 choisissent le paiement de l'offrande.
            (Shortcut::Take(place), ScreenMode::PayingTribute) => {
                self.take_nth(place, |action| {
                    matches!(action, Action::PayAltarTribute { .. })
                });
            }
            (Shortcut::Confirm, ScreenMode::EndingTurn(_)) => self.command(Command::ConfirmEndTurn),
            // Spec 031, Q8 : Entrée valide l'attaque ou la parade en cours ; spec 070 : pas si elle
            // ne suffit pas.
            (Shortcut::Confirm, ScreenMode::Normal) => {
                if self.cancel_in_progress().is_some() {
                    return;
                }
                let legal = self.legal_actions();
                // Spec #252 (C2) : dans le combat entre joueurs, le bouton principal du bandeau.
                let duel = self.view().duel.and_then(|duel| {
                    crate::screen::duel_main_action(&duel, &legal)
                        .filter(|(_, enter)| *enter)
                        .and_then(|(wanted, _)| legal.iter().position(|action| *action == wanted))
                });
                if let Some(index) = duel {
                    self.command(Command::Play(index));
                } else if let Some(command) =
                    // Spec #277 (C16) : le bouton principal du combat contre les monstres.
                    crate::screen::primary_command(&self.view(), &legal, self.undo_status())
                {
                    self.command(command);
                }
            }
            // Spec 070 : Échap annule l'attaque ou la parade insuffisante.
            (Shortcut::Cancel, ScreenMode::Normal) if self.cancel_in_progress().is_some() => {
                if let Some(command) = self.cancel_in_progress() {
                    self.command(command);
                }
            }
            // Issue #367 : Échap replie le menu du site, comme le bouton bulle, sans le rouvrir.
            (Shortcut::Cancel, ScreenMode::Normal)
                if self.view().interaction.is_some() && !self.site_menu_folded =>
            {
                self.command(Command::ToggleSiteMenu);
            }
            (Shortcut::Cancel, _) => self.command(Command::CancelChoice),
            (Shortcut::Undo, _) => self.command(Command::Undo),
            (Shortcut::Save, _) => self.command(Command::Save),
            (Shortcut::OpenLoad, _) => self.command(Command::OpenLoad),
            (
                Shortcut::EndTurn
                | Shortcut::Confirm
                | Shortcut::NewGame
                | Shortcut::Offers
                | Shortcut::Take(_)
                | Shortcut::Interact
                | Shortcut::EnterSite
                | Shortcut::Discard
                | Shortcut::Quit
                | Shortcut::Fullscreen
                | Shortcut::Preferences
                // Spec 078 : les flèches ne servent qu'à l'écran de nouvelle partie.
                | Shortcut::PreviousChoice
                | Shortcut::NextChoice
                | Shortcut::PreviousStep
                | Shortcut::RevealHand
                | Shortcut::NextStep,
                _,
            ) => {}
        }
    }

    /// Spec 060 : une touche pendant le choix de la tactique.
    pub(super) fn tactic_shortcut(&mut self, shortcut: Shortcut) {
        let legal = self.legal_actions();
        match (shortcut, &self.mode) {
            (Shortcut::Take(place), _) => {
                if let Some(tactic) = self
                    .view()
                    .tactic_choice
                    .iter()
                    .find(|(tactic, _)| tactic.number() == place)
                    .map(|(tactic, _)| *tactic)
                    .filter(|&tactic| legal.contains(&Action::ChooseTactic { tactic }))
                {
                    self.command(Command::SelectTactic(tactic));
                }
            }
            (Shortcut::Confirm, ScreenMode::ChoosingTactic(tactic)) => {
                let wanted = Action::ChooseTactic { tactic: *tactic };
                if let Some(index) = legal.iter().position(|action| *action == wanted) {
                    self.command(Command::Play(index));
                }
            }
            _ => {}
        }
    }

    /// Joue la `place`-ième (à partir de 1) des actions légales qui vérifient `wanted`, s'il y en a
    /// autant.
    pub(super) fn take_nth(&mut self, place: u8, wanted: fn(&Action) -> bool) {
        if let Some(index) = self
            .legal_actions()
            .iter()
            .enumerate()
            .filter(|(_, action)| wanted(action))
            .nth(usize::from(place).saturating_sub(1))
            .map(|(index, _)| index)
        {
            self.command(Command::Play(index));
        }
    }

    /// Prend la `place`-ième (à partir de 1) unité de l'offre proposée en récompense ; sans jeton
    /// libre, ouvre le choix de l'unité à renvoyer (spec 045, C39).
    pub(super) fn take_unit_reward(&mut self, place: u8) {
        let legal = self.legal_actions();
        let mut offered = Vec::new();
        for action in &legal {
            if let Action::TakeUnitReward { unit, .. } = action
                && !offered.contains(unit)
            {
                offered.push(*unit);
            }
        }
        let Some(&unit) = offered.get(usize::from(place).wrapping_sub(1)) else {
            return;
        };
        let free = Action::TakeUnitReward {
            unit,
            disband: None,
        };
        match legal.iter().position(|action| *action == free) {
            Some(index) => self.command(Command::Play(index)),
            None => self.command(Command::ChooseDisband(unit)),
        }
    }
}
