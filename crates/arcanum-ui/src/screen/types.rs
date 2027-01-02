//! Ce que l'écran affiche et les modes de saisie : des données déjà traduites, sans calcul.

use super::*;

/// Ce que fait un bouton de l'écran de partie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Choisir l'action d'index donné parmi les actions légales.
    Play(usize),
    /// Passer en mode choix de la carte à défausser pour cette option d'effet de base (spec 013).
    ChooseDiscard {
        card: CardId,
        option: u8,
    },
    /// Même chose pour une option d'effet renforcé (spec 022).
    ChooseStrongDiscard {
        card: CardId,
        option: u8,
    },
    /// Passer en mode choix du mana pour cette option d'effet renforcé (spec 022).
    ChooseMana {
        card: CardId,
        option: u8,
        discard: Option<CardId>,
    },
    /// Même chose pour une option d'effet de base qui coûte du mana (spec 025).
    ChooseBasicMana {
        card: CardId,
        option: u8,
    },
    /// En mode fin du tour, choisir la carte à défausser pour reprendre Euphorie cristalline,
    /// ou aucune (spec 025).
    ChooseReclaim(Option<CardId>),
    /// Passer en mode « mettre un dé sur une couleur » pour cette option d'effet renforcé
    /// (Source de mana, Attraction de mana : spec 025).
    ChooseSetDice {
        card: CardId,
        option: u8,
    },
    /// Dans ce mode, choisir le dé de la Source à cette position…
    PickSetDie(u8),
    /// … puis sa couleur, quand il reste un dé à choisir.
    PickSetColor(BasicColor),
    /// Dés choisis, plusieurs paiements possibles : passer au choix du mana.
    ChooseSetDiceMana {
        card: CardId,
        option: u8,
        set_dice: [Option<DieSetting>; 2],
    },
    /// Passer à cette étape du mode Concentration renforcée (spec 025), ou Effet maximum (spec
    /// 056).
    ChooseBoost(BoostChoice),
    /// Passer à cette étape du choix d'une carte d'offre (Entraînement, Don pour la magie ; spec
    /// 056) : la carte à détruire, la carte prise, puis le mana.
    ChooseGain(GainChoice),
    /// Passer au choix du mana et de l'ennemi visé d'un sort (spec 054).
    ChooseCast(CastChoice),
    /// Paiement choisi d'un déplacement par effet : l'arrivée se choisit sur le plateau (spec 057,
    /// issue privée 257).
    ChooseDestination(DestinationChoice),
    /// Choisir, ou retirer, une carte de Méditation : l'ordre des clics est celui du deck (spec
    /// 057).
    PickMeditationCard(CardId),
    /// Passer au choix du dé de la Source de cette option (Tempête de mana, spec 056).
    ChooseDie {
        card: CardId,
        option: u8,
    },
    /// Spec #197 (C32) : ouvrir la fenêtre de proposition d'un assaut coopératif de cette cité.
    OpenCooperativeProposal(Hex),
    /// Inviter ou non le partenaire de cette ligne de la fenêtre.
    ToggleCooperativeInvite(u8),
    /// Un ennemi de plus ou de moins pour cette ligne de la fenêtre.
    ChangeCooperativeCount {
        row: u8,
        more: bool,
    },
    /// Quitter le mode choix ou le mode fin du tour sans rien jouer.
    CancelChoice,
    /// Passer en mode fin du tour (spec 016).
    OpenEndTurn,
    /// Cocher ou décocher une carte à défausser avant de repiocher.
    ToggleEndTurnDiscard(CardId),
    /// Finir le tour avec les cartes cochées.
    ConfirmEndTurn,
    /// Garder ou non Temporisation à la fin du tour (spec 052, C39).
    ToggleSteadyTempo,
    /// Demander la confirmation de l'annonce de la fin de la manche (spec 023).
    OpenAnnounce,
    /// Revenir en arrière : reprendre la dernière décision (spec 024).
    Undo,
    /// Écrire une nouvelle sauvegarde (spec 024).
    Save,
    /// Ouvrir la fenêtre de chargement (spec 024).
    OpenLoad,
    /// Charger la sauvegarde de cette ligne de la fenêtre de chargement.
    Load(usize),
    /// Fermer la fenêtre de chargement.
    CloseLoad,
    /// Cocher ou décocher un ennemi pour la prochaine attaque (spec 031).
    ToggleTarget(EnemyToken),
    /// Cocher ou décocher un ennemi visé par le sort en cours (Ailes de la nuit, issue privée 258).
    ToggleCastEnemy(EnemyToken),
    /// Cocher ou décocher une unité visée par le sort en cours (Renaissance, Flux d'énergie,
    /// issue privée 258).
    ToggleCastUnit(UnitCard),
    /// Spec #228 (C28) : cocher ou décocher une unité de l'autre joueur, cible des effets.
    ToggleDuelTarget(UnitCard),
    /// Passer à cette étape du choix d'un artefact joué (spec 055) : cartes à défausser, ennemis
    /// visés et couleurs cochés jusqu'ici.
    ChooseArtifact(ArtifactPlay),
    /// Choisir l'unité à qui assigner cette bannière de la main (spec 055, C6).
    AssignBanner(CardId),
    /// Fin de manche : les bannières cochées pour être reprises dans le deck (spec 055, C9).
    ChooseReclaimed(arcanum_core::Picks<CardId>),
    /// « Voir le plateau » ou « Retour au combat » (spec 031).
    ToggleCombatBoard,
    /// Spec #252 (C26) : « Continuer » du panneau de résultat du combat entre joueurs.
    CloseDuelResult,
    /// Le bouton bulle pendant une interaction : replier ou déplier le menu du site (spec 075,
    /// C30).
    ToggleSiteMenu,
    /// Spec #355 : ouvrir ou fermer la liste des unités recrutables de ce lieu.
    ToggleRecruitPlace(Hex),
    /// Spec #355 : fermer cette liste.
    CloseRecruitPlace,
    /// « Annuler » une parade insuffisante : revenir en arrière jusqu'avant « Parer » (spec 070).
    CancelBlock,
    /// « Annuler » une attaque insuffisante : revenir en arrière jusqu'avant « Attaquer ».
    CancelAttack,
    /// « Voir le plateau » : fermer la fenêtre de fin (spec 063).
    CloseScore,
    /// Spec #192 : « Voir ma main » du bandeau de passage.
    RevealHand,
    /// Spec #206 (C62) : « Fermer » des mains montrées par Lecture d'esprit.
    CloseShownHands,
    /// Spec #200 (C20) : « Accélérer » : le reste du tour de l'ordinateur se joue sans animation.
    HurryAi,
    /// Spec #313 (C8) : « Suivant » : termine la pause de fin de tour de l'ordinateur.
    EndAiPause,
    /// Spec #313 (C19, C20) : ouvre la défausse de cet autre joueur ; `CloseDiscard` la ferme.
    OpenPlayerDiscard(arcanum_core::PlayerId),
    /// Spec #313 (C21) : ouvre la fenêtre du tour précédent de cet autre joueur.
    OpenPreviousTurn(arcanum_core::PlayerId),
    /// Spec #313 (C21) : ferme la fenêtre du tour précédent (Fermer, Échap).
    ClosePreviousTurn,
    /// « Score final » : rouvrir la fenêtre de fin.
    ReopenScore,
    /// « Nouvelle partie… » : ouvrir la fenêtre de nouvelle partie (spec 065).
    OpenNewGame,
    /// Spec #192 : le nombre de joueurs de l'étape Joueurs (1 à 4).
    SetPlayerCount(usize),
    /// Spec #192 : l'étape Héros choisit le héros de ce joueur (indice dans le formulaire).
    SelectPlayer(usize),
    /// Spec #200 (C26, L2) : étape Joueurs, le siège de ce joueur devient humain ou ordinateur.
    SetSeat(usize, crate::SeatChoice),
    /// Spec #200 (C26) : le niveau du siège automatique de ce joueur.
    SetAiLevel(usize, arcanum_core::AiLevel),
    /// Cocher ce héros dans la fenêtre de nouvelle partie.
    ChooseHero(arcanum_core::Hero),
    /// Cocher ce scénario.
    ChooseScenario(arcanum_core::ScenarioId),
    /// Afficher cette étape de l'écran de nouvelle partie (spec 078) : onglet ou « Suivant ».
    ChooseStep(crate::NewGameStep),
    /// Spec 061 : coche ou décoche le joueur fantôme.
    ToggleDummy,
    /// Spec #274 : coche ou décoche l'assaut coopératif de cité (étape Options, Conquête).
    ToggleCooperativeAssault,
    /// Spec #206 (C57) : la case des compétences et sorts contre les autres joueurs.
    ToggleInteractions,
    /// Spec #439 (C27) : la case « Version épique ».
    ToggleEpic,
    /// Spec #438 : ce qui s'ajoute au niveau de toutes les cités (étape Options).
    SetCityLevelChange(i8),
    /// Spec #502 : la case « Mégapole », et le niveau choisi pour elle.
    ToggleMegapolis,
    SetMegapolisLevel(u8),
    /// Spec #438 : coche ou décoche les cités aléatoires.
    ToggleRandomCities,
    /// Spec #156 : cocher ou décocher « Tutoriel » (étape Scénario).
    ToggleTutorial,
    /// Spec #156 : « Suivant » d'une bulle, ou « Compris » sur la dernière.
    TutorialNext,
    /// Spec #156 : « Quitter le tutoriel », à toute étape (C19).
    QuitTutorial,
    /// Spec 061 : choisit le héros du fantôme.
    ChooseDummyHero(arcanum_core::DummyHeroChoice),
    /// « Commencer » : lancer la partie du formulaire.
    StartNewGame,
    /// « Annuler » : fermer la fenêtre et revenir à la partie en cours.
    CancelNewGame,
    /// « Continuer » : reprendre la sauvegarde automatique, au lancement.
    ContinueGame,
    /// Ouvrir ou fermer la fenêtre Offres (spec 050).
    OpenOffers,
    CloseOffers,
    /// Passer au choix de l'unité visée par cette option de compétence (Inspiration, spec 051).
    ChooseSkillUnit {
        skill: arcanum_core::Skill,
        option: u8,
    },
    /// Passer au choix de la cible de cette option de compétence : carte jouée de côté et son
    /// mana, case, ennemi, couleur ou dé (spec 058).
    ChooseSkillTarget(SkillChoice),
    /// Passer au choix de l'option, du mana ou de l'unité visée de cette capacité (spec 042).
    ChooseUnitAbility {
        unit: UnitCard,
        ability: u8,
        /// Le choix réduit à cette option, depuis son bouton d'effet (spec 073, C22).
        option: Option<u8>,
    },
    /// Choisir le premier des deux jetons de cette capacité (issue #417).
    PickToken {
        unit: UnitCard,
        ability: u8,
        color: ManaColor,
    },
    /// Recruter cette unité, jetons de commandement tous pris : choisir l'unité à renvoyer.
    ChooseDisband(UnitCard),
    /// Demander la confirmation de l'incendie du monastère (spec 041).
    OpenBurn,
    /// Passer au choix du mana qui paie l'achat de ce sort (spec 043, C41).
    ChooseSpellMana(CardId),
    /// Demander la confirmation de l'entrée dans le site d'aventure (spec 044, C40).
    OpenAdventure,
    /// Ouvrir la fenêtre de l'offrande à l'autel (spec 045, C34).
    OpenAltar,
    /// En mode fin du tour sur une clairière, jeter une Blessure de la main, de la défausse, ou
    /// aucune (spec 044, C47).
    ChooseGlade(Option<WoundPile>),
    /// Ouvrir ou fermer la fenêtre de la défausse (spec 073, C35).
    OpenDiscard,
    CloseDiscard,
    /// Spec 061 : ouvre la fenêtre de la défausse du fantôme ; `CloseDiscard` la ferme.
    OpenDummyDiscard,
    /// Commandes de la fenêtre, du Menu (spec 074) : recadrer le plateau, passer en plein écran
    /// ou en sortir, quitter le jeu.
    Recenter,
    ToggleFullscreen,
    Quit,
    /// Boutons de la confirmation de Quitter (spec 074, Q1).
    ConfirmQuit,
    CancelQuit,
    /// Fenêtre des préférences (spec 080) : l'ouvrir (ou la fermer), la fermer.
    OpenPreferences,
    ClosePreferences,
    /// Fenêtre « À propos » (spec #33) : l'ouvrir (ou la fermer), la fermer.
    OpenAbout,
    CloseAbout,
    /// Spec #74 : le tableau des scores. L'ouvrir (le relire) ou le fermer ; le fermer ; trier sur
    /// une colonne (inverse le sens sur la colonne déjà triée) ; filtrer une colonne sur la
    /// valeur n° i de sa liste, `None` pour toutes.
    OpenScores,
    CloseScores,
    SortScores(ScoreColumn),
    FilterScores(ScoreColumn, Option<usize>),
    /// Spec #307 : déplier la partie n° i du fichier des scores lu, ou la replier.
    ToggleScoreDetail(usize),
    /// Choisir la langue des préférences : sa place dans la liste des langues disponibles, `None`
    /// pour la langue du système. Une place et non la `Language`, pour que `Command` reste `Copy`.
    SetLanguage(Option<usize>),
    /// Cocher ou décocher « Plein écran au lancement ».
    SetFullscreenAtLaunch(bool),
    /// Spec #5 : cocher ou décocher « Animations ».
    SetAnimations(bool),
    /// Spec #200 (C28) : la vitesse de l'ordinateur.
    SetAiSpeed(arcanum_persistance::preferences::AiSpeed),
    /// Spec #313 (C17) : cocher ou décocher « Pause après chaque tour de l'ordinateur ».
    SetAiTurnPause(bool),
    /// Spec 081 : changer un volume pour la session pendant qu'on glisse le curseur, sans écrire
    /// le fichier ; le premier changement d'un glissé demande l'échantillon de ce type de son.
    SetVolume(arcanum_audio::SoundCategory, u8),
    /// Spec 081 : le curseur lâché : écrire le fichier et arrêter l'échantillon.
    SaveVolumes,
    /// Encadrer cette tactique dans la fenêtre de choix (spec 060).
    SelectTactic(arcanum_core::Tactic),
    /// Encadrer cette compétence dans la fenêtre du niveau pair, sans rien jouer (spec #20, Q1).
    SelectSkill(arcanum_core::Skill),
    /// Encadrer la carte de cette place dans la fenêtre de choix ouverte, sans rien jouer (spec
    /// #369) ; sans effet sur une carte refusée.
    SelectCard(usize),
    /// Prendre cette action avancée au niveau pair : la compétence encadrée, puis la carte
    /// (spec #20, C5).
    TakeLevelReward(CardId),
    /// Cocher ou décocher une carte de la main : Faux départ, Méditation nocturne (spec 060).
    ToggleTacticCard(CardId),
    /// Ouvrir le choix des cartes de Méditation nocturne (spec 060).
    OpenMidnightMeditation,
    /// Ouvrir le choix des dés d'Appel du mana (spec 060).
    OpenManaSearch,
    /// Cocher ou décocher un dé de la Source pour Appel du mana (spec 060).
    ToggleTacticDie(u8),
}

/// Mode de l'écran : un état de l'UI, jamais du moteur, qui ne reçoit que l'action complète.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ScreenMode {
    #[default]
    Normal,
    /// Choix de la carte à défausser (spec 013).
    ChoosingDiscard(DiscardChoice),
    /// Choix des cartes à défausser avant de repiocher (spec 016).
    EndingTurn(EndTurnChoice),
    /// Choix de la carte à défausser pour un effet renforcé (spec 022).
    ChoosingStrongDiscard(DiscardChoice),
    /// Choix du mana qui paie un effet renforcé (spec 022).
    ChoosingMana(ManaChoice),
    /// Choix du mana qui paie une option d'effet de base (spec 025).
    ChoosingBasicMana(ManaChoice),
    /// Choix des dés à mettre sur une couleur, un par un (spec 025).
    SettingDice(SetDiceChoice),
    /// Dés choisis : choix du mana qui paie l'effet renforcé (spec 025).
    ChoosingSetDiceMana(SetDiceChoice),
    /// Concentration renforcée : la carte à renforcer, puis ses choix et le mana (spec 025).
    Boosting(BoostChoice),
    /// Confirmation de l'annonce de la fin de la manche, cartes en main (spec 023).
    ConfirmingEndOfRound,
    /// Choix de l'option, du mana ou de l'unité visée d'une capacité d'unité (spec 042).
    ChoosingUnitAbility {
        unit: UnitCard,
        ability: u8,
        option: Option<u8>,
    },
    /// Le premier des deux jetons d'une unité est choisi (Mages d'Altem, issue #417) ;
    /// l'écran reste celui du mode normal.
    PickingToken {
        unit: UnitCard,
        ability: u8,
        first: ManaColor,
    },
    /// Choix de l'unité à renvoyer pour recruter celle-ci (spec 042).
    Disbanding(UnitCard),
    /// Confirmation de l'incendie du monastère : le jeton tiré empêche le retour (spec 041).
    ConfirmingBurn,
    /// Choix du mana qui paie l'achat de ce sort, à une tour de mage conquise (spec 043, C41).
    ChoosingSpellMana(CardId),
    /// Confirmation de l'entrée dans un site d'aventure : le jeton tiré empêche le retour
    /// (spec 044, C40).
    ConfirmingAdventure,
    /// Spec #197 (C32) : la fenêtre de proposition d'un assaut coopératif, sa cité et sa répartition.
    ProposingCooperativeAssault {
        city: Hex,
        draft: super::CooperativeDraft,
    },
    /// Fenêtre de l'offrande à l'autel : le choix du paiement (spec 045, C34).
    PayingTribute,
    /// Entraînement, Don pour la magie : la carte à détruire, la carte d'offre, puis le mana
    /// (spec 056).
    ChoosingGain(GainChoice),
    /// Méditation : les cartes choisies, dans l'ordre où elles iront sur ou sous le deck (spec
    /// 057).
    Meditating(Vec<CardId>),
    /// Tempête de mana : le dé de la Source (spec 056, C13).
    ChoosingDie(DiscardChoice),
    /// Sort lancé : le mana, le noir, le mana en plus et l'ennemi visé (spec 054).
    Casting(CastChoice),
    /// Déplacement par effet payé : l'arrivée, d'un clic sur le plateau (spec 057, issue privée 257).
    ChoosingDestination(DestinationChoice),
    /// Artefact joué : ses choix, cochés un par un (spec 055).
    PlayingArtifact(ArtifactPlay),
    /// Bannière de la main : l'unité qui la portera, d'un clic (spec 055, C6).
    AssigningBanner(CardId),
    /// Fin de manche : les bannières cochées pour être reprises (spec 055, C9).
    ReclaimingBanners(arcanum_core::Picks<CardId>),
    /// Option de compétence choisie : l'unité visée, d'un clic dans la section Unités
    /// (Inspiration, spec 051, C22).
    ChoosingSkillUnit {
        skill: arcanum_core::Skill,
        option: u8,
    },
    /// Option de compétence choisie : sa cible (spec 058) ; pour une carte jouée de côté, la carte
    /// puis le mana de Pouvoir universel.
    ChoosingSkillTarget(SkillChoice),
    /// Spec 060 : la tactique encadrée dans la fenêtre de choix, pas encore prise.
    ChoosingTactic(arcanum_core::Tactic),
    /// Spec #20 : la compétence encadrée dans la fenêtre du niveau pair, pas encore prise.
    ChoosingLevelSkill(arcanum_core::Skill),
    /// Spec 060 : les cartes de la main cochées pour Faux départ ou Méditation nocturne.
    PickingTacticCards(Vec<CardId>),
    /// Spec 060 : les dés de la Source cochés pour Appel du mana.
    PickingTacticDice(Vec<u8>),
}

/// Option de compétence en attente de sa cible (spec 058) : la carte jouée de côté et son effet,
/// une fois choisie (le mana de Pouvoir universel reste à choisir).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillChoice {
    pub skill: arcanum_core::Skill,
    pub option: u8,
    pub card: Option<(CardId, arcanum_core::SidewaysEffect)>,
}

/// Artefact en attente de ses choix (spec 055) : son effet renforcé (détruit) ou de base, l'option,
/// et ce qui est déjà choisi (cartes défaussées, ennemis, couleurs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtifactPlay {
    pub card: CardId,
    pub strong: bool,
    pub option: u8,
    pub picks: arcanum_core::ArtifactChoices,
}

/// La bannière que porte une unité (spec 055, C42) : son nom, l'infobulle, retournée ou non.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerTag {
    pub name: String,
    pub tooltip: String,
    pub flipped: bool,
}

/// Fenêtre de fin de manche (spec 055, C9) : une ligne par bannière assignée, « Garder sur
/// l'unité » ou « Reprendre », puis « Valider ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReclaimWindow {
    pub title: String,
    pub banners: Vec<ReclaimLine>,
    pub confirm: Option<Button>,
}

/// Une bannière de la fenêtre de fin de manche : « Bannière de courage (Paysans) », reprise ou non.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReclaimLine {
    pub text: String,
    pub taken: bool,
    pub keep: Button,
    pub take: Button,
}

/// Sort de déplacement par effet dont le paiement est choisi (Voyage souterrain, Attaque
/// souterraine, Ailes du vent) : `payment` est le lancer sans son arrivée (spec 057, issue privée 257).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestinationChoice {
    pub choice: CastChoice,
    pub payment: CardPlay,
}

/// Arrivée légale d'un déplacement par effet, en évidence sur le plateau : un clic y joue
/// `command` (spec 057, issue privée 257).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastDestination {
    pub hex: Hex,
    pub command: Command,
}

/// Sort en attente de ses choix (spec 054) : l'option, ou toutes celles du sort quand il est
/// lancé depuis l'offre (`None`), puis le mana, le noir, le mana en plus et l'ennemi visé, en un
/// seul bandeau.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastChoice {
    pub card: CardId,
    /// L'effet renforcé (`true`) ou de base, et son option.
    pub option: Option<(bool, u8)>,
    pub from_offer: bool,
    /// Les cibles cochées jusqu'ici (issue privée 258).
    pub picks: CastPicks,
}

/// Les cibles cochées d'un sort de la spec 057 (issue privée 258) : les unités de Renaissance et de
/// Flux d'énergie dans le panneau du bas, les ennemis d'Ailes de la nuit sur l'écran de combat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CastPicks {
    pub units: arcanum_core::Picks<UnitCard>,
    pub enemies: arcanum_core::Picks<EnemyToken>,
}

/// Carte qui prend une carte d'une offre, en attente de ses choix, dans l'ordre : la carte action
/// à détruire (Entraînement), la carte de l'offre, puis le mana de l'effet renforcé (spec 056).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GainChoice {
    pub card: CardId,
    pub option: u8,
    pub strong: bool,
    pub discard: Option<CardId>,
    pub gain: Option<CardId>,
}

/// Effet renforcé en attente du choix du mana : un état de l'écran, jamais du moteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManaChoice {
    pub card: CardId,
    pub option: u8,
    pub discard: Option<CardId>,
}

/// Source de mana ou Attraction de mana renforcée en attente du choix des dés : les dés déjà
/// mis sur une couleur, et le dé choisi dont on attend la couleur (spec 025).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetDiceChoice {
    pub card: CardId,
    pub option: u8,
    pub settings: [Option<DieSetting>; 2],
    pub die: Option<u8>,
}

/// Concentration renforcée (spec 025) ou Effet maximum (spec 056) en attente de ses choix, dans
/// l'ordre : la carte à renforcer et son option, la carte que celle-ci défausse, ses dés mis sur
/// une couleur (avec le dé choisi dont on attend la couleur), puis le mana qui paie la carte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoostChoice {
    pub card: CardId,
    pub option: u8,
    /// Effet maximum de base (spec 056) : la cible joue son effet de base, sans mana.
    pub basic: bool,
    pub target: Option<CardId>,
    pub target_option: u8,
    pub discard: Option<CardId>,
    pub settings: [Option<DieSetting>; 2],
    pub die: Option<u8>,
}

/// Cartes cochées en mode fin du tour, dans l'ordre où elles l'ont été, et carte défaussée pour
/// reprendre Euphorie cristalline (spec 025).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndTurnChoice {
    pub discard: Vec<CardId>,
    pub reclaim: Option<CardId>,
    /// Sur une clairière, la Blessure à jeter choisie ; `None` tant que rien n'est choisi : le
    /// choix par défaut s'applique (spec 044, C47).
    pub glade: Option<Option<WoundPile>>,
    /// Temporisation gardée sur ou sous le deck ; `None` tant que rien n'est choisi : gardée si
    /// c'est légal (spec 052, Q5).
    pub steady_tempo: Option<bool>,
}

impl EndTurnChoice {
    /// L'action `EndTurn` correspondante : les cartes cochées encore en main, dans l'ordre de
    /// la main, sauf celle de la reprise ; sur une clairière, la Blessure à jeter choisie, ou
    /// celle du choix par défaut (spec 044, C47).
    pub fn action(&self, view: &PlayerView, legal_actions: &[Action]) -> Action {
        // Spec 052, C21 : la clairière d'arrivée de la retraite forcée et ses Blessures comptent.
        let view = &*super::end_turn::after_withdrawal(view);
        let hand = &view.hand;
        let reclaim = self.reclaim.filter(|card| hand.contains(card));
        let discard: Vec<CardId> = hand
            .iter()
            .filter(|card| self.discard.contains(card) && reclaim != Some(**card))
            .copied()
            .collect();
        let glade = glade_choice(view, self.glade, &discard, reclaim);
        Action::EndTurn {
            discard,
            reclaim,
            glade,
            steady_tempo: self.steady_tempo.unwrap_or(true)
                && super::end_turn::steady_tempo_offered(legal_actions),
        }
    }
}

/// Une ligne du panneau qui commence par des valeurs à icône, suivies d'un texte (spec 071) :
/// Mouvement et Influence puis le Soin, Gloire puis le niveau, Armure puis la limite de main.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IconLine {
    pub icons: Vec<crate::IconValue>,
    /// Vide quand il n'y a rien après les icônes.
    pub text: String,
}

impl IconLine {
    /// Le texte de repli, sans fichier d'icône (L1) : « Mouvement 3 · Influence 2 · Soin : 2 ».
    pub fn fallback_text(&self) -> String {
        self.icons
            .iter()
            .map(crate::IconValue::fallback_text)
            .chain((!self.text.is_empty()).then(|| self.text.clone()))
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Bouton : son libellé et ce qu'il fait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    pub command: Command,
    /// Libellé de sa touche, déjà traduit : « Ctrl+Z », « Entrée » ; `None` sans touche (spec 071).
    pub shortcut: Option<String>,
}

/// Carte en cours de jeu en attendant le choix de la carte à défausser : un état de l'écran,
/// jamais du moteur, qui ne reçoit que l'action complète.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscardChoice {
    pub card: CardId,
    pub option: u8,
}

/// Une carte de la main, déjà traduite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandCard {
    pub card: CardId,
    pub name: String,
    /// `None` pour une Blessure, qui n'a pas de couleur (spec 031).
    pub color: Option<BasicColor>,
    /// Texte de l'effet de base.
    pub effect: String,
    /// Boutons sous la carte : effet de base, ou « Défausser » en mode choix.
    pub plays: Vec<Button>,
    /// Un bouton-icône par effet de côté légal, dans l'ordre Mouvement, Influence, Attaque,
    /// Parade (spec 071, C14) ; en mode choix, seulement ceux d'une compétence, avec leur valeur
    /// (issue #150).
    pub sideways: Vec<crate::IconButton>,
    /// Texte de l'effet renforcé : « Renforcé : Mouvement 4 » (spec 022).
    pub strong_effect: String,
    /// Boutons « Renforcer : … », un par option jouable hors combat ; vide en mode choix.
    pub strong_plays: Vec<StrongButton>,
    /// Options de l'effet de base qui coûtent du mana : « Payer rouge : cristal rouge »,
    /// grisées quand on ne peut pas payer (spec 025) ; vide en mode choix.
    pub paid_plays: Vec<StrongButton>,
    /// Case « Défausser », seulement en mode fin du tour (spec 016).
    pub discard_toggle: Option<DiscardToggle>,
    /// « siège seulement » : ses attaques à distance ne se jouent pas contre le groupe fortifié
    /// visé (spec 032, C21).
    pub combat_note: Option<String>,
    /// Son illustration, dessinée en bande sous le nom si l'image est présente (spec 072, C5 ;
    /// spec 077).
    pub illustration: crate::Illustration,
    /// Spec 077, C1 : l'image occupe la carte, seule sous le nom (une Blessure, sans texte).
    pub art_fills_card: bool,
    /// Spec 073 : un bouton d'effet par option de l'effet de base, grisé quand l'option n'est pas
    /// légale ; vide en mode choix (les `plays` les remplacent) et pour une Blessure.
    pub basic_effects: Vec<EffectButton>,
    /// Le texte de l'effet renforcé, sans « Renforcé : » (le bloc a son titre).
    pub strong_text: String,
    /// Un bouton d'effet par option renforcée, puis un par option payante (spec 025).
    pub strong_effects: Vec<EffectButton>,
    /// Rajeunissement : « Jouer : Rendre disponible … · Paysans », sous les blocs (spec 042).
    pub unit_plays: Vec<Button>,
    /// Spec #11 : le texte complet de la carte, derrière le bouton « i » ; `None` pour une
    /// Blessure et un artefact.
    pub info: Option<CardInfo>,
    /// Spec #11 (Q1) : la carte écrit son texte sur elle (un artefact seulement).
    pub show_text: bool,
    /// Spec #11 : le titre du bloc renforcé, « Renforcé », le nom renforcé d'un sort, ou « si
    /// détruit » pour un artefact.
    pub strong_heading: String,
    /// Spec #11 : les pastilles de ce titre, la couleur de la carte (puis le noir pour un sort).
    pub strong_colors: Vec<ManaColor>,
    /// Spec #23 : « Jeter (1) » en haut à droite d'une Blessure, avec des points de soin, en mode
    /// normal (C1, C2, C7).
    pub heal: Option<HealingButton>,
}

/// Bouton de soin sur une carte ou une unité (spec #23) : grisé (sans commande) quand les points
/// ne suffisent pas, l'action ou la raison en infobulle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealingButton {
    pub label: String,
    pub command: Option<Command>,
    pub tooltip: String,
}

/// Le texte complet d'une carte de la main, montré par son bouton « i » (spec #11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardInfo {
    /// Le nom de base.
    pub name: String,
    pub basic: String,
    /// « Renforcé », ou le nom renforcé d'un sort.
    pub strong_title: String,
    pub strong: String,
}

/// Le visage d'un bouton d'effet (spec 073) : une icône et sa valeur, un cristal, ou le texte de
/// l'effet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectFace {
    Icon(crate::IconValue),
    /// Cristal gagné, dans sa couleur, sans valeur ; `label`, son texte de repli.
    Crystal {
        color: BasicColor,
        label: String,
    },
    /// Jeton de mana gagné, rond (spec #473) ; `label`, son texte de repli.
    Token {
        color: BasicColor,
        label: String,
    },
    Text(String),
}

/// Bouton d'effet d'une carte ou d'une unité (spec 073) : grisé (sans commande) quand le moteur
/// ne rend pas l'option légale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectButton {
    pub face: EffectFace,
    /// « ÷2 » quand l'effet compte à moitié (spec 032), « · 1 Blessure(s) » quand son mana en
    /// coûte (spec #206, C59).
    pub mark: Option<String>,
    /// Pastille du mana à payer : effet renforcé, option payante, capacité d'unité.
    pub color: Option<ManaColor>,
    /// Seconde pastille, pour une option qui coûte deux manas (Mages d'Altem, Feu glacé 9).
    pub second_color: Option<ManaColor>,
    pub command: Option<Command>,
    /// « Jouer : Attaque 2 », puis la raison du grisé s'il y en a une.
    pub tooltip: String,
    /// « ×2 si » et l'icône Vif, après la valeur d'une Parade vive (spec #27, C13) ; `None`
    /// ailleurs.
    pub condition: Option<EffectCondition>,
}

/// La condition d'un effet à icône (spec #27, C13) : un court texte suivi d'une icône, qui a son
/// infobulle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectCondition {
    pub text: String,
    pub icon: crate::IconValue,
}

impl EffectButton {
    /// Le texte de repli, sans fichier d'icône (spec 071, L1) : « Attaque 2 ».
    pub fn fallback_text(&self) -> String {
        let text = match &self.face {
            EffectFace::Icon(value) => value.fallback_text(),
            EffectFace::Crystal { label, .. }
            | EffectFace::Token { label, .. }
            | EffectFace::Text(label) => label.clone(),
        };
        // Spec #27, C13 : « Parade 4 ×2 si Vif ».
        let text = match &self.condition {
            Some(condition) => format!("{text} {} {}", condition.text, condition.icon.tooltip),
            None => text,
        };
        match &self.mark {
            Some(mark) => format!("{text} {mark}"),
            None => text,
        }
    }
}

/// Bouton d'un effet payé en mana : grisé, avec la raison, quand on ne peut pas payer
/// (specs 022 et 025).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrongButton {
    pub label: String,
    /// Couleur du mana à payer : celle de la carte, ou celle de l'option (spec 025).
    pub color: BasicColor,
    pub command: Command,
    pub enabled: bool,
    pub tooltip: Option<String>,
}

/// Bandeau du mode choix du mana (spec 022).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManaPrompt {
    pub text: String,
    /// Un bouton par paiement distinct.
    pub payments: Vec<Button>,
    pub cancel: Button,
}

/// Sélection à bascule (défausser une carte, cibler une unité ou un ennemi), bouton avec sa case (issue #22).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscardToggle {
    pub label: String,
    pub checked: bool,
    pub command: Command,
}

/// Bandeau du mode fin du tour (spec 016).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndTurnPrompt {
    pub text: String,
    /// Nombre de cartes qui seront piochées.
    pub draw: String,
    /// Présent quand rien n'a été joué ni coché (MKUE p. 6, 5.a).
    pub must_discard: Option<String>,
    pub confirm: Button,
    pub confirm_enabled: bool,
    pub cancel: Button,
    /// Menu de reprise d'Euphorie cristalline, quand elle a été jouée (spec 025).
    pub reclaim: Option<ReclaimMenu>,
    /// « Clairière magique : jeter une Blessure » et ses trois choix (spec 044, C47).
    pub glade: Option<GladeMenu>,
    /// « Retraite forcée : 1 case(s), 1 Blessure(s) en main », sur une case non sécurisée (spec
    /// 052, C26).
    pub forced_withdrawal: Option<String>,
    /// « Garder Temporisation sous le deck », cochée d'office, quand garder est légal (spec 052,
    /// C39, C40 ; Q5).
    pub steady_tempo: Option<DiscardToggle>,
    /// « Il vous reste 1 point(s) de soin : … », quand une dépense est encore possible (spec #23,
    /// C9, C10).
    pub healing_lost: Option<String>,
}

/// La ligne de la clairière en mode fin du tour : de la main, de la défausse, ne pas jeter
/// (spec 044, C47).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GladeMenu {
    pub label: String,
    pub options: Vec<GladeOption>,
}

/// Un choix à choix unique de la clairière : grisé (sans Blessure à cet endroit), coché ou non.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GladeOption {
    pub label: String,
    pub command: Command,
    pub enabled: bool,
    pub selected: bool,
}

/// Fenêtre « Récompense : choisissez la couleur du cristal » (spec 044, C46) : un bouton par
/// couleur de base, grisé si l'inventaire en est plein.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrystalChoice {
    pub title: String,
    /// Rouge, bleu, blanc, vert.
    pub colors: Vec<CrystalButton>,
}

/// Bouton d'une couleur du choix du cristal : grisé (sans commande) si l'inventaire en est plein.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrystalButton {
    pub color: BasicColor,
    pub label: String,
    pub command: Option<Command>,
    /// « 1 » à « 4 », dans l'ordre rouge, bleu, blanc, vert (spec 071, C22).
    pub shortcut: Option<String>,
}

/// « Reprendre Euphorie cristalline en défaussant : » et le choix de la carte (spec 025).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReclaimMenu {
    pub label: String,
    /// Le choix en cours : une carte de la main, ou « (ne pas reprendre) ».
    pub selected: String,
    /// « (ne pas reprendre) », puis une entrée par carte de la main.
    pub options: Vec<Button>,
}

/// Un jeton de mana de la zone de jeu (spec 025).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenView {
    /// Toutes couleurs : or et noir des Mages d'Altem (spec 042).
    pub color: ManaColor,
    pub tooltip: String,
}

/// « Effets en cours » de la zone de jeu : une ligne par modificateur, sa source puis son texte
/// (spec 052, C4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModifierList {
    pub title: String,
    pub lines: Vec<String>,
}

/// Ligne « Jetons : » de la zone de jeu (spec 025).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenLine {
    pub title: String,
    /// Dans l'ordre où ils ont été gagnés.
    pub tokens: Vec<TokenView>,
    /// Les jetons dépensés ce tour, grisés, dans l'ordre (spec 073, C26).
    pub spent: Vec<TokenView>,
}

/// « Choisissez un dé de la Source, puis sa couleur. », et les couleurs une fois le dé choisi
/// (spec 025).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetDicePrompt {
    pub text: String,
    /// Une par couleur de base, vide tant que le dé n'est pas choisi.
    pub colors: Vec<StrongButton>,
    pub cancel: Button,
}

/// Bandeau d'annonce de la fin de la manche (spec 023) : ce n'est pas un mode, sauf pendant la
/// confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnouncePrompt {
    pub text: String,
    /// « Annoncer la fin de la manche », ou « Confirmer » et « Annuler ».
    pub buttons: Vec<Button>,
}

/// Icône du moment de la journée devant la ligne de la manche (spec 023).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    pub time_of_day: TimeOfDay,
    /// « Jour » ou « Nuit ».
    pub tooltip: String,
}

/// Dans `PlayedLine::text`, la place de l'icône du mana posé (spec #473) : le caractère Unicode
/// « objet de remplacement ».
pub const MANA_MARK: &str = "\u{FFFC}";

/// Une carte de la zone de jeu : sa ligne de texte (spec 073) et sa miniature (spec #98).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayedLine {
    pub color: BasicColor,
    pub text: String,
    /// La carte, pour son vol depuis la main (spec #98, C10).
    pub card: CardId,
    pub illustration: crate::Illustration,
    /// Le mana posé sur la carte, dans l'ordre du paiement (spec #98, C2 à C7, C13 à C15).
    pub mana: Vec<(PaidMana, ManaColor)>,
    /// Renforcée : le liseré doré (spec #98, C2).
    pub strong: bool,
    /// Jouée de côté, et pour quel effet : l'icône « jouée de côté » sur la miniature (spec #98, C8).
    pub sideways: Option<SidewaysEffect>,
    /// La carte entière, au survol, comme dans les fenêtres Offres (spec #98, C9).
    pub card_view: OfferCardView,
}

/// D'où vient un mana posé sur une carte jouée (spec #98) : un carré pour un dé, un cristal pour
/// un cristal, un rond pour un jeton (spec #473).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaidMana {
    Die,
    Crystal,
    Token,
}

/// Bandeau du mode choix de la carte à défausser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscardPrompt {
    pub text: String,
    pub cancel: Button,
}

/// Un dé de la Source, déjà traduit (spec 020).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceDie {
    pub color: ManaColor,
    /// Nom de la couleur : « vert ».
    pub name: String,
    pub tooltip: String,
    /// En mode « mettre un dé sur une couleur », le clic qui choisit ce dé (spec 025).
    pub pick: Option<Command>,
    /// Grisé : plus de dé de la Source ce tour (Magie inutile à +3, spec 058, C6).
    pub forbidden: bool,
    /// Coché pour Appel du mana (spec 060).
    pub checked: bool,
}

/// Ligne « Source » du panneau latéral (spec 020).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLine {
    pub title: String,
    /// Dés utilisables, dans l'ordre du lancer.
    pub dice: Vec<SourceDie>,
    /// « épuisé : », présent s'il y a des dés épuisés.
    pub depleted_title: Option<String>,
    /// Dés épuisés, à part (MKUE p. 5, 3.c).
    pub depleted: Vec<SourceDie>,
    /// Dés pris ce tour, relancés à la fin du tour.
    pub taken: Vec<SourceDie>,
    /// « Garder ce dé tel quel » : le dé pris avec l'avantage d'Embrasure de la Source, pas
    /// relancé à la fin du tour (spec 058, C39).
    pub keep: Option<Button>,
}

/// Les cristaux d'une couleur de l'inventaire (spec 021).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrystalGroup {
    pub color: BasicColor,
    pub count: u8,
    /// Emplacements dessinés : la limite de trois (MKUE p. 5, 1.b).
    pub limit: u8,
    /// « Cristaux verts : 1 sur 3 ».
    pub tooltip: String,
}

/// Ligne « Inventaire » du panneau latéral (spec 021).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InventoryLine {
    /// Une par couleur de base, dans l'ordre rouge, bleu, blanc, vert.
    pub groups: Vec<CrystalGroup>,
}

/// Spec #192 : le bandeau de passage, « Sam, à vous de jouer », qui cache la main du joueur de
/// l'écran jusqu'à « Voir ma main ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandOver {
    pub player: arcanum_core::PlayerId,
    pub hero: Option<arcanum_core::Hero>,
    pub title: String,
    pub hint: String,
    /// Spec #252 (C36) : les phrases d'historique du combat depuis le dernier coup du joueur.
    pub since: Vec<String>,
    pub reveal: Button,
    /// Spec #313 (C12, QS1) : « Ordinateur 3 a fini son tour. », quand la pause de l'ordinateur
    /// et le bandeau de passage ne font qu'un.
    pub turn_over: Option<String>,
}

/// Spec #192 (C12, C14), issue #468 : le ruban « Ordre du tour », en tête du panneau de droite, et
/// les encarts des autres joueurs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOrderSection {
    /// « Ordre du tour ».
    pub title: String,
    /// Une carte par joueur (et le fantôme), dans l'ordre du tour ; les éliminés à la fin (spec #439).
    pub cards: Vec<TurnOrderCard>,
    /// « Sam a annoncé la fin de la manche : c'est votre dernier tour. », pour les autres.
    pub announced: Option<String>,
    /// Spec #194 : « Sam passe son tour (défense complète) », rempli par la session.
    pub skipped: Option<String>,
}

impl TurnOrderSection {
    /// Les cases du ruban : les joueurs encore en jeu et le fantôme (spec #439, C35).
    pub fn ribbon(&self) -> Vec<&TurnOrderCard> {
        self.cards
            .iter()
            .filter(|card| card.eliminated.is_none())
            .collect()
    }

    /// Issue #468 : les autres joueurs dans l'ordre des sièges, le même à chaque manche.
    pub fn others(&self) -> Vec<&TurnOrderCard> {
        let mut others: Vec<_> = self
            .cards
            .iter()
            .filter(|card| card.player.is_some() && !card.own)
            .collect();
        others.sort_by_key(|card| card.player);
        others
    }
}

/// Issue #468 : ce que montre l'encart complet d'un joueur, celui de l'écran ou l'ordinateur qui
/// joue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroSide {
    pub portrait: Option<HeroPortrait>,
    pub level: String,
    pub fame: crate::IconValue,
    pub fame_bar: super::FameBar,
    pub level_stats: IconLine,
    pub points: IconLine,
    pub reputation: ReputationNote,
    pub city_shields: Option<String>,
    pub interaction_influence: Option<String>,
    pub inventory: InventoryLine,
    pub tactic: Option<TacticLine>,
    pub deck: String,
    pub discard: PurchaseButton,
    pub set_aside: Option<String>,
}

impl HeroSide {
    /// L'encart du joueur que montre l'écran.
    pub fn of(screen: &super::GameScreen) -> Self {
        HeroSide {
            portrait: screen.portrait.clone(),
            level: screen.player_level.clone(),
            fame: screen.player_fame.clone(),
            fame_bar: screen.fame_bar.clone(),
            level_stats: screen.level_stats.clone(),
            points: screen.points.clone(),
            reputation: screen.reputation.clone(),
            city_shields: screen.city_shields.clone(),
            interaction_influence: screen.interaction_influence.clone(),
            inventory: screen.inventory.clone(),
            tactic: screen.tactic.clone(),
            deck: screen.deck.clone(),
            discard: screen.discard_button.clone(),
            set_aside: screen.set_aside.clone(),
        }
    }
}

/// Spec #192 : un joueur, ou le joueur fantôme (`player` vide) : sa case du ruban et son encart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOrderCard {
    pub player: Option<arcanum_core::PlayerId>,
    /// Issue #468 : le joueur de l'écran, dont l'encart est le premier.
    pub own: bool,
    /// Issue #468 : son nom dans le ruban : « Vous », « Fantôme », « Ordi. 2 », « Léa ».
    pub chip: String,
    /// Issue #468 : le numéro de sa tactique dans le ruban, une fois prise.
    pub number: Option<String>,
    /// Sa petite figurine (spec 061, 075).
    pub portrait: HeroPortrait,
    /// « Léa · Arythea », le héros seul pour le joueur en solo, « Joueur fantôme : Goldyx ».
    pub title: String,
    /// « Tactique : 3 Planification », une fois prise (infobulle du ruban).
    pub tactic: Option<String>,
    /// « Planification », dans son encart déplié (le numéro est dans le ruban).
    pub tactic_name: Option<String>,
    /// « Niv. 2 », pour un joueur.
    pub level: Option<String>,
    /// L'icône Gloire et sa valeur, pour un joueur.
    pub fame: Option<crate::IconValue>,
    /// « Rép. +1 », pour un joueur.
    pub reputation: Option<String>,
    /// « Main 5 · Deck 11 », pour un joueur.
    pub cards: Option<String>,
    /// Spec #200 (C25) : « Ordinateur, niveau Hasard », pour un ordinateur.
    pub seat: Option<String>,
    /// Spec #439 (C35) : « Éliminé » ; son encart reste, sans case dans le ruban.
    pub eliminated: Option<String>,
    /// « Dernier tour joué », pour un joueur qui l'a joué (fin de manche annoncée).
    pub last_turn_played: Option<String>,
    /// Spec #194 (C42), #252 (C40) : « Défense complète : passe son prochain tour ».
    pub flipped: Option<String>,
    /// Le joueur actif, au liseré doré : l'ordinateur qui joue ou décide (spec #200, C25), sinon
    /// le joueur de l'écran.
    pub current: bool,
    /// Spec #313 (C18) : « Défausse 3 », pour chaque autre joueur ; grisé si elle est vide.
    pub discard: Option<PurchaseButton>,
    /// Spec #313 (C18) : « Tour préc. », pour chaque autre joueur ; grisé avant son premier
    /// tour terminé.
    pub previous_turn: Option<PurchaseButton>,
}

/// Spec #200 (C20, C22) : la barre d'action pendant une décision de l'ordinateur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiBanner {
    /// « Ordinateur 2 réfléchit… », tant qu'il n'a pas répondu.
    pub thinking: Option<String>,
    /// « Accélérer » (Espace), pendant son tour.
    pub hurry: Option<Button>,
}

/// Spec #313 (C7, C8) : le bandeau de la pause de fin de tour de l'ordinateur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiPauseBanner {
    /// « Ordinateur 2 a fini son tour. »
    pub text: String,
    /// « Suivant » (Entrée).
    pub next: Button,
}

/// Spec #313 (C21) : la fenêtre « Tour précédent de Ordinateur 2 » : ses cartes jouées puis ses
/// faits, comme la zone de jeu et les faits du tour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviousTurnWindow {
    pub title: String,
    pub play_area: Vec<PlayedLine>,
    /// « Aucune carte jouée », sans carte.
    pub play_area_empty: Option<String>,
    pub turn_facts: Vec<String>,
    /// « Rien de marquant », sans fait.
    pub nothing_this_turn: Option<String>,
    /// « Fermer » (Échap).
    pub close: Button,
}

/// Portrait du héros dans le panneau latéral (spec 065) : sa figurine (spec 075) et son nom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroPortrait {
    pub image: crate::ImageId,
    pub fallback: eframe::egui::Color32,
    pub name: String,
}

/// Issue #421 : « +1 (réputation +2) », après l'Influence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReputationNote {
    pub text: String,
    /// « Interaction impossible », sur la case X.
    pub tooltip: Option<String>,
}

/// Section « Unités » du panneau latéral (spec 042).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitsSection {
    /// « Unités : 1/2 » : unités de la zone sur jetons de commandement, puis « +1 » par emplacement
    /// en plus (issue #421).
    pub header: String,
    /// Dans l'ordre du recrutement.
    pub units: Vec<UnitLine>,
    /// « Aucune unité », sans unité (spec 073, C8).
    pub empty: Option<String>,
    /// Issue #421 : d'où vient chaque jeton de commandement et chaque emplacement en plus.
    pub header_tooltip: String,
}

/// Une unité de la zone, déjà traduite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitLine {
    /// Le choix des deux jetons (Mages d'Altem), à la place de leurs boutons (issue #417).
    pub tokens: Option<TokenPicker>,
    pub card: UnitCard,
    /// La fiche que montre le « i » de la tuile (issue #417).
    pub info: OfferCardView,
    /// « Paysans · niveau I » (spec 071, C13).
    pub text: String,
    /// L'icône Armure et l'armure de l'unité.
    pub armor: crate::IconValue,
    /// Une icône par résistance, sans valeur.
    pub resistances: Vec<crate::IconValue>,
    /// « Disponible » ou « Épuisée », suivi de « Blessée (1) » si elle l'est.
    pub state: String,
    /// Un bouton par capacité, dans l'ordre de la carte.
    pub abilities: Vec<AbilityButton>,
    /// « Renvoyer », pendant le choix de l'unité à renvoyer ; « Assigner », pendant celui de
    /// l'unité d'une bannière (spec 055).
    pub disband: Option<Button>,
    /// Case « cible » du sort en cours qui peut la viser (Renaissance, Flux d'énergie, issue
    /// privée 258).
    pub spell_target: Option<DiscardToggle>,
    /// La bannière qu'elle porte (spec 055, C22, C42).
    pub banner: Option<BannerTag>,
    /// Les capacités de sa bannière : « Annuler l'attaque : Swordsmen (Gloire +1) », « Rendre
    /// disponible » (spec 055, C15, C22).
    pub banner_uses: Vec<Button>,
    /// Son illustration, dessinée en vignette si l'image est présente (spec 072, C7).
    pub illustration: crate::Illustration,
    /// Spec 073 : un bouton d'effet par option de chaque capacité, avec la pastille du mana
    /// qu'elle coûte ; une capacité pas encore codée garde un bouton texte grisé.
    pub effects: Vec<EffectButton>,
    /// Spec #23 : « Soigner (2) » en haut à droite d'une unité blessée, en mode normal (C3 à C5).
    pub heal: Option<HealingButton>,
}

/// Bouton d'achat pendant l'interaction (spec 041) : grisé (sans commande) quand l'influence ne
/// suffit pas ; le texte d'une action avancée en infobulle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseButton {
    pub label: String,
    pub command: Option<Command>,
    pub tooltip: Option<String>,
    /// Spec #20, C21 à C23 : la carte hors zone d'un achat de carte, montrée en infobulle à la
    /// place de `tooltip` ; rien pour un achat sans carte ou d'une carte cachée.
    pub card: Option<super::OfferCardView>,
    /// « E » pour l'offrande à l'autel (spec 071, C21) ; `None` sans touche.
    pub shortcut: Option<String>,
    /// Spec #252 (C39), issue #507 : mis en avant, comme le bouton principal d'une fenêtre ; la
    /// prochaine action attendue, un seul à la fois.
    pub primary: bool,
}

/// Fenêtre de choix (spec #20) : seulement les cartes à prendre maintenant, en cartes hors zone ;
/// un clic encadre, « Valider » prend (spec #369) : artefact (spec 041), sort (spec 043), action
/// avancée ou unité d'une récompense (spec 045), carte d'un effet « gagner » (spec 056),
/// Préparation (spec 060). Les fenêtres de consultation (défausses) la réutilisent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardChoiceWindow {
    pub title: String,
    pub cards: Vec<ChoiceCard>,
    /// « Valider », grisé tant qu'aucune carte n'est encadrée ; absent d'une fenêtre de
    /// consultation et pendant le choix de l'unité à renvoyer.
    pub validate: Option<PurchaseButton>,
    /// Issue #377 : « Choisir l'unité à renvoyer » et « Annuler », à la place de « Valider ».
    pub prompt: Option<DiscardPrompt>,
    /// « Renoncer » (unité d'une récompense), « Annuler » (effet « gagner ») ; rien pour un choix
    /// qu'on ne refuse pas.
    pub close: Option<Button>,
}

/// Fenêtre « Offrande : 3 mana bleu, 7 Gloire » (spec 045, C34) : une ligne-bouton par paiement
/// légal, la note et « Annuler ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AltarWindow {
    pub title: String,
    /// « dé bleu, cristal bleu, jeton bleu », dans l'ordre des actions légales.
    pub payments: Vec<Button>,
    /// « La gloire est gagnée aussitôt. »
    pub note: String,
    pub cancel: Button,
}

/// Bouton d'une capacité d'unité : grisé (sans commande) quand elle ne s'active pas maintenant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbilityButton {
    pub label: String,
    pub command: Option<Command>,
    /// « pas encore disponible » pour une capacité pas encore codée.
    pub tooltip: Option<String>,
}

/// Sorte d'un bouton d'action du plateau (spec 075, issue privée 169) : son icône et sa place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoardActionKind {
    Challenge,
    StartCombat,
    Interact,
    Plunder,
    Burn,
    Enter,
    Tribute,
}

/// Un bouton d'action du plateau, sans sa position : la case où il se pose, ce qu'il fait et son
/// infobulle (spec 075). Il existe exactement quand existait le bouton de la section Ici.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardActionButton {
    pub hex: Hex,
    pub kind: BoardActionKind,
    /// Nom court (`board.action.*`) : lecteurs d'écran et repli sans icône.
    pub label: String,
    /// `None` : grisé (offrande sans mana).
    pub command: Option<Command>,
    /// Infobulle : le libellé du bouton d'avant, son avertissement, puis « Raccourci : … ».
    pub tooltip: Vec<String>,
}

/// Menu du site pendant une interaction, à côté de sa case (spec 075, C30) : ses lignes sont
/// `GameScreen::recruit` puis `GameScreen::purchases`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteMenu {
    pub hex: Hex,
    /// « Interaction : Village ».
    pub title: String,
    /// Replié par le bouton bulle (`Command::ToggleSiteMenu`).
    pub open: bool,
}

/// Spec #355 : un lieu où recruter, vu de loin : sa pastille et sa liste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecruitPlace {
    pub hex: Hex,
    /// « Recrutement : Village ».
    pub title: String,
    /// Infobulle de la pastille ; la seconde ligne invite à cliquer, tant que la liste est fermée.
    pub tooltip: Vec<String>,
    pub units: Vec<RecruitLine>,
    pub close: Button,
}

/// Une unité de la liste : son nom, son coût imprimé et sa carte au survol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecruitLine {
    pub name: String,
    pub cost: crate::IconValue,
    pub card: OfferCardView,
}

/// Fenêtre du choix en attente de Rituel de sang renforcé (spec 056, C4, C5) : les six couleurs de
/// jeton tant qu'il en reste à choisir, puis les paiements du cristal et « Non merci ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenChoice {
    pub title: String,
    /// Une par couleur de mana, or et noir compris ; vide pendant le choix du cristal.
    pub tokens: Vec<TokenButton>,
    /// « Cristal vert · jeton vert », un par paiement légal ; vide pendant le choix des jetons.
    pub payments: Vec<Button>,
    /// « Non merci », pendant le choix du cristal.
    pub decline: Option<Button>,
}

/// Fenêtre de répétition de l'Effet maximum en cours (spec #6, C27) : « Instinct : répétition 1
/// sur 2 », puis un bouton par répétition légale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepetitionWindow {
    pub title: String,
    pub buttons: Vec<Button>,
}

/// La fenêtre de Méditation (spec 057) : les cartes en attente, puis « Sur le deck » et « Sous le
/// deck » une fois l'ordre connu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeditationWindow {
    pub title: String,
    pub cards: Vec<MeditationCard>,
    pub top: Option<Button>,
    pub bottom: Option<Button>,
}

/// Une carte de Méditation : son nom, sa place choisie (1 = la plus haute), et le clic qui la
/// choisit ou la retire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeditationCard {
    pub name: String,
    pub place: Option<usize>,
    pub pick: Option<Command>,
}

/// Bouton d'une couleur de jeton de Rituel de sang (spec 056).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenButton {
    pub color: ManaColor,
    pub label: String,
    pub command: Command,
    /// « 1 » à « 6 », dans l'ordre des couleurs.
    pub shortcut: Option<String>,
}

/// Section « Compétences » du panneau du bas, à droite de la main (spec 051).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillsSection {
    /// « Compétences ».
    pub title: String,
    /// Dans l'ordre où elles ont été gagnées.
    pub skills: Vec<SkillLine>,
    /// Spec #267 : les compétences coopératives de vos alliés, à leur rendre ; `None` sans elles.
    pub offered: Option<OfferedSkills>,
    /// Spec #206 (C58) : les effets des autres en place contre le joueur ; `None` sans eux.
    pub rivals: Option<super::RivalEffects>,
}

/// La section « Offert par vos alliés » (spec #267, C16), sous les compétences du joueur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedSkills {
    /// « Offert par vos alliés ».
    pub title: String,
    pub lines: Vec<OfferedSkillLine>,
}

/// Une compétence posée au centre par un allié : « Rituel de guérison de Léa », et le bouton
/// « Avantage de Rituel de guérison » quand le joueur peut la rendre maintenant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedSkillLine {
    pub skill: arcanum_core::Skill,
    pub text: String,
    /// Le texte de la compétence.
    pub tooltip: String,
    pub advantage: Option<EffectButton>,
}

/// Une compétence gagnée, déjà traduite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillLine {
    pub skill: arcanum_core::Skill,
    pub name: String,
    /// « Une fois par tour » ou « Une fois par manche ».
    pub usage: String,
    /// « Utilisée ce tour », « Retournée jusqu'à la prochaine manche », « Pas encore disponible »
    /// ou le blocage de Motivation ; `None` quand elle est prête.
    pub state: Option<String>,
    /// Un bouton par option, grisé quand elle ne sert pas maintenant.
    pub options: Vec<EffectButton>,
    /// Nom, fréquence, « Hors combat » s'il y a lieu, puis le texte.
    pub tooltip: String,
}

/// Fenêtre du niveau pair (spec #20, C1 à C8) : les compétences révélées, l'offre commune et sa
/// note, puis l'offre d'actions avancées, dont les cartes s'encadrent selon la compétence encadrée,
/// et « Valider » (spec #369).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelChoiceWindow {
    /// « Niveau 2 : choisir une compétence et une action avancée ».
    pub title: String,
    pub revealed_title: String,
    /// Vides une fois la compétence du niveau prise (sauvegarde faite entre les deux choix).
    pub revealed: Vec<SkillOffer>,
    pub common_title: String,
    pub common_note: String,
    /// Vide sans offre commune.
    pub common: Vec<SkillOffer>,
    /// « Actions avancées ».
    pub advanced_actions_title: String,
    /// L'offre d'actions avancées dans son ordre ; vide quand elle l'est (C7).
    pub advanced_actions: Vec<ChoiceCard>,
    /// « Choisissez d'abord une compétence. », tant qu'aucune n'est encadrée.
    pub hint: Option<String>,
    /// « Valider » : la compétence et la carte encadrées, ou la compétence seule quand l'offre est
    /// vide (spec #369).
    pub validate: Option<PurchaseButton>,
}

/// Une carte d'une fenêtre de choix (spec #369) : la carte hors zone, encadrée ou non, la commande
/// qui l'encadre quand elle peut se prendre, sinon l'infobulle qui dit pourquoi (note de l'offre
/// commune, spec #20, C3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceCard {
    /// Sans `take` : « Valider » est sous les cartes.
    pub card: super::OfferCardView,
    pub selected: bool,
    pub select: Option<Command>,
    pub tooltip: Option<String>,
}

/// Une compétence proposée : nom, fréquence, texte ; encadrée ou non, la commande qui l'encadre
/// quand elle est prenable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillOffer {
    pub skill: arcanum_core::Skill,
    pub name: String,
    pub usage: String,
    pub text: String,
    pub selected: bool,
    pub select: Option<Command>,
    /// « Compétence de votre héros : pas prenable ici ».
    pub note: Option<String>,
}

/// Fenêtre du choix de la tactique (spec 060) : six places, une par numéro, en 2 lignes de 3 ;
/// `None` pour une tactique retirée de la partie (un trou).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TacticWindow {
    pub title: String,
    pub slots: Vec<Option<TacticCard>>,
    /// « Valider », grisé tant qu'aucune n'est encadrée ; absent pendant le
    /// retrait de tactique de l'équipe, où un clic sur une tactique la retire (spec #198, C37).
    pub take: Option<PurchaseButton>,
}

/// Une tactique de la fenêtre de choix : grand numéro, nom, texte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TacticCard {
    pub tactic: arcanum_core::Tactic,
    pub number: u8,
    pub name: String,
    pub text: String,
    /// Encadrée : celle que « Valider » prendrait.
    pub selected: bool,
    /// Le clic qui l'encadre ; `None` si elle n'est pas proposée (prise par un autre joueur).
    pub select: Option<Command>,
    /// Spec #192 (C19) : « Prise par Léa », quand un autre joueur l'a prise.
    pub taken_by: Option<String>,
}

/// La tactique du joueur dans le panneau de droite (spec 060).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TacticLine {
    pub name: String,
    /// Son texte, en infobulle.
    pub text: String,
    /// « Retournée : a servi ».
    pub flipped: Option<String>,
    /// « Dessous : 2 carte(s) » (Provisions), sur la ligne du nom (issue #474).
    pub stored: Option<String>,
    /// Dé volé, Au bon moment annoncé.
    pub notes: Vec<String>,
    /// Ses boutons légaux : Au bon moment, Longue Nuit, Appel du mana, Méditation nocturne.
    pub buttons: Vec<Button>,
}

/// Fenêtre d'une décision de tactique : Provisions avant le tour, Longue Nuit pendant la pioche
/// (spec 060, C24, C31 à C33).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TacticDecision {
    pub text: String,
    /// « Dernier tour de la manche : dernière occasion de prendre ces 5 carte(s) en main. », avant
    /// le dernier tour de la manche (Provisions, spec #369).
    pub warning: Option<String>,
    pub buttons: Vec<PurchaseButton>,
}

/// Spec 061 : la section « Joueur fantôme » du panneau de droite (C37).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DummySection {
    /// Le portrait de son héros, en petit (spec 065).
    pub portrait: HeroPortrait,
    /// « Joueur fantôme : Goldyx ».
    pub title: String,
    /// « Faux départ », une fois tirée.
    pub tactic: Option<String>,
    /// « Deck (11) » et une case par carte, en dos de carte (MKUE p. 15, *Note 1* ; spec #21, C1).
    pub deck: DummyPile,
    /// « Défausse (5) » et une case par carte, à sa couleur ; toute la barre ouvre la fenêtre de
    /// sa défausse (spec 061, C38 ; spec #21, C6).
    pub discard: DummyPile,
    pub crystals: DummyCrystals,
    /// « A annoncé la fin de la manche : c'est votre dernier tour. », en orange (C40).
    pub announced: Option<String>,
}

/// Spec #21 : le deck ou la défausse du fantôme, une case par carte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DummyPile {
    /// « Deck (11) », « Défausse (5) ».
    pub label: String,
    /// De la plus ancienne à la plus récente, à droite.
    pub cells: Vec<PileCell>,
    /// Le clic sur la barre : la fenêtre de la défausse, quand elle a des cartes (C6).
    pub command: Option<Command>,
}

/// Spec #21 : une carte du deck ou de la défausse du fantôme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PileCell {
    /// La couleur de la carte ; aucune pour un dos de carte (deck).
    pub color: Option<BasicColor>,
    pub mark: CellMark,
    /// Le nom de la carte, les cartes en plus si elle est du dernier tour, et l'aide de la barre.
    pub tooltip: String,
}

/// Spec #21 : le cadre d'une case, selon le dernier tour du fantôme (C2, C3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellMark {
    /// Pas du dernier tour.
    None,
    /// Une des 3 cartes du dernier tour : cerclée de blanc.
    Turn,
    /// Une carte en plus, gagnée par ses cristaux : cerclée de rouge.
    Extra,
}

/// Spec 061 : les cristaux du fantôme, l'icône colorée de l'inventaire une fois par cristal, rangés
/// par couleur, sans emplacement vide (retour de Mathieu).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DummyCrystals {
    pub crystals: Vec<BasicColor>,
    /// « bleu : 1, vert : 2 ».
    pub tooltip: String,
}

/// « 2 jetons : » et les six couleurs, sur la tuile de l'unité (issue #417). La couleur déjà prise
/// reste cliquable et sans marque : on peut la prendre deux fois.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenPicker {
    pub prompt: String,
    /// Le premier jeton, montré à côté de la consigne ; un clic dessus le retire.
    pub chosen: Option<ManaColor>,
    pub undo: String,
    pub colors: Vec<PickerColor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerColor {
    pub color: ManaColor,
    pub command: Option<Command>,
    pub tooltip: String,
}
