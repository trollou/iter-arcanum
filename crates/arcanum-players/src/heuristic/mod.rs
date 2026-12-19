//! Spec #201 : le joueur heuristique des niveaux Facile et Normal. Il ne lit que sa vue et le
//! simulateur scellé (ADR 0011), jamais l'état de la partie.

mod params;

pub use params::{
    AiParams, AiParamsError, CardValues, EnemyValue, FrontierParams, NoteParams, PlannerParams,
    RuleParams,
};
