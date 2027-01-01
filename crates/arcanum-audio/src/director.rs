//! Directeur audio (spec 081) : pur, sans I/O ni Kira. Il reçoit à chaque image la situation et
//! les événements nouveaux, et rend les ordres de son.

use std::collections::BTreeMap;
use std::time::Duration;

use arcanum_core::{CombatPhase, EnemyToken, PlayerEvent, PlayerId};

use crate::cues::{Hearing, cue_of};
use crate::{Ambience, AudioCommand, Cue, Fade, Music, Outcome, SoundCategory, SoundSituation};

/// Effets différents joués au plus par image (C15).
const MAX_CUES_PER_FRAME: usize = 4;

/// Écart entre deux cartes retournées par le joueur fantôme, son et animation (spec #21, C7, C13).
pub const CARD_SLIDE_INTERVAL: Duration = Duration::from_millis(250);

/// Spec #277 (C32) : écart entre deux sons de coup d'une même image (dégâts automatiques).
pub const HIT_INTERVAL: Duration = Duration::from_millis(350);

/// Le son des Blessures après le dernier coup de l'image : le temps que l'ennemi tremble et que
/// les Blessures volent jusqu'à la main (spec #277, C30 et C31).
pub const WOUND_AFTER_HIT: Duration = Duration::from_millis(600);

/// Fondu de sortie d'un échantillon, au lâcher du curseur.
const PREVIEW_FADE_OUT_MS: u64 = 500;

/// Ce que l'échantillon d'un curseur a ajouté à la mise en son.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Preview {
    Music,
    Ambience,
    Cue,
}

/// Bruits de pas par case, un à chaque pied posé (spec #523, D6).
const FOOTSTEPS_PER_HEX: usize = 2;

/// Garde la musique et l'ambiance en cours, et ne rend un ordre que sur un changement.
#[derive(Clone, Debug)]
pub struct AudioDirector {
    step_interval: Duration,
    situation: Option<SoundSituation>,
    music: Option<Music>,
    ambience: Option<Ambience>,
    /// Lectures de chaque effet depuis le lancement, pour tourner entre ses variantes (C16).
    plays: BTreeMap<Cue, usize>,
    preview: Option<Preview>,
    /// Un bouton cliqué depuis la dernière image (spec #17, Q4).
    clicked: bool,
    /// Spec #192 (C22) : le joueur de l'écran, dont les effets sonnent.
    listener: PlayerId,
    /// Issue #209 : l'issue du combat de l'écran, pour le jingle de fin de combat.
    combat: Outcome,
    /// Spec #252 (C33, C34) : plusieurs humains devant l'écran.
    shared: bool,
    /// Spec #277 (C32) : l'ennemi dont les dégâts attendent d'être assignés, lu dans la vue.
    damage_waiting: Option<EnemyToken>,
    /// Spec #277 (C32) : l'ennemi dont le coup a déjà sonné dans cette phase des dégâts.
    struck: Option<EnemyToken>,
}

impl AudioDirector {
    /// `step_interval` : durée d'une case de l'animation du trajet (spec 075), pour espacer les pas.
    pub fn new(step_interval: Duration) -> Self {
        Self {
            step_interval,
            situation: None,
            music: None,
            ambience: None,
            plays: BTreeMap::new(),
            preview: None,
            clicked: false,
            listener: PlayerId::SOLO,
            combat: Outcome::Victory,
            shared: false,
            damage_waiting: None,
            struck: None,
        }
    }

    /// Spec #192 (C22) : le joueur dont l'écran montre la vue ; seuls ses effets sonnent.
    pub fn set_listener(&mut self, player: PlayerId) {
        self.listener = player;
    }

    /// Spec #252 (C34) : plusieurs humains devant l'écran, pour le jingle de fin d'un combat
    /// entre joueurs.
    pub fn set_shared_screen(&mut self, shared: bool) {
        self.shared = shared;
    }

    /// Issue #209 : l'issue du combat de l'écran, lue dans la vue à chaque image : tous les
    /// ennemis vaincus ou non.
    pub fn set_combat_outcome(&mut self, outcome: Outcome) {
        self.combat = outcome;
    }

    /// Spec #277 (C32) : l'ennemi dont les dégâts attendent d'être assignés, lu dans la vue à
    /// chaque image, avant `update`.
    pub fn set_damage_waiting(&mut self, enemy: Option<EnemyToken>) {
        self.damage_waiting = enemy;
    }

    /// Spec #277 (C32) : combien de coups sonnent dans cette image, un par ennemi dont
    /// l'assignation des dégâts commence : à l'entrée dans la phase des dégâts, quand les dégâts
    /// du précédent sont faits (l'ennemi qui attend change), et avant les Blessures de chaque
    /// ennemi résolu seul. Une image sans événement (retour en arrière, chargement) ne sonne pas.
    fn hits(&mut self, events: &[PlayerEvent]) -> usize {
        use PlayerEvent as E;
        let mut hits = 0;
        let mut seen = false;
        // Seulement dans une phase des dégâts suivie : entrée dans l'image, ou coup déjà sonné.
        let mut tracking = self.struck.is_some();
        for event in events {
            match event {
                E::CombatPhaseStarted {
                    player,
                    phase: CombatPhase::AssignDamage,
                } if *player == self.listener => {
                    self.struck = None;
                    seen = true;
                    tracking = true;
                }
                E::WoundsTaken { player, enemy, .. }
                | E::DamageAssignedToUnit { player, enemy, .. }
                    if *player == self.listener =>
                {
                    seen = true;
                    if tracking && self.struck != Some(*enemy) {
                        self.struck = Some(*enemy);
                        hits += 1;
                    }
                }
                _ => {}
            }
        }
        if let Some(waiting) = self.damage_waiting.filter(|_| seen)
            && self.struck != Some(waiting)
        {
            self.struck = Some(waiting);
            hits += 1;
        }
        hits
    }

    /// Une image : la situation de l'écran et les événements apparus depuis l'image d'avant.
    pub fn update(
        &mut self,
        situation: SoundSituation,
        events: &[PlayerEvent],
    ) -> Vec<AudioCommand> {
        let mut commands = Vec::new();
        if self.situation != Some(situation) {
            let fade = fade(self.situation, situation);
            self.situation = Some(situation);
            if self.music != situation.music() {
                self.music = situation.music();
                commands.push(AudioCommand::Music {
                    music: self.music,
                    fade,
                });
            }
            let ambience = situation.ambience(self.ambience);
            if self.ambience != ambience {
                self.ambience = ambience;
                commands.push(AudioCommand::Ambience {
                    ambience: self.ambience,
                    fade,
                });
            }
        }
        commands.extend(self.cues(situation, events));
        commands
    }

    /// Un bouton cliqué à la souris (spec #17, Q4) : `Click` à la prochaine image, sauf effet de
    /// jeu dans la même image.
    pub fn clicked(&mut self) {
        self.clicked = true;
    }

    /// Les effets d'une image : chacun une fois (les pas, deux par case), quatre au plus dans
    /// l'ordre de la table (C13 à C15).
    fn cues(&mut self, situation: SoundSituation, events: &[PlayerEvent]) -> Vec<AudioCommand> {
        let mut heard: BTreeMap<Cue, usize> = BTreeMap::new();
        for (cue, count) in events.iter().filter_map(|event| {
            cue_of(
                event,
                situation,
                self.combat,
                Hearing {
                    listener: self.listener,
                    shared: self.shared,
                },
            )
        }) {
            *heard.entry(cue).or_default() += count;
        }
        let hits = self.hits(events);
        if hits > 0 {
            heard.insert(Cue::Hit, hits);
        }
        // La fin de manche n'a que le coq ou le hibou (spec #17, Q2).
        if events
            .iter()
            .any(|event| matches!(event, PlayerEvent::RoundEnded { .. }))
        {
            heard.remove(&Cue::TurnEnd);
        }
        // Un clic qui produit un effet de jeu ne donne que cet effet (spec #17, Q4).
        if std::mem::take(&mut self.clicked) && heard.is_empty() {
            heard.insert(Cue::Click, 1);
        }
        if heard.len() > MAX_CUES_PER_FRAME {
            let left: Vec<Cue> = heard.keys().skip(MAX_CUES_PER_FRAME).copied().collect();
            log::debug!("trop d'effets sonores dans une image, laissés : {left:?}");
        }
        // Les Blessures après le dernier coup de l'image, pas en même temps (dégâts automatiques).
        let wound_delay = heard.get(&Cue::Hit).map_or(Duration::ZERO, |&hits| {
            HIT_INTERVAL * (hits as u32 - 1) + WOUND_AFTER_HIT
        });
        let mut commands = Vec::new();
        for (cue, count) in heard.into_iter().take(MAX_CUES_PER_FRAME) {
            // Les pas suivent le trajet ; les glissements, les cartes du fantôme (spec #21, C13).
            let (repeats, interval) = match cue {
                Cue::Footstep => (
                    count * FOOTSTEPS_PER_HEX,
                    self.step_interval / FOOTSTEPS_PER_HEX as u32,
                ),
                Cue::CardSlide => (count, CARD_SLIDE_INTERVAL),
                Cue::Hit => (count, HIT_INTERVAL),
                _ => (1, Duration::ZERO),
            };
            let start = if cue == Cue::Wound {
                wound_delay
            } else {
                Duration::ZERO
            };
            for step in 0..repeats {
                let plays = self.plays.entry(cue).or_default();
                commands.push(AudioCommand::Cue {
                    cue,
                    nth: *plays,
                    delay: start + interval * step as u32,
                });
                *plays += 1;
            }
        }
        commands
    }

    /// Échantillon du curseur tenu (`Some`), ou son arrêt (`None`) (C21, C30).
    pub fn preview(&mut self, category: Option<SoundCategory>) -> Vec<AudioCommand> {
        let Some(category) = category else {
            return self.stop_preview();
        };
        let (added, command) = match category {
            SoundCategory::Music if self.music.is_none() => (
                Preview::Music,
                AudioCommand::Music {
                    music: Some(Music::Title),
                    fade: Fade::millis(0, 0),
                },
            ),
            SoundCategory::Ambience if self.ambience.is_none() => (
                Preview::Ambience,
                AudioCommand::Ambience {
                    ambience: Some(Ambience::Day),
                    fade: Fade::millis(0, 0),
                },
            ),
            // La musique ou l'ambiance en cours sert d'échantillon.
            SoundCategory::Music | SoundCategory::Ambience => return Vec::new(),
            SoundCategory::Effects | SoundCategory::Master => {
                (Preview::Cue, AudioCommand::StartCueLoop(Cue::Preview))
            }
        };
        self.preview = Some(added);
        vec![command]
    }

    /// Arrête ce que l'échantillon avait ajouté, par un fondu court.
    fn stop_preview(&mut self) -> Vec<AudioCommand> {
        let fade = Fade::millis(PREVIEW_FADE_OUT_MS, 0);
        match self.preview.take() {
            None => Vec::new(),
            Some(Preview::Music) => vec![AudioCommand::Music { music: None, fade }],
            Some(Preview::Ambience) => vec![AudioCommand::Ambience {
                ambience: None,
                fade,
            }],
            Some(Preview::Cue) => vec![AudioCommand::StopCueLoop {
                fade_out: fade.fade_out,
            }],
        }
    }

    /// Un volume changé : transmis au lecteur, sans rien changer à la mise en son (L4).
    pub fn set_volume(&mut self, category: SoundCategory, volume: u8) -> Vec<AudioCommand> {
        vec![AudioCommand::Volume { category, volume }]
    }
}

/// Fondu d'une transition entre deux situations (table de la spec, Q4) : des durées à régler à
/// l'oreille, pas une mécanique de jeu.
pub fn fade(from: Option<SoundSituation>, to: SoundSituation) -> Fade {
    use SoundSituation::{Combat, Exploration, GameOver, Title};
    match (from, to) {
        (None, Title) => Fade::millis(0, 1000),
        (Some(Title), Exploration(..)) => Fade::millis(1500, 1500),
        (Some(Exploration(..)), Combat(..)) => Fade::millis(500, 0),
        (Some(Combat(..)), Exploration(..)) => Fade::millis(2000, 3000),
        // Même moment, autre paysage : l'ambiance seule change (spec #17).
        (Some(Exploration(before, _)), Exploration(after, _)) if before == after => {
            Fade::millis(2000, 2000)
        }
        (Some(Exploration(..)), Exploration(..)) => Fade::millis(4000, 4000),
        (_, GameOver(..)) => Fade::millis(3000, 0),
        _ => Fade::millis(1000, 1000),
    }
}
