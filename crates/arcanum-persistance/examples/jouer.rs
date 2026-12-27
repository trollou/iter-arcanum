//! Jouer en texte : `jouer FICHIER nouvelle HEROS GRAINE` puis `jouer FICHIER commande commande…`
use arcanum_core::*;
use serde_json::Value;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

struct Texte(Rc<Cell<Option<usize>>>);
impl Player for Texte {
    fn request(&mut self, _: &PlayerView, _: &[Action]) {}
    fn poll(&mut self) -> Option<usize> {
        self.0.take()
    }
}

fn mini(v: &Value) -> String {
    match v {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "yes".into(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => {
            let t: Vec<String> = a.iter().map(mini).filter(|s| !s.is_empty()).collect();
            if t.is_empty() {
                String::new()
            } else {
                format!("[{}]", t.join(","))
            }
        }
        Value::Object(o) => {
            // Un identifiant de carte, d'unité ou de jeton : son seul nom.
            if o.len() == 2 && o.contains_key("copy") {
                return o
                    .iter()
                    .find(|(k, _)| *k != "copy")
                    .map(|(_, v)| mini(v))
                    .unwrap_or_default();
            }
            if o.len() == 2 && o.contains_key("q") && o.contains_key("r") {
                return format!("{},{}", o["q"], o["r"]);
            }
            if o.len() == 1 {
                let (k, v) = o.iter().next().unwrap();
                let t = mini(v);
                if [
                    "Basic",
                    "Advanced",
                    "Spell",
                    "Artifact",
                    "BasicAction",
                    "AdvancedAction",
                ]
                .contains(&k.as_str())
                    && v.is_string()
                {
                    return t;
                }
                return if t.is_empty() {
                    k.clone()
                } else {
                    format!("{k}({t})")
                };
            }
            o.iter()
                .map(|(k, v)| (k, mini(v)))
                .filter(|(_, t)| !t.is_empty())
                .map(|(k, t)| format!("{k}={t}"))
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}
fn m<T: serde::Serialize>(t: &T) -> String {
    mini(&serde_json::to_value(t).unwrap())
}
fn texte(a: &Action) -> String {
    match a {
        Action::PlayCard { card, play } => {
            let c = m(card);
            match play {
                CardPlay::Sideways(s) => format!("{c} side {}", m(s)),
                p => format!("{c} {}", m(p).replace("option=", "o").replace("mana=", "")),
            }
        }
        Action::MoveHero { to } => format!("move {}", m(to)),
        Action::FollowRoute { to } => format!("route {}", m(to)),
        Action::EndTurn {
            discard,
            reclaim,
            glade,
            steady_tempo,
        } => {
            let mut d: Vec<String> = discard.iter().map(m).collect();
            d.sort();
            format!(
                "end[{}]{}{}{}",
                d.join(","),
                if reclaim.is_some() { " reclaim" } else { "" },
                glade
                    .map(|g| format!(" glade={}", m(&g)))
                    .unwrap_or_default(),
                if *steady_tempo { " tempo" } else { "" }
            )
        }
        a => m(a),
    }
}
fn ennemi(t: &EnemyToken) -> String {
    let d = t.enemy().definition();
    let mut s = format!("{:?}[A{} {:?}", t.enemy(), d.armor, d.attack);
    for x in &d.abilities {
        s += &format!(" {x:?}");
    }
    for x in &d.resistances {
        s += &format!(" res{x:?}");
    }
    s + &format!(" G{}]", d.fame)
}
fn voir_carte(v: &PlayerView) {
    let mut cases: Vec<(Hex, SpaceContent)> = v
        .map
        .tiles()
        .flat_map(|(p, _)| p.hexes())
        .filter_map(|h| v.map.space(h).map(|s| (h, s)))
        .collect();
    cases.sort_by_key(|(h, _)| (h.r, h.q));
    let min = cases.iter().map(|(h, _)| 2 * h.q + h.r).min().unwrap_or(0);
    let mut ligne = i32::MIN;
    let mut s = String::new();
    let mut larg = 0usize;
    for (h, c) in cases {
        if i32::from(h.r as i16) != ligne {
            ligne = h.r;
            s += "\n";
            larg = 0;
        }
        let col = usize::try_from((2 * h.q + h.r - min) * 7).unwrap();
        s += &" ".repeat(col.saturating_sub(larg));
        larg = larg.max(col);
        let t = match format!("{:?}", c.terrain).as_str() {
            "Plains" => "pl".into(),
            "Hills" => "hi".into(),
            "Forest" => "FO".into(),
            "Wasteland" => "wa".into(),
            "Desert" => "de".into(),
            "Swamp" => "sw".into(),
            "Lake" => "~~".into(),
            "Mountain" => "^^".into(),
            "Sea" => "==".to_string(),
            o => o.to_string(),
        };
        let mut e = match c.feature {
            Some(Feature::Site(x)) => format!("{x:?}")
                .replace("MagicalGlade", "Glade")
                .replace("MageTower", "Tower")
                .replace("SpawningGrounds", "Spawn")
                .replace("MonsterDen", "Den")
                .replace("Monastery", "Monast"),
            _ => String::new(),
        };
        e.truncate(6);
        if v.shields.contains_key(&h) {
            e += "*";
        }
        if v.enemy_tokens.contains_key(&h) || v.face_down_defenders.contains_key(&h) {
            e += "!";
        }
        if v.figure == Some(h) {
            e = format!("@{e}");
        }
        let cell = format!("{},{}{}{}", h.q, h.r, t, e);
        larg += cell.chars().count();
        s += &cell;
    }
    println!("CARTE (q,r terrain site ; * conquis, ! ennemi, @ moi){s}");
    for (h, l) in &v.enemy_tokens {
        println!(
            "  {},{} {}",
            h.q,
            h.r,
            l.iter().map(ennemi).collect::<Vec<_>>().join(" + ")
        );
    }
    for (h, l) in &v.face_down_defenders {
        println!("  {},{} caché {l:?}", h.q, h.r);
    }
    for (h, l) in &v.ruins {
        println!(
            "  {},{} ruine {}",
            h.q,
            h.r,
            l.as_ref().map(m).unwrap_or("cachée".into())
        );
    }
    for (h, l) in &v.cities {
        println!("  {},{} cité {}", h.q, h.r, m(l));
    }
}
fn noms(c: &[CardId]) -> String {
    let mut n: Vec<String> = c.iter().map(m).collect();
    n.sort();
    n.join(", ")
}
fn etat(v: &PlayerView, large: bool) {
    println!(
        "== M{} T{} {} | score {} gloire {} (niv {} ; suivant {:?}) arm {} main {} cmd {} réput {} ({:?}) | cristaux {} | Source {} (pris {:?}/{}) | tuiles {}+{} | fantôme {}",
        v.round,
        v.turn,
        m(&v.time_of_day),
        v.provisional_score.total(),
        v.fame,
        v.level,
        v.next_level_fame,
        v.armor,
        v.hand_limit,
        v.command_tokens,
        v.reputation.value(),
        v.reputation_bonus,
        m(&v.inventory),
        v.source
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{i}:{}", m(c)))
            .collect::<Vec<_>>()
            .join(" "),
        v.dice_taken,
        v.dice_limit,
        v.tile_deck.countryside,
        v.tile_deck.core,
        v.dummy
            .as_ref()
            .map(|d| format!(
                "deck {}{}",
                d.deck_size,
                if d.announced { " ANNONCÉ" } else { "" }
            ))
            .unwrap_or_default()
    );
    println!(
        "MAIN {} | dépl {} infl {} soin {} jetons {} | joué {}",
        noms(&v.hand),
        v.move_points,
        v.influence_points,
        v.healing_points,
        m(&v.mana_tokens),
        noms(&v.play_area.iter().map(|c| c.card).collect::<Vec<_>>())
    );
    println!(
        "DECK({}) {} | DÉFAUSSE {} | tactique {}",
        v.deck_size,
        noms(&v.deck_cards),
        noms(&v.discard),
        v.tactic.as_ref().map(m).unwrap_or_default()
    );
    if !v.units.is_empty() {
        println!(
            "UNITÉS {}",
            v.units
                .iter()
                .map(|u| format!(
                    "{:?}{}{}{}",
                    u.card.unit,
                    if u.ready { "" } else { "(épuisée)" },
                    "*".repeat(u.wounds.into()),
                    u.banner.map(|b| format!("+{}", m(&b))).unwrap_or_default()
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if !v.skills.is_empty() {
        println!(
            "COMP {}",
            v.skills.iter().map(m).collect::<Vec<_>>().join(" ; ")
        );
    }
    if let Some(c) = &v.combat {
        println!(
            "COMBAT phase {:?} en cours {}",
            c.phase,
            c.in_progress.as_ref().map(m).unwrap_or_default()
        );
        for e in &c.enemies {
            println!(
                "  {}{}{}{}{}",
                ennemi(&e.token),
                if e.defeated { " VAINCU" } else { "" },
                if e.blocked { " paré" } else { "" },
                if e.site_fortified {
                    " fortifié-site"
                } else {
                    ""
                },
                e.summoned
                    .as_ref()
                    .map(|s| format!(" invoque {}", ennemi(s)))
                    .unwrap_or_default()
            );
        }
        if let Some(a) = &c.assigning {
            println!("  dégâts à assigner {}", m(a));
        }
    }
    if large {
        for (o, c) in &v.offers {
            println!(
                "OFFRE {o:?}: {}",
                c.iter().map(m).collect::<Vec<_>>().join(", ")
            );
        }
        println!(
            "offre commune comp {} | tactiques {}",
            m(&v.common_skills),
            m(&v.tactic_choice)
        );
        voir_carte(v);
    }
}
fn actions(legal: &[Action], v: &PlayerView, filtre: Option<&str>) {
    // Un groupe par début de texte, pour tenir en peu de lignes.
    let g = arcanum_players::grouping::group_actions(v, legal);
    let mut par: Vec<(String, Vec<String>)> = Vec::new();
    for x in &g {
        let t = texte(&legal[x.representative]);
        if let Some(f) = filtre
            && !t.to_lowercase().contains(&f.to_lowercase())
        {
            continue;
        }
        let (a, b) = t.split_once(' ').unwrap_or((&t, ""));
        match par.iter_mut().find(|(k, _)| k == a) {
            Some((_, l)) => {
                if !l.contains(&b.to_string()) {
                    l.push(b.into())
                }
            }
            None => par.push((a.into(), vec![b.into()])),
        }
    }
    println!("ACTIONS");
    for (k, l) in par {
        let n = l.len();
        let max = if filtre.is_some() { 200 } else { 14 };
        println!(
            "  {k} {}{}",
            l.into_iter().take(max).collect::<Vec<_>>().join(" | "),
            if n > max {
                format!(" … ({n})")
            } else {
                String::new()
            }
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let chemin = Path::new(&args[0]);
    let choix = Rc::new(Cell::new(None));
    let siege: Vec<Box<dyn Player>> = vec![Box::new(Texte(choix.clone()))];
    let moi = PlayerId(0);
    let nouvelle = args.get(1).is_some_and(|a| a == "nouvelle");
    let mut r = if nouvelle {
        assert!(!chemin.exists(), "la partie existe déjà");
        let hero = Hero::ALL
            .into_iter()
            .find(|h| format!("{h:?}").eq_ignore_ascii_case(&args[2]))
            .unwrap();
        GameRunner::new(
            GameConfig::solo(args[3].parse().unwrap(), Scenario::solo_conquest(), hero),
            siege,
        )
    } else {
        arcanum_persistance::load(chemin)
            .unwrap()
            .resume(siege)
            .unwrap()
    };
    let mut large = nouvelle;
    let mut liste = true;
    for c in args.iter().skip(if nouvelle { 4 } else { 1 }) {
        let avant = r.log().entries().len();
        if c == "undo" {
            println!("> undo {:?}", r.undo());
            continue;
        }
        if c == "carte" {
            large = true;
            continue;
        }
        if c == "muet" {
            liste = false;
            continue;
        }
        let v = view(r.state(), moi);
        let legal = legal_actions(r.state(), moi);
        if let Some(f) = c.strip_prefix('?') {
            actions(&legal, &v, Some(f));
            liste = false;
            continue;
        }
        let groupes = arcanum_players::grouping::group_actions(&v, &legal);
        let cherche = c.to_lowercase();
        let index = if c == "end" {
            groupes
                .iter()
                .map(|g| g.representative)
                .find(|&i| matches!(legal[i], Action::EndTurn { .. }))
        } else {
            let t: Vec<String> = legal.iter().map(|a| texte(a).to_lowercase()).collect();
            let exact = t.iter().position(|x| *x == cherche);
            exact.or_else(|| {
                // Tous les mots de la commande, dans n'importe quel ordre.
                let mots: Vec<&str> = cherche.split(' ').collect();
                let mut ok: Vec<usize> = (0..t.len())
                    .filter(|&i| mots.iter().all(|w| t[i].contains(w)))
                    .collect();
                if ok.iter().any(|&i| t[i].starts_with(mots[0])) {
                    ok.retain(|&i| t[i].starts_with(mots[0]));
                }
                ok.dedup_by_key(|&mut i| t[i].clone());
                let gr: Vec<usize> = groupes
                    .iter()
                    .filter(|g| g.members.iter().any(|x| ok.contains(x)))
                    .map(|g| g.representative)
                    .collect();
                if gr.len() == 1 {
                    return Some(gr[0]);
                }
                if ok.len() == 1 {
                    return Some(ok[0]);
                }
                println!(
                    "!! « {c} » : {} actions {:?}",
                    ok.len(),
                    ok.iter().take(12).map(|&i| &t[i]).collect::<Vec<_>>()
                );
                None
            })
        };
        let Some(i) = index else {
            println!("!! arrêt à « {c} »");
            break;
        };
        println!("> {}", texte(&legal[i]));
        choix.set(Some(i));
        if let Err(e) = r.step() {
            println!("!! {e}");
            break;
        }
        for e in r.log().filtered_for(moi).iter().skip(avant) {
            let t = format!("{e:?}")
                .replace("player: moi, ", "")
                .replace("player: PlayerId(0), ", "")
                .replace("PlayerId(0)", "moi")
                .replace("CardId { card: ", "")
                .replace("EnemyToken { enemy: ", "")
                .replace("Hex { ", "{");
            if [
                "CardPlayed",
                "HeroMoved",
                "MovePoints",
                "DieTaken",
                "StepTaken",
            ]
            .iter()
            .any(|p| t.starts_with(p))
            {
                continue;
            }
            println!("   . {}", t.chars().take(230).collect::<String>());
        }
    }
    let v = view(r.state(), moi);
    etat(&v, large);
    let legal = legal_actions(r.state(), moi);
    if legal.is_empty() {
        println!(
            "FIN {}",
            v.final_score
                .as_ref()
                .map(|s| format!("{} {}", s.total(), m(s)))
                .unwrap_or_default()
        );
    } else if liste {
        actions(&legal, &v, None);
    }
    let jeu = arcanum_persistance::SaveGame::from_runner(&r, "2026-12-27T21:00:00Z").unwrap();
    std::fs::write(chemin, serde_json::to_string(&jeu).unwrap()).unwrap();
}
