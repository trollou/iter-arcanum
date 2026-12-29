//! Issue #371 : un fichier de séries longues, et son découpage en lots de durées voisines.

use std::path::Path;

use super::ArenaConfig;
use super::args::{self, Command};

/// Au-delà, une plage de graines est une faute de frappe.
const MAX_GAMES: u64 = 1_000_000;

/// Spec #304 : à partir de là, les graines sont celles du réglage (`tune`) ; une mesure n'y touche pas, sans
/// quoi elle confirmerait un réglage sur ses propres parties.
pub const TUNING_SEEDS: u64 = 1_000_000_000;

/// Spec #426 : à partir de là, celles de l'entraînement du juge (`train`) ; `tune` n'y arriverait qu'avec `--seed`
/// 99900.
pub const TRAINING_SEEDS: u64 = 1_000_000_000_000;

/// Une ligne du fichier : une série nommée, et la durée d'une de ses parties (pour équilibrer les lots).
#[derive(Clone, Debug)]
pub struct Series {
    pub name: String,
    pub config: ArenaConfig,
    pub seconds_per_game: u64,
}

/// Lit un fichier de séries : `nom scénario sièges premier..dernier [secondes]`, `#` en commentaire.
/// Les sièges sont ceux de `--seats`, `niveau=fichier.ron` valant aussi `--params`.
pub fn parse(text: &str) -> Result<Vec<Series>, String> {
    let mut series: Vec<Series> = Vec::new();
    for (number, line) in (1..).zip(text.lines().map(str::trim)) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let refused = |error: String| format!("line {number}: {error}");
        let read = one(line).map_err(refused)?;
        // Le bilan réunit les lignes d'un même nom : elles sont du même scénario.
        if series
            .iter()
            .any(|other| other.name == read.name && other.config.scenario != read.config.scenario)
        {
            return Err(refused(format!(
                "series {} already has another scenario",
                read.name
            )));
        }
        series.push(read);
    }
    Ok(series)
}

/// Lit le fichier de séries `file`.
pub fn load(file: &Path) -> Result<Vec<Series>, String> {
    std::fs::read_to_string(file)
        .map_err(|error| error.to_string())
        .and_then(|text| parse(&text))
        .map_err(|error| format!("--series {}: {error}", file.display()))
}

/// Une ligne, lue comme la ligne de commande qu'elle abrège : mêmes refus.
fn one(line: &str) -> Result<Series, String> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let (name, scenario, seats, seeds, seconds) = match fields[..] {
        [name, scenario, seats, seeds] => (name, scenario, seats, seeds, None),
        [name, scenario, seats, seeds, seconds] => (name, scenario, seats, seeds, Some(seconds)),
        _ => {
            return Err("expected: name scenario seats first..last [seconds-per-game]".to_string());
        }
    };
    let (first, last) = seeds
        .split_once("..")
        .and_then(|(first, last)| Some((first.parse::<u64>().ok()?, last.parse::<u64>().ok()?)))
        .filter(|(first, last)| first <= last && last - first < MAX_GAMES)
        .ok_or_else(|| format!("seeds must be first..last: {seeds}"))?;
    if last >= TUNING_SEEDS {
        return Err(format!(
            "seeds from {TUNING_SEEDS} are kept for tuning: {seeds}"
        ));
    }
    let seconds_per_game = match seconds {
        None => 1,
        Some(text) => text
            .parse::<u64>()
            .ok()
            .filter(|&seconds| seconds > 0)
            .ok_or_else(|| format!("seconds-per-game must be a positive integer: {text}"))?,
    };
    let mut argv = vec!["--scenario".to_string(), scenario.to_string()];
    let mut levels = Vec::new();
    for (index, seat) in seats.split(',').enumerate() {
        let (level, file) = seat
            .split_once('=')
            .map_or((seat, None), |(l, f)| (l, Some(f)));
        levels.push(level);
        if let Some(file) = file {
            argv.extend(["--params".to_string(), format!("{}={file}", index + 1)]);
        }
    }
    argv.extend(["--seats".to_string(), levels.join(",")]);
    argv.extend(["--seed".to_string(), first.to_string()]);
    argv.extend(["--games".to_string(), (last - first + 1).to_string()]);
    match args::parse(&argv)? {
        Command::Run { mut configs, .. } if configs.len() == 1 => {
            let mut config = configs.remove(0);
            config.series = Some(name.to_string());
            Ok(Series {
                name: name.to_string(),
                config,
                seconds_per_game,
            })
        }
        _ => Err(format!("unknown scenario for --scenario: {scenario}")),
    }
}

/// Les parties du lot `batch` (compté de 1) sur `batches`, une configuration par partie : les plus
/// longues d'abord, chacune au lot le moins chargé. Le même fichier donne les mêmes lots partout.
pub fn batch(series: &[Series], batch: usize, batches: usize) -> Vec<ArenaConfig> {
    let mut games: Vec<(u64, &Series, u64)> = series
        .iter()
        .flat_map(|one| (0..one.config.games).map(move |game| (one.seconds_per_game, one, game)))
        .collect();
    games.sort_by_key(|&(seconds, ..)| std::cmp::Reverse(seconds));
    let mut loads = vec![0u64; batches.max(1)];
    let mut chosen = Vec::new();
    for (seconds, one, game) in games {
        let (lightest, load) = loads
            .iter_mut()
            .enumerate()
            .min_by_key(|(_, load)| **load)
            // Invariant : il y a au moins un lot.
            .expect("un lot");
        *load = load.saturating_add(seconds);
        if lightest + 1 == batch {
            chosen.push(ArenaConfig {
                games: 1,
                seed: one.config.seed.wrapping_add(game),
                ..one.config.clone()
            });
        }
    }
    chosen
}
