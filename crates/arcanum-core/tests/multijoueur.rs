//! Scénarios de la spec #191 : partie de 2 à 4 joueurs humains (Première reconnaissance).

use arcanum_core::{ConfigError, DummyHeroChoice, GameConfig, Hero, Scenario};

use Hero::*;

fn reco(heroes: &[Hero]) -> GameConfig {
    GameConfig {
        heroes: heroes.to_vec(),
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Arythea)
    }
}

// L1 : 0 ou plus de 4 héros, un héros pris deux fois, un joueur fantôme à plusieurs, Conquête en
// solitaire ou bac à sable à plusieurs (D4).
#[test]
fn invalid_multiplayer_configs_refused() {
    assert_eq!(reco(&[]).validate(), Err(ConfigError::PlayerCount));
    let five = GameConfig {
        heroes: vec![Arythea, Tovak, Goldyx, Norowas, Arythea],
        ..reco(&[])
    };
    assert_eq!(five.validate(), Err(ConfigError::PlayerCount));
    assert_eq!(
        reco(&[Arythea, Arythea]).validate(),
        Err(ConfigError::DuplicateHero)
    );
    let dummy = GameConfig {
        dummy_hero: DummyHeroChoice::Hero(Goldyx),
        ..reco(&[Arythea, Tovak])
    };
    assert_eq!(dummy.validate(), Err(ConfigError::DummyWithSeveralPlayers));
    for scenario in [Scenario::solo_conquest(), Scenario::sandbox()] {
        let config = GameConfig {
            scenario,
            ..reco(&[Arythea, Tovak])
        };
        assert_eq!(config.validate(), Err(ConfigError::SoloScenario));
    }
    assert_eq!(reco(&[Arythea, Tovak, Goldyx, Norowas]).validate(), Ok(()));
    assert_eq!(reco(&[Tovak]).validate(), Ok(()));
}
