//! MAQUETTE #102, jamais fusionnée : textes en dur, pas d'i18n.

use arcanum_core::{GameContent, LevelReward, PlayerView};

fn shown_level(view: &PlayerView) -> u8 {
    view.pending_level.unwrap_or(view.level)
}

pub(super) fn progress(view: &PlayerView) -> u16 {
    let track = GameContent::embedded().fame_track();
    let level = shown_level(view);
    let from = track.definition(level).fame;
    match track.next_threshold(level) {
        Some(to) => (view.fame.saturating_sub(from) * 1000 / (to - from)).min(1000) as u16,
        None => 1000,
    }
}

fn gain(level: u8) -> String {
    let track = GameContent::embedded().fame_track();
    let now = track.definition(level);
    let before = track.definition(level - 1).token;
    match now.reward {
        LevelReward::SkillAndAdvancedAction => "une compétence et une action avancée".into(),
        _ => {
            let mut parts = Vec::new();
            if now.token.armor > before.armor {
                parts.push(format!("Armure {}", now.token.armor));
            }
            if now.token.hand_limit > before.hand_limit {
                parts.push(format!("limite de main {}", now.token.hand_limit));
            }
            parts.push("un jeton de commandement de plus".into());
            parts.join(", ")
        }
    }
}

pub(super) fn next_reward(view: &PlayerView) -> Option<String> {
    let next = shown_level(view) + 1;
    (next <= 10).then(|| format!("Niveau {next} : {}", gain(next)))
}

pub(super) fn table(view: &PlayerView) -> Vec<(String, bool)> {
    let track = GameContent::embedded().fame_track();
    (2..=10)
        .map(|level| {
            (
                format!(
                    "Niveau {level} ({} Gloire) : {}",
                    track.definition(level).fame,
                    gain(level)
                ),
                level == shown_level(view),
            )
        })
        .collect()
}
