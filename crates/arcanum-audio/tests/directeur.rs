//! Spec 081 : le directeur audio, musique et ambiance selon la situation (C1 à C5, C27, L4).
//! Aucune règle du livret : la mise en son seulement.

use std::time::Duration;

use arcanum_audio::{
    Ambience, AudioCommand, AudioDirector, Battle, Fade, Landscape, Music, Outcome, SoundCategory,
    SoundSituation,
};
use arcanum_core::TimeOfDay::{Day, Night};

const STEP: Duration = Duration::from_millis(150);

fn director() -> AudioDirector {
    AudioDirector::new(STEP)
}

fn music(music: Option<Music>, fade: Fade) -> AudioCommand {
    AudioCommand::Music { music, fade }
}

fn ambience(ambience: Option<Ambience>, fade: Fade) -> AudioCommand {
    AudioCommand::Ambience { ambience, fade }
}

/// Le directeur déjà passé par ces situations, ordres oubliés.
fn director_after(situations: &[SoundSituation]) -> AudioDirector {
    let mut director = director();
    for situation in situations {
        director.update(*situation, &[]);
    }
    director
}

#[test]
fn title_starts_title_music() {
    // C1 : départ doux, aucune ambiance sur l'écran de lancement.
    let commands = director().update(SoundSituation::Title, &[]);
    assert_eq!(
        commands,
        vec![music(Some(Music::Title), Fade::millis(0, 1000))]
    );
}

#[test]
fn exploration_by_day_crossfades_once() {
    // C2
    let mut director = director_after(&[SoundSituation::Title]);
    let fade = Fade::millis(1500, 1500);
    assert_eq!(
        director.update(SoundSituation::Exploration(Day, Some(Landscape::Open)), &[]),
        vec![
            music(Some(Music::Day), fade),
            ambience(Some(Ambience::Day), fade)
        ]
    );
    assert_eq!(
        director.update(SoundSituation::Exploration(Day, Some(Landscape::Open)), &[]),
        vec![]
    );
}

#[test]
fn combat_switches_music_and_back() {
    // C3 : entrée en combat franche, ambiance inchangée (Q5) ; retour au calme lent.
    let mut director = director_after(&[
        SoundSituation::Title,
        SoundSituation::Exploration(Day, Some(Landscape::Open)),
    ]);
    assert_eq!(
        director.update(
            SoundSituation::Combat(Day, Some(Landscape::Open), Battle::Field),
            &[]
        ),
        vec![music(Some(Music::Combat), Fade::millis(500, 0))]
    );
    assert_eq!(
        director.update(SoundSituation::Exploration(Day, Some(Landscape::Open)), &[]),
        vec![music(Some(Music::Day), Fade::millis(2000, 3000))]
    );
}

#[test]
fn nightfall_switches_music_and_ambience() {
    // C4
    let mut director = director_after(&[
        SoundSituation::Title,
        SoundSituation::Exploration(Day, Some(Landscape::Open)),
    ]);
    let fade = Fade::millis(4000, 4000);
    assert_eq!(
        director.update(
            SoundSituation::Exploration(Night, Some(Landscape::Open)),
            &[]
        ),
        vec![
            music(Some(Music::Night), fade),
            ambience(Some(Ambience::Night), fade)
        ]
    );
}

#[test]
fn game_over_fades_music_out() {
    // C5 : la musique s'efface, l'ambiance de nuit reste.
    let mut director = director_after(&[
        SoundSituation::Title,
        SoundSituation::Exploration(Night, Some(Landscape::Open)),
    ]);
    assert_eq!(
        director.update(SoundSituation::GameOver(Night, Outcome::Defeat), &[]),
        vec![music(None, Fade::millis(3000, 0))]
    );
}

#[test]
fn unlisted_transition_uses_fallback_fade() {
    // C27 : de combat à l'écran de lancement, valeur de repli ; l'ambiance s'arrête aussi.
    let mut director = director_after(&[
        SoundSituation::Title,
        SoundSituation::Exploration(Day, Some(Landscape::Open)),
        SoundSituation::Combat(Day, Some(Landscape::Open), Battle::Field),
    ]);
    let fade = Fade::millis(1000, 1000);
    assert_eq!(
        director.update(SoundSituation::Title, &[]),
        vec![music(Some(Music::Title), fade), ambience(None, fade)]
    );
}

#[test]
fn zero_master_volume_keeps_directing() {
    // L4 : le volume passe au lecteur, le directeur suit toujours la situation.
    let mut director = director_after(&[SoundSituation::Title]);
    assert_eq!(
        director.set_volume(SoundCategory::Master, 0),
        vec![AudioCommand::Volume {
            category: SoundCategory::Master,
            volume: 0
        }]
    );
    let commands = director.update(SoundSituation::Exploration(Day, Some(Landscape::Open)), &[]);
    assert!(commands.contains(&music(Some(Music::Day), Fade::millis(1500, 1500))));
}

// --- Spec #17 : ambiance selon le terrain, musique de cité (C12 à C16) ---

fn exploring(time: arcanum_core::TimeOfDay, landscape: Landscape) -> SoundSituation {
    SoundSituation::Exploration(time, Some(landscape))
}

#[test]
fn terrains_group_into_landscapes() {
    // Spec #17, Q1 : plaines et collines, forêt, marais, désert et désolation ; lac, montagne
    // et mer ne portent le héros qu'en vol.
    use arcanum_core::Terrain::*;
    let cases = [
        (Plains, Some(Landscape::Open)),
        (Hills, Some(Landscape::Open)),
        (Forest, Some(Landscape::Forest)),
        (Swamp, Some(Landscape::Swamp)),
        (Desert, Some(Landscape::Arid)),
        (Wasteland, Some(Landscape::Arid)),
        (Lake, None),
        (Mountain, None),
        (Sea, None),
    ];
    for (terrain, expected) in cases {
        assert_eq!(Landscape::of(terrain), expected, "{terrain:?}");
    }
}

#[test]
fn forest_ambience_by_day() {
    // Spec #17, C12 : de jour, l'ambiance du paysage ; la musique du jour ne change pas.
    let commands =
        director_after(&[SoundSituation::Title]).update(exploring(Day, Landscape::Forest), &[]);
    let fade = Fade::millis(1500, 1500);
    assert_eq!(
        commands,
        vec![
            music(Some(Music::Day), fade),
            ambience(Some(Ambience::Forest), fade)
        ]
    );
    for (landscape, expected) in [
        (Landscape::Open, Ambience::Day),
        (Landscape::Swamp, Ambience::Swamp),
        (Landscape::Arid, Ambience::Arid),
    ] {
        assert_eq!(
            exploring(Day, landscape).ambience(None),
            Some(expected),
            "{landscape:?}"
        );
    }
}

#[test]
fn night_has_one_ambience() {
    // Spec #17, C13 (Q1) : une seule ambiance de nuit, quel que soit le terrain.
    assert_eq!(
        exploring(Night, Landscape::Forest).ambience(Some(Ambience::Forest)),
        Some(Ambience::Night)
    );
}

#[test]
fn terrain_change_switches_ambience_only() {
    // Spec #17, C14 : un seul ordre d'ambiance, fondu de 2 s, aucun ordre de musique.
    let mut director = director_after(&[SoundSituation::Title, exploring(Day, Landscape::Open)]);
    assert_eq!(
        director.update(exploring(Day, Landscape::Forest), &[]),
        vec![ambience(Some(Ambience::Forest), Fade::millis(2000, 2000))]
    );
}

#[test]
fn flying_over_a_lake_keeps_the_ambience() {
    // Spec #17, Q1 : une case sans paysage garde l'ambiance d'avant.
    let mut director = director_after(&[SoundSituation::Title, exploring(Day, Landscape::Swamp)]);
    assert_eq!(
        director.update(SoundSituation::Exploration(Day, None), &[]),
        vec![]
    );
    // Sans ambiance de terrain avant (la nuit vient de finir), celle des plaines.
    assert_eq!(
        SoundSituation::Exploration(Day, None).ambience(Some(Ambience::Night)),
        Some(Ambience::Day)
    );
}

#[test]
fn field_combat_keeps_combat_music() {
    // Spec #17, C15 : combat hors cité, musique de combat (spec 081), ambiance du moment.
    let mut director = director_after(&[SoundSituation::Title, exploring(Day, Landscape::Forest)]);
    assert_eq!(
        director.update(
            SoundSituation::Combat(Day, Some(Landscape::Forest), Battle::Field),
            &[]
        ),
        vec![music(Some(Music::Combat), Fade::millis(500, 0))]
    );
}

#[test]
fn city_assault_plays_city_music() {
    // Spec #17, C16 (Q8) : une musique pour l'assaut de toute cité.
    let mut director = director_after(&[SoundSituation::Title, exploring(Day, Landscape::Open)]);
    assert_eq!(
        director.update(
            SoundSituation::Combat(Day, Some(Landscape::Open), Battle::CityAssault),
            &[]
        ),
        vec![music(Some(Music::CityCombat), Fade::millis(500, 0))]
    );
}
