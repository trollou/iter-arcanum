//! Décision : une action validée devient des événements (`decide`), sans toucher à l'état.
//! La validation, l'aiguillage et les suites communes sont ici ; chaque thème décide de ses
//! actions dans son sous-module, comme `apply/` et `legal/`.

use super::*;

mod cards;
mod combat;
mod cooperative;
mod duel;
mod mana;
mod map;
mod progression;
mod sites;
mod turn;
mod units;

use cards::*;
use combat::*;
use cooperative::*;
use duel::*;
use mana::*;
use map::*;
use progression::*;
use sites::*;
use turn::*;
use units::*;

/// Valide l'action et produit ses événements, sans toucher à l'état.
pub fn decide(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    validate(state, player, action)?;
    // Spec #277 : la déclaration que l'action ouvre d'abord, puis l'action dans l'état déclaré.
    if let Some(opening) = implicit_opening_for(state, player, action) {
        let opened = apply(state.clone(), &opening);
        let mut events = vec![opening];
        events.extend(decide(&opened, player, action, rngs)?);
        return Ok(events);
    }
    let events = theme_events(state, player, action, rngs)?;
    let events = with_duel_unit_effects(state, player, action, events);
    // Spec #194 (D2) : la fin du tour du défenseur complet rend la main à l'agresseur, sans
    // commencer le tour suivant.
    let events = if state.ends_defender_turn(player) {
        // Issue #305 : sans `TurnStarted`, rien ne referme la pioche arrêtée par Longue Nuit ;
        // `DrawStopped` sans carte manquante la clôt.
        let closes_draw = state
            .player(player)
            .is_some_and(|p| p.draw_stopped.is_some())
            && matches!(action, Action::UseLongNight | Action::DeclineLongNight);
        let mut kept: Vec<Event> = events
            .into_iter()
            .filter(|event| !matches!(event, Event::TurnStarted { .. }))
            .collect();
        if closes_draw {
            kept.push(Event::DrawStopped { player, missing: 0 });
        }
        kept
    } else {
        events
    };
    Ok(with_line_fame(
        state,
        with_grail(
            state,
            with_turn_fame(
                state,
                with_banner_losses(
                    state,
                    with_glade_token(
                        state,
                        player,
                        with_round_end(
                            state,
                            player,
                            with_turn_order(state, player, with_dummy_turns(state, player, events)),
                            rngs,
                        ),
                    ),
                ),
            ),
        ),
    ))
}

/// Les événements propres à l'action, par son thème.
fn theme_events(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    // Aiguillage exhaustif : une nouvelle action doit être rangée dans un thème.
    match action {
        Action::ProposeCooperativeAssault { .. }
        | Action::AnswerCooperativeAssault { .. }
        | Action::GiveUpCooperativeAssault => cooperative_actions(state, player, action, rngs),
        Action::AttackPlayer { .. }
        | Action::AttendDuel { .. }
        | Action::DeclareDuelAttack
        | Action::PassDuelAttack
        | Action::DeclareDuelBlock
        | Action::AssignDuelDamage { .. }
        | Action::EndDuelDamage
        | Action::OnDuelUnits { .. } => duel_actions(state, player, action, rngs),
        Action::PlayCard { .. }
        | Action::PlayCardOnUnit { .. }
        | Action::PlayRepetition { .. }
        | Action::PlaceOnDeck { .. }
        | Action::LearnAdvancedAction { .. }
        | Action::SpendHealing { .. } => card_actions(state, player, action, rngs),
        Action::ChooseTokenColor { .. }
        | Action::PayForCrystal { .. }
        | Action::DeclineCrystal
        | Action::ChooseCrystalColor { .. }
        | Action::KeepSourceDie => mana_actions(state, player, action, rngs),
        Action::MoveHero { .. } | Action::FollowRoute { .. } | Action::Explore { .. } => {
            map_actions(state, player, action, rngs)
        }
        Action::AnnounceEndOfRound
        | Action::ChooseTactic { .. }
        | Action::RethinkDiscard { .. }
        | Action::PrepareCard { .. }
        | Action::StealDie { .. }
        | Action::ManaSearch { .. }
        | Action::MidnightMeditation { .. }
        | Action::SparingPower { .. }
        | Action::UseLongNight
        | Action::DeclineLongNight
        | Action::AnnounceRightMoment
        | Action::EndTurn { .. }
        | Action::ReclaimBanners { .. }
        | Action::RemoveTactic { .. } => turn_actions(state, player, action, rngs),
        Action::Challenge { .. }
        | Action::StartCombat
        | Action::NextCombatPhase
        | Action::CallSummons
        | Action::EndCombat
        | Action::DeclareAttack { .. }
        | Action::ResolveAttack
        | Action::DeclareBlock { .. }
        | Action::ResolveBlock
        | Action::AssignDamage { .. }
        | Action::SpendMoveAsAttack
        | Action::SpendInfluenceAsBlock
        | Action::UseDeferredAttack => combat_actions(state, player, action, rngs),
        Action::Interact
        | Action::RecruitUnit { .. }
        | Action::BuyHealing
        | Action::BuyAdvancedActionFromDeck
        | Action::BuyArtifact
        | Action::AddEliteUnit
        | Action::BuyAdvancedAction { .. }
        | Action::BuySpell { .. }
        | Action::PlunderVillage
        | Action::EnterAdventureSite
        | Action::BurnMonastery
        | Action::PayAltarTribute { .. } => site_actions(state, player, action, rngs),
        Action::UseSkill { .. }
        | Action::ChooseSkill { .. }
        | Action::GainAdvancedAction { .. }
        | Action::TakeSpell { .. }
        | Action::TakeArtifact { .. }
        | Action::TakeUnitReward { .. }
        | Action::DeclineUnitReward => progression_actions(state, player, action, rngs),
        Action::ActivateUnit { .. } | Action::UseBanner { .. } | Action::AssignBanner { .. } => {
            unit_actions(state, player, action, rngs)
        }
    }
}

/// Spec #228 : dans un combat entre joueurs, l'effet de l'action sur les unités de l'autre, celles
/// qu'elle vise (`Action::OnDuelUnits`) et toutes pour un effet « tous les ennemis ».
fn with_duel_unit_effects(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    mut events: Vec<Event>,
) -> Vec<Event> {
    let (inner, units) = match action {
        Action::OnDuelUnits { action, units } => (&**action, units.as_slice()),
        other => (other, &[][..]),
    };
    if state
        .duel
        .as_ref()
        .is_some_and(|duel| duel.involves(player) && duel.outcome.is_none())
    {
        events.extend(unit_effect_events(state, player, inner, units));
    }
    events
}

/// L'action est-elle celle du joueur attendu, et légale ?
fn validate(state: &GameState, player: PlayerId, action: &Action) -> Result<(), ActionError> {
    let decision = pending_decision(state).ok_or(ActionError::NotLegal)?;
    if decision.player != player {
        return Err(ActionError::WrongPlayer { player });
    }
    let legal = legal_actions(state, player);
    let accepted = match action {
        // Spec 034 : les Blessures étant identiques, une fin de tour en nomme d'autres que les
        // actions légales ; elle est légale si une fin de tour l'est et si sa défausse l'est.
        Action::EndTurn {
            discard,
            reclaim,
            glade,
            steady_tempo,
        } => {
            let after = after_forced_withdrawal(state, player);
            let p = after.player(player).ok_or(ActionError::NotLegal)?;
            legal
                .iter()
                .any(|action| matches!(action, Action::EndTurn { .. }))
                && end_turn_allowed(
                    &p.hand,
                    &p.play_area,
                    p.played_elsewhere,
                    !p.moved_or_fought,
                    discard,
                    *reclaim,
                )
                && glade_allowed(&after, p, discard, *reclaim, *glade)
                && (!*steady_tempo || steady_tempo_keep(p).is_some())
        }
        _ => legal.contains(action),
    };
    if accepted {
        Ok(())
    } else {
        Err(ActionError::NotLegal)
    }
}
