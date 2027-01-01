//! Écran de nouvelle partie (specs 065 et 078) : assistant en deux étapes, Scénario puis Héros,
//! avec la liste à gauche et la fiche à droite, calculé sans egui.

use arcanum_core::{
    AiLevel, AiSeat, BasicAction, BasicColor, CardId, CityRule, Columns, DeedCard, DummyHeroChoice,
    DummyRule, GameConfig, Hero, MAX_MEGAPOLIS_LEVEL, MIN_MEGAPOLIS_LEVEL, MapShape, PlayerCount,
    Scenario, ScenarioId, Seat,
};
use arcanum_i18n::Catalog;
use arcanum_persistance::SaveSummary;
use arcanum_players::ai_seed;
use eframe::egui::Color32;

use crate::controls::summary_without_date;
use crate::screen::{
    card_effect_texts, card_strong_text, megapolis_level_text, scenario_levels_text, signed,
};
use crate::{
    Button, Command, Illustration, ImageId, Shortcut, hero_color, hero_illustration, hero_image,
    shortcut_label,
};

/// La plus grande graine, `u64::MAX`, a 20 chiffres (L7).
pub const SEED_MAX_CHARS: usize = 20;

/// Étape de l'écran (spec 078) : une seule montrée à la fois, dans l'ordre du livret (MKUE p. 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NewGameStep {
    Scenario,
    /// Spec #192 (D4) : le nombre de joueurs et leurs noms.
    Players,
    Hero,
    /// Spec #442 : le plateau et les cités.
    Board,
    /// Spec 061 : les options du scénario (le joueur fantôme).
    Options,
}

impl NewGameStep {
    pub const ALL: [NewGameStep; 5] = [
        NewGameStep::Scenario,
        NewGameStep::Players,
        NewGameStep::Hero,
        NewGameStep::Board,
        NewGameStep::Options,
    ];
}

/// Spec #192 : le plus grand nombre de joueurs (MKUE p. 2 : 1 à 4).
pub const MAX_PLAYERS: usize = 4;

/// Spec #192 (C10) : un nom a 20 caractères au plus.
pub const NAME_MAX_CHARS: usize = 20;

/// Spec #200 : un siège de l'étape Joueurs, humain (par défaut) ou ordinateur et son niveau.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeatChoice {
    #[default]
    Human,
    Ai(AiLevel),
}

/// Spec #192 : un joueur de l'étape Joueurs, son nom tel que saisi et son héros ; spec #200 : son
/// siège.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerEntry {
    pub name: String,
    pub hero: Hero,
    pub seat: SeatChoice,
}

impl PlayerEntry {
    /// Un joueur humain sans nom.
    pub fn new(hero: Hero) -> Self {
        Self {
            name: String::new(),
            hero,
            seat: SeatChoice::Human,
        }
    }
}

/// Spec #200 (C25, C29) : un ordinateur sans nom prend « Ordinateur n » (sa place), écrit dans la
/// configuration au lancement, pour qu'il soit inscrit sous ce nom.
pub fn name_ai_seats(config: &mut GameConfig, catalog: &Catalog) {
    let names: Vec<String> = (0..MAX_PLAYERS)
        .map(|index| default_ai_name(index, catalog))
        .collect();
    name_ai_seats_with(config, &names);
}

/// Comme `name_ai_seats`, avec les noms par défaut déjà traduits, par place.
pub(crate) fn name_ai_seats_with(config: &mut GameConfig, names: &[String]) {
    for (index, seat) in config.seats.iter().enumerate() {
        if !matches!(seat, Seat::Ai(_)) {
            continue;
        }
        if config.player_names.len() <= index {
            config.player_names.resize(index + 1, String::new());
        }
        if let Some(name) = config.player_names.get_mut(index)
            && name.trim().is_empty()
            && let Some(default) = names.get(index)
        {
            name.clone_from(default);
        }
    }
}

/// « Ordinateur 2 » : le nom d'un ordinateur sans nom, d'après sa place (spec #200, C25).
pub(crate) fn default_ai_name(index: usize, catalog: &Catalog) -> String {
    catalog.format("player.default_ai_name", &[("n", &(index + 1).to_string())])
}

/// Spec #200 (L2) : le joueur `index` est le dernier humain parmi les joueurs actifs.
fn last_human(form: &NewGameForm, index: usize) -> bool {
    let players = active_players(form);
    players
        .get(index)
        .is_some_and(|player| player.seat == SeatChoice::Human)
        && players
            .iter()
            .filter(|player| player.seat == SeatChoice::Human)
            .count()
            == 1
}

/// Spec #200 (C26, L2) : « Humain », « Ordinateur » et la liste « Niveau » d'une ligne.
fn seat_buttons(form: &NewGameForm, index: usize, catalog: &Catalog) -> Option<SeatButtons> {
    let player = active_players(form).get(index)?;
    let locked = last_human(form, index);
    let level = match player.seat {
        SeatChoice::Ai(level) => Some(level),
        SeatChoice::Human => None,
    };
    Some(SeatButtons {
        human: SeatToggle {
            label: catalog.text("new_game.seat_human"),
            selected: level.is_none(),
            enabled: true,
            tooltip: None,
            command: Command::SetSeat(index, SeatChoice::Human),
        },
        ai: SeatToggle {
            label: catalog.text("new_game.seat_ai"),
            selected: level.is_some(),
            enabled: !locked,
            tooltip: locked.then(|| catalog.text("new_game.one_human")),
            // Spec #201 (D3) : Normal par défaut.
            command: Command::SetSeat(index, SeatChoice::Ai(level.unwrap_or(AiLevel::Normal))),
        },
        level_label: catalog.text("new_game.ai_level"),
        levels: level
            .map(|chosen| {
                AiLevel::ALL
                    .into_iter()
                    .map(|level| AiLevelOption {
                        label: catalog.text(ai_level_key(level)),
                        selected: level == chosen,
                        command: Command::SetAiLevel(index, level),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// La clé du nom d'un niveau de l'ordinateur (« Hasard »).
pub(crate) fn ai_level_key(level: AiLevel) -> &'static str {
    match level {
        AiLevel::Random => "ai.level.random",
        AiLevel::Easy => "ai.level.easy",
        AiLevel::Normal => "ai.level.normal",
        AiLevel::Hard => "ai.level.hard",
        AiLevel::Expert => "ai.level.expert",
    }
}

/// Spec #200 (C26, L2) : le siège `index` devient `seat` ; le dernier humain reste humain.
pub(crate) fn set_seat(form: &mut NewGameForm, index: usize, seat: SeatChoice) {
    if index >= active_players(form).len() || (seat != SeatChoice::Human && last_human(form, index))
    {
        return;
    }
    if let Some(player) = form.players.get_mut(index) {
        player.seat = seat;
    }
}

/// Spec #200 (C26) : le niveau d'un siège automatique.
pub(crate) fn set_ai_level(form: &mut NewGameForm, index: usize, level: AiLevel) {
    if let Some(player) = form.players.get_mut(index)
        && matches!(player.seat, SeatChoice::Ai(_))
    {
        player.seat = SeatChoice::Ai(level);
    }
}

/// Spec #200 (L2) : au moins un humain parmi les joueurs ; sinon, le premier le devient.
pub(crate) fn keep_one_human(form: &mut NewGameForm) {
    if form
        .players
        .iter()
        .all(|player| player.seat != SeatChoice::Human)
        && let Some(first) = form.players.first_mut()
    {
        first.seat = SeatChoice::Human;
    }
}

/// Ce que le joueur a coché et saisi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewGameForm {
    /// Spec #192 : 1 à 4 joueurs, dans l'ordre du choix des héros (MKUE p. 3) ; au moins un.
    pub players: Vec<PlayerEntry>,
    /// Spec #192 : le joueur dont l'étape Héros choisit le héros.
    pub selected_player: usize,
    pub scenario: ScenarioId,
    /// Texte du champ de la graine, tel que saisi.
    pub seed: String,
    /// Étape affichée (spec 078).
    pub step: NewGameStep,
    /// Spec 061, Q1 : avec le joueur fantôme, si le scénario en a un.
    pub dummy: bool,
    /// Spec 061, Q2 : le héros du fantôme, au hasard par défaut.
    pub dummy_hero: DummyHeroChoice,
    /// Spec #156 : partie guidée de Première reconnaissance, cochée par défaut (C2).
    pub tutorial: bool,
    /// Spec #274 (D1) : assaut coopératif de cité permis en Conquête à plusieurs, coché par défaut.
    pub cooperative_assault: bool,
    /// Spec #206 (D1) : compétences et sorts contre les autres joueurs, cochés par défaut.
    pub interactions: bool,
    /// Spec #438 (D1) : ce qui s'ajoute au niveau de toutes les cités, tel que choisi ; borné selon
    /// le scénario et les joueurs par `city_level_change`.
    pub city_level_change: i8,
    /// Spec #438 (D4) : cités au hasard, décochée par défaut.
    pub random_cities: bool,
    /// Spec #502 : la dernière cité révélée devient une Mégapole, décochée par défaut.
    pub megapolis: bool,
    /// Spec #502 (C26) : le niveau choisi pour elle ; `None` tant qu'on n'y a pas touché, il suit
    /// alors celui de la dernière cité.
    pub megapolis_level: Option<u8>,
    /// Spec #442 : la forme choisie, celle du scénario par défaut.
    pub shape: Option<MapShape>,
    pub tile_changes: [i8; 3],
    pub random_rotation: bool,
}

impl NewGameForm {
    /// Le héros du joueur sélectionné : celui de l'étape Héros (le premier en solo).
    pub fn hero(&self) -> Hero {
        self.players
            .get(selected_player(self))
            .map_or(Hero::Arythea, |player| player.hero)
    }
}

/// Spec #193 (C26) : le scénario se joue de 2 à 4 joueurs ; le bouton « 1 » est grisé.
pub(crate) fn several_only(form: &NewGameForm) -> bool {
    !Scenario::of(form.scenario).players().allows_solo()
}

/// Spec #198 (C33, D1) : le scénario se joue à `count` joueurs ; les coopérations à 2 ou 3.
pub(crate) fn count_allowed(form: &NewGameForm, count: usize) -> bool {
    Scenario::of(form.scenario).players().allows(count)
}

/// Spec #198 (C34, D5) : la partie du formulaire, à plusieurs, a un joueur fantôme (coopération).
fn several_with_dummy(form: &NewGameForm) -> bool {
    Scenario::of(form.scenario)
        .for_players(active_players(form).len())
        .dummy()
        != DummyRule::None
}

/// Spec #192 (L1) : le scénario ou le tutoriel impose un joueur ; la clé de la raison.
fn solo_lock(form: &NewGameForm) -> Option<&'static str> {
    if tutorial_applies(form) {
        Some("new_game.tutorial_locked")
    } else if !Scenario::of(form.scenario).players().allows_several() {
        Some("new_game.solo_only")
    } else {
        None
    }
}

/// Spec #192 (L1) : les joueurs de la partie ; un seul quand il est imposé, les lignes saisies
/// restant dans le formulaire.
pub fn active_players(form: &NewGameForm) -> &[PlayerEntry] {
    let count = if solo_lock(form).is_some() {
        1
    } else {
        form.players.len()
    };
    &form.players[..count.min(form.players.len())]
}

/// Spec #192 : la partie du formulaire a plusieurs joueurs.
fn several(form: &NewGameForm) -> bool {
    active_players(form).len() > 1
}

/// Spec #192 : l'indice du joueur dont l'étape Héros choisit le héros, parmi les joueurs actifs.
pub fn selected_player(form: &NewGameForm) -> usize {
    form.selected_player
        .min(active_players(form).len().saturating_sub(1))
}

/// Spec #192 (C9, L2) : le joueur actif, autre que `except`, qui a ce héros.
pub fn hero_taken_by(form: &NewGameForm, hero: Hero, except: usize) -> Option<usize> {
    active_players(form)
        .iter()
        .enumerate()
        .find(|(index, player)| *index != except && player.hero == hero)
        .map(|(index, _)| index)
}

/// Spec #192 (C8) : le premier héros de `Hero::ALL` qu'aucun joueur n'a.
pub fn first_free_hero(players: &[PlayerEntry]) -> Option<Hero> {
    Hero::ALL
        .into_iter()
        .find(|hero| players.iter().all(|player| player.hero != *hero))
}

/// Spec #192 (C10, L4) : le nom sans espaces de bord, coupé à 20 caractères ; vide s'il n'y a
/// que des espaces.
pub fn clean_name(name: &str) -> String {
    name.trim().chars().take(NAME_MAX_CHARS).collect()
}

/// Spec #192 (L4) : le nom d'un joueur du formulaire, ou « Joueur n » s'il est vide.
fn entry_name(index: usize, entry: &PlayerEntry, catalog: &Catalog) -> String {
    let name = clean_name(&entry.name);
    if name.is_empty() {
        catalog.format("player.default_name", &[("n", &(index + 1).to_string())])
    } else {
        name
    }
}

impl Default for NewGameForm {
    /// C1 : Arythea, Première reconnaissance, graine vide, étape Scénario.
    fn default() -> Self {
        Self {
            players: vec![PlayerEntry::new(Hero::Arythea)],
            selected_player: 0,
            scenario: ScenarioId::FirstReconnaissance,
            seed: String::new(),
            step: NewGameStep::Scenario,
            dummy: true,
            dummy_hero: DummyHeroChoice::Random,
            tutorial: true,
            cooperative_assault: true,
            interactions: true,
            city_level_change: 0,
            random_cities: false,
            megapolis: false,
            megapolis_level: None,
            shape: None,
            tile_changes: [0; 3],
            random_rotation: false,
        }
    }
}

/// La graine saisie n'est pas un entier de 0 à `u64::MAX` (C8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSeed;

/// Graine du champ : `None` s'il est vide (tirée de l'horloge), espaces autour ignorés (C7).
/// Seuls les chiffres sont acceptés : ni signe, ni virgule.
pub fn parse_seed(text: &str) -> Result<Option<u64>, InvalidSeed> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(InvalidSeed);
    }
    text.parse().map(Some).map_err(|_| InvalidSeed)
}

/// D'où s'ouvre l'écran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewGameContext {
    /// Au lancement, sans partie : le résumé de la sauvegarde automatique, si sa partie n'est
    /// pas terminée (C15).
    Launch { autosave: Option<SaveSummary> },
    /// Par-dessus une partie ; `finished` : elle est terminée, rien ne sera sauvegardé (C14).
    InGame { finished: bool },
}

/// Un héros de la liste, avec son illustration et son accroche (spec 078, C8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroChoice {
    pub hero: Hero,
    pub name: String,
    pub tagline: String,
    /// Portrait généré (C9b), à la place de `image` quand il est là.
    pub portrait: Illustration,
    pub image: ImageId,
    pub fallback: Color32,
    pub selected: bool,
    /// Spec #156, C4 : grisé quand le tutoriel impose Tovak.
    pub enabled: bool,
    pub command: Command,
}

/// Un scénario de la liste, avec son accroche (spec 078, C2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioChoice {
    pub scenario: ScenarioId,
    pub name: String,
    pub tagline: String,
    pub selected: bool,
    pub command: Command,
}

/// Un onglet de la barre d'étapes (C1, C7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepTab {
    pub step: NewGameStep,
    /// 1 ou 2, dessiné dans la pastille.
    pub number: u8,
    pub label: String,
    pub active: bool,
    pub command: Command,
}

/// Un fait de la fiche du scénario : « Durée », « 4 manches : … » (C3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetFact {
    pub label: String,
    pub value: String,
}

/// Une rubrique de fiche : un titre et ses puces (C3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetSection {
    pub title: String,
    pub bullets: Vec<String>,
}

/// La fiche du scénario coché (C3, C4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioSheet {
    pub name: String,
    pub flavor: String,
    /// Durée, Joueurs, Type.
    pub facts: Vec<SheetFact>,
    /// Objectif, Règles spéciales, Fin de partie, Décompte.
    pub sections: Vec<SheetSection>,
    /// « Pas encore dans le jeu : … », s'il y a lieu.
    pub missing: Option<String>,
}

/// Une carte propre sur la fiche du héros (C10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnCardSheet {
    pub card: BasicAction,
    pub name: String,
    /// « à la place de Rage ».
    pub replaces: String,
    pub color: BasicColor,
    pub basic_title: String,
    pub basic: String,
    /// « Renforcé (mana rouge) ».
    pub strong_title: String,
    pub strong: String,
}

/// La fiche du héros coché (C9, C10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroSheet {
    pub name: String,
    /// Portrait généré (C9b), à la place de `image` quand il est là.
    pub portrait: Illustration,
    pub image: ImageId,
    pub fallback: Color32,
    pub description: String,
    /// « Style de jeu » et ses puces.
    pub style: SheetSection,
    pub own_cards_title: String,
    pub own_cards: Vec<OwnCardSheet>,
}

/// Un héros de la liste déroulante du fantôme : « Au hasard », puis les trois autres (spec 061).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DummyHeroItem {
    pub choice: DummyHeroChoice,
    pub label: String,
    pub selected: bool,
    pub command: Command,
}

/// La case du joueur fantôme et la liste de son héros (spec 061, C41).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DummyOption {
    /// « Joueur fantôme », titre de la case et de l'aide.
    pub label: String,
    /// Spec 064, Q3 : fantôme obligatoire, « Ce scénario se joue avec le joueur fantôme. » à la
    /// place de la case.
    pub required: Option<String>,
    pub checked: bool,
    pub command: Command,
    /// Fiche de droite : ce qu'il fait, avec ou sans lui.
    pub help: String,
    /// « Héros du joueur fantôme ».
    pub hero_label: String,
    /// Le libellé du choix affiché.
    pub hero_selected: String,
    /// Grisée quand la case est décochée.
    pub hero_enabled: bool,
    pub heroes: Vec<DummyHeroItem>,
    /// Spec #156, C4 : « Imposé par le tutoriel. », case et liste grisées.
    pub locked: Option<String>,
}

/// Spec #156 : la case « Tutoriel » de l'étape Scénario, sous la fiche de Première
/// reconnaissance (C2, C7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TutorialOption {
    pub label: String,
    pub help: String,
    pub checked: bool,
    pub command: Command,
}

/// Une case de l'étape Options à plusieurs : « Assaut coopératif de cité » (spec #274), les
/// interactions (spec #206).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedOption {
    pub label: String,
    pub help: String,
    pub checked: bool,
    pub command: Command,
}

/// Spec #438 : « − » ou « + » du niveau des cités, grisé à la borne (C14).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CityLevelButton {
    pub enabled: bool,
    pub command: Command,
}

/// Spec #438 : la ligne « Niveau des cités » de l'étape Options (C11 à C14).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CityLevelOption {
    pub label: String,
    pub help: String,
    /// « +2 », « −1 », « 0 ».
    pub change: String,
    /// « Niveaux : 7, 10 », un niveau par cité.
    pub result: String,
    pub lower: CityLevelButton,
    pub raise: CityLevelButton,
}

/// Spec #502 : la case « Mégapole » de l'étape Options, et son compteur une fois cochée (C25 à C28).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MegapolisOption {
    pub case: CheckedOption,
    pub level: Option<MegapolisLevel>,
}

/// Spec #502 : le niveau de la Mégapole, entre « − » et « + ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MegapolisLevel {
    pub value: String,
    pub lower: CityLevelButton,
    pub raise: CityLevelButton,
}

/// Spec #442 : un compteur de tuiles, « Campagne [−] 8 [+] prévu : 7 ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileCounter {
    pub label: String,
    pub value: String,
    pub planned: Option<String>,
    pub lower: CityLevelButton,
    pub raise: CityLevelButton,
}

/// Spec #442 : le plateau de jeu, à l'étape Plateau.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardOption {
    pub shape_label: String,
    pub shape_help: String,
    pub shape: MapShape,
    pub shape_name: String,
    pub shapes: Vec<(String, bool, Command)>,
    pub tiles_label: String,
    pub tiles_help: String,
    pub tiles: Vec<TileCounter>,
    pub rotation: CheckedOption,
}

/// L'étape Options (spec 061) : la case du fantôme et les options du scénario.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionsSheet {
    /// Spec #442 : le plateau de jeu.
    pub board: Option<Box<BoardOption>>,
    pub dummy: Option<DummyOption>,
    pub none: Option<String>,
    /// Spec #274 : la case de l'assaut coopératif, en Conquête à plusieurs.
    pub cooperative_assault: Option<Box<CheckedOption>>,
    /// Spec #206 (C57) : les compétences et sorts contre les autres joueurs, en compétition.
    pub interactions: Option<Box<CheckedOption>>,
    /// Spec #438 : le niveau des cités, quand elles sont ouvertes.
    pub city_level: Option<Box<CityLevelOption>>,
    /// Spec #438 : les cités au hasard, quand elles sont ouvertes.
    pub random_cities: Option<Box<CheckedOption>>,
    /// Spec #502 : la Mégapole, dans les parties qui la permettent.
    pub megapolis: Option<Box<MegapolisOption>>,
}

/// La fiche de droite, selon l'étape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewGameSheet {
    Scenario(ScenarioSheet),
    Hero(HeroSheet),
    /// Spec 061 : la liste (case et héros) et l'aide, dessinées ensemble.
    Options(OptionsSheet),
}

/// Bouton « Commencer », grisé si la graine est invalide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartButton {
    pub label: String,
    pub enabled: bool,
    pub command: Command,
    /// « Entrée » (spec 071, C23).
    pub shortcut: Option<String>,
}

/// Spec #192 : un bouton du nombre de joueurs, 1 à 4 (C7, C8, L1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerCountButton {
    pub count: usize,
    pub label: String,
    pub selected: bool,
    /// Grisé quand le scénario ou le tutoriel impose un joueur (L1).
    pub enabled: bool,
    pub command: Command,
}

/// Spec #192 : la ligne d'un joueur de l'étape Joueurs, « Nom du joueur 2 » et son champ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRow {
    pub index: usize,
    pub label: String,
    /// « Joueur 2 », en indication dans le champ vide ; « Ordinateur 2 » pour un ordinateur
    /// (spec #200, C26).
    pub hint: String,
    pub name: String,
    /// Spec #200 (C26, L1) : « Humain », « Ordinateur » et le niveau ; absent quand le scénario
    /// impose un joueur.
    pub seat: Option<SeatButtons>,
}

/// Spec #200 (C26, L2) : un bouton bascule du siège.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatToggle {
    pub label: String,
    pub selected: bool,
    pub enabled: bool,
    /// « Il faut au moins un joueur humain. », sur « Ordinateur » grisé (L2).
    pub tooltip: Option<String>,
    pub command: Command,
}

/// Spec #200 (C26) : un niveau de la liste « Niveau ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiLevelOption {
    pub label: String,
    pub selected: bool,
    pub command: Command,
}

/// Spec #200 (C26) : sous le nom, « Humain » et « Ordinateur » ; pour un ordinateur, la liste
/// « Niveau ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatButtons {
    pub human: SeatToggle,
    pub ai: SeatToggle,
    /// « Niveau ».
    pub level_label: String,
    /// Les niveaux, pour un ordinateur ; vide pour un humain.
    pub levels: Vec<AiLevelOption>,
}

/// Spec #192 : l'étape Joueurs (C7, C8, L1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayersStep {
    /// « Nombre de joueurs ».
    pub count_label: String,
    pub counts: Vec<PlayerCountButton>,
    /// « Ce scénario se joue seul. » ou « Imposé par le tutoriel. » (L1).
    pub locked: Option<String>,
    pub rows: Vec<PlayerRow>,
}

/// Spec #192 : la pastille d'un joueur à l'étape Héros, « 1 Léa : Arythea » (C9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerChip {
    pub label: String,
    pub hero: Hero,
    pub selected: bool,
    pub command: Command,
    /// « 1 » à « 4 ».
    pub shortcut: Option<String>,
}

/// L'écran de nouvelle partie, déjà traduit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewGameScreen {
    pub title: String,
    pub step: NewGameStep,
    /// La barre d'étapes : Scénario puis Héros.
    pub steps: Vec<StepTab>,
    /// « Votre partie : ».
    pub recap_label: String,
    /// « Première reconnaissance · Arythea ».
    pub recap: String,
    /// « Scénarios » ou « Héros », selon l'étape.
    pub list_title: String,
    /// Spec #192 : l'étape Joueurs, quand elle est affichée.
    pub players: Option<PlayersStep>,
    /// Spec #192 : les pastilles des joueurs à l'étape Héros, à plusieurs seulement (C9).
    pub player_chips: Vec<PlayerChip>,
    /// Toujours calculées ; la liste de l'étape est dessinée.
    pub scenarios: Vec<ScenarioChoice>,
    pub heroes: Vec<HeroChoice>,
    pub sheet: NewGameSheet,
    /// Spec #156 : la case « Tutoriel », à l'étape Scénario de Première reconnaissance (C2, C7).
    pub tutorial: Option<TutorialOption>,
    /// Spec #156, C4 : « Le tutoriel se joue avec Tovak. », à l'étape Héros.
    pub hero_locked: Option<String>,
    /// « Suivant : choisir le héros », à l'étape Scénario seulement (C6).
    pub next: Option<Button>,
    pub seed_label: String,
    pub seed_hint: String,
    /// En rouge sous le champ quand la graine est invalide (C8).
    pub seed_invalid: Option<String>,
    /// Spec #156, C4 : « Imposé par le tutoriel. », champ de la graine grisé.
    pub seed_locked: Option<String>,
    /// En cours de partie non terminée : elle sera sauvegardée, puis remplacée.
    pub abandon_warning: Option<String>,
    /// Échec de la sauvegarde de la partie abandonnée (L2) ; rempli par la session.
    pub notice: Option<String>,
    pub start: StartButton,
    /// En cours de partie seulement (L3).
    pub cancel: Option<Button>,
    /// Au lancement, quand la sauvegarde automatique a une partie non terminée.
    pub continue_game: Option<Button>,
    /// Au lancement seulement.
    pub load: Option<Button>,
    /// « Préférences… », au lancement seulement, à côté de « Charger… » (spec 080, C23).
    pub preferences: Option<Button>,
    /// « Tableau des scores… », au lancement seulement, à côté de « Préférences… » (spec #74, C18).
    pub scores: Option<Button>,
}

pub fn new_game_screen(
    form: &NewGameForm,
    context: &NewGameContext,
    catalog: &Catalog,
) -> NewGameScreen {
    // Spec #156, C4 : le tutoriel impose Tovak, la graine et l'absence de fantôme.
    let tutorial = tutorial_applies(form);
    let locked = || tutorial.then(|| catalog.text("new_game.tutorial_locked"));
    let selected = selected_player(form);
    let heroes = Hero::ALL
        .into_iter()
        .map(|hero| {
            // Spec #192 (C9, L2) : le héros d'un autre joueur s'échange, « Échanger avec
            // Sam » (issue #364).
            let taken = hero_taken_by(form, hero, selected);
            HeroChoice {
                hero,
                name: catalog.text(hero.label_key()),
                tagline: match taken {
                    Some(index) => catalog.format(
                        "new_game.hero_swap",
                        &[("name", &entry_name(index, &form.players[index], catalog))],
                    ),
                    None => catalog.text(&sheet_key(hero.label_key(), "tagline")),
                },
                portrait: hero_illustration(hero),
                image: hero_image(hero),
                fallback: hero_color(hero),
                selected: shown_hero(form) == hero,
                enabled: !tutorial || hero == crate::tutorial::TUTORIAL_HERO,
                command: Command::ChooseHero(hero),
            }
        })
        .collect();
    let scenarios = ScenarioId::ALL
        .into_iter()
        .map(|scenario| ScenarioChoice {
            scenario,
            name: catalog.text(scenario.label_key()),
            tagline: catalog.text(&sheet_key(scenario.label_key(), "tagline")),
            selected: form.scenario == scenario,
            command: Command::ChooseScenario(scenario),
        })
        .collect();
    let valid = tutorial || parse_seed(&form.seed).is_ok();
    let button = |key: &str, command| Button {
        label: catalog.text(key),
        command,
        shortcut: None,
    };
    let (abandon_warning, cancel, continue_game, load) = match context {
        NewGameContext::Launch { autosave } => (
            None,
            None,
            autosave.as_ref().map(|summary| Button {
                label: catalog.format(
                    "new_game.continue",
                    &[("summary", &summary_without_date(summary, catalog))],
                ),
                command: Command::ContinueGame,
                shortcut: None,
            }),
            Some(button("new_game.load", Command::OpenLoad)),
        ),
        NewGameContext::InGame { finished } => (
            (!finished).then(|| catalog.text("new_game.abandon_warning")),
            Some(Button {
                shortcut: shortcut_label(Shortcut::Cancel, catalog),
                ..button("new_game.cancel", Command::CancelNewGame)
            }),
            None,
            None,
        ),
    };
    NewGameScreen {
        title: catalog.text("new_game.title"),
        step: form.step,
        steps: step_tabs(form.step, catalog),
        recap_label: catalog.text("new_game.recap"),
        recap: recap(form, catalog),
        list_title: catalog.text(match form.step {
            NewGameStep::Scenario => "new_game.scenarios",
            NewGameStep::Players => "new_game.step_players",
            NewGameStep::Hero => "new_game.heroes",
            NewGameStep::Board => "new_game.step_board",
            NewGameStep::Options => "new_game.step_options",
        }),
        players: (form.step == NewGameStep::Players).then(|| players_step(form, catalog)),
        player_chips: if form.step == NewGameStep::Hero && several(form) {
            player_chips(form, catalog)
        } else {
            Vec::new()
        },
        scenarios,
        heroes,
        sheet: match form.step {
            NewGameStep::Scenario | NewGameStep::Players => {
                NewGameSheet::Scenario(scenario_sheet_for(form.scenario, several(form), catalog))
            }
            NewGameStep::Hero => NewGameSheet::Hero(hero_sheet(shown_hero(form), catalog)),
            NewGameStep::Board | NewGameStep::Options => {
                NewGameSheet::Options(options_sheet(form, catalog))
            }
        },
        tutorial: (form.step == NewGameStep::Scenario
            && form.scenario == ScenarioId::FirstReconnaissance)
            .then(|| TutorialOption {
                label: catalog.text("new_game.tutorial"),
                help: catalog.text("new_game.tutorial_help"),
                checked: form.tutorial,
                command: Command::ToggleTutorial,
            }),
        hero_locked: tutorial.then(|| catalog.text("new_game.tutorial_hero")),
        // Spec #192 (C6) : « Suivant » aux étapes Scénario et Joueurs.
        next: match form.step {
            NewGameStep::Scenario => Some(("new_game.next_players", NewGameStep::Players)),
            NewGameStep::Players => Some(("new_game.next", NewGameStep::Hero)),
            NewGameStep::Hero | NewGameStep::Board | NewGameStep::Options => None,
        }
        .map(|(key, step)| Button {
            label: catalog.text(key),
            command: Command::ChooseStep(step),
            shortcut: None,
        }),
        seed_label: catalog.text("new_game.seed"),
        seed_hint: catalog.text("new_game.seed_hint"),
        seed_invalid: (!valid).then(|| catalog.text("new_game.seed_invalid")),
        seed_locked: locked(),
        abandon_warning,
        notice: None,
        start: StartButton {
            label: catalog.text("new_game.start"),
            enabled: valid,
            command: Command::StartNewGame,
            shortcut: shortcut_label(Shortcut::Confirm, catalog),
        },
        cancel,
        continue_game,
        load,
        // Spec 080, C23 : au lancement, à côté de « Charger… ».
        preferences: matches!(context, NewGameContext::Launch { .. }).then(|| Button {
            shortcut: shortcut_label(Shortcut::Preferences, catalog),
            ..button("preferences.button", Command::OpenPreferences)
        }),
        // Spec #74, C18 : au lancement, à côté de « Préférences… ».
        scores: matches!(context, NewGameContext::Launch { .. })
            .then(|| crate::screen::scores_button(catalog)),
    }
}

/// Spec #192 (C7, C8, L1) : le nombre de joueurs et une ligne par joueur.
fn players_step(form: &NewGameForm, catalog: &Catalog) -> PlayersStep {
    let lock = solo_lock(form);
    let players = active_players(form);
    PlayersStep {
        count_label: catalog.text("new_game.player_count"),
        counts: (1..=MAX_PLAYERS)
            .map(|count| PlayerCountButton {
                count,
                label: count.to_string(),
                selected: players.len() == count,
                enabled: lock.is_none() && count_allowed(form, count),
                command: Command::SetPlayerCount(count),
            })
            .collect(),
        locked: lock
            .or(
                (Scenario::of(form.scenario).players() == PlayerCount::Cooperative)
                    .then_some("new_game.cooperative_only"),
            )
            .or(several_only(form).then_some("new_game.several_only"))
            .map(|key| catalog.text(key)),
        rows: players
            .iter()
            .enumerate()
            .map(|(index, player)| {
                let n = (index + 1).to_string();
                PlayerRow {
                    index,
                    label: catalog.format("new_game.player_name", &[("n", &n)]),
                    hint: match player.seat {
                        SeatChoice::Human => catalog.format("player.default_name", &[("n", &n)]),
                        SeatChoice::Ai(_) => default_ai_name(index, catalog),
                    },
                    name: player.name.clone(),
                    // L1 : un joueur imposé n'a pas de siège à choisir.
                    seat: lock
                        .is_none()
                        .then(|| seat_buttons(form, index, catalog))
                        .flatten(),
                }
            })
            .collect(),
    }
}

/// Spec #192 (C9) : « 1 Léa : Arythea », une pastille par joueur, la sélectionnée en évidence.
fn player_chips(form: &NewGameForm, catalog: &Catalog) -> Vec<PlayerChip> {
    let selected = selected_player(form);
    active_players(form)
        .iter()
        .enumerate()
        .map(|(index, player)| PlayerChip {
            label: catalog.format(
                "new_game.player_chip",
                &[
                    ("n", &(index + 1).to_string()),
                    ("name", &entry_name(index, player, catalog)),
                    ("hero", &catalog.text(player.hero.label_key())),
                ],
            ),
            hero: player.hero,
            selected: index == selected,
            command: Command::SelectPlayer(index),
            shortcut: u8::try_from(index + 1)
                .ok()
                .and_then(|n| shortcut_label(Shortcut::Take(n), catalog)),
        })
        .collect()
}

/// La barre d'étapes : un onglet par étape, l'affichée active (C1, C7).
fn step_tabs(current: NewGameStep, catalog: &Catalog) -> Vec<StepTab> {
    NewGameStep::ALL
        .into_iter()
        .zip(1..)
        .map(|(step, number)| StepTab {
            step,
            number,
            label: catalog.text(match step {
                NewGameStep::Scenario => "new_game.scenario",
                NewGameStep::Players => "new_game.step_players",
                NewGameStep::Hero => "new_game.hero",
                NewGameStep::Board => "new_game.step_board",
                NewGameStep::Options => "new_game.step_options",
            }),
            active: step == current,
            command: Command::ChooseStep(step),
        })
        .collect()
}

/// « Première reconnaissance · Tovak », suivi au besoin de « · sans joueur fantôme » ou de
/// « · joueur fantôme : Goldyx » (spec 061, Libellés).
/// Spec #438 (C17) : puis « · niveau des cités +2 » et « · cités au hasard » ;
/// spec #502 (C29) : puis « · Mégapole 9 ».
fn recap(form: &NewGameForm, catalog: &Catalog) -> String {
    city_recap(form, catalog)
        .into_iter()
        .fold(game_recap(form, catalog), |recap, extra| {
            appended(&recap, &extra, catalog)
        })
}

/// Le séparateur « · » est celui du récapitulatif : le même libellé, appliqué une fois de plus.
fn appended(recap: &str, extra: &str, catalog: &Catalog) -> String {
    catalog.format(
        "new_game.recap_choice",
        &[("scenario", recap), ("hero", extra)],
    )
}

/// Ce que les options des cités changent au scénario ; rien au réglage du livret.
fn city_recap(form: &NewGameForm, catalog: &Catalog) -> Vec<String> {
    if !city_options_offered(form) {
        return Vec::new();
    }
    let change = city_level_change(form);
    let level = (change != 0).then(|| {
        catalog.format(
            "new_game.recap_city_level",
            &[("change", &signed(change.into()))],
        )
    });
    let random = form
        .random_cities
        .then(|| catalog.text("new_game.recap_random_cities"));
    let megapolis = megapolis_level(form).map(|level| megapolis_level_text(level, catalog));
    level.into_iter().chain(random).chain(megapolis).collect()
}

/// Le scénario, le héros ou les joueurs, et leurs options.
fn game_recap(form: &NewGameForm, catalog: &Catalog) -> String {
    // Spec #192 (C11) : « Première reconnaissance · 3 joueurs ».
    if several(form) {
        // Spec #200 (C27) : « Conquête éclair · 3 joueurs, dont 1 ordinateur(s) ».
        let ai = active_players(form)
            .iter()
            .filter(|player| player.seat != SeatChoice::Human)
            .count();
        let cooperative = cooperative_assault_offered(form) && form.cooperative_assault;
        if ai > 0 {
            // Issue #310 : l'assaut coopératif se dit aussi avec un ordinateur à la table.
            let key = if cooperative {
                "new_game.recap_players_ai_cooperative"
            } else {
                "new_game.recap_players_ai"
            };
            return catalog.format(
                key,
                &[
                    ("scenario", &catalog.text(form.scenario.label_key())),
                    ("count", &active_players(form).len().to_string()),
                    ("ai", &ai.to_string()),
                ],
            );
        }
        let key = if cooperative {
            "new_game.recap_players_cooperative"
        } else {
            "new_game.recap_players"
        };
        return catalog.format(
            key,
            &[
                ("scenario", &catalog.text(form.scenario.label_key())),
                ("count", &active_players(form).len().to_string()),
            ],
        );
    }
    // Spec #156, C6 : « Première reconnaissance · Tovak · tutoriel ».
    if tutorial_applies(form) {
        let hero = catalog.format(
            "new_game.recap_tutorial",
            &[("hero", &catalog.text(shown_hero(form).label_key()))],
        );
        return catalog.format(
            "new_game.recap_choice",
            &[
                ("scenario", &catalog.text(form.scenario.label_key())),
                ("hero", &hero),
            ],
        );
    }
    let base = catalog.format(
        "new_game.recap_choice",
        &[
            ("scenario", &catalog.text(form.scenario.label_key())),
            ("hero", &catalog.text(form.hero().label_key())),
        ],
    );
    let extra = match (has_dummy(form.scenario), with_dummy(form), dummy_hero(form)) {
        (true, false, _) => Some(catalog.text("new_game.recap_no_dummy")),
        (true, true, DummyHeroChoice::Hero(hero)) => Some(catalog.format(
            "new_game.recap_dummy_hero",
            &[("hero", &catalog.text(hero.label_key()))],
        )),
        _ => None,
    };
    match extra {
        Some(extra) => appended(&base, &extra, catalog),
        None => base,
    }
}

/// Spec #274 (C12, C14) : la case de l'assaut coopératif se montre en Conquête éclair ou totale,
/// à plusieurs ; ni en Première reconnaissance, ni en coopération (toujours permis), ni en solo.
fn cooperative_assault_offered(form: &NewGameForm) -> bool {
    several(form)
        && matches!(
            form.scenario,
            ScenarioId::BlitzConquest | ScenarioId::FullConquest
        )
}

/// Le scénario a un joueur fantôme, que l'étape Options peut retirer (spec 061, Q1).
fn has_dummy(scenario: ScenarioId) -> bool {
    Scenario::of(scenario).dummy() != DummyRule::None
}

/// Le fantôme est de la partie : case cochée, ou fantôme obligatoire (spec 064, Q3).
fn with_dummy(form: &NewGameForm) -> bool {
    form.dummy || !Scenario::of(form.scenario).dummy_optional()
}

/// Le héros montré : Tovak pendant le tutoriel (spec #156, C4), sinon celui du formulaire.
fn shown_hero(form: &NewGameForm) -> Hero {
    if tutorial_applies(form) {
        crate::tutorial::TUTORIAL_HERO
    } else {
        form.hero()
    }
}

/// Le héros du fantôme du formulaire, ramené à « Au hasard » s'il est celui du joueur (L10), ou
/// celui d'un des joueurs à plusieurs (spec #198, D5).
pub fn dummy_hero(form: &NewGameForm) -> DummyHeroChoice {
    match form.dummy_hero {
        DummyHeroChoice::Hero(hero) if hero_taken_by(form, hero, usize::MAX).is_some() => {
            DummyHeroChoice::Random
        }
        choice => choice,
    }
}

/// Spec #206 : les scénarios où les joueurs s'affrontent, qui ont l'option des interactions.
fn competitive(scenario: ScenarioId) -> bool {
    matches!(
        scenario,
        ScenarioId::FirstReconnaissance | ScenarioId::BlitzConquest | ScenarioId::FullConquest
    )
}

/// Spec #206 (C57) : la case des interactions n'existe qu'à plusieurs, en compétition.
fn interactions_offered(form: &NewGameForm) -> bool {
    several(form) && competitive(form.scenario)
}

/// Spec #438 : le scénario du formulaire, à sa taille, sans les options des cités.
fn sized_scenario(form: &NewGameForm) -> Scenario {
    let scenario = Scenario::of(form.scenario).for_players(active_players(form).len());
    with_board(form, scenario)
}

fn with_board(form: &NewGameForm, scenario: Scenario) -> Scenario {
    if form.scenario == ScenarioId::FirstReconnaissance {
        return scenario;
    }
    let scenario = scenario.with_tile_changes(form.tile_changes);
    let scenario = match form.shape {
        Some(shape) => scenario.with_shape(shape),
        None => scenario,
    };
    if form.random_rotation {
        scenario.with_random_rotation()
    } else {
        scenario
    }
}

/// Spec #438 (C12) : les options des cités, partout où elles sont ouvertes.
fn city_options_offered(form: &NewGameForm) -> bool {
    sized_scenario(form).cities() != CityRule::Closed
}

/// Spec #438 (C15, L3) : le réglage du formulaire, ramené aux bornes du scénario et des joueurs ;
/// le formulaire garde ce qui a été choisi.
fn city_level_change(form: &NewGameForm) -> i8 {
    let changes = sized_scenario(form).city_level_changes();
    form.city_level_change
        .clamp(*changes.start(), *changes.end())
}

/// Spec #502 (C28) : la case « Mégapole », à trois cités ouvertes au plus (MKUE p. 18).
fn megapolis_offered(form: &NewGameForm) -> bool {
    sized_scenario(form).allows_megapolis()
}

/// Spec #502 (C26, D1) : le niveau de la Mégapole de la partie, s'il y en a une : celui choisi, sinon
/// celui de la dernière cité, réglage global compris.
fn megapolis_level(form: &NewGameForm) -> Option<u8> {
    if !form.megapolis || !megapolis_offered(form) {
        return None;
    }
    let scenario = sized_scenario(form).with_city_level_change(city_level_change(form));
    form.megapolis_level
        .or_else(|| scenario.city_levels().last().copied())
        .map(|level| level.clamp(MIN_MEGAPOLIS_LEVEL, MAX_MEGAPOLIS_LEVEL))
}

/// Spec #438 (C15, C16) et spec #502 : `scenario` avec les options des cités du formulaire, seulement
/// si elles sont ouvertes.
fn with_city_options(form: &NewGameForm, scenario: Scenario) -> Scenario {
    if !city_options_offered(form) {
        return scenario;
    }
    let scenario = scenario.with_city_level_change(city_level_change(form));
    let scenario = if form.random_cities {
        scenario.with_random_cities()
    } else {
        scenario
    };
    // Le niveau est ramené aux bornes et le scénario la permet : elle n'est jamais refusée.
    megapolis_level(form)
        .and_then(|level| scenario.with_megapolis(level).ok())
        .unwrap_or(scenario)
}

/// Spec #502 (C25 à C27) : la case « Mégapole », et son compteur une fois cochée.
fn megapolis_option(form: &NewGameForm, case: CheckedOption) -> MegapolisOption {
    let button = |target: u8| CityLevelButton {
        enabled: (MIN_MEGAPOLIS_LEVEL..=MAX_MEGAPOLIS_LEVEL).contains(&target),
        command: Command::SetMegapolisLevel(target),
    };
    MegapolisOption {
        case,
        level: megapolis_level(form).map(|level| MegapolisLevel {
            value: level.to_string(),
            lower: button(level.saturating_sub(1)),
            raise: button(level.saturating_add(1)),
        }),
    }
}

/// Spec #438 (C11 à C14) : la ligne « Niveau des cités ».
fn city_level_option(form: &NewGameForm, catalog: &Catalog) -> CityLevelOption {
    let scenario = sized_scenario(form);
    let changes = scenario.city_level_changes();
    let change = city_level_change(form);
    let button = |target: i8| CityLevelButton {
        enabled: changes.contains(&target),
        command: Command::SetCityLevelChange(target),
    };
    CityLevelOption {
        label: catalog.text("new_game.options.city_level"),
        help: catalog.text("new_game.options.city_level_help"),
        change: signed(change.into()),
        result: catalog.format(
            "new_game.options.city_level_result",
            &[(
                "levels",
                &scenario_levels_text(&with_city_options(form, scenario), catalog),
            )],
        ),
        lower: button(change.saturating_sub(1)),
        raise: button(change.saturating_add(1)),
    }
}

fn shape_key(shape: MapShape) -> &'static str {
    match shape {
        MapShape::Wedge | MapShape::StandardWedge => "new_game.board.wedge",
        MapShape::Open(Columns::Three) => "new_game.board.open_3",
        MapShape::Open(Columns::Four) => "new_game.board.open_4",
        MapShape::Open(Columns::Five) => "new_game.board.open_5",
    }
}

/// Spec #442 : l'étape Plateau.
fn board_option(form: &NewGameForm, catalog: &Catalog) -> BoardOption {
    let planned = Scenario::of(form.scenario).for_players(active_players(form).len());
    let scenario = with_board(form, planned);
    let wedge = match planned.shape() {
        MapShape::Wedge => MapShape::Wedge,
        _ => MapShape::StandardWedge,
    };
    let name = |shape: MapShape| {
        let name = catalog.text(shape_key(shape));
        if shape == planned.shape() {
            catalog.format("new_game.board.planned_shape", &[("shape", &name)])
        } else {
            name
        }
    };
    let counts = |s: Scenario| {
        let deck = s.tile_deck();
        [deck.countryside, deck.core_non_city, deck.core_city]
    };
    let (now, base) = (counts(scenario), counts(planned));
    let tiles = ["countryside", "core", "cities"]
        .into_iter()
        .enumerate()
        .map(|(i, key)| {
            let bounds = planned.tile_bounds()[i].clone();
            let button = |target: i16| {
                let mut changes = form.tile_changes;
                changes[i] = (target - i16::from(base[i])) as i8;
                CityLevelButton {
                    enabled: (i16::from(*bounds.start())..=i16::from(*bounds.end()))
                        .contains(&target),
                    command: Command::SetTileChanges(changes),
                }
            };
            TileCounter {
                label: catalog.text(&format!("new_game.board.{key}")),
                value: now[i].to_string(),
                planned: (now[i] != base[i]).then(|| {
                    catalog.format("new_game.board.planned", &[("count", &base[i].to_string())])
                }),
                lower: button(i16::from(now[i]) - 1),
                raise: button(i16::from(now[i]) + 1),
            }
        })
        .collect();
    BoardOption {
        shape_label: catalog.text("new_game.board.shape"),
        shape_help: catalog.text(&format!("{}_help", shape_key(scenario.shape()))),
        shape: scenario.shape(),
        shape_name: name(scenario.shape()),
        shapes: [
            wedge,
            MapShape::Open(Columns::Three),
            MapShape::Open(Columns::Four),
            MapShape::Open(Columns::Five),
        ]
        .into_iter()
        .map(|shape| {
            let chosen = (shape != planned.shape()).then_some(shape);
            (
                name(shape),
                shape == scenario.shape(),
                Command::SetMapShape(chosen),
            )
        })
        .collect(),
        tiles_label: catalog.text("new_game.board.tiles"),
        tiles_help: catalog.text("new_game.board.tiles_help"),
        tiles,
        rotation: CheckedOption {
            label: catalog.text("new_game.board.rotation"),
            help: catalog.text("new_game.board.rotation_help"),
            checked: form.random_rotation,
            command: Command::ToggleRandomRotation,
        },
    }
}

/// L'étape Options : le joueur fantôme ou les cases à plusieurs, puis les cités.
fn options_sheet(form: &NewGameForm, catalog: &Catalog) -> OptionsSheet {
    let checked_option = |key: &str, checked, command| {
        Box::new(CheckedOption {
            label: catalog.text(&format!("new_game.options.{key}")),
            help: catalog.text(&format!("new_game.options.{key}_help")),
            checked,
            command,
        })
    };
    let board = form.step == NewGameStep::Board;
    let cities = board && city_options_offered(form);
    let rules = !board;
    // Spec #192 (C11) : pas de joueur fantôme à plusieurs, sauf en coopération (spec #198, C34).
    let several_without_dummy = several(form) && !several_with_dummy(form);
    OptionsSheet {
        board: (board && form.scenario != ScenarioId::FirstReconnaissance)
            .then(|| Box::new(board_option(form, catalog))),
        dummy: (rules && !several_without_dummy && has_dummy(form.scenario))
            .then(|| dummy_option(form, catalog)),
        none: (rules && several_without_dummy)
            .then(|| catalog.text("new_game.options.no_dummy_several")),
        cooperative_assault: (rules && cooperative_assault_offered(form)).then(|| {
            checked_option(
                "cooperative_assault",
                form.cooperative_assault,
                Command::ToggleCooperativeAssault,
            )
        }),
        interactions: (rules && interactions_offered(form)).then(|| {
            checked_option(
                "interactions",
                form.interactions,
                Command::ToggleInteractions,
            )
        }),
        city_level: cities.then(|| Box::new(city_level_option(form, catalog))),
        random_cities: cities.then(|| {
            checked_option(
                "random_cities",
                form.random_cities,
                Command::ToggleRandomCities,
            )
        }),
        megapolis: (board && megapolis_offered(form)).then(|| {
            let case = checked_option("megapolis", form.megapolis, Command::ToggleMegapolis);
            Box::new(megapolis_option(form, *case))
        }),
    }
}

/// Spec 061 (C41) : la case du fantôme et la liste de son héros (« Au hasard », puis les héros
/// autres que ceux des joueurs, dans l'ordre de `Hero::ALL`).
fn dummy_option(form: &NewGameForm, catalog: &Catalog) -> DummyOption {
    let tutorial = tutorial_applies(form);
    // Spec #472, C2 : le fantôme imposé par le tutoriel.
    let current = if tutorial {
        DummyHeroChoice::Hero(crate::tutorial::TUTORIAL_DUMMY)
    } else {
        dummy_hero(form)
    };
    let label = |choice: DummyHeroChoice| match choice {
        DummyHeroChoice::Random => catalog.text("new_game.options.dummy_hero_random"),
        DummyHeroChoice::Hero(hero) => catalog.text(hero.label_key()),
    };
    let heroes = std::iter::once(DummyHeroChoice::Random)
        .chain(
            Hero::ALL
                .into_iter()
                .filter(|hero| hero_taken_by(form, *hero, usize::MAX).is_none())
                .map(DummyHeroChoice::Hero),
        )
        .map(|choice| DummyHeroItem {
            choice,
            label: label(choice),
            selected: choice == current,
            command: Command::ChooseDummyHero(choice),
        })
        .collect();
    let required = !Scenario::of(form.scenario).dummy_optional();
    DummyOption {
        label: catalog.text("new_game.options.dummy"),
        required: required.then(|| catalog.text("new_game.options.dummy_required")),
        checked: with_dummy(form) || tutorial,
        command: Command::ToggleDummy,
        // L'aide d'habitude conseille de jouer sans lui : fausse quand il est obligatoire.
        help: catalog.text(if required {
            "new_game.options.dummy_required"
        } else {
            "new_game.options.dummy_help"
        }),
        hero_label: catalog.text("new_game.options.dummy_hero"),
        hero_selected: label(current),
        hero_enabled: with_dummy(form) && !tutorial,
        heroes,
        locked: tutorial.then(|| catalog.text("new_game.tutorial_locked")),
    }
}

/// Spec #156 : la partie du formulaire est un tutoriel (case cochée, Première reconnaissance).
pub fn tutorial_applies(form: &NewGameForm) -> bool {
    form.tutorial && form.scenario == ScenarioId::FirstReconnaissance
}

/// La configuration de la partie du formulaire : scénario sans fantôme si la case est décochée
/// (spec 061, Q1), héros du fantôme choisi (Q2).
pub fn form_config(form: &NewGameForm, seed: u64) -> GameConfig {
    // Spec #156, C3 : le tutoriel impose sa partie.
    if tutorial_applies(form) {
        return crate::tutorial::tutorial_config();
    }
    let scenario = Scenario::of(form.scenario);
    let players = active_players(form);
    // Spec #192 (C10) : à plusieurs, les noms saisis et pas de joueur fantôme, sauf en
    // coopération (spec #198, C34).
    let several = players.len() > 1;
    let dummy = with_dummy(form) && (!several || several_with_dummy(form));
    let scenario = if dummy {
        scenario
    } else {
        scenario.without_dummy()
    };
    // Spec #274 : l'option de la Conquête à plusieurs, si la case est cochée.
    let scenario = if cooperative_assault_offered(form) && form.cooperative_assault {
        scenario.with_cooperative_assault()
    } else {
        scenario
    };
    // Spec #206 (C57) : les interactions, si leur case est cochée.
    let scenario = if interactions_offered(form) && form.interactions {
        scenario.with_interactions()
    } else {
        scenario
    };
    let scenario = with_board(form, with_city_options(form, scenario));
    GameConfig {
        seed,
        scenario,
        heroes: players.iter().map(|player| player.hero).collect(),
        dummy_hero: if dummy {
            dummy_hero(form)
        } else {
            DummyHeroChoice::Random
        },
        player_names: if several {
            players
                .iter()
                .map(|player| clean_name(&player.name))
                .collect()
        } else {
            Vec::new()
        },
        // Spec #200 (C27) : les sièges, vides s'ils sont tous humains (format d'avant).
        seats: if players
            .iter()
            .any(|player| player.seat != SeatChoice::Human)
        {
            players
                .iter()
                .enumerate()
                .map(|(index, player)| match player.seat {
                    SeatChoice::Human => Seat::Human,
                    SeatChoice::Ai(level) => Seat::Ai(AiSeat {
                        level,
                        seed: ai_seed(seed, index),
                    }),
                })
                .collect()
        } else {
            Vec::new()
        },
    }
}

/// Le formulaire qui reprend le scénario et le héros d'une partie (spec 078, C11, C16) ; les
/// options du fantôme repartent de leur défaut, case cochée et « Au hasard » (spec 061, C41).
pub fn form_of(config: &GameConfig) -> NewGameForm {
    let defaults = NewGameForm::default();
    NewGameForm {
        // Spec #192 : les joueurs de la partie, leurs noms et leurs héros.
        players: if config.heroes.is_empty() {
            defaults.players.clone()
        } else {
            config
                .heroes
                .iter()
                .enumerate()
                .map(|(index, &hero)| PlayerEntry {
                    name: config.player_names.get(index).cloned().unwrap_or_default(),
                    hero,
                    // Spec #200 : la nouvelle partie reprend les sièges.
                    seat: match config.seats.get(index) {
                        Some(Seat::Ai(ai)) => SeatChoice::Ai(ai.level),
                        _ => SeatChoice::Human,
                    },
                })
                .collect()
        },
        scenario: config.scenario.id(),
        // Spec #274 (D2) : la Conquête garde son option ; ailleurs, le défaut (coché).
        cooperative_assault: match config.scenario.id() {
            ScenarioId::BlitzConquest | ScenarioId::FullConquest => {
                config.scenario.cooperative_assault_allowed()
            }
            _ => defaults.cooperative_assault,
        },
        // Spec #206 (C57) : le choix d'une partie qui l'avait ; ailleurs, le défaut (coché).
        interactions: if competitive(config.scenario.id()) && config.heroes.len() > 1 {
            config.scenario.interactions()
        } else {
            defaults.interactions
        },
        // Spec #438 (C18) : « Nouvelle partie… » reprend les options des cités.
        city_level_change: config.scenario.city_level_change(),
        random_cities: config.scenario.random_cities(),
        // Spec #502 (C30) : et la Mégapole, son niveau compté comme choisi.
        megapolis: config.scenario.megapolis().is_some(),
        megapolis_level: config.scenario.megapolis(),
        ..defaults
    }
}

/// Champs de la fiche d'un scénario, dans l'ordre de l'écran : faits, puis rubriques.
const SCENARIO_FACTS: [(&str, &str); 3] = [
    ("new_game.fact_length", "length"),
    ("new_game.fact_players", "players"),
    ("new_game.fact_kind", "kind"),
];
const SCENARIO_SECTIONS: [(&str, &str); 4] = [
    ("new_game.objective", "objective"),
    ("new_game.special_rules", "special_rules"),
    ("new_game.game_end", "game_end"),
    ("new_game.scoring", "scoring"),
];
const SCENARIO_TEXTS: [&str; 2] = ["tagline", "flavor"];
const HERO_TEXTS: [&str; 3] = ["tagline", "description", "style"];

/// Les scénarios qui ont une ligne « Pas encore dans le jeu » (spec 078, Modèle) : plus aucun
/// depuis le joueur fantôme (spec 061, C42).
fn has_missing_line(scenario: ScenarioId) -> bool {
    match scenario {
        ScenarioId::FirstReconnaissance
        | ScenarioId::SoloConquest
        | ScenarioId::BlitzConquest
        | ScenarioId::FullConquest
        | ScenarioId::FullCooperation
        | ScenarioId::BlitzCooperation
        | ScenarioId::Sandbox => false,
    }
}

/// La clé sœur du nom : `scenario.sandbox.name` et `flavor` donnent `scenario.sandbox.flavor`.
fn sheet_key(name_key: &str, field: &str) -> String {
    let group = name_key.strip_suffix(".name").unwrap_or(name_key);
    format!("{group}.{field}")
}

/// Une puce par ligne du libellé (spec 078, Libellés).
fn bullet_lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

/// La fiche d'un scénario (C3, C4).
pub fn scenario_sheet(scenario: ScenarioId, catalog: &Catalog) -> ScenarioSheet {
    scenario_sheet_for(scenario, false, catalog)
}

/// La fiche d'un scénario pour `several` joueurs (issue #217) : les scénarios qui se jouent à
/// plusieurs ont leurs propres libellés pour les rubriques de `SEVERAL_FIELDS`.
fn scenario_sheet_for(scenario: ScenarioId, several: bool, catalog: &Catalog) -> ScenarioSheet {
    // Spec #193 (C27) : une variante `several_` seulement pour un scénario qui se joue aussi seul.
    let several = several && Scenario::of(scenario).players() == PlayerCount::SoloOrSeveral;
    let key = |field: &str| {
        if several && SEVERAL_FIELDS.contains(&field) {
            sheet_key(scenario.label_key(), &format!("several_{field}"))
        } else {
            sheet_key(scenario.label_key(), field)
        }
    };
    ScenarioSheet {
        name: catalog.text(scenario.label_key()),
        flavor: catalog.text(&key("flavor")),
        facts: SCENARIO_FACTS
            .into_iter()
            .map(|(label, field)| SheetFact {
                label: catalog.text(label),
                value: catalog.text(&key(field)),
            })
            .collect(),
        sections: SCENARIO_SECTIONS
            .into_iter()
            .map(|(title, field)| SheetSection {
                title: catalog.text(title),
                bullets: bullet_lines(&catalog.text(&key(field))),
            })
            .collect(),
        missing: has_missing_line(scenario).then(|| catalog.text(&key("missing"))),
    }
}

/// La fiche d'un héros (C9, C10).
pub fn hero_sheet(hero: Hero, catalog: &Catalog) -> HeroSheet {
    let key = |field| sheet_key(hero.label_key(), field);
    HeroSheet {
        name: catalog.text(hero.label_key()),
        portrait: hero_illustration(hero),
        image: hero_image(hero),
        fallback: hero_color(hero),
        description: catalog.text(&key("description")),
        style: SheetSection {
            title: catalog.text("new_game.style"),
            bullets: bullet_lines(&catalog.text(&key("style"))),
        },
        own_cards_title: catalog.text("new_game.own_cards_title"),
        own_cards: hero
            .own_cards()
            .into_iter()
            .filter_map(|own| own_card_sheet(own.card, own.replaced, catalog))
            .collect(),
    }
}

/// Une carte propre : ses effets au texte de la fenêtre des offres, le renforcé sans son préfixe
/// (C10). Une carte sans définition de couleur n'en est pas une (contenu validé par arcanum-core).
fn own_card_sheet(
    card: BasicAction,
    replaced: BasicAction,
    catalog: &Catalog,
) -> Option<OwnCardSheet> {
    let id = CardId::new(DeedCard::Basic(card), 0);
    let color = id.card().definition()?.color;
    let (basic, _) = card_effect_texts(id, catalog);
    Some(OwnCardSheet {
        card,
        name: catalog.text(card.label_key()),
        replaces: catalog.format(
            "new_game.card_replaces",
            &[("card", &catalog.text(replaced.label_key()))],
        ),
        color,
        basic_title: catalog.text("new_game.card_basic"),
        basic,
        strong_title: catalog.format(
            "new_game.card_strong",
            &[("color", &catalog.text(mana_key(color)))],
        ),
        strong: card_strong_text(id, catalog),
    })
}

fn mana_key(color: BasicColor) -> &'static str {
    match color {
        BasicColor::Red => "mana.red",
        BasicColor::Blue => "mana.blue",
        BasicColor::White => "mana.white",
        BasicColor::Green => "mana.green",
    }
}

/// Les clés de fiche d'un scénario, sœurs de son nom : pour vérifier qu'aucune ne manque (C17).
pub fn sheet_keys_of_scenario(scenario: ScenarioId) -> Vec<String> {
    let fields = SCENARIO_TEXTS
        .into_iter()
        .chain(SCENARIO_FACTS.map(|(_, field)| field))
        .chain(SCENARIO_SECTIONS.map(|(_, field)| field))
        .chain(has_missing_line(scenario).then_some("missing"));
    fields
        .map(|field| sheet_key(scenario.label_key(), field))
        .collect()
}

/// Issue #217 : les clés de la fiche d'un scénario joué à plusieurs.
pub fn sheet_keys_of_scenario_several(scenario: ScenarioId) -> Vec<String> {
    SEVERAL_FIELDS
        .into_iter()
        .map(|field| sheet_key(scenario.label_key(), &format!("several_{field}")))
        .collect()
}

/// Issue #217 : les rubriques de la fiche qui changent à plusieurs (MKUE p. 18) ; les autres sont
/// communes. Chacune a une clé sœur `several_<rubrique>`.
const SEVERAL_FIELDS: [&str; 4] = ["length", "special_rules", "game_end", "scoring"];

/// Les clés de fiche d'un héros (C17).
pub fn sheet_keys_of_hero(hero: Hero) -> Vec<String> {
    HERO_TEXTS
        .into_iter()
        .map(|field| sheet_key(hero.label_key(), field))
        .collect()
}
