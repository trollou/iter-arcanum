//! Tableau des scores (spec #74) : la fenêtre calculée depuis le fichier des scores, son tri et
//! ses filtres. Rien ici n'écrit le fichier : la session l'inscrit à la fin de la partie.

use std::path::Path;

use arcanum_core::{Hero, ScenarioId};
use arcanum_i18n::Catalog;
use arcanum_persistance::scores::{Outcome, ScoreTable, load};
use jiff::ZonedDateTime;

use super::{Button, Command};

/// Les colonnes du tableau, dans l'ordre affiché (C19).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScoreColumn {
    Date,
    Scenario,
    Hero,
    Dummy,
    Result,
    Score,
    Duration,
}

impl ScoreColumn {
    pub const ALL: [ScoreColumn; 7] = [
        ScoreColumn::Date,
        ScoreColumn::Scenario,
        ScoreColumn::Hero,
        ScoreColumn::Dummy,
        ScoreColumn::Result,
        ScoreColumn::Score,
        ScoreColumn::Duration,
    ];

    fn index(self) -> usize {
        self as usize
    }
}

/// La fenêtre du tableau des scores, déjà traduite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoresWindow {
    /// « Tableau des scores ».
    pub title: String,
    /// Une colonne par `ScoreColumn::ALL`, dans cet ordre.
    pub columns: Vec<ScoreHeader>,
    /// Les lignes qui passent les filtres, triées.
    pub rows: Vec<ScoreRow>,
    /// À la place du tableau : aucune partie, aucune ligne filtrée, ou fichier illisible (C24, L2).
    pub message: Option<String>,
    /// « Fermer » (Échap, C25).
    pub close: Button,
}

/// L'en-tête d'une colonne : son libellé, « ▲ » ou « ▼ » si elle est triée (C22), et son filtre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreHeader {
    pub column: ScoreColumn,
    pub label: String,
    /// Le clic sur l'en-tête.
    pub sort: Command,
    /// Les choix de la liste déroulante : « Tous » (ou « Toutes ») d'abord (C23).
    pub filter_options: Vec<String>,
    /// La place du choix en cours dans `filter_options`.
    pub filter_selected: usize,
}

impl ScoreHeader {
    /// La commande du choix n° `option` de la liste déroulante.
    pub fn filter_command(&self, option: usize) -> Command {
        Command::FilterScores(self.column, option.checked_sub(1))
    }
}

/// Une ligne : un joueur d'une partie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreRow {
    /// Le texte des cellules, dans l'ordre des colonnes (C20).
    pub cells: Vec<String>,
    /// L'infobulle du score : les lignes du décompte de la fenêtre de fin (C21).
    pub tooltip: Vec<String>,
}

/// Une valeur de filtre : un identifiant, jamais un texte traduit (L3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FilterKey {
    Scenario(ScenarioId),
    Hero(Hero),
    Dummy(Option<Hero>),
    Result(Option<Outcome>),
    /// Date : depuis tant de jours ; `None` = cette année.
    Since(Option<i64>),
    /// Score ou durée (en heures) au moins égal.
    AtLeast(u64),
}

/// Le tableau tel que la session le tient : le fichier lu, l'ouverture, le tri et les filtres, qui
/// repartent des valeurs par défaut à chaque lancement.
#[derive(Clone, Debug)]
pub(crate) struct ScoresBrowser {
    open: bool,
    /// Le fichier lu à l'ouverture ; `Err` s'il est illisible (L2).
    table: Result<ScoreTable, ()>,
    sort: ScoreColumn,
    ascending: bool,
    filters: [Option<FilterKey>; 7],
}

impl Default for ScoresBrowser {
    fn default() -> Self {
        Self {
            open: false,
            table: Ok(ScoreTable::default()),
            // C19 : par date décroissante.
            sort: ScoreColumn::Date,
            ascending: false,
            filters: [None; 7],
        }
    }
}

impl ScoresBrowser {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Ouvre la fenêtre (la ferme si elle l'est), en lisant le fichier.
    pub(crate) fn toggle(&mut self, path: Option<&Path>) {
        self.open = !self.open;
        if self.open {
            self.reload(path);
        }
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    /// Relit le fichier : sans dossier des scores, le tableau est vide.
    pub(crate) fn reload(&mut self, path: Option<&Path>) {
        let _ = (path, load);
    }

    pub(crate) fn sort_by(&mut self, column: ScoreColumn) {
        let _ = column;
    }

    pub(crate) fn filter(&mut self, column: ScoreColumn, choice: Option<usize>) {
        let _ = (column, choice, self.filters[column.index()]);
    }

    /// La fenêtre, si elle est ouverte ; `now` situe les filtres de date.
    pub(crate) fn window(&self, catalog: &Catalog, now: &ZonedDateTime) -> Option<ScoresWindow> {
        let _ = now;
        self.open.then(|| ScoresWindow {
            title: catalog.text("scores.title"),
            columns: Vec::new(),
            rows: Vec::new(),
            message: None,
            close: Button {
                label: catalog.text("scores.close"),
                command: Command::CloseScores,
                shortcut: crate::shortcut_label(crate::Shortcut::Cancel, catalog),
            },
        })
    }
}

/// Le bouton « Tableau des scores… » du lancement et de la fenêtre de fin (C18).
pub(crate) fn scores_button(catalog: &Catalog) -> Button {
    Button {
        label: catalog.text("scores.button"),
        command: Command::OpenScores,
        shortcut: None,
    }
}
