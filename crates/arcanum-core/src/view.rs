use std::collections::BTreeMap;

use crate::city::CityState;
use crate::combat::{PlayMoment, is_playable_now, spell_enemy_targets};
use crate::engine::{after_forced_withdrawal, forced_withdrawal_path, wings_of_night_castable};
use crate::exploration::removed_counts;
use crate::{
    Action, CardPlay, CommonSkillView, ManaPayment, PolarSource, Skill, SkillEffect, SkillView,
};
use crate::{
    Assault, BasicColor, CardId, Combat, CommonCard, CommonDeck, Effect, EnemyColor, EnemyToken,
    FinalScore, FinalScoring, GameContent, GameEndReason, GameState, Hero, Hex, Interaction,
    Inventory, LastTurn, ManaChoice, ManaColor, Map, Meditation, Modifier, ModifierKind, MoveRules,
    NextTile, Offer, OwnedUnit, PlayedCard, PlayerId, Reputation, RuinToken, Scenario, Tactic,
    TacticSlot, TacticView, TileDeckCounts, TimeOfDay, TurnFact, final_score, next_tile,
};

/// Ce qu'un joueur a le droit de connaître de l'état.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PlayerView {
    pub player: PlayerId,
    pub hand: Vec<CardId>,
    pub deck_size: usize,
    /// Spec #201 (D2) : les cartes de sa pioche, triées, jamais leur ordre ; le joueur les connaît
    /// par différence (cartes possédées moins main, défausse et zone de jeu). Celles sous Provisions y
    /// sont aussi : personne ne sait lesquelles (spec #302, C8), d'où `deck_size` à part.
    pub deck_cards: Vec<CardId>,
    /// Spec #201 (D2) : son décompte si la partie finissait maintenant, sans les titres qui
    /// comparent les joueurs.
    pub provisional_score: FinalScore,
    pub has_pending_decision: bool,
    /// Spec #206, tout public : un effet nouveau touche les autres joueurs ; la suite en attente
    /// d'un sort ; les mains montrées ; ce que les autres lui ont fait depuis son dernier tour ; les
    /// Malédictions de mana contre lui ; les Blessures que lui coûterait un mana de chaque couleur
    /// (seulement celles qui en coûtent).
    pub interactions_open: bool,
    pub rival_effect: Option<crate::RivalEffect>,
    pub shown_hands: Vec<crate::ShownHand>,
    pub suffered: Vec<crate::Suffered>,
    pub curses: Vec<crate::ManaCurseView>,
    pub payment_wounds: Vec<(ManaColor, usize)>,
    /// Public, forme du plateau de jeu comprise.
    pub scenario: Option<Scenario>,
    pub hero: Option<Hero>,
    pub map: Map,
    pub figure: Option<Hex>,
    /// Seul le dos des tuiles de la pioche se voit (MKUE p. 3).
    pub tile_deck: TileDeckCounts,
    /// Publics : zone de jeu, points du tour et défausse (spec 013).
    pub play_area: Vec<PlayedCard>,
    pub move_points: u32,
    pub influence_points: i32,
    pub discard: Vec<CardId>,
    /// Public (spec 014).
    pub time_of_day: TimeOfDay,
    /// Dos de la prochaine tuile à révéler, ou tuile écartée, ou rien (spec 015).
    pub next_tile: NextTile,
    /// Tuiles écartées encore révélables, par dos : leur nombre est public, pas leur identité.
    pub removed_tiles: TileDeckCounts,
    /// Numéro du tour, public (spec 016).
    pub turn: u32,
    /// Spec #201 (D9) : les cases entrées pendant le tour, sans la case de départ.
    pub turn_steps: usize,
    /// Numéro de la manche, public (spec 023) ; le nombre de manches est dans le scénario.
    pub round: u32,
    /// Source, publique (spec 020).
    pub source: Vec<ManaColor>,
    /// Inventaire, public (spec 021).
    pub inventory: Inventory,
    /// Dés pris ce tour, publics (spec 022).
    pub dice_taken: Vec<u8>,
    /// Jetons de mana de la zone de jeu, publics (spec 025).
    pub mana_tokens: Vec<ManaColor>,
    /// Dés que le joueur peut prendre ce tour, dés de plus compris (spec 025).
    pub dice_limit: usize,
    /// Dés mis sur une couleur ce tour, publics (spec 025).
    pub dice_set: Vec<u8>,
    /// Jetons d'ennemis face visible, par case (spec 030) ; sans les défenseurs face cachée
    /// (spec 043).
    /// Une liste par case (spec 044, Q1).
    #[serde(serialize_with = "crate::serde_pairs::serialize")]
    pub enemy_tokens: BTreeMap<Hex, Vec<EnemyToken>>,
    /// Défenseurs face cachée : leur case et leur couleur seulement (spec 043).
    #[serde(serialize_with = "crate::serde_pairs::serialize")]
    pub face_down_defenders: BTreeMap<Hex, Vec<EnemyColor>>,
    /// Spec 062, public : chaque cité révélée, sa couleur, son niveau, ses Boucliers et son Seigneur.
    #[serde(serialize_with = "crate::serde_pairs::serialize")]
    pub cities: BTreeMap<Hex, CityState>,
    /// Nombre de jetons de chaque pile d'ennemis : l'ordre reste caché (spec 030).
    pub enemy_piles: BTreeMap<EnemyColor, usize>,
    /// Phase de mouvement finie (provocation, spec 030 ; début de l'action, issue privée 164), et cases
    /// des ennemis à combattre.
    pub movement_ended: bool,
    pub enemies_to_fight: Vec<Hex>,
    /// Le combat entier est public : ennemis, phase, cibles, totaux (spec 031).
    pub combat: Option<Combat>,
    /// Total de gloire, public (spec 031).
    pub fame: u32,
    /// Défausses d'ennemis, publiques ; l'ordre d'une pile ne l'est jamais (spec 031).
    pub enemy_discards: BTreeMap<EnemyColor, Vec<EnemyToken>>,
    /// Le héros peut encore se reposer ce tour (spec 034).
    pub can_rest: bool,
    /// Issue #540 : une carte a été jouée ce tour, même sortie de la zone de jeu (artefact détruit,
    /// bannière assignée : spec 055), sans celles d'une défense partielle ; pour le tour minimum.
    pub card_played: bool,
    /// Spec 055 (Q2) : la manche finie, le choix des bannières à reprendre attend.
    pub banner_reclaim: bool,
    /// L'action du tour n'est plus possible, ou pas encore (interagir, entrer, faire une offrande) ;
    /// public. L'écran s'en sert pour ses boutons grisés au lieu de recopier la règle (issue privée 141).
    pub turn_action_taken: bool,
    /// Spec 035, tout public : niveau, valeurs du jeton de niveau, gloire du niveau suivant
    /// (aucune au niveau 10), niveau atteint à la fin du tour s'il change, niveaux gagnés à la
    /// dernière fin de tour.
    pub level: u8,
    pub armor: u8,
    pub hand_limit: usize,
    pub command_tokens: u8,
    pub next_level_fame: Option<u32>,
    pub pending_level: Option<u8>,
    pub levels_gained: Vec<u8>,
    /// Spec 063, tout public : dernier tour, raison de la fin de partie, et le décompte final,
    /// donné seulement une fois la partie terminée et si le scénario en a un (C19).
    pub last_turn: LastTurn,
    /// Issue #223 : à plusieurs, ce joueur est dans son propre dernier tour (`last_turn` est global).
    pub on_last_turn: bool,
    /// Issue #470 : ce joueur a encore son dernier tour de la partie à jouer, après celui en cours.
    pub last_turn_to_come: bool,
    pub game_end: Option<GameEndReason>,
    pub final_score: Option<FinalScore>,
    /// Spec 064 : cités conquises et cités du scénario, seulement pour Conquête en solitaire.
    pub conquest: Option<crate::ConquestProgress>,
    /// Spec 050 : les trois offres (première place en tête), le nombre de cartes de chaque pioche
    /// commune (jamais leur ordre), les choix d'action avancée en attente.
    pub offers: BTreeMap<Offer, Vec<CommonCard>>,
    pub common_decks: BTreeMap<CommonDeck, usize>,
    pub advanced_action_choices: u8,
    /// Spec 040, public : réputation et son bonus d'interaction (`None` sur X).
    pub reputation: Reputation,
    pub reputation_bonus: Option<i8>,
    /// L'interaction en cours ce tour, publique (spec 040).
    pub interaction: Option<Interaction>,
    /// Spec 042, public : la zone des unités, dans l'ordre du recrutement, et les points de soin.
    /// Les dégâts en cours d'assignation sont dans `combat`.
    pub units: Vec<OwnedUnit>,
    pub healing_points: u32,
    /// Issue privée 341, public : les unités de l'offre recrutables dans le lieu de l'interaction en
    /// cours, dans l'ordre de l'offre, quelle que soit l'Influence (l'écran grise les trop chères).
    pub recruitable_units: Vec<crate::UnitCard>,
    /// Spec 041, public : les jetons Bouclier par case, les monastères incendiés, le monastère
    /// incendié ce tour (son combat exclut les unités), les récompenses artefact du tour et les
    /// artefacts tirés en attente du choix.
    #[serde(serialize_with = "crate::serde_pairs::serialize")]
    pub shields: BTreeMap<Hex, PlayerId>,
    pub burned_monasteries: Vec<Hex>,
    pub burning: Option<Hex>,
    pub artifact_rewards: u8,
    pub drawn_artifacts: Vec<CardId>,
    /// Spec 043, public : l'assaut du tour (site assailli, case de départ), les récompenses sort
    /// du tour et les choix de sort en attente.
    pub assault: Option<Assault>,
    pub spell_rewards: u8,
    pub spell_choices: u8,
    /// Spec 044, public : le site d'aventure où le joueur est entré ce tour, et le moment de la
    /// journée du combat (la Nuit dans un donjon ou un tombeau).
    pub adventure: Option<Hex>,
    pub combat_time_of_day: TimeOfDay,
    /// Spec 044, public : les cristaux aléatoires gagnés ce tour et les choix de couleur en
    /// attente.
    pub crystal_rewards: u8,
    pub crystal_choices: u8,
    /// Spec 044, public : le dé de récompense du donjon conquis ce tour (C45).
    pub reward_die: Option<ManaColor>,
    /// Bonus de limite de main de la pioche près d'une forteresse possédée, public (spec 043).
    pub keep_hand_bonus: usize,
    /// Bonus de limite de main d'une cité conquise à portée (spec 062) : +1 avec un Bouclier,
    /// +2 pour le Seigneur.
    pub city_hand_bonus: usize,
    /// Spec 057 : les cartes en plus de Méditation à la prochaine pioche (issue #421).
    pub draw_bonus: usize,
    /// Spec 045 : les ruines non conquises, par case, avec leur jeton face visible, ou `None` face
    /// cachée ; le nombre de jetons de la pile (son ordre reste caché).
    #[serde(serialize_with = "crate::serde_pairs::serialize")]
    pub ruins: BTreeMap<Hex, Option<RuinToken>>,
    pub ruin_pile: usize,
    /// Le nombre de compétences encore dans la pile ; jamais leur ordre (spec 051).
    pub skill_pile_count: usize,
    /// Spec 045, public : les récompenses de ruines du tour (lot de cristaux, action avancée,
    /// unité), les choix d'unité et d'artefacts à garder en attente, et les ruines révélées par le
    /// dernier pas ou trajet (C40).
    pub crystal_set_rewards: u8,
    pub advanced_action_rewards: u8,
    pub unit_rewards: u8,
    pub unit_choices: u8,
    pub artifacts_to_keep: u8,
    pub revealed_ruins: Vec<Hex>,
    /// Spec 073, public : les faits du tour, dans l'ordre, et les jetons de mana dépensés ce tour.
    pub turn_facts: Vec<TurnFact>,
    pub spent_mana_tokens: Vec<ManaColor>,
    /// Spec 052, public : les effets en cours, avec leur source, et les règles de déplacement
    /// qu'ils font (coûts réduits, lacs franchissables).
    pub modifiers: Vec<Modifier>,
    pub move_rules: MoveRules,
    /// Spec 052, public : la retraite forcée qui suivrait la fin du tour maintenant, hors assaut en
    /// cours.
    pub forced_withdrawal: Option<ForcedWithdrawalPreview>,
    /// Spec 052, public : la vue telle que la laisserait cette retraite forcée (figurine sur la case
    /// d'arrivée, Blessures en main, limite de main près d'une forteresse), pour l'écran de fin du
    /// tour (issue privée 217).
    pub after_withdrawal: Option<Box<PlayerView>>,
    /// Spec 056, public : le choix en attente de Rituel de sang renforcé (jetons restant à choisir,
    /// cristal proposé).
    pub mana_choice: Option<ManaChoice>,
    /// Spec #6, public : l'Effet maximum en cours (cible, base ou renforcé, répétitions jouées et
    /// total), et les Effets maximum joués ce tour, finis compris, pour la zone de jeu.
    pub maximal_effect: Option<crate::MaximalEffect>,
    pub maximal_effects: Vec<crate::MaximalEffect>,
    /// Spec 058, public : les avantages du centre de ce tour, l'Influence d'interaction (Fortune
    /// clinquante), plus de dé de la Source ce tour (Magie inutile à +3), l'unité sous le jeton
    /// de Loyauté sans faille.
    pub center_advantages: Vec<crate::CenterAdvantage>,
    /// Spec #267, public : les compétences au centre de tous les joueurs.
    pub center_skills: Vec<crate::CenterSkillView>,
    pub interaction_influence: u32,
    pub source_dice_forbidden: bool,
    pub bonds_unit: Option<crate::UnitCard>,
    /// Spec 056, public : les cristaux qui reviendront à la fin du tour avec Maîtrise du cristal
    /// renforcée, au plus 3 par couleur.
    pub crystals_to_return: Vec<BasicColor>,
    /// Spec 057, public : le dé de la Source gardé par Puits de mana (par sa position), les cartes
    /// écartées par Distorsion temporelle, le tour supplémentaire en cours, les cartes de
    /// Méditation qui attendent leur place, et le Mouvement en combat d'Ailes de la nuit.
    pub kept_die: Option<u8>,
    pub set_aside: Vec<CardId>,
    pub extra_turn: bool,
    pub meditation: Option<Meditation>,
    pub fly_in_combat: bool,
    /// Spec 051, public : les compétences gagnées (état, options utilisables), les deux révélées
    /// en attente du choix, l'offre commune (prenable ou non), et la contrainte de la dernière
    /// place après une compétence de l'offre commune.
    pub skills: Vec<SkillView>,
    pub skill_choice: Vec<Skill>,
    pub common_skills: Vec<CommonSkillView>,
    pub lowest_advanced_action_only: bool,
    /// Spec #20, public : pendant le choix d'un niveau pair, pour chaque compétence prenable, les
    /// actions avancées de l'offre qu'elle laisse prendre, dans l'ordre de l'offre ; vide sinon.
    pub skill_choice_cards: Vec<(Skill, Vec<CardId>)>,
    /// Spec 060, public : pendant le choix, une case par tactique du moment (disponible, retirée,
    /// prise par un joueur) ; les tactiques retirées de la partie ; la tactique du joueur et son
    /// état ; les cartes du deck pendant le choix de Préparation, triées (pas leur ordre).
    pub tactic_choice: Vec<(Tactic, TacticSlot)>,
    pub removed_tactics: Vec<Tactic>,
    pub tactic: Option<TacticView>,
    pub preparation_choice: Vec<CardId>,
    /// Spec 061, public (MKUE p. 15, *Note 1* ; Compendium, *Miscellaneous* S2) : le joueur
    /// fantôme sans l'ordre de son deck ni de sa pile de compétences ; qui joue en premier.
    pub dummy: Option<DummyView>,
    pub round_order: Option<crate::RoundOrder>,
    /// Spec #191 (C23), public : les autres joueurs, dans l'ordre du tour, sans leur main ni
    /// l'ordre de leur deck ; l'ordre du tour et le joueur dont c'est le tour ou le choix.
    pub opponents: Vec<OpponentView>,
    pub turn_order: Vec<PlayerId>,
    pub current_player: Option<PlayerId>,
    /// Spec #439, public : le joueur a été éliminé à la fermeture du portail.
    pub eliminated: bool,
    /// Spec #439 : le héros sur la case du portail ; s'ils sont deux, celui que l'autre a rejoint. Ouvert
    /// ou fermé : voir `portal()`.
    pub portal_holder: Option<PlayerId>,
    /// Spec #191 (C25, C26), public : à plusieurs, la partie finie, le décompte de chaque joueur
    /// et les vainqueurs.
    pub final_scores: Option<crate::Standings>,
    /// Spec #192, public : le nom de chaque joueur (indice = `PlayerId`), vide s'il n'en a pas, et
    /// qui a annoncé la fin de la manche en cours (MKUE p. 6, 3).
    pub player_names: Vec<String>,
    /// Spec #200, public : humain ou ordinateur, et son niveau, pour chaque joueur (indice =
    /// `PlayerId`) ; jamais la graine de l'ordinateur.
    pub seats: Vec<crate::SeatKind>,
    pub round_announced_by: Option<PlayerId>,
    /// Spec #194 (C34), public : le combat entre joueurs en cours, ou fini dans ce tour.
    pub duel: Option<DuelView>,
    /// Spec #194 (C42) : le jeton d'ordre du tour du joueur retourné (il passera son prochain tour).
    pub round_order_flipped: bool,
    /// Spec #198, public : le retrait de tactique en attente, les tactiques que l'équipe peut
    /// retirer ; vide sinon.
    pub team_removal: Vec<Tactic>,
    /// Spec #198, public : l'ordre du tour avec la place du joueur fantôme à plusieurs, une fois
    /// toutes les tactiques prises (`GameState::turn_seats`).
    pub turn_seats: Vec<crate::TurnSeat>,
    /// Spec #197 (C2), #273 (C7) : les assauts coopératifs que le joueur peut proposer, une cité
    /// chacun : celles à un pas d'abord.
    pub cooperative_assault_offers: Vec<crate::CooperativeAssaultOffer>,
    /// Spec #197 (C8, C34) : l'invité qui a refusé la dernière proposition du joueur.
    pub cooperative_refusal: Option<PlayerId>,
    /// Spec #197 (C30), public : l'assaut coopératif en cours, la même vue pour tous.
    pub cooperative_assault: Option<crate::CooperativeAssault>,
    /// Spec #273 (C14), public : l'initiateur, pas encore entré, viendra avec Attaque souterraine.
    pub cooperative_by_spell: bool,
    /// Spec #197 (C35) : la cause du jeton d'ordre du tour retourné du joueur.
    pub round_order_flip: Option<crate::RoundOrderFlip>,
    /// Spec #277 (C8) : pendant l'assignation, ce que ferait chaque `AssignDamage` légale.
    pub damage_previews: Vec<crate::DamagePreview>,
    /// Spec #277 (C9) : pendant un combat, les unités qui ne peuvent pas recevoir de dégâts.
    pub undamageable_units: Vec<crate::UndamageableUnit>,
}

/// Spec #194 (C34) : le combat entre joueurs tel que chacun le voit ; tout y est public.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DuelView {
    pub aggressor: PlayerId,
    pub defender: PlayerId,
    pub hex: Hex,
    pub attendance: Option<crate::Attendance>,
    pub phase: crate::DuelPhase,
    pub step: crate::DuelStep,
    /// Le joueur qui attaque dans l'échange en cours.
    pub attacker: PlayerId,
    /// L'attaque en cours de l'attaquant, par élément, avant validation.
    pub attack_in_progress: Option<crate::ElementPoints>,
    /// L'attaque validée de l'échange, par élément.
    pub attack: Option<crate::ElementPoints>,
    /// À distance, l'attaquant n'a que le siège (MKUE p. 12, 3.a ; C40).
    pub siege_only: bool,
    /// La parade en cours du pareur : inefficaces avant division, efficaces, total et réduction.
    pub block_in_progress: Option<DuelBlockView>,
    /// La parade validée de l'échange.
    pub block: Option<crate::DuelBlock>,
    /// Les dégâts restants à assigner.
    pub damage: u32,
    /// Les cibles des dégâts, à l'étape d'assignation.
    pub targets: Vec<DuelTargetView>,
    pub passes: u8,
    pub history: Vec<crate::DuelRecord>,
    /// Une fois fini : le vainqueur, ou `None` pour un nul.
    pub outcome: Option<Option<PlayerId>>,
    /// Spec #228 (C27) : les unités des deux joueurs, avec leurs changements dans le combat.
    pub units: Vec<DuelUnitView>,
    /// Spec #228 (C27) : la part de chaque unité dans l'attaque validée, et si elle est annulée.
    pub contributions: Vec<crate::DuelContribution>,
    /// Spec #252 (C15) : la Gloire que gagnerait l'attaquant de l'échange en l'emportant, publique
    /// comme les Gloires et niveaux dont elle se déduit ; 0 hors de l'assignation des dégâts.
    pub win_fame: u32,
}

/// Spec #228 (C27) : une unité d'un participant, telle que le combat la compte.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DuelUnitView {
    pub owner: PlayerId,
    pub unit: crate::UnitCard,
    /// L'armure qui compte : bannière comprise, réduite, jamais sous 1 (MKUE p. 13, 2.d).
    pub armor: u32,
    /// L'armure sans réduction, bannière comprise.
    pub printed_armor: u32,
    /// Les résistances qui comptent : bannière comprise, moins celles perdues.
    pub resistances: Vec<crate::Resistance>,
    /// Les changements du combat (armure réduite, résistances et fortification perdues).
    pub changes: Option<crate::DuelUnitChanges>,
}

/// Spec #194 : la parade en cours contre un joueur (C38).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DuelBlockView {
    pub halved: u32,
    pub full: u32,
    pub total: u32,
    pub reduction: u32,
}

/// Spec #194 : une cible des dégâts et son coût ; abordable avec les dégâts restants (C39).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DuelTargetView {
    pub target: crate::DuelTarget,
    pub cost: u32,
    pub affordable: bool,
}

/// Un autre joueur tel que le joueur le voit (spec #191, C23) : ce qui est sur la table, et le
/// nombre de cartes de sa main, de son deck et de sa défausse.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct OpponentView {
    pub player: PlayerId,
    pub hero: Option<Hero>,
    pub figure: Option<Hex>,
    pub fame: u32,
    pub level: u8,
    pub reputation: Reputation,
    /// Unités et leurs Blessures.
    pub units: Vec<OwnedUnit>,
    /// Cristaux.
    pub inventory: Inventory,
    pub skills: Vec<crate::OwnedSkill>,
    pub tactic: Option<Tactic>,
    pub hand_size: usize,
    pub deck_size: usize,
    /// Spec #313 : sa défausse, face visible (MKUE p. 3), dans l'ordre de la pile.
    pub discard: Vec<CardId>,
    /// La fin de la manche annoncée, ce joueur a joué son dernier tour (MKUE p. 6, 3).
    pub last_turn_played: bool,
    /// Spec #194 (C42) : son jeton d'ordre du tour retourné.
    pub round_order_flipped: bool,
    /// Spec #197 (C35) : la cause de son jeton retourné.
    pub round_order_flip: Option<crate::RoundOrderFlip>,
    /// Spec #200, public : son tour en cours (cartes posées face visible, MKUE p. 3 ; points et
    /// jetons sur la table), vide hors de son tour.
    pub play_area: Vec<PlayedCard>,
    pub turn_facts: Vec<TurnFact>,
    pub move_points: u32,
    pub influence_points: i32,
    pub mana_tokens: Vec<ManaColor>,
    /// Issue #421, public : de quoi détailler sa limite de main (forteresses, cité,
    /// Méditation) et son emplacement de Loyauté sans faille occupé.
    pub keep_hand_bonus: usize,
    pub city_hand_bonus: usize,
    pub draw_bonus: usize,
    pub bonds_unit: Option<crate::UnitCard>,
    /// Spec #439 : éliminé à la fermeture du portail ; il n'est plus dans `turn_order`.
    pub eliminated: bool,
    /// Spec #313 : son dernier tour terminé, cartes jouées et faits ; `None` avant son premier
    /// tour fini (issue #321).
    pub previous_turn: Option<crate::TurnRecord>,
}

/// Le joueur fantôme tel que le joueur le voit (spec 061, C31).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DummyView {
    pub hero: Hero,
    pub tactic: Option<Tactic>,
    pub deck_size: usize,
    pub discard: Vec<CardId>,
    /// Cristaux par couleur, dans l'ordre de `BasicColor::ALL`.
    pub crystals: Vec<(BasicColor, u8)>,
    pub last_turn: Vec<CardId>,
    pub announced: bool,
    pub skill_count: usize,
}

/// Spec 061 : le fantôme sans l'ordre de son deck ni de sa pile.
fn dummy_view(dummy: &crate::DummyState) -> DummyView {
    DummyView {
        hero: dummy.hero(),
        tactic: dummy.tactic(),
        deck_size: dummy.deck().len(),
        discard: dummy.discard().to_vec(),
        crystals: BasicColor::ALL
            .into_iter()
            .map(|color| (color, dummy.crystals(color)))
            .collect(),
        last_turn: dummy.last_turn().to_vec(),
        announced: dummy.announced(),
        skill_count: dummy.skills().len(),
    }
}

impl DummyView {
    pub fn crystals(&self, color: BasicColor) -> u8 {
        self.crystals
            .iter()
            .find(|(held, _)| *held == color)
            .map_or(0, |(_, count)| *count)
    }
}

/// La retraite forcée annoncée, hors assaut en cours : la figurine est alors sur le site, qu'elle
/// quittera par la retraite d'assaut (spec 052, C26).
fn forced_withdrawal_preview(
    state: &GameState,
    player: PlayerId,
) -> Option<ForcedWithdrawalPreview> {
    let p = state.player(player)?;
    if p.assault.is_some() {
        return None;
    }
    let path = forced_withdrawal_path(state, p)?;
    Some(ForcedWithdrawalPreview {
        to: *path.last()?,
        wounds: path.len(),
    })
}

/// La retraite forcée annoncée (spec 052) : la case d'arrivée et le nombre de Blessures, une par
/// case parcourue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ForcedWithdrawalPreview {
    pub to: Hex,
    pub wounds: usize,
}

/// Spec #439 : le portail d'un scénario où il se ferme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalState {
    /// La première manche : plusieurs figurines, et personne à y attaquer.
    Open,
    /// Fermé, personne dessus.
    Free,
    /// Fermé, tenu par ce joueur.
    Held(PlayerId),
}

/// Le héros dont c'est le tour vient d'entrer : tant qu'un autre est là, il ne tient rien (C18).
fn portal_holder(state: &GameState) -> Option<PlayerId> {
    let on_portal = |&player: &PlayerId| state.figure(player) == Some(Hex::ORIGIN);
    state
        .turn_order()
        .iter()
        .copied()
        .filter(on_portal)
        .min_by_key(|&player| player == state.active)
}

impl PlayerView {
    /// Spec #439 (MKUE p. 22, *Special Rules*) : l'état du portail, s'il se ferme dans ce scénario.
    pub fn portal(&self) -> Option<PortalState> {
        self.scenario.filter(Scenario::portal_closes)?;
        if self.round <= 1 {
            return Some(PortalState::Open);
        }
        Some(
            self.portal_holder
                .map_or(PortalState::Free, PortalState::Held),
        )
    }

    /// Spec #502 : la cité de cette case, l'une ou l'autre moitié d'une Mégapole, et la case où elle
    /// est rangée dans `cities`, sa moitié gauche.
    pub fn city_of(&self, hex: Hex) -> Option<(Hex, &crate::CityState)> {
        crate::city::city_of(&self.cities, hex)
    }

    /// Issue #419 : une conversion (spec 052 : Agilité, Diplomatie) deviendrait-elle possible en
    /// faisant cette déclaration d'attaque ou de parade ? Faux pour toute autre action, ou hors
    /// d'un combat.
    pub fn conversion_after(&self, declaration: &Action) -> bool {
        let Some(mut combat) = self.combat.clone() else {
            return false;
        };
        match declaration {
            Action::DeclareAttack { targets } => combat.declare_attack(targets),
            Action::DeclareBlock { target } => combat.declare_block(*target),
            _ => return false,
        }
        crate::combat::move_conversion(&self.modifiers, self.move_points, &combat).is_some()
            || crate::combat::influence_conversion(&self.modifiers, self.influence_points, &combat)
                .is_some()
    }

    /// Issue #208 : l'Armure de l'unité qui compte, bannière et bonus du tour compris (Bannière de
    /// gloire), pour que l'écran montre le bonus.
    pub fn unit_armor(&self, unit: crate::UnitCard) -> u8 {
        unit.unit
            .definition()
            .armor
            .saturating_add(crate::combat::armor_bonus(
                &self.units,
                &self.modifiers,
                unit,
            ))
    }

    /// Issue #208 : l'effet d'une capacité de l'unité avec ses bonus (Bannière de gloire, Au cœur
    /// du combat), tel que le moteur le compte à l'activation.
    pub fn unit_effect(&self, unit: crate::UnitCard, effect: Effect) -> Effect {
        crate::combat::unit_effect_bonus(&self.units, &self.modifiers, unit, effect)
    }

    /// Vrai si l'effet se joue maintenant, mana mis à part : la même règle que les actions légales
    /// (issue privée 111), pour que l'écran montre aussi les effets renforcés faute de mana.
    pub fn is_playable_now(&self, effect: Effect) -> bool {
        self.is_option_playable_now(effect, &[])
    }

    /// Les ennemis que viserait maintenant un sort de `color` dont l'option a ces points et pose ces
    /// modificateurs (spec 054) : les cibles des actions légales, pour que l'écran dise pourquoi un
    /// sort qui vise un ennemi reste grisé (issue #207). Vide hors combat et contre un joueur.
    pub fn spell_targets(
        &self,
        effect: Effect,
        modifiers: &[ModifierKind],
        color: BasicColor,
    ) -> Vec<EnemyToken> {
        let Some(combat) = self
            .combat
            .as_ref()
            .filter(|combat| !combat.ended && combat.duel.is_none())
        else {
            return Vec::new();
        };
        let kinds: Vec<crate::EnemyModifierKind> = modifiers
            .iter()
            .filter_map(|kind| match *kind {
                ModifierKind::OnTargetEnemy(kind) => Some(kind),
                ModifierKind::OnTargetEnemyByFortification { plain, .. } => Some(plain),
                _ => None,
            })
            .collect();
        spell_enemy_targets(combat, &kinds, effect == Effect::DestroyEnemy, color)
    }

    /// Vrai si l'offre d'unités a une unité (spec 057).
    fn unit_offer(&self) -> bool {
        self.offers
            .get(&Offer::Units)
            .is_some_and(|cards| cards.iter().any(|card| card.unit().is_some()))
    }

    /// Vrai si une option (effet de points et modificateurs posés) se joue maintenant, mana mis à
    /// part (spec 052) : ses points servent, ou l'un de ses modificateurs.
    pub fn is_option_playable_now(&self, effect: Effect, modifiers: &[ModifierKind]) -> bool {
        // Un combat fini laisse le tour se dérouler comme avant (`Moment::Free`).
        let combat = self.combat.as_ref().filter(|combat| !combat.ended);
        is_playable_now(
            effect,
            modifiers,
            PlayMoment {
                combat,
                movement_ended: self.movement_ended,
                interacting: self.interaction.is_some(),
                modifiers: &self.modifiers,
                // L'aventure de nuit n'est pas dans la vue : les actions légales le savent.
                units_fight: !self.units.is_empty() && self.burning.is_none(),
                // Spec 057 : le Mouvement d'Ailes de la nuit, le tour supplémentaire.
                fly_in_combat: self.fly_in_combat,
                extra_turn: self.extra_turn,
                unit_offer: self.unit_offer(),
                offer_units_fight: self.unit_offer()
                    && (combat.is_none() || self.burning.is_none()),
                interactions: self.interactions_open,
            },
        )
    }
}

pub fn view(state: &GameState, player: PlayerId) -> PlayerView {
    view_with(state, player, crate::engine::decision_and_legal(state))
}

/// La vue, la décision en attente et les actions légales déjà calculées (`decision_and_legal`).
pub(crate) fn view_with(
    state: &GameState,
    player: PlayerId,
    known: Option<(crate::PendingDecision, Vec<Action>)>,
) -> PlayerView {
    let mut view = base_view(state, player, known);
    if view.forced_withdrawal.is_some() {
        // Calculé par le moteur, comme les fins de tour légales ; la vue d'après n'a plus de retraite.
        let after = after_forced_withdrawal(state, player);
        let known = crate::engine::decision_and_legal(&after);
        view.after_withdrawal = Some(Box::new(base_view(&after, player, known)));
    }
    view
}

fn base_view(
    state: &GameState,
    player: PlayerId,
    known: Option<(crate::PendingDecision, Vec<Action>)>,
) -> PlayerView {
    // Calculées une fois : la décision en attente et les actions légales coûtent un calcul
    // complet des actions (le simulateur de la spec #201 demande une vue par coup).
    let decision = known.as_ref().map(|(decision, _)| *decision);
    let legal = match known {
        Some((decision, legal)) if decision.player == player => legal,
        _ => Vec::new(),
    };
    PlayerView {
        player,
        hand: state.hand(player).to_vec(),
        deck_size: state.deck(player).len(),
        deck_cards: {
            let mut cards = state.deck(player).to_vec();
            // Spec #302 (C8) : les cartes sous Provisions, que personne ne connaît.
            cards.extend(state.tactic(player).into_iter().flat_map(|t| &t.stored));
            cards.sort_unstable();
            cards
        },
        provisional_score: final_score(state, player),
        has_pending_decision: decision.is_some_and(|d| d.player == player),
        interactions_open: state.interactions_open(),
        rival_effect: state.rival_effect().cloned(),
        shown_hands: state.shown_hands().to_vec(),
        suffered: state.suffered(player).to_vec(),
        curses: state.curses(player),
        payment_wounds: ManaColor::ALL
            .into_iter()
            .map(|color| (color, state.payment_wounds(player, color)))
            .filter(|&(_, wounds)| wounds > 0)
            .collect(),
        scenario: state.scenario().copied(),
        hero: state.hero(player),
        map: state.map().clone(),
        figure: state.figure(player),
        tile_deck: state.tile_deck().counts(),
        play_area: state.play_area(player).to_vec(),
        move_points: state.move_points(player),
        influence_points: state.influence_points(player),
        discard: state.discard_pile(player).to_vec(),
        time_of_day: state.time_of_day(),
        next_tile: next_tile(state.map(), state.tile_deck()),
        removed_tiles: removed_counts(state.map(), state.tile_deck()),
        turn: state.turn(),
        turn_steps: state.turn_steps(player),
        round: state.round(),
        source: state.source().to_vec(),
        inventory: state.inventory(player),
        dice_taken: state.dice_taken(player).to_vec(),
        mana_tokens: state.mana_tokens(player).to_vec(),
        dice_limit: state.dice_limit(player),
        dice_set: state.dice_set(player).to_vec(),
        enemy_tokens: state
            .enemy_tokens()
            .iter()
            .filter(|(hex, _)| !state.is_face_down(**hex))
            .map(|(hex, tokens)| (*hex, tokens.clone()))
            .collect(),
        face_down_defenders: state.face_down_defenders(),
        cities: state.cities().clone(),
        enemy_piles: EnemyColor::ALL
            .into_iter()
            .map(|color| (color, state.enemy_pile(color).len()))
            .collect(),
        movement_ended: state.movement_ended(player),
        enemies_to_fight: state.enemies_to_fight(player).to_vec(),
        combat: state.combat(player).cloned(),
        fame: state.fame(player),
        enemy_discards: EnemyColor::ALL
            .into_iter()
            .map(|color| (color, state.enemy_discard(color).to_vec()))
            .collect(),
        can_rest: state.can_rest(player),
        card_played: state.player(player).is_some_and(crate::engine::card_played),
        banner_reclaim: state.player(player).is_some_and(|p| p.banner_reclaim),
        turn_action_taken: state.turn_action_taken(player),
        level: state.level(player),
        armor: state.armor(player),
        hand_limit: state.hand_limit(player),
        command_tokens: state.command_tokens(player),
        next_level_fame: GameContent::embedded()
            .fame_track()
            .next_threshold(state.level(player)),
        pending_level: state.pending_level(player),
        levels_gained: state.levels_gained(player).to_vec(),
        last_turn: state.last_turn(),
        on_last_turn: state.on_last_turn(player),
        last_turn_to_come: state.last_turn_to_come(player),
        game_end: state.game_end(),
        // Le décompte compte les Blessures du deck, caché : seulement quand plus rien ne se pioche.
        final_score: state
            .game_end()
            .filter(|_| {
                state
                    .scenario()
                    .is_some_and(|scenario| scenario.scoring() != FinalScoring::None)
            })
            .map(|_| final_score(state, player)),
        conquest: crate::conquest_progress(state),
        offers: Offer::ALL
            .into_iter()
            .map(|offer| (offer, state.offer(offer).to_vec()))
            .collect(),
        common_decks: CommonDeck::ALL
            .into_iter()
            .map(|deck| (deck, state.common_deck(deck).len()))
            .collect(),
        advanced_action_choices: state.advanced_action_choices(player),
        reputation: state.reputation(player),
        reputation_bonus: state.reputation_bonus(player),
        interaction: state.interaction(player),
        units: state.units(player).to_vec(),
        healing_points: state.healing_points(player),
        recruitable_units: crate::engine::recruitable_units(state, player),
        shields: state.shields().clone(),
        burned_monasteries: state.burned_monasteries(),
        burning: state.burning(player),
        artifact_rewards: state.artifact_rewards(player),
        drawn_artifacts: state.drawn_artifacts(player).to_vec(),
        assault: state.assault(player),
        spell_rewards: state.spell_rewards(player),
        spell_choices: state.spell_choices(player),
        adventure: state.adventure(player),
        combat_time_of_day: state.combat_time_of_day(player),
        crystal_rewards: state.crystal_rewards(player),
        crystal_choices: state.crystal_choices(player),
        reward_die: state.reward_die(player),
        keep_hand_bonus: state.keep_hand_bonus(player),
        city_hand_bonus: state.city_hand_bonus(player),
        draw_bonus: state.player(player).map_or(0, |p| p.draw_bonus()),
        ruins: state
            .ruins()
            .iter()
            .map(|(&hex, placed)| (hex, placed.face_up.then_some(placed.token)))
            .collect(),
        ruin_pile: state.ruin_pile().len(),
        skill_pile_count: state.skill_pile(player).len(),
        crystal_set_rewards: state.crystal_set_rewards(player),
        advanced_action_rewards: state.advanced_action_rewards(player),
        unit_rewards: state.unit_rewards(player),
        unit_choices: state.unit_choices(player),
        artifacts_to_keep: state.artifacts_to_keep(player),
        revealed_ruins: state.revealed_ruins(player).to_vec(),
        turn_facts: state.turn_facts(player).to_vec(),
        spent_mana_tokens: state.spent_mana_tokens(player).to_vec(),
        modifiers: state.modifiers(player).to_vec(),
        move_rules: state.move_rules(player),
        forced_withdrawal: forced_withdrawal_preview(state, player),
        after_withdrawal: None,
        mana_choice: state.mana_choice(player),
        maximal_effect: state.maximal_effect(player),
        maximal_effects: state.maximal_effects(player),
        crystals_to_return: state.crystals_to_return(player),
        kept_die: state.kept_die(player),
        skills: skill_views(state, player, &legal),
        center_advantages: state.center_advantages(player).to_vec(),
        center_skills: center_skill_views(state, player, decision),
        interaction_influence: state.interaction_influence(player),
        source_dice_forbidden: state.source_dice_forbidden(player),
        bonds_unit: state.bonds_unit(player),
        skill_choice: state.skill_choice(player).to_vec(),
        common_skills: state
            .common_skills()
            .iter()
            .map(|&skill| CommonSkillView {
                skill,
                takeable: !state.skill_choice(player).is_empty()
                    && legal.contains(&Action::ChooseSkill { skill })
                    && !state.skill_choice(player).contains(&skill),
            })
            .collect(),
        lowest_advanced_action_only: state.lowest_advanced_action_only(player),
        skill_choice_cards: crate::engine::skill_choice_cards(state, player, &legal),
        set_aside: state.set_aside(player).to_vec(),
        extra_turn: state.extra_turn(player),
        meditation: state.player(player).and_then(|p| p.meditation.clone()),
        fly_in_combat: state
            .player(player)
            .is_some_and(|p| wings_of_night_castable(state, p)),
        tactic_choice: tactic_choice(state, player),
        removed_tactics: state.removed_tactics().to_vec(),
        tactic: state.tactic(player).map(|tactic| TacticView {
            tactic: tactic.tactic,
            flipped: tactic.flipped,
            stolen_die: tactic
                .stolen_die
                .and_then(|die| Some((die, *state.source().get(usize::from(die))?))),
            stored: tactic.stored_count(),
            mana_search_used: tactic.mana_search_used,
            right_moment: tactic.right_moment,
        }),
        preparation_choice: preparation_choice(state, player),
        dummy: state.dummy().map(dummy_view),
        round_order: state.round_order(),
        opponents: opponents(state, player),
        turn_order: state.turn_order().to_vec(),
        current_player: decision.map(|decision| decision.player),
        eliminated: state.is_eliminated(player),
        portal_holder: portal_holder(state),
        final_scores: final_scores(state),
        player_names: state.player_names().to_vec(),
        seats: state.seats().iter().map(crate::Seat::kind).collect(),
        round_announced_by: state.round_announced_by(),
        duel: duel_view(state),
        round_order_flipped: state.round_order_flipped(player),
        team_removal: state.team_removal().to_vec(),
        turn_seats: state.turn_seats(),
        cooperative_assault_offers: crate::engine::cooperative_assault_offers(
            state, player, decision,
        ),
        cooperative_refusal: state
            .cooperative_refusal()
            .filter(|_| player == state.active_player()),
        cooperative_assault: state.cooperative_assault().cloned(),
        cooperative_by_spell: crate::engine::cooperative_by_spell(state),
        round_order_flip: state.round_order_flip(player),
        damage_previews: crate::combat::damage_previews(state, player),
        undamageable_units: state
            .player(player)
            .map(crate::combat::undamageable_units)
            .unwrap_or_default(),
    }
}

/// Spec #194 (C34) : le combat entre joueurs, public.
fn duel_view(state: &GameState) -> Option<DuelView> {
    let duel = state.duel()?;
    let attacker_combat = state.combat(duel.attacker);
    let blocker_combat = state.combat(duel.blocker());
    let attack_in_progress = match attacker_combat.and_then(|combat| combat.in_progress.as_ref()) {
        Some(crate::InProgress::Attack { points, .. }) => Some(*points),
        _ => None,
    };
    let block_in_progress = blocker_combat.and_then(|combat| {
        let block = combat.duel_block()?;
        let (halved, full) = combat.in_progress_split()?;
        Some(DuelBlockView {
            halved,
            full,
            total: block.total,
            reduction: block.reduction,
        })
    });
    let targets = if duel.step == crate::DuelStep::Damage && duel.outcome.is_none() {
        crate::duel::duel_targets(state)
            .into_iter()
            .map(|(target, cost)| DuelTargetView {
                target,
                cost,
                affordable: cost <= duel.damage,
            })
            .collect()
    } else {
        Vec::new()
    };
    Some(DuelView {
        aggressor: duel.aggressor,
        defender: duel.defender,
        hex: duel.hex,
        attendance: duel.attendance,
        phase: duel.phase,
        step: duel.step,
        attacker: duel.attacker,
        attack_in_progress,
        attack: duel.attack,
        siege_only: attacker_combat
            .and_then(|combat| combat.duel)
            .is_some_and(|part| part.siege_only),
        block_in_progress,
        block: duel.block,
        damage: duel.damage,
        targets,
        passes: duel.passes,
        history: duel.history.clone(),
        outcome: duel.outcome,
        units: duel_units(state, duel),
        contributions: duel.contributions.clone(),
        // MKUE p. 13, *Combat Outcome* 1 : le repousser finit le combat, l'attaquant l'emporte.
        win_fame: if duel.step == crate::DuelStep::Damage && duel.outcome.is_none() {
            crate::duel::winner_fame(state, duel.attacker, duel.blocker())
        } else {
            0
        },
    })
}

/// Spec #228 (C27) : les unités des deux participants, dans l'ordre de leur zone.
fn duel_units(state: &GameState, duel: &crate::Duel) -> Vec<DuelUnitView> {
    [duel.aggressor, duel.defender]
        .into_iter()
        .flat_map(|owner| {
            state.units(owner).iter().map(move |owned| DuelUnitView {
                owner,
                unit: owned.card,
                armor: crate::duel::unit_armor(state, owner, owned.card),
                printed_armor: u32::from(owned.card.unit.definition().armor)
                    + state.player(owner).map_or(0, |p| {
                        u32::from(crate::combat::unit_armor_bonus(p, owned.card))
                    }),
                resistances: crate::duel::unit_resistances(state, owner, owned.card),
                changes: crate::duel::unit_changes(state, owner, owned.card).cloned(),
            })
        })
        .collect()
}

/// Spec #191 (C23) : les autres joueurs, dans l'ordre du tour ; spec #439 : puis les éliminés.
fn opponents(state: &GameState, player: PlayerId) -> Vec<OpponentView> {
    state
        .seated_order()
        .into_iter()
        .filter(|&other| other != player)
        .map(|other| OpponentView {
            player: other,
            hero: state.hero(other),
            figure: state.figure(other),
            fame: state.fame(other),
            level: state.level(other),
            reputation: state.reputation(other),
            units: state.units(other).to_vec(),
            inventory: state.inventory(other),
            skills: state.skills(other).to_vec(),
            tactic: state.tactic(other).map(|tactic| tactic.tactic),
            hand_size: state.hand(other).len(),
            deck_size: state.deck(other).len(),
            discard: state.discard_pile(other).to_vec(),
            last_turn_played: state.last_turn_played(other),
            round_order_flipped: state.round_order_flipped(other),
            round_order_flip: state.round_order_flip(other),
            play_area: state.play_area(other).to_vec(),
            turn_facts: state.turn_facts(other).to_vec(),
            move_points: state.move_points(other),
            influence_points: state.influence_points(other),
            mana_tokens: state.mana_tokens(other).to_vec(),
            previous_turn: state.previous_turn(other),
            keep_hand_bonus: state.keep_hand_bonus(other),
            city_hand_bonus: state.city_hand_bonus(other),
            draw_bonus: state.player(other).map_or(0, |p| p.draw_bonus()),
            bonds_unit: state.bonds_unit(other),
            eliminated: state.is_eliminated(other),
        })
        .collect()
}

/// Spec #191 (C25, C26) : à plusieurs, le décompte de tous une fois la partie finie, si le
/// scénario en a un.
fn final_scores(state: &GameState) -> Option<crate::Standings> {
    let scored = state.game_end().is_some()
        && state.is_multiplayer()
        && state
            .scenario()
            .is_some_and(|scenario| scenario.scoring() != FinalScoring::None);
    scored.then(|| crate::final_standings(state))
}

/// Spec 060 (remarque de Mathieu, grille 2 × 3) : pendant le choix du joueur, les six tactiques
/// du moment, chacune disponible, retirée de la partie, ou prise cette manche par un joueur.
fn tactic_choice(state: &GameState, player: PlayerId) -> Vec<(Tactic, TacticSlot)> {
    let choosing = state.tactic_choice && state.player(player).is_some_and(|p| p.tactic.is_none());
    if !choosing
        || state
            .scenario()
            .is_none_or(|s| s.tactics() == crate::TacticRule::None)
    {
        return Vec::new();
    }
    Tactic::of(state.time_of_day())
        .map(|tactic| {
            let taken = state
                .players
                .iter()
                .position(|p| p.tactic.as_ref().is_some_and(|held| held.tactic == tactic));
            let slot = if state.removed_tactics().contains(&tactic) {
                TacticSlot::Removed
            } else if state.dummy().and_then(|dummy| dummy.tactic()) == Some(tactic) {
                // Spec #198 : tirée par le fantôme avant les joueurs.
                TacticSlot::Dummy
            } else if let Some(index) = taken.and_then(|index| u8::try_from(index).ok()) {
                TacticSlot::Taken(PlayerId(index))
            } else {
                TacticSlot::Available
            };
            (tactic, slot)
        })
        .collect()
}

/// Spec 060 (C30) : les cartes du deck pendant le choix de Préparation, triées.
fn preparation_choice(state: &GameState, player: PlayerId) -> Vec<CardId> {
    let preparing = state.player(player).is_some_and(|p| {
        p.tactic_follow_up
            && p.tactic
                .as_ref()
                .is_some_and(|tactic| tactic.tactic == Tactic::Preparation)
    });
    if !preparing {
        return Vec::new();
    }
    let mut cards = state.deck(player).to_vec();
    cards.sort();
    cards
}

/// Spec 051 (C26) et 058 (C44) : les compétences gagnées, avec ce que les actions légales en font
/// maintenant : options, cartes, unités et cibles.
fn skill_views(state: &GameState, player: PlayerId, legal: &[Action]) -> Vec<SkillView> {
    let blocked = state.motivation_blocked(player);
    state
        .skills(player)
        .iter()
        .map(|owned| {
            let mut seen = SkillView {
                skill: owned.skill,
                state: owned.state,
                usable: Vec::new(),
                unsupported: owned.skill.definition().effect == SkillEffect::Unsupported,
                motivation_blocked: blocked && owned.skill.is_motivation(),
                cards: Vec::new(),
                units: Vec::new(),
                targets: Vec::new(),
            };
            for action in legal {
                note_skill_use(&mut seen, action);
            }
            seen
        })
        .collect()
}

fn push_new<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}

/// Ce que cette action légale fait de la compétence vue (spec 058) : une option utilisée seule,
/// un jeu de côté, un paiement (Invocation, Polarisation), une unité sous Charisme.
fn note_skill_use(seen: &mut SkillView, action: &Action) {
    match action {
        Action::UseSkill {
            skill,
            option,
            target,
            ..
        } if *skill == seen.skill => {
            push_new(&mut seen.usable, *option);
            if let Some(target) = target {
                push_new(&mut seen.targets, *target);
            }
        }
        Action::PlayCard { card, play } | Action::PlayCardOnUnit { card, play, .. } => {
            if let CardPlay::SidewaysSkill { skill, option, .. } = play
                && *skill == seen.skill
            {
                push_new(&mut seen.usable, *option);
                push_new(&mut seen.cards, *card);
            }
            for payment in play_payments(play) {
                note_payment(seen, payment);
            }
        }
        Action::ActivateUnit {
            unit,
            mana,
            leadership,
            ..
        } => {
            if *leadership && seen.skill == Skill::Leadership {
                push_new(&mut seen.usable, 0);
                push_new(&mut seen.units, *unit);
            }
            for &payment in mana {
                note_payment(seen, payment);
            }
        }
        _ => {}
    }
}

/// Les paiements d'un jeu de carte.
fn play_payments(play: &CardPlay) -> Vec<ManaPayment> {
    match *play {
        CardPlay::Basic { mana, .. } => mana.into_iter().collect(),
        CardPlay::SidewaysSkill { mana, .. } => mana.map(|mana| mana.payment).into_iter().collect(),
        CardPlay::Strong {
            mana, extra_mana, ..
        } => [Some(mana), extra_mana].into_iter().flatten().collect(),
        CardPlay::Cast {
            mana,
            black,
            extra_mana,
            ..
        } => [Some(mana), black, extra_mana]
            .into_iter()
            .flatten()
            .collect(),
        _ => Vec::new(),
    }
}

fn note_payment(seen: &mut SkillView, payment: ManaPayment) {
    let invoked = match payment {
        ManaPayment::Invocation(card) => Some(card),
        ManaPayment::Polarized { source, .. } => {
            if seen.skill == Skill::Polarization {
                push_new(&mut seen.usable, 0);
            }
            match source {
                PolarSource::Invocation(card) => Some(card),
                _ => None,
            }
        }
        _ => None,
    };
    if let Some(card) = invoked
        && seen.skill == Skill::Invocation
    {
        push_new(&mut seen.usable, 0);
        push_new(&mut seen.cards, card);
    }
}

/// Spec #197 (C35) : la cause du jeton retourné de l'autre joueur `other`, dans la vue `view`.
pub fn opponent_flip(view: &PlayerView, other: PlayerId) -> Option<crate::RoundOrderFlip> {
    view.opponents
        .iter()
        .find(|opponent| opponent.player == other)
        .and_then(|opponent| opponent.round_order_flip)
}

/// Spec #267 : les compétences au centre de tous les joueurs, et si `player` peut en rendre une
/// maintenant (c'est son tour, et l'avantage est ouvert pour lui).
fn center_skill_views(
    state: &GameState,
    player: PlayerId,
    decision: Option<crate::PendingDecision>,
) -> Vec<crate::CenterSkillView> {
    let acting = decision.is_some_and(|decision| decision.player == player);
    (0u8..)
        .map(PlayerId)
        .zip(&state.players)
        .flat_map(|(owner, p)| {
            p.center_advantages
                .iter()
                .map(move |advantage| (owner, *advantage))
        })
        .map(|(owner, advantage)| crate::CenterSkillView {
            owner,
            skill: advantage.skill,
            color: advantage.color,
            can_return: acting
                && state
                    .center_advantage_for(player, advantage.skill)
                    .is_some_and(|(found, _)| found == owner),
        })
        .collect()
}
