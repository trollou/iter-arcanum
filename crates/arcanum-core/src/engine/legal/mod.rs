//! Actions légales : ce que le joueur peut faire dans l'état courant (`legal_actions`).
//! Le détail est rangé par thème dans les sous-modules ; ici, l'aiguillage et le déplacement.

use super::*;

mod artifacts;
mod cards;
mod cooperative;
mod duel;
mod mana;
mod maximal;
mod rivals;
mod sites;
mod skills;
mod spells;
mod turn_end;
mod units;

// Chaque thème partage ses fonctions avec le reste du moteur à la visibilité qu'elles ont :
// un glob ne réexporte un élément qu'à sa propre visibilité, au plus celle du `use`.
use artifacts::*;
pub(super) use cards::*;
pub(crate) use cooperative::*;
use duel::*;
pub(super) use mana::*;
pub(super) use maximal::*;
pub(super) use rivals::*;
pub use sites::*;
pub(super) use skills::*;
pub use spells::*;
pub use turn_end::*;
pub use units::*;

pub fn legal_actions(state: &GameState, player: PlayerId) -> Vec<Action> {
    match decision_and_legal(state) {
        Some((decision, legal)) if decision.player == player => legal,
        _ => Vec::new(),
    }
}

/// Les actions légales parmi celles que le joueur de la décision a sous la main.
pub(super) fn legal_among(available: Vec<Action>) -> Vec<Action> {
    available
        .into_iter()
        .filter(|action| !invokes_played_card(action))
        .collect()
}

/// Spec 058 (L2 ; Compendium, *Invocation* S2) : Invocation ne défausse pas une carte que l'action
/// joue (la carte jouée, celle qu'elle défausse ou joue avec elle) : elle n'est plus en main.
fn invokes_played_card(action: &Action) -> bool {
    let (Action::PlayCard { card, play } | Action::PlayCardOnUnit { card, play, .. }) = action
    else {
        return false;
    };
    let payments: Vec<ManaPayment> = match *play {
        CardPlay::Basic { mana, .. } => mana.into_iter().collect(),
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
        CardPlay::SidewaysSkill { mana, .. } => mana.map(|mana| mana.payment).into_iter().collect(),
        _ => Vec::new(),
    };
    let with = match *play {
        CardPlay::Basic { with, .. } | CardPlay::Strong { with, .. } => with,
        _ => None,
    };
    let played: Vec<CardId> = [Some(*card), play_discard(*play)]
        .into_iter()
        .chain(with.map(|target| Some(target.card)))
        .chain(with.map(|target| target.discard))
        .flatten()
        .collect();
    payments.into_iter().any(|payment| match payment {
        ManaPayment::Invocation(invoked)
        | ManaPayment::Polarized {
            source: PolarSource::Invocation(invoked),
            ..
        } => played.contains(&invoked),
        _ => false,
    })
}

/// Les suites de `count` cartes distinctes de `cards`, dans l'ordre de `cards` (spec 057).
fn arrangements(cards: &[CardId], count: usize) -> Vec<Vec<CardId>> {
    if count == 0 {
        return vec![Vec::new()];
    }
    let mut orders = Vec::new();
    for (index, &card) in cards.iter().enumerate() {
        let mut rest = cards.to_vec();
        rest.remove(index);
        for mut order in arrangements(&rest, count - 1) {
            order.insert(0, card);
            orders.push(order);
        }
    }
    orders
}

/// Énumération exhaustive : les cartes dans l'ordre de la spec 013, les déplacements par
/// direction (spec 014), les trajets suivis dans l'ordre des trajets (spec 036), les explorations par emplacement (spec 015), les défis (spec 031), puis
/// les fins de tour (spec 016). Autour du combat, seulement ce que permet son moment (spec 031).
pub(super) fn available_actions(state: &GameState, player: PlayerId) -> Vec<Action> {
    actions_of(state, player, true)
}

/// Spec #277 : l'événement que l'ouverture implicite ajoute devant `action`, légale : la seule
/// déclaration d'attaque ou de parade possible, quand l'action n'est légale qu'avec elle.
pub(crate) fn implicit_opening_for(
    state: &GameState,
    player: PlayerId,
    action: &Action,
) -> Option<Event> {
    let combat = state.player(player)?.combat.as_ref()?;
    let opening = implicit_opening(combat, player)?;
    (!actions_of(state, player, false).contains(action)).then_some(opening)
}

/// Spec #277 (ouverture implicite) : pendant un combat contre des monstres, sans attaque ni
/// parade en cours, la déclaration quand une seule `DeclareAttack`, ou une seule `DeclareBlock`,
/// est légale (MKUE p. 9, *Ranged and Siege Attack Phase* 2 ; *Block Phase* 3).
fn implicit_opening(combat: &Combat, player: PlayerId) -> Option<Event> {
    if combat.in_progress.is_some() || combat.duel.is_some() || combat.ended {
        return None;
    }
    // Une cible : une seule déclaration ; deux, trois. Les compter évite d'énumérer les 1 023 groupes de dix
    // défenseurs à chaque coup simulé (spec #502).
    match (
        attack_targets(combat).as_slice(),
        block_targets(combat).as_slice(),
    ) {
        (&[target], _) => Some(Event::AttackDeclared {
            player,
            targets: vec![target],
        }),
        (_, &[target]) => Some(Event::BlockDeclared { player, target }),
        _ => None,
    }
}

/// Spec #277 : les actions que l'ouverture implicite rend légales, celles de l'état où la
/// déclaration est faite qui ne le sont pas déjà ; jamais la validation d'une attaque vide.
fn opened_actions(
    state: &GameState,
    player: PlayerId,
    combat: &Combat,
    actions: &[Action],
) -> Vec<Action> {
    let Some(opening) = implicit_opening(combat, player) else {
        return Vec::new();
    };
    let opened = apply(state.clone(), &opening);
    actions_of(&opened, player, false)
        .into_iter()
        .filter(|action| !matches!(action, Action::ResolveAttack | Action::ResolveBlock))
        .filter(|action| !actions.contains(action))
        .collect()
}

/// Les actions légales ; `implicit` ajoute celles de l'ouverture implicite (spec #277).
fn actions_of(state: &GameState, player: PlayerId, implicit: bool) -> Vec<Action> {
    let Some(p) = state.player(player) else {
        return Vec::new();
    };
    // Spec #206 (L12) : la réponse à un sort contre les autres joueurs, rien d'autre.
    if let Some(effect) = &state.rival_effect {
        return rival_effect_actions(state, player, effect);
    }
    // Spec #198 (L4) : le retrait de tactique en attente, rien d'autre.
    if !state.team_removal.is_empty() {
        return state
            .team_removal
            .iter()
            .map(|&tactic| Action::RemoveTactic { tactic })
            .collect();
    }
    // Spec 055 (Q2) : à la fin de la manche, chaque ensemble de bannières assignées à reprendre,
    // dans l'ordre des unités.
    if p.banner_reclaim {
        let banners: Vec<CardId> = p.units.iter().filter_map(|owned| owned.banner).collect();
        return (0..=banners.len())
            .flat_map(|size| combinations(&banners, size))
            .map(|banners| Action::ReclaimBanners { banners })
            .collect();
    }
    // Spec 060 : au début de la manche, rien que le choix de la tactique (Compendium, *Turn
    // Start* S1, note †), parmi celles qui restent, par numéro.
    if state.tactic_choice && p.tactic.is_none() {
        return offered_tactics(state)
            .into_iter()
            .map(|tactic| Action::ChooseTactic { tactic })
            .collect();
    }
    // Spec 060 (Q3) : puis le choix qui suit la prise.
    if p.tactic_follow_up {
        return tactic_follow_up_actions(state, p);
    }
    // Spec 060 (Q5) : la pioche de fin de tour arrêtée attend Longue Nuit.
    if p.draw_stopped.is_some() {
        // Issue #305 : Longue Nuit seulement si elle est encore utilisable.
        return long_night_usable(p)
            .then_some(Action::UseLongNight)
            .into_iter()
            .chain([Action::DeclineLongNight])
            .collect();
    }
    // Spec 060 (C31 à C33) : Provisions avant le tour ; deck vide, seul le retournement.
    if p.sparing_pending {
        let store = (!p.deck.is_empty()).then_some(Action::SparingPower { take: false });
        return store
            .into_iter()
            .chain([Action::SparingPower { take: true }])
            .collect();
    }
    // Spec 056 : le choix de Rituel de sang renforcé, aussitôt : les couleurs des jetons, puis le
    // cristal payé d'un mana de base ou refusé (Compendium, *Blood Ritual* S1).
    if let Some(choice) = p.mana_choice {
        if choice.tokens_left > 0 {
            return ManaColor::ALL
                .into_iter()
                .map(|color| Action::ChooseTokenColor { color })
                .collect();
        }
        let mut actions: Vec<Action> = BasicColor::ALL
            .into_iter()
            .flat_map(|color| {
                mana_payments(state, p, color)
                    .into_iter()
                    .map(move |mana| Action::PayForCrystal { color, mana })
            })
            .collect();
        actions.push(Action::DeclineCrystal);
        return actions;
    }
    // Spec 057 (L4) : les cartes de Méditation attendent leur place, aussitôt.
    if let Some(meditation) = &p.meditation {
        let orders = arrangements(&meditation.cards, meditation.pick);
        return [true, false]
            .into_iter()
            .flat_map(|top| {
                orders.iter().map(move |order| Action::PlaceOnDeck {
                    top,
                    order: order.clone(),
                })
            })
            .collect();
    }
    // Spec #6 : l'Effet maximum en cours, rien que ses répétitions (après le choix de Rituel de
    // sang renforcé qu'une répétition ouvre).
    if state.maximal_effect(player).is_some() {
        return repetition_actions(state, player);
    }
    // Spec 044 : à la fin du tour, d'abord la couleur du cristal d'un dé or (Compendium, *End of
    // Turn* Q4), une couleur non pleine.
    if p.crystal_choices > 0 || p.pouch_choices > 0 {
        return BasicColor::ALL
            .into_iter()
            .filter(|&color| !p.inventory.is_full(color))
            .map(|color| Action::ChooseCrystalColor { color })
            .collect();
    }
    // Spec 041 : à la fin du tour, d'abord le choix de l'artefact de la récompense, dans l'ordre
    // du tirage (MKUE p. 11, 5.b, avant 6.b).
    if !p.drawn_artifacts.is_empty() {
        return p
            .drawn_artifacts
            .iter()
            .map(|&card| Action::TakeArtifact { card })
            .collect();
    }
    // Spec 043 : puis le sort de la récompense d'une tour de mage, dans l'ordre de l'offre (MKUE
    // p. 11, 5.c).
    if p.spell_choices > 0 {
        return state
            .offer(Offer::Spells)
            .iter()
            .filter_map(|card| card.deed())
            .map(|card| Action::TakeSpell { card })
            .collect();
    }
    // Spec 051 : à la fin d'un tour à niveau pair, la compétence d'abord, parmi les deux
    // révélées (MKUE p. 11, 6.b).
    // Ou une compétence d'un autre héros de l'offre commune, jamais du sien (Compendium, *Skill
    // Tokens* S3 ; FAQ p3).
    if !p.skill_choice.is_empty() {
        return p
            .skill_choice
            .iter()
            .chain(common_skills_takeable(state, p))
            .map(|&skill| Action::ChooseSkill { skill })
            .collect();
    }
    // Spec 050 : à la fin d'un tour à niveau pair, seulement le choix de l'action avancée, dans
    // l'ordre de l'offre ; spec 051 : une fois la compétence de ce niveau choisie.
    if p.advanced_action_choices > p.skill_choices {
        return level_advanced_actions(state, p.lowest_advanced_action_only)
            .into_iter()
            .map(|card| Action::GainAdvancedAction { card })
            .collect();
    }
    // Spec 045 : puis l'unité de la récompense d'une ruine (MKUE p. 11, 5.d).
    if p.unit_choices > 0 {
        return unit_reward_actions(state, p);
    }
    // Spec #197 : l'assaut coopératif, quand il change les actions du joueur.
    if let Some(actions) = cooperative_available_actions(state, player) {
        return actions;
    }
    // Spec #194 : le combat entre joueurs en cours, ses actions seules.
    if let Some(duel) = &state.duel
        && duel.involves(player)
        && duel.outcome.is_none()
    {
        return duel_available_actions(state, player, duel);
    }
    match moment(p) {
        Moment::Engaging => return engaging_actions(state, player),
        // Issue #8 : l'invocation en attente, seulement les bannières ou le tirage.
        Moment::Fighting(combat) if combat.summons_held => {
            let mut actions = banner_use_actions(p);
            actions.push(Action::CallSummons);
            return actions;
        }
        Moment::Fighting(combat) => {
            let mut actions = card_actions(state, player);
            actions.extend(unit_actions(state, player));
            // Spec 051 : les compétences, après les unités.
            actions.extend(skill_actions(state, player));
            actions.extend(frozen_crystal_actions(state, player));
            // Spec 057 : Appel à la gloire, en combat aussi.
            actions.extend(recruit_actions(state, player));
            // Spec 052 : les conversions, après les cartes et les unités.
            actions.extend(conversion_actions(p, combat));
            // Spec 054 : l'attaque différée, dans une attaque en cours de la phase d'attaque.
            if combat.phase == crate::CombatPhase::Attack
                && matches!(combat.in_progress, Some(crate::InProgress::Attack { .. }))
                && deferred_attack(p).is_some()
            {
                actions.push(Action::UseDeferredAttack);
            }
            actions.extend(target_actions(combat));
            actions.extend(assign_actions(p, combat));
            actions.extend(phase_actions(combat));
            // Spec #277 : en dernier, pour que les joueurs automatiques gardent leurs premiers
            // choix.
            if implicit {
                let opened = opened_actions(state, player, combat, &actions);
                actions.extend(opened);
            }
            return actions;
        }
        Moment::Free => {}
    }
    // Spec 040 : l'interaction est l'action du tour ; restent les cartes et la fin du tour (MKUE
    // p. 6, 6.d).
    // Spec #206 : le cristal de Source gelée se prend avant la fin du tour ou l'annonce.
    let frozen = frozen_crystal_actions(state, player);
    // Issue #533 (MKUE p. 6, 3.b, 3.d et 4) : sans carte au début du tour, l'annonce et rien d'autre ; déjà
    // annoncée, ou interdite par un combat entre joueurs, la fin du tour. Longue Nuit sert à tout
    // moment (Compendium, *Long Night* Q1).
    if nothing_to_play(p) {
        if !frozen.is_empty() {
            return frozen;
        }
        let mut actions: Vec<Action> = long_night_action(p).into_iter().collect();
        if can_announce_end_of_round(state, player) {
            actions.push(Action::AnnounceEndOfRound);
        } else {
            actions.extend(end_turn_actions(state, player));
        }
        return actions;
    }
    if p.interaction.is_some() {
        let mut actions = card_actions(state, player);
        actions.extend(unit_actions(state, player));
        actions.extend(skill_actions(state, player));
        let may_end = frozen.is_empty();
        actions.extend(frozen);
        actions.extend(healing_actions(state, player));
        actions.extend(recruit_actions(state, player));
        actions.extend(purchase_actions(state, player));
        actions.extend(learn_actions(state, player));
        actions.extend(keep_die_action(p));
        actions.extend(right_moment_action(p));
        actions.extend(long_night_action(p));
        actions.extend(mana_search_actions(state, p));
        actions.extend(meditation_actions(p));
        if may_end {
            actions.extend(end_turn_actions(state, player));
        }
        return actions;
    }
    // Spec #191 (MKUE p. 7, 8.e) : sur la case d'un autre joueur, aucune action du site ni défi.
    let shared = p
        .figure
        .is_some_and(|figure| other_player_on(state, player, figure));
    // Spec 041 (Q1) : le pillage, en tête, avant toute autre chose du tour.
    let mut actions = Vec::new();
    if !shared && can_plunder(state, player) {
        actions.push(Action::PlunderVillage);
    }
    actions.extend(card_actions(state, player));
    actions.extend(unit_actions(state, player));
    actions.extend(skill_actions(state, player));
    let may_end = frozen.is_empty();
    actions.extend(frozen);
    actions.extend(healing_actions(state, player));
    // Spec 057 : Appel à la gloire, hors de toute interaction.
    actions.extend(recruit_actions(state, player));
    actions.extend(learn_actions(state, player));
    actions.extend(
        affordable_moves(state, player)
            .into_iter()
            .map(|(to, _)| Action::MoveHero { to }),
    );
    actions.extend(
        affordable_routes(state, player)
            .into_iter()
            .map(|route| Action::FollowRoute { to: route.to }),
    );
    actions.extend(
        affordable_explorations(state, player)
            .into_iter()
            .map(|position| Action::Explore { position }),
    );
    if !shared && interaction_site(state, player).is_some() {
        actions.push(Action::Interact);
    }
    if !shared && burnable_monastery(state, player).is_some() {
        actions.push(Action::BurnMonastery);
    }
    if !shared && enterable_adventure_site(state, player).is_some() {
        actions.push(Action::EnterAdventureSite);
    }
    // Spec 045 : l'offrande à l'autel, une action par paiement ; une ruine a un autel ou des
    // ennemis, jamais les deux.
    if !shared
        && let Some((_, color)) = tribute_altar(state, player)
        && let Some(p) = state.player(player)
    {
        actions.extend(
            altar_payments(state, p, color)
                .into_iter()
                .map(|mana| Action::PayAltarTribute { mana }),
        );
    }
    if !shared {
        actions.extend(engaging_actions(state, player));
    }
    // Spec #197 : proposer un assaut coopératif, après les défis.
    actions.extend(proposal_actions(state, player));
    actions.extend(keep_die_action(p));
    actions.extend(right_moment_action(p));
    actions.extend(long_night_action(p));
    actions.extend(mana_search_actions(state, p));
    actions.extend(meditation_actions(p));
    // Spec #194 (MKUE p. 6, 6.b) : sur la case d'un autre, quand le combat est permis, l'attaquer
    // ou repartir ; pas de fin du tour.
    match attackable_player(state, player) {
        Some(defender) => actions.push(Action::AttackPlayer { defender }),
        None if may_end => actions.extend(end_turn_actions(state, player)),
        None => {}
    }
    // Spec 023 : en dernier, pour que le joueur « premier choix » joue ses cartes avant.
    if may_end && can_announce_end_of_round(state, player) {
        actions.push(Action::AnnounceEndOfRound);
    }
    actions
}

/// Le site où le héros peut interagir avec les habitants maintenant (spec 040) : un village ou un
/// monastère sous la figurine (MKUE p. 8, 1), réputation hors de X (2.a), ni interaction, ni
/// combat, ni ennemi provoqué ou défié ce tour (MKUE p. 6, 6.b à 6.d). Comme pour un défi : pas
/// avec une main de Blessures sans carte jouée (Compendium, *Resting* S4).
/// L'attaque différée du Bouclier ardent en attente (spec 054), la première posée.
pub(super) fn deferred_attack(p: &PlayerState) -> Option<(u8, Element)> {
    p.modifiers.iter().find_map(|modifier| match modifier.kind {
        ModifierKind::DeferredAttack { amount, element } => Some((amount, element)),
        _ => None,
    })
}

/// Spec 060 : le choix qui suit la prise de la tactique (Q3).
fn tactic_follow_up_actions(state: &GameState, p: &PlayerState) -> Vec<Action> {
    match p.tactic.as_ref().map(|taken| taken.tactic) {
        // Carte : 0 à 3 cartes de la main, Blessures comprises ; les Blessures étant identiques,
        // les premières de la main, une combinaison par nombre (comme la fin du tour).
        Some(Tactic::Rethink) => hand_choices(&p.hand, 0, 3)
            .into_iter()
            .map(|cards| Action::RethinkDiscard { cards })
            .collect(),
        // Carte ; Compendium, *Preparation* S1 : une action par carte distincte du deck, dans
        // l'ordre des cartes et non du deck, qui reste caché.
        Some(Tactic::Preparation) => {
            let mut cards: Vec<CardId> = p.deck.cards().to_vec();
            cards.sort();
            cards.dedup_by_key(|card| card.card());
            cards
                .into_iter()
                .map(|card| Action::PrepareCard { card })
                .collect()
        }
        // Carte : un dé de couleur de base de la Source, dans l'ordre de la Source.
        Some(Tactic::ManaSteal) => stealable_dice(state, p)
            .into_iter()
            .map(|die| Action::StealDie { die })
            .collect(),
        _ => Vec::new(),
    }
}

/// Spec 060 : les ensembles de `min` à `max` cartes de `hand`, par taille croissante ; les cartes
/// autres que les Blessures dans l'ordre de la main, suivies d'autant de Blessures qu'il faut,
/// les premières de la main.
pub(super) fn hand_choices(hand: &[CardId], min: usize, max: usize) -> Vec<Vec<CardId>> {
    let (wounds, others): (Vec<CardId>, Vec<CardId>) =
        hand.iter().partition(|card| card.card().is_wound());
    let mut choices = Vec::new();
    for size in min..=max.min(hand.len()) {
        for taken in 0..=size.min(wounds.len()) {
            if size - taken > others.len() {
                continue;
            }
            for mut cards in combinations(&others, size - taken) {
                cards.extend_from_slice(&wounds[..taken]);
                choices.push(cards);
            }
        }
    }
    choices
}

/// Les sous-ensembles de `cards` (cartes, cibles…) de taille `size`, dans l'ordre lexicographique des positions.
pub(crate) fn combinations<T: Copy>(cards: &[T], size: usize) -> Vec<Vec<T>> {
    if size == 0 {
        return vec![Vec::new()];
    }
    (0..cards.len())
        .flat_map(|first| {
            combinations(&cards[first + 1..], size - 1)
                .into_iter()
                .map(move |mut rest| {
                    rest.insert(0, cards[first]);
                    rest
                })
        })
        .collect()
}

/// Emplacements où la figurine peut révéler la prochaine tuile, si elle a les 2 points
/// (MKUE p. 7, 5.a à 5.e).
fn affordable_explorations(state: &GameState, player: PlayerId) -> Vec<TilePosition> {
    let (Some(figure), Some(scenario)) = (state.figure(player), state.scenario()) else {
        return Vec::new();
    };
    // Spec 030 : une provocation termine le déplacement, exploration comprise.
    if state.move_points(player) < u32::from(EXPLORE_COST) || state.movement_ended(player) {
        return Vec::new();
    }
    let next = next_tile(&state.map, &state.tile_deck);
    // Spec 057 : avec Distorsion spatiale, depuis une case à 2 de l'emplacement (Compendium,
    // *Space Bending* S2).
    let mut positions = free_positions_touching(&state.map, figure);
    if state.move_rules(player).space_bending {
        for neighbor in figure.neighbors() {
            positions.extend(free_positions_touching(&state.map, neighbor));
        }
        positions.sort();
        positions.dedup();
    }
    positions
        .into_iter()
        .filter(|position| {
            placement(&state.map, scenario.shape(), *position, next) == Placement::Allowed
        })
        .collect()
}

/// Cases adjacentes à la figurine où elle peut entrer avec ses points, et leur coût, dans
/// l'ordre des directions (MKUE p. 7, 3).
pub(super) fn affordable_moves(state: &GameState, player: PlayerId) -> Vec<(Hex, u8)> {
    let Some((figure, points)) = state
        .player(player)
        .filter(|p| !p.movement_ended)
        .and_then(|p| p.figure.map(|figure| (figure, p.move_points)))
    else {
        return Vec::new();
    };
    let rampaging = rampaging_enemies(state);
    // Spec 052 : les coûts réduits et les terrains franchissables.
    let rules = state.move_rules(player);
    // Spec 057 : avec Distorsion spatiale, les cases à 2 aussi.
    crate::steps(figure, rules.space_bending)
        .into_iter()
        // MKUE p. 7, 4.b : pas d'entrée sur la case d'un ennemi errant (spec 030).
        .filter(|to| !rampaging.contains(to))
        // Spec #191 (MKUE p. 12, 1, note ; Compendium, *Combat* S32 (a)) : pas de pas qui
        // provoque vers la case d'un autre joueur.
        .filter(|&to| {
            !other_player_on(state, player, to) || provoked(figure, to, &rampaging).is_empty()
        })
        .filter(|&to| {
            !owner_in_keep(state, player, to) || attackable_owner_in_keep(state, player, to)
        })
        .filter_map(|to| {
            let space = state.map.space(to)?;
            match move_cost(space, &rules) {
                MoveCost::Points(cost) if u32::from(cost) <= points => Some((to, cost)),
                // Spec 043 : l'assaut d'une forteresse ou d'une tour de mage coûte son terrain ;
                // conquise, c'est une case ordinaire.
                // Spec 062 : une cité en jeu, assaillie ou conquise ; jamais une cité fermée.
                MoveCost::Fortified(cost)
                    if (is_assault_for(state, player, to) || state.is_conquered(to))
                        && u32::from(cost) <= points =>
                {
                    Some((to, cost))
                }
                // Infranchissable, ou cité fermée (spec 062).
                MoveCost::Points(_) | MoveCost::Inaccessible | MoveCost::Fortified(_) => None,
            }
        })
        .collect()
}

/// Trajets retenus vers les cases lointaines qu'on peut payer avec les points déjà disponibles,
/// dans l'ordre de `routes_avoiding` : ni case d'ennemi errant, ni pas qui provoque (spec 036 ;
/// spec 030, C19). Les voisines restent aux `MoveHero` (une action légale par déplacement).
pub(super) fn affordable_routes(state: &GameState, player: PlayerId) -> Vec<Route> {
    let Some((figure, points)) = state
        .player(player)
        .filter(|p| !p.movement_ended)
        .and_then(|p| p.figure.map(|figure| (figure, p.move_points)))
    else {
        return Vec::new();
    };
    let enemies = rampaging_enemies(state);
    let assaults = assault_targets(state, player);
    let conquered = state.conquered_sites();
    crate::movement::routes_within(
        &state.map,
        figure,
        state.move_rules(player),
        &enemies,
        &assaults,
        &conquered,
        points,
    )
    .into_iter()
    .filter(|route| route.steps.len() >= 2)
    .filter(|route| !owner_in_keep(state, player, route.to))
    .collect()
}

/// Au bon moment (spec 060, C20, C22) : pendant le tour, avant la fin engagée, une fois.
fn right_moment_action(p: &PlayerState) -> Option<Action> {
    p.tactic
        .as_ref()
        .filter(|tactic| tactic.tactic == crate::Tactic::TheRightMoment && !tactic.flipped)
        .map(|_| Action::AnnounceRightMoment)
}

/// Longue Nuit (spec 060, C23) : pendant le tour, deck vide.
fn long_night_action(p: &PlayerState) -> Option<Action> {
    (p.deck.is_empty() && long_night_usable(p)).then_some(Action::UseLongNight)
}

/// Appel du mana (spec 060, C26, C27, L6) : une fois par tour, avant tout dé de la Source pris,
/// 1 ou 2 dés de la Source, les dés or d'abord.
fn mana_search_actions(state: &GameState, p: &PlayerState) -> Vec<Action> {
    let usable = p.tactic.as_ref().is_some_and(|tactic| {
        tactic.tactic == crate::Tactic::ManaSearch && !tactic.mana_search_used
    }) && p.dice_taken.is_empty();
    if !usable {
        return Vec::new();
    }
    let dice: Vec<u8> = (0..state.source.len())
        .filter_map(|die| u8::try_from(die).ok())
        .filter(|&die| die_free(state, p, die))
        .collect();
    let gold = |die: &u8| state.source.get(usize::from(*die)) == Some(&ManaColor::Gold);
    let golds = dice.iter().filter(|die| gold(die)).count();
    (1..=2)
        .flat_map(|size| combinations(&dice, size))
        .filter(|chosen| chosen.iter().filter(|die| gold(die)).count() == golds.min(chosen.len()))
        .map(|dice| Action::ManaSearch { dice })
        .collect()
}

/// Méditation nocturne (spec 060, C28, C29) : avant le tour, rien de fait encore (Compendium,
/// *Turn Start* S1) ; 1 à 5 cartes de la main.
fn meditation_actions(p: &PlayerState) -> Vec<Action> {
    let usable = p.tactic.as_ref().is_some_and(|tactic| {
        tactic.tactic == crate::Tactic::MidnightMeditation && !tactic.flipped
    });
    if !usable || !turn_untouched(p) {
        return Vec::new();
    }
    hand_choices(&p.hand, 1, 5)
        .into_iter()
        .map(|cards| Action::MidnightMeditation { cards })
        .collect()
}

/// Spec 051 : les actions avancées de l'offre prenables au niveau pair, dans l'ordre de l'offre ;
/// après une compétence de l'offre commune, seulement la carte en dernière place (MKUE p. 11,
/// 6.b ; FAQ p3). Partagée avec la vue (spec #20, `PlayerView::skill_choice_cards`).
pub(crate) fn level_advanced_actions(state: &GameState, lowest_only: bool) -> Vec<CardId> {
    let offer = state.offer(Offer::AdvancedActions);
    let from = if lowest_only {
        offer.len().saturating_sub(1)
    } else {
        0
    };
    offer[from..]
        .iter()
        .filter_map(|card| card.deed())
        .collect()
}

/// Spec #20 : pendant le choix d'un niveau pair, chaque compétence prenable et les actions
/// avancées qu'elle laisse prendre ensuite : toutes pour une révélée, la dernière place pour une
/// de l'offre commune (MKUE p. 11, 6.b). Vide hors de ce choix.
/// `legal` : ses actions légales, déjà calculées par la vue.
pub(crate) fn skill_choice_cards(
    state: &GameState,
    player: PlayerId,
    legal: &[Action],
) -> Vec<(Skill, Vec<CardId>)> {
    let Some(p) = state.player(player) else {
        return Vec::new();
    };
    legal
        .iter()
        .filter_map(|action| match *action {
            Action::ChooseSkill { skill } => Some((
                skill,
                level_advanced_actions(state, !p.skill_choice.contains(&skill)),
            )),
            _ => None,
        })
        .collect()
}

/// Rien de fait depuis le début du tour : ni carte, ni déplacement, ni dé, ni jeton, ni cristal,
/// ni unité, ni interaction, ni combat, ni fait du tour (spec 060, « avant un tour »).
fn turn_untouched(p: &PlayerState) -> bool {
    p.play_area.is_empty()
        && !p.played_elsewhere
        && !p.moved_or_fought
        && p.turn_path.len() <= 1
        && p.dice_taken.is_empty()
        && p.spent_mana_tokens.is_empty()
        && p.crystals_spent.is_empty()
        && !p.unit_activated
        && p.interaction.is_none()
        && p.combat.is_none()
        && p.turn_facts.is_empty()
}
