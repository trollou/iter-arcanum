use rand_chacha::ChaCha8Rng;

use thiserror::Error;

use crate::{DummyHeroChoice, GameRngs, Hero, PlayerId, Scenario};

/// Générateur du moteur : ChaCha8, même suite d'une plateforme à l'autre.
pub type GameRng = ChaCha8Rng;

/// Ce qui suffit à créer une partie (spec 012) : scénario, héros, graine.
/// Le deck vient du héros (spec 013). Les variantes y auront leur place quand la première existera.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameConfig {
    pub seed: u64,
    /// La valeur entière du scénario : une sauvegarde rejoue la même mise en place
    /// même si sa définition change plus tard.
    pub scenario: Scenario,
    /// Spec #191 (D1) : les héros des joueurs, dans l'ordre du choix ; le joueur d'indice i est
    /// `PlayerId(i)`. Le héros du joueur fantôme reste à part : ce n'est pas un joueur.
    pub heroes: Vec<Hero>,
    /// Le héros du joueur fantôme, s'il y en a un (spec 061, Q2) ; absent d'une sauvegarde
    /// d'avant : au hasard.
    #[serde(default)]
    pub dummy_hero: DummyHeroChoice,
    /// Spec #192 (D2) : les noms des joueurs, dans l'ordre de `heroes` ; un nom vide ou absent
    /// s'affiche « Joueur n ». Les noms n'entrent dans aucun tirage (C2).
    #[serde(default)]
    pub player_names: Vec<String>,
}

/// Le plus de joueurs d'une partie (MKUE p. 3, jeu de base).
pub const MAX_PLAYERS: usize = 4;

/// Refus d'une configuration incohérente (spec 061, L10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("le joueur fantôme ne peut pas prendre le héros du joueur")]
    DummyHeroIsPlayerHero,
    /// Spec #191 (L1) : de 1 à 4 héros.
    #[error("une partie se joue de 1 à 4 joueurs")]
    PlayerCount,
    #[error("un héros ne peut être pris que par un seul joueur")]
    DuplicateHero,
    #[error("pas de joueur fantôme à plusieurs")]
    DummyWithSeveralPlayers,
    /// Conquête en solitaire et bac à sable (D4) restent à un joueur.
    #[error("ce scénario se joue seul")]
    SoloScenario,
    /// Spec #193 (L1) : Conquête éclair et Conquête totale se jouent de 2 à 4.
    #[error("ce scénario se joue de 2 à 4 joueurs")]
    NeedsSeveralPlayers,
    /// Spec #198 (L1) : les coopérations se jouent à 2 ou 3 (MKUE p. 20 ; D1).
    #[error("ce scénario se joue à 2 ou 3 joueurs")]
    CooperativePlayerCount,
}

impl GameConfig {
    /// La configuration d'une partie à un joueur (spec #191, D1).
    pub fn solo(seed: u64, scenario: Scenario, hero: Hero) -> Self {
        GameConfig {
            seed,
            scenario,
            heroes: vec![hero],
            dummy_hero: DummyHeroChoice::default(),
            player_names: Vec::new(),
        }
    }

    /// Les générateurs de la partie, un par usage, dérivés de la graine (spec 038).
    pub fn rngs(&self) -> GameRngs {
        GameRngs::new(self.seed)
    }

    /// Le héros du joueur `player`, s'il existe.
    pub fn hero(&self, player: PlayerId) -> Option<Hero> {
        self.heroes.get(usize::from(player.0)).copied()
    }

    /// Vérifie la configuration avant de créer la partie (spec 061, L10).
    pub fn validate(&self) -> Result<(), ConfigError> {
        // Spec #191 (L1) : de 1 à 4 joueurs, chacun son héros.
        if !(1..=MAX_PLAYERS).contains(&self.heroes.len()) {
            return Err(ConfigError::PlayerCount);
        }
        if self
            .heroes
            .iter()
            .enumerate()
            .any(|(i, hero)| self.heroes[..i].contains(hero))
        {
            return Err(ConfigError::DuplicateHero);
        }
        if matches!(self.dummy_hero, DummyHeroChoice::Hero(h) if self.heroes.contains(&h)) {
            return Err(ConfigError::DummyHeroIsPlayerHero);
        }
        // Spec #198 (L1) : les coopérations à 2 ou 3 seulement.
        if self.scenario.players() == crate::PlayerCount::Cooperative
            && !(2..=3).contains(&self.heroes.len())
        {
            return Err(ConfigError::CooperativePlayerCount);
        }
        if self.heroes.len() == 1 && !self.scenario.players().allows_solo() {
            return Err(ConfigError::NeedsSeveralPlayers);
        }
        if self.heroes.len() > 1 {
            // Spec #198 (D5) : un héros choisi pour le fantôme, s'il y en a un à plusieurs.
            let dummy = self.scenario.for_players(self.heroes.len()).dummy();
            if self.dummy_hero != DummyHeroChoice::Random && dummy == crate::DummyRule::None {
                return Err(ConfigError::DummyWithSeveralPlayers);
            }
            if !self.scenario.players().allows_several() {
                return Err(ConfigError::SoloScenario);
            }
        }
        Ok(())
    }
}
