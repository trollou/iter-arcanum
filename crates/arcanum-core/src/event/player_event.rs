//! `PlayerEvent` : l'événement tel qu'un joueur a le droit de le voir (produit par `filter_event`).

use super::*;

/// Un événement tel qu'un joueur a le droit de le voir.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub enum PlayerEvent {
    // Spec #206 : ce qu'un joueur fait aux autres.
    /// Une Blessure en main de `to`, sans jet ni parade ; `payment` : la couleur du mana que `to`
    /// vient d'utiliser, si c'est son propre paiement que l'effet de `from` punit.
    WoundGiven {
        from: PlayerId,
        to: PlayerId,
        source: crate::RivalSource,
        payment: Option<ManaColor>,
    },
    /// Fuite de mana : `player` perd ce cristal, tiré au hasard, par le sort `spell` de `by`.
    CrystalLost {
        by: PlayerId,
        spell: CardId,
        player: PlayerId,
        color: BasicColor,
    },
    /// Lecture d'esprit : `player` n'a pas de carte de la couleur et montre sa main à tous, jusqu'à
    /// la fin du tour de `by`.
    HandRevealed {
        by: PlayerId,
        player: PlayerId,
        cards: Vec<CardId>,
    },
    /// Lecture d'esprit : `player` défausse cette carte de sa main.
    CardDiscardedByOther {
        by: PlayerId,
        spell: CardId,
        player: PlayerId,
        card: CardId,
    },
    /// Vol d'esprit : `card`, défaussée par `from`, va dans la main de `to` sous le nom `gained` (le
    /// numéro d'exemplaire change si `to` l'a déjà).
    CardStolen {
        spell: CardId,
        from: PlayerId,
        to: PlayerId,
        card: CardId,
        gained: CardId,
    },
    /// Flux d'énergie : `by` épuise cette unité de `owner`, sans utiliser sa capacité.
    UnitSpentByOther {
        by: PlayerId,
        spell: CardId,
        owner: PlayerId,
        unit: UnitCard,
    },
    /// La suite d'un sort contre les autres joueurs attend des réponses.
    RivalEffectStarted {
        effect: crate::RivalEffect,
    },
    /// Fuite de mana : le lanceur prend un des cristaux perdus (le gain suit).
    LostCrystalTaken {
        player: PlayerId,
        color: BasicColor,
    },
    /// Le lanceur ne prend rien, ou n'épuise pas d'unité chez l'adversaire en cours.
    InteractionDeclined {
        player: PlayerId,
    },
    // Spec #197 : assaut coopératif de cité, public.
    CooperativeAssaultProposed {
        initiator: PlayerId,
        city: Hex,
        shares: Vec<(PlayerId, u8)>,
    },
    CooperativeAssaultAnswered {
        player: PlayerId,
        accept: bool,
    },
    CooperativeAssaultStarted {
        shares: Vec<(PlayerId, Vec<EnemyToken>)>,
    },
    CooperativeAssaultTurn {
        player: PlayerId,
    },
    CooperativeAssaultGivenUp {
        player: PlayerId,
    },
    CooperativeAssaultCombatsEnded,
    // Spec #194 : combat entre joueurs.
    DuelStarted {
        aggressor: PlayerId,
        defender: PlayerId,
        hex: Hex,
        from: Hex,
    },
    DuelAttended {
        player: PlayerId,
        full: bool,
    },
    RoundOrderTokenFlipped {
        player: PlayerId,
    },
    DuelAttackDeclared {
        attacker: PlayerId,
        points: crate::ElementPoints,
    },
    DuelPassed {
        player: PlayerId,
    },
    DuelPhaseEnded,
    /// Spec #194 : Blessures mises dans la main du héros par l'autre joueur (MKUE p. 12, 5.b).
    DuelWoundsTaken {
        player: PlayerId,
        wounds: Vec<CardId>,
    },
    DuelBlockDeclared {
        blocker: PlayerId,
        total: u32,
        reduction: u32,
        damage: u32,
    },
    DuelDamageAssigned {
        target: crate::DuelTarget,
        cost: u32,
    },
    ArtifactStolen {
        from: PlayerId,
        to: PlayerId,
        card: CardId,
    },
    PlayerPushedBack {
        player: PlayerId,
        to: Hex,
    },
    DuelDamageEnded {
        lost: u32,
    },
    DuelEnded {
        winner: Option<PlayerId>,
    },
    RoundOrderTokenFlippedBack {
        player: PlayerId,
    },
    DuelUnitAffected {
        player: PlayerId,
        unit: UnitCard,
        change: crate::DuelUnitChange,
        source: crate::ModifierSource,
    },
    DuelContributionCancelled {
        player: PlayerId,
        unit: UnitCard,
        points: crate::ElementPoints,
        source: crate::ModifierSource,
    },
    DuelUnitMarked {
        player: PlayerId,
        unit: UnitCard,
        source: crate::ModifierSource,
    },
    DuelFortificationsLifted {
        player: PlayerId,
    },
    GameStarted {
        config: GameConfig,
    },
    TilePlaced {
        tile: TileId,
        position: TilePosition,
    },
    /// Seul le dos des tuiles se voit.
    TileDeckFormed {
        counts: TileDeckCounts,
    },
    TileRevealed {
        tile: TileId,
        position: TilePosition,
    },
    HeroFigurePlaced {
        player: PlayerId,
        hex: Hex,
    },
    DeckShuffled {
        player: PlayerId,
        count: usize,
    },
    /// `card` n'est connue que du joueur qui pioche.
    CardDrawn {
        player: PlayerId,
        card: Option<CardId>,
    },
    CardPlayed {
        player: PlayerId,
        card: CardId,
        play: CardPlay,
        effect: Effect,
    },
    CardDiscarded {
        player: PlayerId,
        card: CardId,
    },
    HeroMoved {
        player: PlayerId,
        from: Hex,
        to: Hex,
        cost: u8,
    },
    Explored {
        player: PlayerId,
        position: TilePosition,
        cost: u8,
    },
    TurnEnded {
        player: PlayerId,
    },
    TurnStarted {
        player: PlayerId,
        turn: u32,
    },
    /// Publique : la Source se voit sur la table.
    SourceRolled {
        dice: Vec<ManaColor>,
    },
    /// Cristal gagné dans l'inventaire : à la fin du tour sur une mine (spec 021).
    CrystalGained {
        player: PlayerId,
        color: BasicColor,
    },
    /// Dé de la Source pris pour payer un effet ; il reste à sa place jusqu'à la fin du tour
    /// (spec 022).
    DieTaken {
        player: PlayerId,
        die: u8,
        color: ManaColor,
    },
    /// Cristal de l'inventaire dépensé pour payer un effet (spec 022).
    CrystalUsed {
        player: PlayerId,
        color: BasicColor,
    },
    /// Dé pris relancé et rendu à la Source à la fin du tour ; `color` est le résultat
    /// (spec 022).
    DieReturned {
        player: PlayerId,
        die: u8,
        color: ManaColor,
    },
    /// Spec 025 : jetons et reprise, publics.
    ManaTokenGained {
        player: PlayerId,
        color: ManaColor,
    },
    ManaTokenUsed {
        player: PlayerId,
        color: ManaColor,
    },
    CardReturnedToHand {
        player: PlayerId,
        card: CardId,
    },
    DieSet {
        player: PlayerId,
        die: u8,
        color: BasicColor,
    },
    /// Fin de la manche `round`, annoncée deck vide (spec 023) : plus de décision jusqu'à la
    /// manche suivante, ni après la dernière.
    RoundEnded {
        round: u32,
    },
    /// Spec #439 : `player` était sur le portail quand il s'est fermé ; il ne joue plus.
    HeroEliminated {
        player: PlayerId,
    },
    /// Début de la manche `round` : le plateau Jour/Nuit a été retourné, `time_of_day` est
    /// déjà calculé (spec 023).
    RoundStarted {
        round: u32,
        time_of_day: TimeOfDay,
    },
    /// Seul le nombre de jetons se voit (spec 030).
    EnemyPileShuffled {
        color: EnemyColor,
        count: usize,
    },
    /// Seul le nombre de jetons se voit (spec 031).
    EnemyPileReshuffled {
        color: EnemyColor,
        count: usize,
    },
    EnemyTokenPlaced {
        token: EnemyToken,
        hex: Hex,
    },
    /// Spec 043 : un défenseur face cachée ne montre que sa couleur.
    DefenderPlaced {
        color: EnemyColor,
        hex: Hex,
    },
    CityPlaced {
        hex: Hex,
        color: crate::BasicColor,
        level: u8,
    },
    MegapolisPlaced {
        city: Hex,
        hex: Hex,
        color: crate::BasicColor,
        level: u8,
    },
    EnemyTokenRevealed {
        hex: Hex,
        token: EnemyToken,
    },
    AssaultStarted {
        player: PlayerId,
        site: Hex,
        from: Hex,
    },
    EnemiesProvoked {
        player: PlayerId,
        enemies: Vec<Hex>,
    },
    /// Spec 031 : le combat est public.
    EnemyChallenged {
        player: PlayerId,
        enemy: Hex,
    },
    CombatStarted {
        player: PlayerId,
        enemies: Vec<(Hex, EnemyToken)>,
    },
    CombatPhaseStarted {
        player: PlayerId,
        phase: CombatPhase,
    },
    CombatEnded {
        player: PlayerId,
    },
    AttackDeclared {
        player: PlayerId,
        targets: Vec<EnemyToken>,
    },
    EnemiesDefeated {
        player: PlayerId,
        enemies: Vec<EnemyToken>,
        fame: u32,
    },
    AttackFailed {
        player: PlayerId,
    },
    BlockDeclared {
        player: PlayerId,
        target: EnemyToken,
    },
    EnemyBlocked {
        player: PlayerId,
        enemy: EnemyToken,
    },
    BlockFailed {
        player: PlayerId,
    },
    /// Les Blessures n'ont rien de caché : copiées telles quelles.
    WoundsTaken {
        player: PlayerId,
        enemy: EnemyToken,
        wounds: Vec<CardId>,
    },
    /// Spec 053 : public.
    WoundFromCard {
        player: PlayerId,
        card: CardId,
        wound: CardId,
    },
    /// Spec 033 : le combat est public.
    PoisonWoundsDiscarded {
        player: PlayerId,
        enemy: EnemyToken,
        wounds: Vec<CardId>,
    },
    HandParalyzed {
        player: PlayerId,
        cards: Vec<CardId>,
    },
    EnemySummoned {
        player: PlayerId,
        summoner: EnemyToken,
        token: EnemyToken,
    },
    SummonedEnemyDiscarded {
        player: PlayerId,
        summoner: EnemyToken,
    },
    SummonsHeld {
        player: PlayerId,
        held: bool,
    },
    WoundsHealed {
        player: PlayerId,
        wounds: Vec<CardId>,
    },
    KnockedOut {
        player: PlayerId,
        cards: Vec<CardId>,
    },
    /// Spec 035 : public.
    LevelGained {
        player: PlayerId,
        level: u8,
    },
    /// Gloire gagnée hors combat : une tuile révélée dans « Première reconnaissance » (spec 063).
    FameGained {
        player: PlayerId,
        fame: u32,
    },
    /// Spec #193 : la Gloire de ligne de Conquête éclair, publique.
    LineFameGained {
        player: PlayerId,
        fame: u32,
    },
    /// Une cité a été révélée : le tour qui suit celui-ci est le dernier (MKUE p. 18 ; spec 063).
    LastTurnAnnounced {
        player: PlayerId,
    },
    /// La partie est terminée : plus aucune décision (spec 063).
    /// Seul le nombre de cartes se voit (spec 050).
    CommonDeckShuffled {
        deck: CommonDeck,
        count: usize,
    },
    /// La carte du dessus de sa pioche entre dans l'offre : en première place pour les actions
    /// avancées et les sorts, à la suite pour les unités (spec 050).
    OfferCardDealt {
        offer: Offer,
        card: CommonCard,
    },
    /// La carte quitte l'offre et va sous sa pioche (MKUE p. 4, 2.c à 2.e ; spec 050).
    OfferCardReturned {
        offer: Offer,
        card: CommonCard,
    },
    /// Les deux compétences du dessus de la pile révélées à un niveau pair, en attente du choix
    /// (MKUE p. 11, 6.b ; spec 051).
    SkillsRevealed {
        player: PlayerId,
        skills: Vec<Skill>,
    },
    /// La compétence gagnée, face visible devant le joueur (MKUE p. 5, *Using Skills* 2.a).
    SkillGained {
        player: PlayerId,
        skill: Skill,
    },
    /// La compétence prise dans l'offre commune : l'action avancée sera la dernière (spec 051).
    SkillTakenFromCommonOffer {
        player: PlayerId,
        skill: Skill,
    },
    /// La compétence révélée non gardée, posée dans l'offre commune (spec 051).
    SkillToCommonOffer {
        skill: Skill,
    },
    /// La compétence utilisée, avec l'effet de l'option au moment de la journée (spec 051) :
    /// utilisée ce tour, ou retournée si elle sert une fois par manche.
    SkillUsed {
        player: PlayerId,
        skill: Skill,
        option: u8,
        effect: Effect,
    },
    /// Une compétence coopérative posée au centre (MKUE p. 5, *Using Skills* 4.b ; spec 058) : son
    /// avantage au tour suivant du joueur, avec la couleur de Surcharge de mana.
    SkillPlacedInCenter {
        player: PlayerId,
        skill: Skill,
        color: Option<ManaColor>,
    },
    /// L'avantage du centre de cette compétence, consommé (spec 058).
    CenterAdvantageUsed {
        player: PlayerId,
        skill: Skill,
    },
    /// À la fin du tour suivant, la compétence posée au centre revient retournée, son avantage
    /// perdu (MKUE p. 4, 2.g ; Compendium, *Skill Tokens* S4, S5 ; spec 058).
    CenterSkillReturned {
        player: PlayerId,
        skill: Skill,
    },
    /// L'unité recrutée va sous le jeton de Loyauté sans faille (spec 058).
    UnitUnderBonds {
        player: PlayerId,
        unit: UnitCard,
    },
    /// Le dé pris avec l'avantage d'Embrasure de la Source sera rendu tel quel à la fin du tour
    /// (spec 058).
    SourceDieKept {
        player: PlayerId,
        die: u8,
    },
    /// Botte secrète sur cet ennemi : Armure −`by` (ses résistances au moment de l'utiliser),
    /// jamais sous 1, pour le combat (spec 058).
    ResistanceBroken {
        player: PlayerId,
        enemy: EnemyToken,
        by: u8,
    },
    /// Le joueur gagne la carte de l'offre : sur le dessus de son deck (MKUE p. 5, *"Gain"
    /// Effects* 3 ; spec 050).
    OfferCardGained {
        player: PlayerId,
        offer: Offer,
        card: CommonCard,
        /// Où va la carte : le dessus du deck, sauf quand la carte qui la fait gagner dit autre
        /// chose (spec 056).
        to: CardDestination,
    },
    /// La réputation change de `change`, bornée à la piste, aussitôt (spec 040, Q3).
    ReputationChanged {
        player: PlayerId,
        change: i8,
    },
    /// Le héros interagit avec les habitants de ce site : mouvement non dépensé perdu, puis le
    /// bonus de réputation s'ajoute à l'influence déjà jouée, gardée par variante maison
    /// (MKUE p. 6, 6.e ; p. 8, 2.a ; spec 040 ; issue #95).
    InteractionStarted {
        player: PlayerId,
        site: Site,
        bonus: i8,
        city_shields: u8,
    },
    /// Unité recrutée : elle quitte l'offre (sans la compléter) et entre dans la zone des unités,
    /// disponible et non blessée ; l'influence baisse de `cost` (MKUE p. 8, 4.a ; spec 042).
    UnitRecruited {
        player: PlayerId,
        unit: UnitCard,
        cost: u8,
    },
    /// Spec 055 : une bannière de la main assignée à une unité (MKUE p. 5, 8).
    BannerAssigned {
        player: PlayerId,
        card: CardId,
        unit: UnitCard,
    },
    /// Spec 055 : la bannière d'une unité va dans la défausse : l'unité détruite ou renvoyée, ou une
    /// autre bannière assignée (MKUE p. 5, 8.a).
    BannerLost {
        player: PlayerId,
        card: CardId,
        unit: UnitCard,
    },
    /// Spec 055 (MKUE p. 5, 8.b ; Q2) : à la fin de la manche, ces bannières quittent leurs unités
    /// pour le deck, avant son mélange ; les bannières retournées se remettent face visible.
    BannersReclaimed {
        player: PlayerId,
        banners: Vec<CardId>,
    },
    /// Spec 055 : un mana payé par la face renforcée d'un anneau (mana illimité de sa couleur ou
    /// noir) ; rien n'est retiré.
    EndlessManaUsed {
        player: PlayerId,
        color: ManaColor,
    },
    /// Spec 055 : la bannière de l'unité a servi. Terreur : l'unité épuisée, `enemy` n'attaque pas
    /// ce combat ; Courage : la bannière retournée.
    BannerUsed {
        player: PlayerId,
        unit: UnitCard,
        enemy: Option<EnemyToken>,
    },
    /// Spec 055 : un dé de mana lancé par l'artefact `card` (Corne de la colère, Poche de mana) ;
    /// ce qu'il donne suit dans ses événements.
    ArtifactDieRolled {
        player: PlayerId,
        card: CardId,
        color: ManaColor,
    },
    /// Unité renvoyée pour en recruter une autre : elle quitte la partie (MKUE p. 5, 4.a).
    UnitDisbanded {
        player: PlayerId,
        unit: UnitCard,
    },
    /// Unité activée pour l'option `option` de sa capacité `ability`, d'effet `effect` : elle est
    /// épuisée, l'effet compte comme celui d'une carte (MKUE p. 5, 5 ; spec 042).
    UnitActivated {
        player: PlayerId,
        unit: UnitCard,
        ability: u8,
        option: u8,
        effect: Effect,
        /// L'ennemi du combat visé par la capacité (spec 053).
        enemy: Option<EnemyToken>,
    },
    /// L'unité redevient disponible (MKUE p. 5, 6 ; spec 042).
    UnitReadied {
        player: PlayerId,
        unit: UnitCard,
    },
    /// L'unité reçoit des Blessures hors dégâts (Épéistes d'Utem ; spec 042).
    UnitWounded {
        player: PlayerId,
        unit: UnitCard,
        wounds: u8,
    },
    /// Les dégâts de l'ennemi de `enemy` assignés à cette unité : `wounds` Blessures (0 à 2) ;
    /// les dégâts restants baissent de son armure (MKUE p. 9, *Assign Damage Phase* 4 ; spec 042).
    DamageAssignedToUnit {
        player: PlayerId,
        enemy: EnemyToken,
        unit: UnitCard,
        wounds: u8,
    },
    /// L'unité est détruite (paralysant, MKUE p. 10, 6.b) : elle quitte la partie.
    UnitDestroyed {
        player: PlayerId,
        unit: UnitCard,
    },
    /// Une Blessure de l'unité soignée pour `cost` points de soin (MKUE p. 11, 3.c ; spec 042).
    UnitHealed {
        player: PlayerId,
        unit: UnitCard,
        cost: u8,
    },
    /// Nouvelle manche : toutes les unités redeviennent disponibles (MKUE p. 4, 2.g ; spec 042).
    UnitsReadied {
        player: PlayerId,
    },
    /// Un point de soin acheté pour `cost` influence pendant une interaction (MKUE p. 8, 4.b ;
    /// spec 041).
    HealingBought {
        player: PlayerId,
        cost: u8,
    },
    /// Action avancée achetée au monastère : elle quitte l'offre d'unités, sans la compléter, pour
    /// le dessus du deck ; l'influence baisse de `cost` (MKUE p. 8, 4.c ; spec 041).
    AdvancedActionBought {
        player: PlayerId,
        card: CardId,
        cost: u8,
    },
    AdvancedActionDrawnBlind {
        player: PlayerId,
        card: CardId,
        cost: u8,
    },
    ArtifactBought {
        player: PlayerId,
        cost: u8,
    },
    EliteUnitAdded {
        player: PlayerId,
        card: CommonCard,
        cost: u8,
    },
    /// Sort acheté à une tour de mage conquise : il quitte l'offre de sorts pour le dessus du
    /// deck ; l'influence baisse de `cost` (MKUE p. 8, 4.d ; spec 043).
    SpellBought {
        player: PlayerId,
        card: CardId,
        cost: u8,
    },
    /// Incendie du monastère de `hex` commencé : points non dépensés perdus, plus de déplacement
    /// ni de repos, le combat qui suit exclut les unités (carte du monastère ; spec 041).
    MonasteryBurnStarted {
        player: PlayerId,
        hex: Hex,
    },
    /// Ennemi du monastère vaincu : un jeton Bouclier du joueur sur `hex`, le monastère est
    /// incendié, une récompense artefact gagnée (carte du monastère ; spec 041).
    MonasteryBurned {
        player: PlayerId,
        hex: Hex,
    },
    /// Le jeton `token` de `hex` quitte le plateau de jeu pour la défausse de sa couleur, sans être vaincu
    /// (ennemi d'un incendie raté ; FAQ p3 ; spec 041).
    EnemyTokenDiscarded {
        hex: Hex,
        token: EnemyToken,
    },
    SiteConquered {
        player: PlayerId,
        hex: Hex,
    },
    CityShieldPlaced {
        player: PlayerId,
        hex: Hex,
        enemy: EnemyToken,
    },
    CityConquered {
        hex: Hex,
        leader: PlayerId,
    },
    HeroWithdrew {
        player: PlayerId,
        from: Hex,
        to: Hex,
    },
    /// Artefacts tirés du dessus de la pioche pour une récompense : ils attendent le choix ; une
    /// récompense de moins (MKUE p. 11, *End of the Turn* 5.b ; spec 041).
    ArtifactsDrawn {
        player: PlayerId,
        cards: Vec<CardId>,
    },
    /// L'artefact pris va sur le dessus du deck (spec 041).
    ArtifactTaken {
        player: PlayerId,
        card: CardId,
    },
    /// L'artefact tiré non pris va sous la pioche d'artefacts (spec 041).
    ArtifactReturned {
        card: CardId,
    },
    /// Village pillé au début du tour : plus de pillage ce tour (carte du village ; spec 041).
    VillagePlundered {
        player: PlayerId,
    },
    /// Mouvement dépensé dans l'attaque en cours (Agilité, spec 052) : 1 point pour Attaque 1
    /// physique, ou 2 pour Attaque à distance 1 (`ranged`, phase d'attaque à distance).
    MoveSpentAsAttack {
        player: PlayerId,
        ranged: bool,
    },
    /// Influence dépensée dans la parade en cours (Diplomatie, spec 052) : 1 point pour Parade 1
    /// de cet élément.
    InfluenceSpentAsBlock {
        player: PlayerId,
        element: Element,
    },
    /// Retraite forcée à la fin du tour (MKUE p. 11, *End of the Turn* 2 ; spec 052) : la figurine
    /// revient sur ses pas par les cases de `path`, jusqu'à la dernière, et prend ces Blessures en
    /// main, une par case.
    ForcedWithdrawal {
        player: PlayerId,
        path: Vec<Hex>,
        wounds: Vec<CardId>,
    },
    /// Temporisation gardée à la fin du tour (spec 052) : la carte quitte la zone de jeu pour le
    /// dessus (`top`) ou le dessous du deck.
    SteadyTempoKept {
        player: PlayerId,
        card: CardId,
        top: bool,
    },
    AdventureSiteEntered {
        player: PlayerId,
        hex: Hex,
    },
    /// Un dé de récompense lancé de la réserve, pas de la Source (Compendium, *Mana* S14 ;
    /// spec 044) : au donjon conquis, or ou noir donnent une récompense sort, sinon artefact ; en
    /// fin de tour, un cristal aléatoire.
    RewardDieRolled {
        player: PlayerId,
        color: ManaColor,
    },
    /// Une Blessure de `from` jetée sur une clairière magique, rendue à la pile de Blessures : pas un
    /// soin (carte de la clairière ; spec 044).
    WoundThrownAway {
        player: PlayerId,
        from: WoundPile,
    },
    /// Seul le nombre de jetons se voit (spec 045).
    RuinPileShuffled {
        count: usize,
    },
    /// La pile est face cachée : seul le nombre de compétences se voit (spec 051).
    SkillPileShuffled {
        player: PlayerId,
        count: usize,
    },
    /// Spec 045 : un jeton posé face cachée ne se voit pas.
    RuinTokenPlaced {
        token: Option<RuinToken>,
        hex: Hex,
        face_up: bool,
    },
    RuinTokenRevealed {
        hex: Hex,
        token: RuinToken,
    },
    AltarTributePaid {
        player: PlayerId,
        hex: Hex,
    },
    UnitRewardTaken {
        player: PlayerId,
        unit: UnitCard,
    },
    UnitRewardDeclined {
        player: PlayerId,
    },
    /// Une carte action quitte le jeu (MKUE p. 5, *Discarding and Throwing Away* 2.b ; spec 056) :
    /// de la main (Décomposition, Entraînement) ou de la zone de jeu (cible d'Effet maximum).
    CardDestroyed {
        player: PlayerId,
        card: CardId,
        from: DestroyedFrom,
    },
    /// Effet maximum joué avec `target` (spec #6) : la cible quitte la main, ses répétitions (3 de
    /// base, 2 renforcé) se jouent une par une.
    MaximalEffectStarted {
        player: PlayerId,
        card: CardId,
        target: CardId,
        strong: bool,
    },
    /// Une répétition de l'Effet maximum en cours (spec #6) : la cible jouée par `play`, son
    /// effet ajouté comme celui d'une carte jouée, sans la déplacer.
    RepetitionPlayed {
        player: PlayerId,
        card: CardId,
        play: CardPlay,
        effect: Effect,
    },
    /// Les répétitions restantes, devenues impossibles, sont perdues (spec #6, Q1).
    RepetitionsLost {
        player: PlayerId,
        count: u8,
    },
    /// Le dé de la Source à cette position est relancé et y reste (Tempête de mana, spec 056).
    DieRerolled {
        die: u8,
        color: ManaColor,
    },
    /// Le joueur refuse le cristal de Rituel de sang renforcé (spec 056).
    CrystalDeclined {
        player: PlayerId,
    },
    /// Influence dépensée pour une action avancée par Apprentissage ; le modificateur est retiré
    /// (spec 056). La carte gagnée suit (`OfferCardGained`).
    AdvancedActionLearned {
        player: PlayerId,
        card: CardId,
        cost: u8,
    },
    /// Les cristaux dépensés ce tour reviennent dans l'inventaire (Maîtrise du cristal, spec 056).
    CrystalsReturned {
        player: PlayerId,
        colors: Vec<BasicColor>,
    },
    /// Distorsion temporelle : les cartes de la zone de jeu reviennent en main au lieu d'aller dans la défausse (spec 057).
    CardsReturnedToHand {
        player: PlayerId,
        cards: Vec<CardId>,
    },
    /// Cette carte de la zone de jeu est écartée jusqu'à la fin de la manche (Distorsion temporelle, spec 057).
    CardSetAside {
        player: PlayerId,
        card: CardId,
    },
    /// Le même joueur joue aussitôt un tour supplémentaire, sans pioche (Distorsion temporelle, spec 057).
    ExtraTurnStarted {
        player: PlayerId,
    },
    /// Les cartes tirées au hasard dans la défausse par Méditation, qui attendent leur place (spec 057).
    DiscardPicked {
        player: PlayerId,
        cards: Vec<CardId>,
    },
    /// Les cartes de Méditation remises de la défausse sur le deck (`top`) ou dessous, la première la plus haute (spec 057).
    CardsPlacedOnDeck {
        player: PlayerId,
        top: bool,
        order: Vec<CardId>,
    },
    /// La pioche a profité des cartes en plus de Méditation (spec 057).
    DrawBonusUsed {
        player: PlayerId,
    },
    /// Le dé de la Source gardé par Puits de mana jusqu'à la fin de la manche, par sa position (spec 057).
    DieKept {
        player: PlayerId,
        die: u8,
    },
    /// Cet ennemi est détruit par un sort : vaincu comme par une attaque (gloire), une créature
    /// invoquée sans gloire (spec 054, Q2).
    EnemyDestroyed {
        player: PlayerId,
        enemy: EnemyToken,
    },
    /// L'attaque différée du Bouclier ardent ajoutée à l'attaque en cours (spec 054).
    DeferredAttackUsed {
        player: PlayerId,
        amount: u8,
        element: Element,
    },
    TacticChosen {
        player: PlayerId,
        tactic: crate::Tactic,
    },
    TacticsRemoved {
        tactics: Vec<crate::Tactic>,
    },
    TacticRemovedByTeam {
        tactic: crate::Tactic,
    },
    DeckReshuffled {
        player: PlayerId,
        count: usize,
    },
    DieStolen {
        player: PlayerId,
        die: u8,
    },
    StolenDieUsed {
        player: PlayerId,
    },
    RightMomentAnnounced {
        player: PlayerId,
    },
    RoundOrderSet {
        order: Vec<PlayerId>,
    },
    TacticFollowUpDone {
        player: PlayerId,
    },
    EndOfRoundAnnounced {
        player: PlayerId,
    },
    TurnForfeited {
        player: PlayerId,
    },
    /// Les cartes remises, triées : leur ordre dans le deck reste caché.
    LongNightUsed {
        player: PlayerId,
        cards: Vec<CardId>,
    },
    DrawStopped {
        player: PlayerId,
        missing: usize,
    },
    ManaSearchUsed {
        player: PlayerId,
    },
    /// Spec #191 (C24) : les cartes viennent de la main, cachées aux autres joueurs, qui n'en
    /// voient que le nombre.
    CardsShuffledIntoDeck {
        player: PlayerId,
        count: usize,
        cards: Option<Vec<CardId>>,
    },
    /// La carte posée reste cachée, au joueur compris (Q4).
    CardStored {
        player: PlayerId,
    },
    StoredCardsTaken {
        player: PlayerId,
    },
    StolenDieReturned {
        player: PlayerId,
        color: ManaColor,
    },
    CardSearched {
        player: PlayerId,
        card: Option<CardId>,
    },
    /// Le deck et la pile triés : leur ordre reste caché (spec 061, C32).
    DummySetUp {
        hero: crate::Hero,
        crystals: Vec<BasicColor>,
        skills: Vec<Skill>,
        deck: Vec<CardId>,
    },
    DummyTacticDrawn {
        tactic: crate::Tactic,
    },
    DummyTurnPlayed {
        cards: Vec<CardId>,
    },
    DummyAnnouncedEndOfRound,
    DummyCardAdded {
        card: CardId,
    },
    DummyCrystalGained {
        color: BasicColor,
    },
    /// Seul le nombre de cartes se voit.
    DummyDeckShuffled {
        count: usize,
    },
    DummySkillRevealed {
        skill: Skill,
    },
    GameEnded {
        reason: GameEndReason,
    },
}
