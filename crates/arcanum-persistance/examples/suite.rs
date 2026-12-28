//! Essai (#426) : l'ordinateur finit une partie de référence depuis le début d'un tour du joueur 0.
//! `suite PARTIE RECHERCHE.ron TOUR CHANCE...` ; un autre hasard à chaque chance. Une ligne par partie finie.
use arcanum_core::*;
use arcanum_players::search::SearchParams;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let game = arcanum_persistance::load(std::path::Path::new(&args[1])).unwrap();
    let params = SearchParams::load(std::path::Path::new(&args[2])).unwrap();
    let starts: Vec<u64> = game
        .events
        .iter()
        .filter(|e| matches!(&e.event, Event::TurnStarted { player, .. } if player.0 == 0))
        .map(|e| e.decision)
        .collect();
    let decision = starts[args[3].parse::<usize>().unwrap()];
    for luck in args[4..].iter().map(|arg| arg.parse::<u64>().unwrap()) {
        let mut cut = game.clone();
        cut.events.retain(|e| e.decision <= decision);
        for position in cut.rng_positions.values_mut() {
            *position += 1000 * u128::from(luck);
        }
        let seat = AiSeat {
            level: AiLevel::Hard,
            seed: 7 + luck,
        };
        let player = arcanum_players::search_player(&seat, 0, params.clone(), 1);
        let mut runner = cut.resume(vec![player as Box<dyn Player>]).unwrap();
        let round = runner.state().round();
        while !matches!(runner.step(), Ok(StepOutcome::Finished) | Err(_)) {}
        let score = final_score(runner.state(), PlayerId::SOLO);
        let taken = runner
            .log()
            .entries()
            .iter()
            .filter(|e| matches!(e.event, Event::CityConquered { .. }))
            .count();
        let name = args[1].rsplit('/').next().unwrap();
        println!(
            "{name} M{round} chance {luck} score {} cités {taken}",
            score.total()
        );
    }
}
