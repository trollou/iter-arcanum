//! Spec 061 : le joueur fantôme dans le panneau de droite (section, ordre du tour) et la fenêtre
//! de sa défausse.

use arcanum_core::{DummyView, RoundOrder};

use super::*;

/// Écart entre deux cartes retournées par le fantôme, en secondes : celui du son (spec #21, C7).
pub const DUMMY_FLIP_SECONDS: f64 = arcanum_audio::CARD_SLIDE_INTERVAL.as_secs_f64();

/// Spec #21 : le retournement en cours des cartes du dernier tour du fantôme, relevé par la session.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DummyFlip {
    /// Les cartes retournées.
    pub cards: usize,
    /// Le temps des animations à sa première image.
    pub started: f64,
}

/// Les cartes du dernier tour pas encore passées à `time` : la carte k (de 1 à n) passe à
/// `(k − 1) × DUMMY_FLIP_SECONDS` ; aucune sans animations (C7, C10).
pub fn dummy_flip_pending(flip: Option<DummyFlip>, time: f64, animations: bool) -> usize {
    let Some(flip) = flip.filter(|_| animations) else {
        return 0;
    };
    let elapsed = (time - flip.started).max(0.0);
    // Troncature voulue : le nombre d'intervalles entiers écoulés.
    let passed = (elapsed / DUMMY_FLIP_SECONDS) as usize + 1;
    flip.cards.saturating_sub(passed)
}

/// Le retournement demande une image suivante tant qu'il dure (C11).
pub fn dummy_flip_animated(flip: Option<DummyFlip>, time: f64, animations: bool) -> bool {
    flip.filter(|_| animations)
        .is_some_and(|flip| time - flip.started < flip.cards as f64 * DUMMY_FLIP_SECONDS)
}

/// La section « Joueur fantôme » (C37), absente sans fantôme.
pub(super) fn dummy_section(view: &PlayerView, catalog: &Catalog) -> Option<DummySection> {
    dummy_section_at(view, catalog, 0)
}

/// La section pendant un retournement : les `pending` dernières cartes du dernier tour encore
/// au deck (spec #21, C7).
pub fn dummy_section_at(
    view: &PlayerView,
    catalog: &Catalog,
    pending: usize,
) -> Option<DummySection> {
    let mut shown = view.dummy.clone()?;
    // Les cartes pas encore passées restent au deck ; jamais plus que le dernier tour.
    let pending = pending.min(shown.last_turn.len());
    shown.deck_size += pending;
    shown.discard.truncate(shown.discard.len() - pending);
    shown.last_turn.truncate(shown.last_turn.len() - pending);
    let dummy = &shown;
    let count = |key: &str, count: usize| catalog.format(key, &[("count", &count.to_string())]);
    Some(DummySection {
        portrait: HeroPortrait {
            image: hero_figure_image(dummy.hero),
            fallback: hero_color(dummy.hero),
            name: catalog.text(dummy.hero.label_key()),
        },
        title: catalog.format(
            "dummy.title",
            &[("hero", &catalog.text(dummy.hero.label_key()))],
        ),
        tactic: dummy.tactic.map(|tactic| {
            catalog.format(
                "dummy.tactic",
                &[
                    ("number", &tactic.number().to_string()),
                    ("name", &tactic_name(tactic, catalog)),
                ],
            )
        }),
        deck: deck_pile(dummy, catalog),
        discard: discard_pile(dummy, catalog),
        crystals: dummy_crystals(dummy, catalog),
        // Spec #198 (C6) : à plusieurs, le fantôme n'a pas de compétences.
        skills: (!several(view)).then(|| count("dummy.skills", dummy.skill_count)),
        last_turn: last_turn_text(dummy, catalog),
        announced: dummy.announced.then(|| catalog.text("dummy.announced")),
    })
}

/// Largeur d'une case des barres du fantôme, en points (spec #21, Interface).
pub const PILE_CELL_WIDTH: f32 = 11.0;
/// Écart entre deux cases quand elles tiennent toutes.
pub const PILE_CELL_GAP: f32 = 3.0;
/// Bande visible d'une case recouverte par la suivante, au moins (L1).
pub const PILE_CELL_MIN_VISIBLE: f32 = 3.0;

/// Le pas entre deux cases des barres pour `cards` cartes (deck et défausse ensemble, pour que les
/// deux barres restent alignées) dans `width` points : 14 points, ou juste assez moins pour tenir,
/// les cases se superposant ; jamais moins de 3 points (L1).
pub fn pile_cell_step(cards: usize, width: f32) -> f32 {
    let natural = PILE_CELL_WIDTH + PILE_CELL_GAP;
    if cards < 2 {
        return natural;
    }
    let fitting = (width - PILE_CELL_WIDTH) / (cards - 1) as f32;
    fitting.clamp(PILE_CELL_MIN_VISIBLE, natural)
}

/// Cartes normales d'un tour du fantôme ; les suivantes sont en plus (MKUE p. 15).
const DUMMY_TURN_CARDS: usize = 3;

/// Son deck : une case par carte, en dos de carte (spec #21, C1).
fn deck_pile(dummy: &DummyView, catalog: &Catalog) -> DummyPile {
    let tooltip = catalog.text("dummy.deck_hint");
    DummyPile {
        label: pile_label("dummy.deck_pile", dummy.deck_size, catalog),
        cells: (0..dummy.deck_size)
            .map(|_| PileCell {
                color: None,
                mark: CellMark::None,
                tooltip: tooltip.clone(),
            })
            .collect(),
        command: None,
    }
}

/// Sa défausse : une case par carte, à sa couleur, le dernier tour marqué (spec #21, C1 à C6).
/// Le dernier tour est la fin de la défausse : le moteur y ajoute les cartes retournées.
fn discard_pile(dummy: &DummyView, catalog: &Catalog) -> DummyPile {
    let hint = catalog.text("dummy.discard_hint");
    let turn_start = dummy.discard.len().saturating_sub(dummy.last_turn.len());
    DummyPile {
        label: pile_label("dummy.discard_pile", dummy.discard.len(), catalog),
        cells: dummy
            .discard
            .iter()
            .enumerate()
            .map(|(index, &card)| PileCell {
                color: card.card().definition().map(|definition| definition.color),
                mark: match index.checked_sub(turn_start) {
                    None => CellMark::None,
                    Some(rank) if rank < DUMMY_TURN_CARDS => CellMark::Turn,
                    Some(_) => CellMark::Extra,
                },
                tooltip: format!("{}\n{hint}", card_name(card, catalog)),
            })
            .collect(),
        command: (!dummy.discard.is_empty()).then_some(Command::OpenDummyDiscard),
    }
}

fn pile_label(key: &str, count: usize, catalog: &Catalog) -> String {
    catalog.format(key, &[("count", &count.to_string())])
}

/// Ses cristaux (retour de Mathieu) : l'icône de l'inventaire, une par cristal, rangées par
/// couleur.
fn dummy_crystals(dummy: &DummyView, catalog: &Catalog) -> DummyCrystals {
    let held: Vec<(BasicColor, u8)> = BasicColor::ALL
        .into_iter()
        .map(|color| (color, dummy.crystals(color)))
        .filter(|(_, count)| *count > 0)
        .collect();
    let tooltip: Vec<String> = held
        .iter()
        .map(|&(color, count)| {
            catalog.format(
                "dummy.crystal_count",
                &[
                    ("color", &color_name(color, catalog)),
                    ("count", &count.to_string()),
                ],
            )
        })
        .collect();
    DummyCrystals {
        title: catalog.text("dummy.crystals"),
        crystals: held
            .iter()
            .flat_map(|&(color, count)| std::iter::repeat_n(color, usize::from(count)))
            .collect(),
        tooltip: tooltip.join(", "),
    }
}

/// Ce qu'il a retourné à son dernier tour ; au-delà de 3 cartes, la couleur de la 3e et le
/// nombre de cartes en plus (spec 061, Libellés).
fn last_turn_text(dummy: &DummyView, catalog: &Catalog) -> String {
    let names: Vec<String> = dummy
        .last_turn
        .iter()
        .map(|&card| card_name(card, catalog))
        .collect();
    let cards = names.join(", ");
    let third_color = dummy
        .last_turn
        .get(2)
        .and_then(|card| card.card().definition())
        .map(|definition| definition.color);
    match (names.len(), third_color) {
        (0, _) => catalog.text("dummy.last_turn_none"),
        (len, Some(color)) if len > 3 => catalog.format(
            "dummy.last_turn_extra",
            &[
                ("cards", &cards),
                ("color", &color_name(color, catalog)),
                ("count", &(len - 3).to_string()),
            ],
        ),
        _ => catalog.format("dummy.last_turn", &[("cards", &cards)]),
    }
}

/// La ligne d'ordre du tour (C39), absente sans fantôme ou avant les tactiques.
pub(super) fn round_order_line(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    // Spec #198 : à plusieurs, l'ordre se lit dans les encarts (spec #192).
    view.round_order.filter(|_| !several(view)).map(|order| {
        catalog.text(match order {
            RoundOrder::PlayerFirst => "round_order.player_first",
            RoundOrder::DummyFirst => "round_order.dummy_first",
        })
    })
}

/// La fenêtre de la défausse du fantôme (C38), comme celle du joueur (spec 073) : la dernière
/// carte retournée en tête ; aucune fenêtre quand sa défausse est vide.
pub fn dummy_discard_window(view: &PlayerView, catalog: &Catalog) -> Option<CardChoiceWindow> {
    let dummy = view.dummy.as_ref()?;
    pile_window(catalog.text("dummy.discard_title"), &dummy.discard, catalog)
}
