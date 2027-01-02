//! Spec #192 (C12, C14), issue #468 : le ruban de l'ordre du tour, en tête du panneau de droite, et
//! l'encart court de chaque autre joueur ; en solo, le joueur et le fantôme ; en coopération, le
//! fantôme à sa place (spec #198).

use arcanum_core::{PlayerId, RoundOrder, Tactic, TurnSeat};

use super::*;

/// « Tactique : 3 Planification » (spec 061, libellé du fantôme repris).
fn tactic_text(tactic: Tactic, catalog: &Catalog) -> String {
    catalog.format(
        "dummy.tactic",
        &[
            ("number", &tactic.number().to_string()),
            ("name", &tactic_name(tactic, catalog)),
        ],
    )
}

fn portrait_of(hero: arcanum_core::Hero, catalog: &Catalog) -> HeroPortrait {
    HeroPortrait {
        image: hero_figure_image(hero),
        fallback: hero_color(hero),
        name: catalog.text(hero.label_key()),
    }
}

/// Issue #468 : le nom d'un joueur dans le ruban : « Vous », « Ordi. 2 » ou le nom saisi.
fn chip_name(view: &PlayerView, player: PlayerId, catalog: &Catalog) -> String {
    if player == view.player {
        return catalog.text("turn_order.you");
    }
    if ai_level(view, player).is_some() && player_name(view, player).trim().is_empty() {
        let place = usize::from(player.0) + 1;
        return catalog.format("turn_order.ai_short", &[("n", &place.to_string())]);
    }
    display_name(view, player, catalog)
}

/// Les données d'un joueur, lues dans la vue : la sienne ou celle d'un autre.
struct Shown {
    hero: arcanum_core::Hero,
    tactic: Option<Tactic>,
    level: u8,
    fame: u32,
    reputation: i8,
    hand: usize,
    deck: usize,
    eliminated: bool,
    last_turn_played: bool,
    flipped: Option<arcanum_core::RoundOrderFlip>,
}

fn shown(view: &PlayerView, player: PlayerId) -> Option<Shown> {
    if player == view.player {
        return Some(Shown {
            hero: view.hero?,
            tactic: view.tactic.as_ref().map(|tactic| tactic.tactic),
            level: view.level,
            fame: view.fame,
            reputation: view.reputation.value(),
            hand: view.hand.len(),
            deck: view.deck_size,
            eliminated: view.eliminated,
            last_turn_played: false,
            flipped: view.round_order_flipped.then_some(
                view.round_order_flip
                    .unwrap_or(arcanum_core::RoundOrderFlip::FullDefense),
            ),
        });
    }
    let other = view
        .opponents
        .iter()
        .find(|opponent| opponent.player == player)?;
    Some(Shown {
        hero: other.hero?,
        tactic: other.tactic,
        level: other.level,
        fame: other.fame,
        reputation: other.reputation.value(),
        hand: other.hand_size,
        deck: other.deck_size,
        eliminated: other.eliminated,
        last_turn_played: other.last_turn_played,
        flipped: other.round_order_flipped.then_some(
            other
                .round_order_flip
                .unwrap_or(arcanum_core::RoundOrderFlip::FullDefense),
        ),
    })
}

/// Un joueur : sa case du ruban et son encart court.
fn player_card(view: &PlayerView, player: PlayerId, catalog: &Catalog) -> Option<TurnOrderCard> {
    let shown = shown(view, player)?;
    let (discard, previous_turn) = other_buttons(view, player, catalog).unzip();
    Some(TurnOrderCard {
        player: Some(player),
        own: player == view.player,
        chip: chip_name(view, player, catalog),
        number: shown.tactic.map(|tactic| tactic.number().to_string()),
        portrait: portrait_of(shown.hero, catalog),
        title: name_and_hero(view, player, shown.hero, catalog),
        tactic: shown.tactic.map(|tactic| tactic_text(tactic, catalog)),
        tactic_name: shown.tactic.map(|tactic| tactic_name(tactic, catalog)),
        level: Some(catalog.format("turn_order.level", &[("level", &shown.level.to_string())])),
        fame: Some(icon_value(Icon::Fame, shown.fame.to_string(), catalog)),
        reputation: Some(catalog.format(
            "turn_order.reputation",
            &[("amount", &signed(i32::from(shown.reputation)))],
        )),
        cards: Some(catalog.format(
            "turn_order.cards",
            &[
                ("hand", &shown.hand.to_string()),
                ("deck", &shown.deck.to_string()),
            ],
        )),
        // Spec #200 (C25) : « Ordinateur, niveau Hasard ».
        seat: ai_level(view, player).map(|level| {
            catalog.format(
                "turn_order.ai",
                &[("level", &catalog.text(crate::new_game::ai_level_key(level)))],
            )
        }),
        eliminated: shown
            .eliminated
            .then(|| catalog.text("turn_order.eliminated")),
        last_turn_played: shown
            .last_turn_played
            .then(|| catalog.text("turn_order.last_turn_played")),
        // Spec #197 (C35) : la cause du jeton retourné.
        flipped: shown.flipped.map(|flip| {
            catalog.text(match flip {
                arcanum_core::RoundOrderFlip::FullDefense => "turn_order.flipped",
                arcanum_core::RoundOrderFlip::CooperativeAssault => "turn_order.flipped_assault",
            })
        }),
        // Spec #200 (C25) : le liseré sur l'ordinateur qui décide, sinon sur le joueur de l'écran.
        current: match view
            .current_player
            .filter(|&decider| ai_level(view, decider).is_some())
        {
            Some(ai) => player == ai,
            None => player == view.player && !view.eliminated,
        },
        discard,
        previous_turn,
    })
}

/// Spec #313 (C18) : « Défausse » et « Tour précédent » sur l'encart d'un autre joueur, grisés
/// quand sa défausse est vide ou qu'il n'a fini aucun tour.
fn other_buttons(
    view: &PlayerView,
    player: PlayerId,
    catalog: &Catalog,
) -> Option<(PurchaseButton, PurchaseButton)> {
    let other = view
        .opponents
        .iter()
        .find(|opponent| opponent.player == player)?;
    let button = |label: String, tooltip: Option<String>, command| PurchaseButton {
        label,
        command,
        tooltip,
        card: None,
        shortcut: None,
        primary: false,
    };
    Some((
        button(
            discard_label(other.discard.len(), catalog),
            None,
            (!other.discard.is_empty()).then_some(Command::OpenPlayerDiscard(player)),
        ),
        button(
            catalog.text("turn_order.previous_turn_short"),
            Some(catalog.text("turn_order.previous_turn")),
            super::has_previous_turn(other).then_some(Command::OpenPreviousTurn(player)),
        ),
    ))
}

/// La case du fantôme dans le ruban ; son encart est sa section (spec 061).
fn dummy_card(view: &PlayerView, catalog: &Catalog) -> Option<TurnOrderCard> {
    let dummy = view.dummy.as_ref()?;
    Some(TurnOrderCard {
        player: None,
        own: false,
        chip: catalog.text("turn_order.dummy"),
        number: dummy.tactic.map(|tactic| tactic.number().to_string()),
        portrait: portrait_of(dummy.hero, catalog),
        title: catalog.format(
            "dummy.title",
            &[("hero", &catalog.text(dummy.hero.label_key()))],
        ),
        tactic: dummy.tactic.map(|tactic| tactic_text(tactic, catalog)),
        tactic_name: None,
        level: None,
        fame: None,
        reputation: None,
        cards: None,
        seat: None,
        eliminated: None,
        last_turn_played: None,
        flipped: None,
        current: false,
        discard: None,
        previous_turn: None,
    })
}

/// Spec #369, C1 à C5 (MKUE p. 6, 3) : « Dernier tour de la manche : Léa a annoncé la fin »,
/// pendant le dernier tour de la manche du joueur de l'écran. `None` quand ce n'est pas son tour,
/// entre deux manches, la partie finie, ou si Au bon moment lui donne un tour de plus.
pub(crate) fn round_last_turn(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    let playing = view.current_player == Some(view.player)
        && view.game_end.is_none()
        && view.team_removal.is_empty()
        // La manche est finie, l'annonce ne s'efface qu'au début de la suivante.
        && !view.banner_reclaim
        && !view.tactic.as_ref().is_some_and(|tactic| tactic.right_moment);
    if !playing {
        return None;
    }
    let name = if view.dummy.as_ref().is_some_and(|dummy| dummy.announced) {
        catalog.text("round.last_turn.dummy")
    } else {
        view.round_announced_by
            .filter(|&announcer| announcer != view.player)
            .map(|announcer| display_name(view, announcer, catalog))?
    };
    Some(catalog.format("round.last_turn.banner", &[("name", &name)]))
}

/// Les encarts : à plusieurs, `turn_order` (MKUE p. 4, 4.a) ; en solo avec fantôme, l'ordre de
/// la manche (spec 061) ; en solo sans fantôme, aucun.
pub(super) fn turn_order_section(view: &PlayerView, catalog: &Catalog) -> Option<TurnOrderSection> {
    let cards: Vec<TurnOrderCard> = if several(view) {
        // Spec #198 (C36) : le fantôme à sa place, d'après sa tactique (MKUE p. 4, 3.c).
        view.turn_seats
            .iter()
            .filter_map(|seat| match seat {
                TurnSeat::Player(player) => player_card(view, *player, catalog),
                TurnSeat::Dummy => dummy_card(view, catalog),
            })
            // Spec #439 (C35) : un éliminé n'a plus de place dans l'ordre du tour, il garde son encart.
            .chain(eliminated_players(view).filter_map(|player| player_card(view, player, catalog)))
            .collect()
    } else {
        let dummy = dummy_card(view, catalog)?;
        let player = player_card(view, view.player, catalog)?;
        match view.round_order {
            Some(RoundOrder::DummyFirst) => vec![dummy, player],
            Some(RoundOrder::PlayerFirst) | None => vec![player, dummy],
        }
    };
    // MKUE p. 6, 3 : chaque autre joueur sait qu'il joue son dernier tour.
    let announced = view
        .round_announced_by
        .filter(|announcer| several(view) && *announcer != view.player && view.game_end.is_none())
        .map(|announcer| {
            catalog.format(
                "turn_order.announced",
                &[("name", &display_name(view, announcer, catalog))],
            )
        });
    Some(TurnOrderSection {
        title: catalog.text("turn_order.title"),
        cards,
        announced,
        skipped: None,
    })
}
