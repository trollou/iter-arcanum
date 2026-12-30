//! Essai de faisabilité de la spec #472 : le script de la spec #156 rejoué avec un joueur fantôme.
//! `cargo test -p arcanum-ui --test essai_472 -- --nocapture`
use arcanum_core::*;
use arcanum_ui::{Command, GameSession, StepKind, tutorial_config};

#[test]
fn essai() {
    for dummy in [Hero::Arythea, Hero::Goldyx, Hero::Norowas] {
        let mut config = tutorial_config();

        config.dummy_hero = DummyHeroChoice::Hero(dummy);
        let mut s = GameSession::new(config).with_tutorial();
        s.run_frame();
        println!("\n===== {dummy:?}");
        let mut turn = 0;
        for _ in 0..200 {
            let Some(step) = s.tutorial() else { break };
            let v = s.view();
            if v.turn != turn || step.id == "s2_16" {
                turn = v.turn;
                println!(
                    "{} tour {} main {:?}\n  source {:?}\n  fantôme {:?}",
                    step.id, v.turn, v.hand, v.source, v.dummy
                );
            }
            match step.kind {
                StepKind::Next | StepKind::Finish => s.command(Command::TutorialNext),
                StepKind::Action { .. } => {
                    let legal = s.legal_actions();
                    if legal.is_empty() {
                        println!("BLOQUÉ {}", step.id);
                        break;
                    }
                    if step.id == "s2_16" {
                        println!("  {legal:?}");
                    }
                    let i = legal
                        .iter()
                        .position(|a| matches!(a, Action::FollowRoute { .. }))
                        .unwrap_or(0);
                    s.command(Command::Play(i));
                    s.run_frame();
                }
            }
        }
        // Après E1 : on ferme les explications et on finit les tours sans rien jouer.
        for _ in 0..40 {
            while let Some(id) = s.explanation() {
                println!("  explication {id}");
                s.command(Command::TutorialNext);
            }
            let legal = s.legal_actions();
            let v = s.view();
            println!(
                "après : tour {} manche {} deck {} main {} annonce {} fantôme deck {:?}",
                v.turn,
                v.round,
                v.deck_size,
                v.hand.len(),
                legal.contains(&Action::AnnounceEndOfRound),
                v.dummy.as_ref().map(|d| d.deck_size)
            );
            if v.round > 1 {
                break;
            }
            let Some(i) = legal
                .iter()
                .position(|a| matches!(a, Action::EndTurn { discard, .. } if discard.len()==1))
                .or_else(|| {
                    legal
                        .iter()
                        .position(|a| matches!(a, Action::EndTurn { .. }))
                })
            else {
                println!("  {:?}", legal.iter().take(6).collect::<Vec<_>>());
                break;
            };
            s.command(Command::Play(i));
            s.run_frame();
        }
    }
}
