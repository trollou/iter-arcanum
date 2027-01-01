//! Fin de partie et décompte final (spec 063) : dernier tour, raison de la fin, Hauts Faits.

use crate::{DeedCard, Feature, FinalScoring, GameState, PlayerId, ScenarioEnd, Site};

/// Où en est le dernier tour annoncé par la révélation d'une cité (MKUE p. 18, *Scenario End*).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum LastTurn {
    /// Aucune cité révélée (ou un scénario sans dernier tour).
    #[default]
    NotAnnounced,
    /// Annoncé pendant ce tour : le tour qui suit est le dernier.
    Next,
    /// Ce tour est le dernier : sa fin termine la partie.
    Current,
}

/// Pourquoi la partie s'est arrêtée (spec 063).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum GameEndReason {
    /// Une cité a été révélée et le dernier tour est joué (MKUE p. 18).
    CityRevealed,
    /// La dernière manche est finie (MKUE p. 4, 5.a).
    LastRound,
    /// Toutes les cités sont conquises et le dernier tour est joué (MKUE p. 19, *Solo Conquest* ;
    /// spec 064).
    AllCitiesConquered,
    /// Maquette #440.
    AllMinesLiberated,
}

/// La raison de la fin quand le dernier tour (ou la manche qui finit pendant lui) s'achève : la
/// fin du scénario qui l'a annoncé (specs 063 et 064).
pub(crate) fn last_turn_reason(state: &GameState) -> GameEndReason {
    match state.scenario().map(|scenario| scenario.end()) {
        Some(ScenarioEnd::AllCitiesConquered) => GameEndReason::AllCitiesConquered,
        Some(ScenarioEnd::AllMinesLiberated) => GameEndReason::AllMinesLiberated,
        _ => GameEndReason::CityRevealed,
    }
}

/// Spec 064 : le dernier tour annoncé par la conquête de la dernière cité du scénario (MKUE p. 19,
/// *Scenario End*), à mettre juste après `pending`, les événements produits mais pas encore
/// appliqués. « Toutes » : les cités du scénario, révélées ou non (Compendium, *Final Scoring* S3).
pub(crate) fn conquest_last_turn(
    state: &GameState,
    player: PlayerId,
    pending: &[crate::Event],
) -> Option<crate::Event> {
    let scenario = state.scenario()?;
    if scenario.end() != ScenarioEnd::AllCitiesConquered
        || state.last_turn != LastTurn::NotAnnounced
    {
        return None;
    }
    let newly: Vec<crate::Hex> = pending
        .iter()
        .filter_map(|event| match event {
            crate::Event::CityConquered { hex, .. } => Some(*hex),
            _ => None,
        })
        .filter(|hex| !state.city(*hex).is_some_and(|city| city.is_conquered()))
        .collect();
    if newly.is_empty() {
        return None;
    }
    let before = state
        .cities()
        .values()
        .filter(|city| city.is_conquered())
        .count();
    (before + newly.len() >= usize::from(scenario.tile_deck().core_city))
        .then_some(crate::Event::LastTurnAnnounced { player })
}

/// Les six Hauts Faits du décompte final, dans l'ordre de la carte de score (MKUE p. 15 ; noms
/// de la prise en main FR p. 19).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Achievement {
    /// Le Savant : sorts et actions avancées (specs 050, 054).
    Knowledge,
    /// Le Collectionneur : artefacts et cristaux.
    Loot,
    /// Le Commandant : unités (spec 042).
    Leader,
    /// Le Conquérant : boucliers sur forteresse, tour de mage, monastère (specs 041, 043).
    Conqueror,
    /// L'Aventurier : boucliers sur un site d'aventure (spec 044).
    Adventurer,
    /// La Victime : Blessures du deck.
    Beating,
}

impl Achievement {
    pub const ALL: [Achievement; 6] = [
        Achievement::Knowledge,
        Achievement::Loot,
        Achievement::Leader,
        Achievement::Conqueror,
        Achievement::Adventurer,
        Achievement::Beating,
    ];
}

/// Le décompte final d'un joueur : ce qu'il compte, pas les points, qui s'en déduisent. Ce que le
/// jeu ne connaît pas encore (bannières) vaut 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FinalScore {
    pub fame: u32,
    /// Cristaux de l'inventaire, toutes couleurs confondues.
    pub crystals: u32,
    /// Blessures de toutes les cartes Acte du joueur : deck, main, défausse, zone de jeu.
    pub wounds: u32,
    /// Actions avancées et sorts du joueur, comptés comme les Blessures (spec 050).
    pub advanced_actions: u32,
    pub spells: u32,
    /// Le Commandant : la somme des niveaux des unités, une unité blessée comptant la moitié de
    /// son niveau, arrondie à l'inférieur (MKUE p. 15 ; spec 042).
    pub unit_levels: u32,
    /// Le Collectionneur : artefacts du joueur, comptés comme les sorts (spec 041).
    pub artifacts: u32,
    /// Le Conquérant : jetons Bouclier du joueur sur une forteresse, une tour de mage ou un
    /// monastère (spec 041).
    pub shields: u32,
    /// L'Aventurier : jetons Bouclier du joueur sur un site d'aventure (spec 044).
    pub adventure_shields: u32,
    /// Spec 064 : les points des cités et du temps, seulement pour le décompte de Conquête en
    /// solitaire.
    pub conquest: Option<ConquestScore>,
    /// Spec #193 : les points de cités, seulement pour les conquêtes à plusieurs ; absents d'un
    /// score d'avant, aucun.
    #[serde(default)]
    pub cities: Option<CityPoints>,
    /// Maquette #440 : mines de campagne et du royaume.
    #[serde(default)]
    pub mines: Option<(u32, u32)>,
}

/// Spec #193 (MKUE p. 19, *Scoring* ; carte de score, *Conquest Scenarios*) : les cités conquises
/// dont le joueur est Seigneur, et celles où il a au moins un Bouclier sans en être Seigneur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CityPoints {
    pub leader: u32,
    pub contributor: u32,
}

impl CityPoints {
    /// 7 par cité dont il est Seigneur, 4 par cité où il a contribué.
    pub fn points(&self) -> i64 {
        7 * i64::from(self.leader) + 4 * i64::from(self.contributor)
    }
}

/// Spec #193 : les points de cités du joueur, seulement pour le décompte des conquêtes à
/// plusieurs ; les Boucliers d'une cité non conquise ne comptent pas (Compendium, *Final
/// Scoring* S2).
fn city_points(state: &GameState, player: PlayerId) -> Option<CityPoints> {
    let scenario = state.scenario()?;
    if scenario.scoring() != FinalScoring::CompetitiveConquest {
        return None;
    }
    let mut points = CityPoints::default();
    for city in state.cities().values().filter(|city| city.is_conquered()) {
        if city.leader == Some(player) {
            points.leader += 1;
        } else if city.shields_of(player) > 0 {
            points.contributor += 1;
        }
    }
    Some(points)
}

/// La partie « conquête » du décompte (MKUE p. 19, *Scoring* ; carte de score, *Co-op and Solo
/// Scenarios* ; spec 064) : ce qu'elle compte, les points s'en déduisent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ConquestScore {
    /// Cités conquises.
    pub conquered: u32,
    /// Cités du scénario, révélées ou non.
    pub cities: u32,
    /// Manches après celle où la partie a fini.
    pub unplayed_rounds: u32,
    /// Cartes encore dans le deck du joueur fantôme.
    pub dummy_deck: u32,
    /// La fin de la manche a été annoncée pendant la dernière manche (par le joueur ou le fantôme).
    pub round_announced: bool,
    /// Mission accomplie : la partie a fini par la conquête de toutes les cités.
    pub all_conquered: bool,
    /// Spec #198 : en coopération, chaque joueur est Seigneur d'au moins une cité conquise ;
    /// absent ailleurs, et d'un score d'avant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub everyone_leader: Option<bool>,
}

/// Une ligne de la partie « conquête » du décompte, dans l'ordre de la spec 064.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConquestLine {
    Cities,
    AllCities,
    /// Spec #198 : chaque joueur Seigneur d'une cité, seulement en coopération.
    EveryoneLeader,
    UnplayedRounds,
    DummyDeck,
    RoundNotAnnounced,
}

impl ConquestLine {
    pub const ALL: [ConquestLine; 6] = [
        ConquestLine::Cities,
        ConquestLine::AllCities,
        ConquestLine::EveryoneLeader,
        ConquestLine::UnplayedRounds,
        ConquestLine::DummyDeck,
        ConquestLine::RoundNotAnnounced,
    ];
}

impl ConquestScore {
    /// Points d'une ligne.
    pub fn points(&self, line: ConquestLine) -> i64 {
        // Q2 : le temps gagné ne compte que si la mission est accomplie.
        let success = |points: i64| if self.all_conquered { points } else { 0 };
        match line {
            ConquestLine::Cities => 10 * i64::from(self.conquered),
            ConquestLine::AllCities => success(15),
            // Spec #198 (D4) : même en cas d'échec.
            ConquestLine::EveryoneLeader => {
                if self.everyone_leader == Some(true) {
                    10
                } else {
                    0
                }
            }
            ConquestLine::UnplayedRounds => success(30 * i64::from(self.unplayed_rounds)),
            ConquestLine::DummyDeck => success(i64::from(self.dummy_deck)),
            ConquestLine::RoundNotAnnounced => success(if self.round_announced { 0 } else { 5 }),
        }
    }

    /// Spec #198 : les lignes du décompte, sans « chaque joueur Seigneur » hors coopération.
    pub fn lines(&self) -> Vec<ConquestLine> {
        ConquestLine::ALL
            .into_iter()
            .filter(|&line| line != ConquestLine::EveryoneLeader || self.everyone_leader.is_some())
            .collect()
    }

    /// La somme des lignes.
    pub fn total(&self) -> i64 {
        ConquestLine::ALL
            .into_iter()
            .map(|line| self.points(line))
            .sum()
    }
}

/// La progression de Conquête en solitaire (spec 064, C22), publique.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ConquestProgress {
    pub conquered: u32,
    pub cities: u32,
}

/// La progression, seulement pour un scénario qui finit par la conquête de toutes les cités.
pub fn conquest_progress(state: &GameState) -> Option<ConquestProgress> {
    let scenario = state.scenario()?;
    (scenario.end() == ScenarioEnd::AllCitiesConquered).then(|| ConquestProgress {
        conquered: u32::try_from(
            state
                .cities()
                .values()
                .filter(|city| city.is_conquered())
                .count(),
        )
        .unwrap_or(u32::MAX),
        cities: u32::from(scenario.tile_deck().core_city),
    })
}

/// La partie « conquête » du décompte, sur l'état complet (L8) : rien de neuf n'est gardé pour
/// elle. L'annonce de la fin de la dernière manche se lit dans `round_over` : vrai après
/// `RoundEnded`, que plus aucune manche ne suit une fois la partie finie.
fn conquest_score(state: &GameState) -> Option<ConquestScore> {
    let scenario = state.scenario()?;
    if scenario.scoring() != FinalScoring::SoloConquest {
        return None;
    }
    cities_and_time(state)
}

/// Les cités et le temps, sans « chaque joueur Seigneur » (specs 064 et #198).
fn cities_and_time(state: &GameState) -> Option<ConquestScore> {
    let scenario = state.scenario()?;
    let progress = conquest_progress(state)?;
    let all_conquered = state.game_end() == Some(GameEndReason::AllCitiesConquered);
    Some(ConquestScore {
        conquered: progress.conquered,
        cities: progress.cities,
        unplayed_rounds: if all_conquered {
            u32::from(scenario.rounds()).saturating_sub(state.round())
        } else {
            0
        },
        dummy_deck: state.dummy().map_or(0, |dummy| {
            u32::try_from(dummy.deck().len()).unwrap_or(u32::MAX)
        }),
        round_announced: state.round_over,
        all_conquered,
        everyone_leader: None,
    })
}

/// Maquette #440 : la mine est sur une tuile royaume.
pub(crate) fn core_mine(state: &GameState, hex: crate::Hex) -> bool {
    matches!(
        state.map().tile_at(crate::TilePosition::containing(hex)),
        Some(crate::TileId::Core(_))
    )
}

fn mine_counts(state: &GameState, player: PlayerId) -> Option<(u32, u32)> {
    state.scenario()?.occupied_mines().then(|| {
        let mut counts = (0, 0);
        for hex in state.mines() {
            if state.shields().get(&hex) == Some(&player) {
                if core_mine(state, hex) {
                    counts.1 += 1;
                } else {
                    counts.0 += 1;
                }
            }
        }
        counts
    })
}

impl FinalScore {
    pub fn mine_points(&self) -> i64 {
        self.mines.map_or(0, |(country, core)| {
            4 * i64::from(country) + 7 * i64::from(core)
        })
    }

    /// Points d'un Haut Fait, sans bonus de titre (MKUE p. 15 et p. 18, *Solo Variant*).
    pub fn points(&self, achievement: Achievement) -> i64 {
        match achievement {
            // 1 par action avancée, 2 par sort (spec 050).
            Achievement::Knowledge => i64::from(self.advanced_actions) + 2 * i64::from(self.spells),
            // 2 par Bouclier sur forteresse, tour de mage ou monastère (spec 041).
            Achievement::Conqueror => 2 * i64::from(self.shields),
            // 2 par Bouclier sur un site d'aventure (spec 044).
            Achievement::Adventurer => 2 * i64::from(self.adventure_shields),
            Achievement::Leader => i64::from(self.unit_levels),
            // 2 par artefact (spec 041), 1 par deux cristaux, arrondi à l'inférieur.
            Achievement::Loot => 2 * i64::from(self.artifacts) + i64::from(self.crystals / 2),
            Achievement::Beating => -2 * i64::from(self.wounds),
        }
    }

    /// La gloire plus les points des six Hauts Faits, et ceux de la conquête ; peut être négatif.
    pub fn total(&self) -> i64 {
        self.conquest.map_or(0, |conquest| conquest.total())
            + self.cities.map_or(0, |cities| cities.points())
            + self.mine_points()
            + i64::from(self.fame)
            + Achievement::ALL
                .into_iter()
                .map(|achievement| self.points(achievement))
                .sum::<i64>()
    }
}

/// Le décompte final calculé sur l'état complet (MKUE p. 15 ; Compendium, *Final Scoring* S4,
/// S5) : une carte jetée hors du jeu n'est plus dans les cartes du joueur, elle ne compte pas.
pub fn final_score(state: &GameState, player: PlayerId) -> FinalScore {
    let crystals = state.inventory(player).total();
    let count = |wanted: fn(DeedCard) -> bool| {
        let count = state
            .deck(player)
            .iter()
            // Spec #302 (C10) : les cartes sous Provisions, et la carte écartée par Distorsion
            // temporelle.
            .chain(state.tactic(player).into_iter().flat_map(|t| &t.stored))
            .chain(state.set_aside(player))
            .chain(state.hand(player))
            .chain(state.discard_pile(player))
            .chain(state.play_area(player).iter().map(|played| &played.card))
            .filter(|card| wanted(card.card()))
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    };
    // Les jetons Bouclier du joueur sur les sites qui répondent à `wanted`.
    let shields_on = |wanted: fn(Site) -> bool| {
        let count = state
            .shields()
            .iter()
            .filter(|&(&hex, &owner)| {
                owner == player
                    && matches!(
                        state.map().space(hex).and_then(|space| space.feature),
                        Some(Feature::Site(site)) if wanted(site)
                    )
            })
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    };
    FinalScore {
        fame: state.fame(player),
        crystals,
        wounds: count(DeedCard::is_wound),
        advanced_actions: count(DeedCard::is_advanced_action),
        spells: count(DeedCard::is_spell),
        unit_levels: state
            .units(player)
            .iter()
            .map(|owned| {
                let level = u32::from(owned.card.unit.definition().level);
                if owned.is_wounded() { level / 2 } else { level }
            })
            .sum(),
        // Spec 055 : une bannière sur une unité compte comme un artefact du joueur.
        artifacts: count(DeedCard::is_artifact).saturating_add(
            u32::try_from(
                state
                    .units(player)
                    .iter()
                    .filter(|owned| owned.banner.is_some())
                    .count(),
            )
            .unwrap_or(u32::MAX),
        ),
        // MKUE p. 15, *The Greatest Conqueror* : forteresse, tour de mage, monastère.
        shields: shields_on(|site| matches!(site, Site::Keep | Site::MageTower | Site::Monastery)),
        // MKUE p. 15, *The Greatest Adventurer* : donjon, tombeau, antre, Sombre Terrier, ruines.
        adventure_shields: shields_on(Site::is_adventure),
        conquest: conquest_score(state),
        cities: city_points(state, player),
        mines: mine_counts(state, player),
    }
}

/// Spec #191 : le décompte d'un joueur à plusieurs, ses titres (Haut Fait et points) et son total.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PlayerStanding {
    pub player: PlayerId,
    pub score: FinalScore,
    pub titles: Vec<(Achievement, i64)>,
    /// Spec #193 : le bonus du Conquérant de cités (+5 seul, +2 à égalité), s'il l'a.
    pub city_title: Option<i64>,
    pub total: i64,
}

/// Spec #191 : le décompte de chaque joueur, dans l'ordre du tour, et les vainqueurs.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Standings {
    pub players: Vec<PlayerStanding>,
    pub winners: Vec<PlayerId>,
    /// Spec #193 : dans une conquête à plusieurs, vrai si toutes les cités du scénario sont
    /// conquises (« Mission accomplie »), sans effet sur le vainqueur.
    pub all_cities_conquered: Option<bool>,
    /// Spec #198 : en coopération, le score d'équipe.
    pub team: Option<TeamScore>,
}

/// Spec #198 (MKUE p. 20, *Scoring* ; carte de score, *Co-op and Solo Scenarios*) : le score
/// d'équipe d'une coopération.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TeamScore {
    /// La plus faible Gloire, et le joueur qui l'a (à égalité, le premier dans l'ordre du tour).
    pub base_fame: u32,
    pub base_player: PlayerId,
    /// Pour chaque Haut Fait, dans l'ordre de `Achievement::ALL`, la valeur retenue : la meilleure,
    /// la pire pour La Victime ; et son joueur.
    pub achievements: Vec<TeamAchievement>,
    /// Les cités et le temps, avec « chaque joueur Seigneur ».
    pub conquest: ConquestScore,
    pub total: i64,
    /// Toutes les cités conquises : l'équipe a gagné.
    pub success: bool,
}

/// Spec #198 : la valeur retenue d'un Haut Fait dans le score d'équipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TeamAchievement {
    pub achievement: Achievement,
    pub points: i64,
    pub player: PlayerId,
}

/// Spec #198 (MKUE p. 20, *Scoring* ; carte de score) : le score d'équipe d'une coopération, sur
/// les décomptes de chacun dans l'ordre du tour : la plus faible Gloire, pour chaque Haut Fait le
/// meilleur (le pire pour La Victime), à égalité le premier dans l'ordre du tour (L7) ; les cités
/// et le temps ; +10 si chaque joueur est Seigneur d'une cité conquise.
fn team_score(state: &GameState, scores: &[(PlayerId, FinalScore)]) -> Option<TeamScore> {
    if state.scenario()?.scoring() != FinalScoring::Cooperative {
        return None;
    }
    // `min_by_key` garde le premier des ex æquo.
    let lowest = |key: &dyn Fn(&FinalScore) -> i64| {
        scores
            .iter()
            .min_by_key(|(_, score)| key(score))
            .map(|&(player, score)| (player, key(&score)))
    };
    let (base_player, base_fame) = lowest(&|score| i64::from(score.fame))?;
    let achievements = Achievement::ALL
        .into_iter()
        .filter_map(|achievement| {
            // La Victime : la valeur la plus basse ; les autres : la plus haute.
            let sign = if achievement == Achievement::Beating {
                1
            } else {
                -1
            };
            let (player, key) = lowest(&|score| sign * score.points(achievement))?;
            Some(TeamAchievement {
                achievement,
                points: sign * key,
                player,
            })
        })
        .collect::<Vec<_>>();
    let leaders: Vec<PlayerId> = state
        .cities()
        .values()
        .filter(|city| city.is_conquered())
        .filter_map(|city| city.leader)
        .collect();
    let conquest = ConquestScore {
        everyone_leader: Some(scores.iter().all(|(player, _)| leaders.contains(player))),
        ..cities_and_time(state)?
    };
    let total = base_fame
        + achievements
            .iter()
            .map(|retained| retained.points)
            .sum::<i64>()
        + conquest.total();
    Some(TeamScore {
        base_fame: u32::try_from(base_fame).unwrap_or(0),
        base_player,
        achievements,
        conquest,
        total,
        success: conquest.all_conquered,
    })
}

/// Spec #191 (MKUE p. 18, *Scoring* ; p. 15) : le décompte final de chaque joueur.
/// Titres (p. 15, *Standard Achievements Scoring*) : +3 au seul meilleur d'un Haut Fait, +1 à
/// chacun des ex æquo, rien si le meilleur est à 0 ; La Victime, −3 au seul qui a le plus de
/// Blessures, −1 aux ex æquo, rien sans Blessure. Vainqueurs : le plus grand total, ex æquo
/// compris.
pub fn final_standings(state: &GameState) -> Standings {
    let scores: Vec<(PlayerId, FinalScore)> = state
        .turn_order()
        .iter()
        .map(|&player| (player, final_score(state, player)))
        .collect();
    let mut players: Vec<PlayerStanding> = scores
        .iter()
        .map(|&(player, score)| PlayerStanding {
            player,
            score,
            titles: Vec::new(),
            city_title: None,
            total: score.total(),
        })
        .collect();
    // Spec #198 (MKUE p. 20) : pas de titres en coopération.
    let cooperative = state
        .scenario()
        .is_some_and(|scenario| scenario.scoring() == FinalScoring::Cooperative);
    for achievement in Achievement::ALL.into_iter().filter(|_| !cooperative) {
        let beating = achievement == Achievement::Beating;
        // La Victime se compte en points négatifs : le « meilleur » est le plus bas.
        let key = |score: &FinalScore| {
            let points = score.points(achievement);
            if beating { -points } else { points }
        };
        let best = scores
            .iter()
            .map(|(_, score)| key(score))
            .max()
            .unwrap_or(0);
        if best <= 0 {
            continue;
        }
        let holders = scores
            .iter()
            .filter(|(_, score)| key(score) == best)
            .count();
        let bonus = match (holders, beating) {
            (1, false) => 3,
            (_, false) => 1,
            (1, true) => -3,
            (_, true) => -1,
        };
        for (standing, (_, score)) in players.iter_mut().zip(&scores) {
            if key(score) == best {
                standing.titles.push((achievement, bonus));
                standing.total += bonus;
            }
        }
    }
    // Spec #193 (MKUE p. 19, *Scoring*) : Le Conquérant de cités, +5 au seul qui a le plus de
    // points de cités, +2 à chacun des ex æquo ; rien si personne n'en a (D3).
    let city = |standing: &PlayerStanding| standing.score.cities.map_or(0, |c| c.points());
    let best = players.iter().map(city).max().unwrap_or(0);
    if best > 0 {
        let holders = players.iter().filter(|s| city(s) == best).count();
        let bonus = if holders == 1 { 5 } else { 2 };
        for standing in players.iter_mut().filter(|s| city(s) == best) {
            standing.city_title = Some(bonus);
            standing.total += bonus;
        }
    }
    let best = players
        .iter()
        .map(|s| s.score.mine_points())
        .max()
        .unwrap_or(0);
    if best > 0 {
        let holders = players
            .iter()
            .filter(|s| s.score.mine_points() == best)
            .count();
        let bonus = if holders == 1 { 5 } else { 2 };
        for standing in players.iter_mut().filter(|s| s.score.mine_points() == best) {
            standing.total += bonus;
        }
    }
    // Spec #198 : en coopération, un score d'équipe ; tous gagnent ou aucun.
    let team = team_score(state, &scores);
    if let Some(team) = team {
        return Standings {
            winners: if team.success {
                players.iter().map(|standing| standing.player).collect()
            } else {
                Vec::new()
            },
            players,
            all_cities_conquered: None,
            team: Some(team),
        };
    }
    let top = players.iter().map(|standing| standing.total).max();
    let winners = players
        .iter()
        .filter(|standing| Some(standing.total) == top)
        .map(|standing| standing.player)
        .collect();
    Standings {
        players,
        winners,
        all_cities_conquered: state
            .scenario()
            .filter(|scenario| scenario.scoring() == FinalScoring::CompetitiveConquest)
            .and_then(|_| conquest_progress(state))
            .map(|progress| progress.conquered >= progress.cities),
        team: None,
    }
}
