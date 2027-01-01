//! Spec #197 : l'assaut coopératif de cité à l'écran. Bandeau d'action (proposer, répondre,
//! entrer ou renoncer), fenêtre de proposition, panneau de droite, bandeaux de passage et ligne
//! de la part en tête du combat. Tout vient de la vue : l'assaut est public.

use super::*;
use arcanum_core::{
    CooperativeAssault, CooperativeAssaultOffer, CooperativeStage, Feature, PlayerId, Site,
};

/// Le bandeau d'action de l'assaut coopératif : ses lignes et ses boutons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CooperativeBanner {
    pub lines: Vec<String>,
    pub buttons: Vec<PurchaseButton>,
}

/// La répartition en cours de composition dans la fenêtre de proposition : un état de l'écran.
/// Ligne 0 : l'initiateur ; puis les partenaires dans l'ordre de l'offre.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CooperativeDraft {
    pub invited: Vec<bool>,
    pub counts: Vec<u8>,
}

impl CooperativeDraft {
    /// Par défaut, tous les partenaires invités, les ennemis répartis le plus également
    /// possible, l'initiateur d'abord.
    pub fn new(offer: &CooperativeAssaultOffer) -> Self {
        let rows = (offer.partners.len() + 1).min(usize::from(offer.defenders).max(1));
        let all = offer.partners.len() + 1;
        let invited: Vec<bool> = (0..all).map(|row| row < rows).collect();
        // `rows` ≥ 1 : le quotient et le reste se calculent sans division par zéro.
        let base = offer.defenders / rows as u8;
        let extra = usize::from(offer.defenders % rows as u8);
        let counts = (0..all)
            .map(|row| match row {
                row if row >= rows => 0,
                row if row < extra => base + 1,
                _ => base,
            })
            .collect();
        CooperativeDraft { invited, counts }
    }

    /// Invite ou retire le partenaire de la ligne `row` (pas l'initiateur, ligne 0) : invité, il
    /// a un ennemi ; retiré, aucun.
    pub fn toggle(&mut self, row: usize) {
        if row == 0 {
            return;
        }
        if let (Some(invited), Some(count)) = (self.invited.get_mut(row), self.counts.get_mut(row))
        {
            *invited = !*invited;
            *count = u8::from(*invited);
        }
    }

    /// Un ennemi de plus ou de moins pour la ligne `row`, invitée ; jamais moins de zéro.
    pub fn change(&mut self, row: usize, more: bool) {
        if !self.invited.get(row).copied().unwrap_or(false) {
            return;
        }
        if let Some(count) = self.counts.get_mut(row) {
            *count = if more {
                count.saturating_add(1)
            } else {
                count.saturating_sub(1)
            };
        }
    }

    /// Les parts de l'action, l'initiateur `me` en premier, si la répartition est complète :
    /// chacun au moins un ennemi, `defenders` en tout.
    fn shares(&self, me: PlayerId, offer: &CooperativeAssaultOffer) -> Option<Vec<(PlayerId, u8)>> {
        let players = std::iter::once(me).chain(offer.partners.iter().copied());
        let shares: Vec<(PlayerId, u8)> = players
            .zip(self.invited.iter().zip(&self.counts))
            .filter(|(_, (invited, _))| **invited)
            .map(|(player, (_, &count))| (player, count))
            .collect();
        let total: u32 = shares.iter().map(|&(_, count)| u32::from(count)).sum();
        let complete = shares.len() > 1
            && shares.iter().all(|&(_, count)| count > 0)
            && total == u32::from(offer.defenders);
        complete.then_some(shares)
    }
}

/// La case « Inviter » d'un partenaire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CooperativeInvite {
    pub label: String,
    pub checked: bool,
    pub command: Command,
}

/// Une ligne de la fenêtre de proposition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalRow {
    pub name: String,
    pub invite: Option<CooperativeInvite>,
    /// « Ennemis ».
    pub enemies: String,
    pub count: u8,
    pub minus: Option<Command>,
    pub plus: Option<Command>,
}

/// La fenêtre de proposition (C32).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalWindow {
    pub title: String,
    pub defenders: String,
    pub rows: Vec<ProposalRow>,
    pub total_hint: Option<String>,
    /// Spec #273 (C19) : de loin, le sort qui fera entrer dans la cité.
    pub by_spell: Option<String>,
    pub rules_hint: String,
    pub send: PurchaseButton,
    pub cancel: Button,
}

/// Le panneau de droite pendant l'assaut (C38).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CooperativePanel {
    pub title: String,
    pub lines: Vec<String>,
}

/// « Cité bleue », et son niveau, de la cité de l'assaut ; « Mégapole », et le niveau de ses deux
/// moitiés (spec #502, C32).
fn city_name(view: &PlayerView, hex: Hex, catalog: &Catalog) -> (String, u8) {
    view.city_of(hex).map_or_else(
        || (String::new(), 0),
        |(_, city)| {
            let feature = Feature::Site(Site::City(city.color));
            (
                feature_name(view, hex, feature, catalog),
                city.total_level(),
            )
        },
    )
}

/// Spec #273 : « Attaque souterraine », le sort qui fait entrer de loin dans la cité.
fn entry_spell(catalog: &Catalog) -> String {
    catalog.text(arcanum_core::Spell::UndergroundTravel.strong_name_key())
}

fn button(label: String, command: Option<Command>, tooltip: Option<String>) -> PurchaseButton {
    PurchaseButton {
        label,
        command,
        tooltip,
        card: None,
        shortcut: None,
        primary: false,
    }
}

/// La commande qui joue l'action légale `wanted`.
fn play(legal_actions: &[Action], wanted: &Action) -> Option<Command> {
    legal_actions
        .iter()
        .position(|action| action == wanted)
        .map(Command::Play)
}

/// Le bandeau d'action : la réponse de l'invité (C33), l'entrée du participant en cours (C36),
/// sinon le bouton de proposition (C31) et le dernier refus (C34).
pub(super) fn cooperative_banner(
    view: &PlayerView,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<CooperativeBanner> {
    if let Some(assault) = &view.cooperative_assault {
        return assault_banner(view, assault, legal_actions, catalog);
    }
    let lines: Vec<String> = view
        .cooperative_refusal
        .map(|player| {
            catalog.format(
                "cooperative.refused",
                &[("name", &display_name(view, player, catalog))],
            )
        })
        .into_iter()
        .collect();
    let buttons: Vec<PurchaseButton> = view
        .cooperative_assault_offers
        .iter()
        .map(|offer| {
            // Spec #273 (C20) : la cité est nommée quand il y a le choix.
            let label = if view.cooperative_assault_offers.len() > 1 {
                let (city, _) = city_name(view, offer.city, catalog);
                catalog.format("cooperative.propose_city", &[("city", &city)])
            } else {
                catalog.text("cooperative.propose")
            };
            button(
                label,
                Some(Command::OpenCooperativeProposal(offer.city)),
                None,
            )
        })
        .collect();
    (!lines.is_empty() || !buttons.is_empty()).then_some(CooperativeBanner { lines, buttons })
}

fn assault_banner(
    view: &PlayerView,
    assault: &CooperativeAssault,
    legal_actions: &[Action],
    catalog: &Catalog,
) -> Option<CooperativeBanner> {
    if assault.invitee_to_answer() == Some(view.player) {
        let (city, level) = city_name(view, assault.city, catalog);
        let mut lines = vec![catalog.format(
            "cooperative.invitation",
            &[
                ("name", &display_name(view, assault.initiator, catalog)),
                ("city", &city),
                ("level", &level.to_string()),
            ],
        )];
        // Spec #273 (C21).
        if view.cooperative_by_spell {
            let name = display_name(view, assault.initiator, catalog);
            lines.push(catalog.format(
                "cooperative.invitation_by_spell",
                &[("name", &name), ("spell", &entry_spell(catalog))],
            ));
        }
        lines.extend(assault.shares.iter().map(|share| {
            let name = display_name(view, share.player, catalog);
            if share.count == 1 {
                catalog.format("cooperative.share_one", &[("name", &name)])
            } else {
                catalog.format(
                    "cooperative.share_many",
                    &[("name", &name), ("count", &share.count.to_string())],
                )
            }
        }));
        lines.push(catalog.text("cooperative.accept_hint"));
        let answer = |accept, key| {
            button(
                catalog.text(key),
                play(legal_actions, &Action::AnswerCooperativeAssault { accept }),
                None,
            )
        };
        return Some(CooperativeBanner {
            lines,
            buttons: vec![
                answer(true, "cooperative.accept"),
                answer(false, "cooperative.refuse"),
            ],
        });
    }
    cooperative_entry_city(view).map(|_| CooperativeBanner {
        // Spec #273 (C22) : seul l'initiateur peut venir de loin, et il entre le premier.
        lines: vec![if view.cooperative_by_spell {
            catalog.format(
                "cooperative.enter_by_spell",
                &[("spell", &entry_spell(catalog))],
            )
        } else {
            catalog.text("cooperative.enter")
        }],
        buttons: play(legal_actions, &Action::GiveUpCooperativeAssault)
            .map(|command| {
                button(
                    catalog.text("cooperative.give_up"),
                    Some(command),
                    Some(catalog.text("cooperative.give_up_hint")),
                )
            })
            .into_iter()
            .collect(),
    })
}

/// Issue #450 : la cité où le joueur doit entrer avant tout autre déplacement (assaut
/// coopératif accepté, spec #197) ; la moitié gauche d'une Mégapole, où il entre par l'une ou l'autre
/// (spec #502).
pub fn cooperative_entry_city(view: &PlayerView) -> Option<Hex> {
    let assault = view.cooperative_assault.as_ref()?;
    let entering = assault.current_participant() == Some(view.player)
        && view
            .figure
            .and_then(|figure| view.city_of(figure))
            .is_none_or(|(home, _)| home != assault.city)
        && view.combat.is_none();
    entering.then_some(assault.city)
}

/// Le mode qui ouvre la fenêtre de proposition de `city`, sa répartition par défaut.
pub fn proposing_cooperative_assault(
    view: &PlayerView,
    city: arcanum_core::Hex,
) -> Option<ScreenMode> {
    let mut offers = view.cooperative_assault_offers.iter();
    let offer = offers.find(|offer| offer.city == city)?;
    let draft = CooperativeDraft::new(offer);
    Some(ScreenMode::ProposingCooperativeAssault { city, draft })
}

/// La fenêtre de proposition, dans le mode qui porte sa répartition (C32).
pub(super) fn proposal_window(
    view: &PlayerView,
    legal_actions: &[Action],
    mode: &ScreenMode,
    catalog: &Catalog,
) -> Option<ProposalWindow> {
    let ScreenMode::ProposingCooperativeAssault { city, draft } = mode else {
        return None;
    };
    let offer = view
        .cooperative_assault_offers
        .iter()
        .find(|offer| offer.city == *city)?;
    let (city, level) = city_name(view, offer.city, catalog);
    let players = std::iter::once(view.player).chain(offer.partners.iter().copied());
    let rows = players
        .enumerate()
        .map(|(row, player)| {
            let invited = draft.invited.get(row).copied().unwrap_or(false);
            let count = draft.counts.get(row).copied().unwrap_or(0);
            // Au plus 255 lignes : quatre joueurs au plus.
            let index = row as u8;
            ProposalRow {
                name: if row == 0 {
                    catalog.text("cooperative.you")
                } else {
                    display_name(view, player, catalog)
                },
                invite: (row > 0).then(|| CooperativeInvite {
                    label: catalog.text("cooperative.invite"),
                    checked: invited,
                    command: Command::ToggleCooperativeInvite(index),
                }),
                enemies: catalog.text("cooperative.enemies"),
                count,
                minus: (invited && count > 0).then_some(Command::ChangeCooperativeCount {
                    row: index,
                    more: false,
                }),
                plus: (invited && count < offer.defenders).then_some(
                    Command::ChangeCooperativeCount {
                        row: index,
                        more: true,
                    },
                ),
            }
        })
        .collect();
    let send = draft.shares(view.player, offer).and_then(|shares| {
        play(
            legal_actions,
            &Action::ProposeCooperativeAssault {
                city: offer.city,
                shares,
            },
        )
    });
    let defenders = offer.defenders.to_string();
    Some(ProposalWindow {
        title: catalog.format(
            "cooperative.title",
            &[("city", &city), ("level", &level.to_string())],
        ),
        defenders: catalog.format("cooperative.defenders", &[("count", &defenders)]),
        rows,
        total_hint: send
            .is_none()
            .then(|| catalog.format("cooperative.total_hint", &[("count", &defenders)])),
        by_spell: offer
            .by_spell
            .then(|| catalog.format("cooperative.by_spell", &[("spell", &entry_spell(catalog))])),
        rules_hint: catalog.text("cooperative.rules_hint"),
        send: button(catalog.text("cooperative.send"), send, None),
        cancel: Button {
            label: catalog.text("cooperative.cancel"),
            command: Command::CancelChoice,
            shortcut: None,
        },
    })
}

/// Le panneau de droite après l'accord : une ligne par participant (C38).
pub(super) fn cooperative_panel(view: &PlayerView, catalog: &Catalog) -> Option<CooperativePanel> {
    let assault = view
        .cooperative_assault
        .as_ref()
        .filter(|assault| assault.stage != CooperativeStage::Proposal)?;
    let (city, _) = city_name(view, assault.city, catalog);
    let lines = assault
        .shares
        .iter()
        .enumerate()
        .map(|(index, share)| {
            let key = if assault.given_up.contains(&share.player) {
                "cooperative.panel_given_up"
            } else if assault.stage == CooperativeStage::TurnEnds || index < assault.current {
                "cooperative.panel_done"
            } else if index == assault.current {
                "cooperative.panel_current"
            } else {
                "cooperative.panel_next"
            };
            catalog.format(
                key,
                &[
                    ("name", &display_name(view, share.player, catalog)),
                    ("count", &share.count.to_string()),
                ],
            )
        })
        .collect();
    Some(CooperativePanel {
        title: catalog.format("cooperative.panel_title", &[("city", &city)]),
        lines,
    })
}

/// La ligne de la part du joueur, en tête de son combat (C37).
pub(crate) fn share_line(view: &PlayerView, catalog: &Catalog) -> Option<String> {
    let assault = view.cooperative_assault.as_ref()?;
    if assault.current_participant() != Some(view.player) {
        return None;
    }
    let enemies = assault.enemies_of(view.player);
    (!enemies.is_empty()).then(|| {
        catalog.format(
            "cooperative.history.share",
            &[(
                "enemies",
                &crate::token_names(enemies.iter().copied(), catalog),
            )],
        )
    })
}

/// La consigne du bandeau de passage pendant l'assaut coopératif (C33, C36).
pub fn cooperative_hand_over(
    view: &PlayerView,
    player: PlayerId,
    catalog: &Catalog,
) -> Option<String> {
    let assault = view.cooperative_assault.as_ref()?;
    let initiator = display_name(view, assault.initiator, catalog);
    if assault.invitee_to_answer() == Some(player) {
        return Some(catalog.format("hand_over.cooperative_invited", &[("name", &initiator)]));
    }
    if assault.current_participant() == Some(player) {
        return Some(catalog.format("hand_over.cooperative_turn", &[("name", &initiator)]));
    }
    (assault.stage == CooperativeStage::TurnEnds && assault.turn_ends.first() == Some(&player))
        .then(|| catalog.text("hand_over.cooperative_end_turn"))
}
