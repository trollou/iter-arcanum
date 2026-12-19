//! Spec #201 : le joueur heuristique des niveaux Facile et Normal (paramètres, niveaux).

use arcanum_core::AiLevel;
use arcanum_players::heuristic::{AiParams, AiParamsError};

fn normal() -> AiParams {
    AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal")
}

// C11 — Les paramètres embarqués se lisent et passent la validation.
#[test]
fn embedded_params_are_valid() {
    let easy = AiParams::embedded(AiLevel::Easy).expect("paramètres de Facile");
    assert_eq!(easy.planner.horizon, Some(1));
    assert!(easy.planner.noise > 0.0);
    let normal = normal();
    assert_eq!(normal.planner.horizon, None);
    assert!(normal.planner.beam_width >= 2);
    assert_eq!(normal.planner.noise, 0.0);
    assert_eq!(easy.validate(), Ok(()));
    assert_eq!(normal.validate(), Ok(()));
    assert!(AiParams::embedded(AiLevel::Random).is_none());
}

// C12 — Chaque règle de cohérence refuse sa valeur fautive.
#[test]
fn invalid_params_are_refused() {
    let refused = |change: fn(&mut AiParams)| {
        let mut params = normal();
        change(&mut params);
        params.validate()
    };
    assert_eq!(
        refused(|p| p.planner.beam_width = 0),
        Err(AiParamsError::BeamWidth)
    );
    assert_eq!(
        refused(|p| p.planner.max_nodes = 0),
        Err(AiParamsError::MaxNodes)
    );
    assert_eq!(
        refused(|p| p.planner.horizon = Some(0)),
        Err(AiParamsError::Horizon)
    );
    assert_eq!(
        refused(|p| p.planner.noise = -1.0),
        Err(AiParamsError::Noise(-1.0))
    );
    assert!(matches!(
        refused(|p| p.note.cities = f64::NAN),
        Err(AiParamsError::NotFinite(field)) if field.contains("cities")
    ));
    assert!(matches!(
        refused(|p| {
            p.frontier.enemies.insert(
                arcanum_core::EnemyColor::Red,
                arcanum_players::heuristic::EnemyValue {
                    base: f64::INFINITY,
                    per_level: 0.0,
                },
            );
        }),
        Err(AiParamsError::NotFinite(_))
    ));
    // Le texte : RON mal formé, puis fichier illisible.
    assert!(matches!(
        AiParams::from_ron("(planner: ("),
        Err(AiParamsError::Ron(_))
    ));
    assert!(matches!(
        AiParams::load(std::path::Path::new("/nulle/part/parametres.ron")),
        Err(AiParamsError::Read(_))
    ));
    // La validation passe aussi par la lecture.
    let text = ron::to_string(&{
        let mut params = normal();
        params.planner.beam_width = 0;
        params
    })
    .expect("écriture RON");
    assert_eq!(AiParams::from_ron(&text), Err(AiParamsError::BeamWidth));
}
