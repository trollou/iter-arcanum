//! Application eframe : l'état d'affichage, les raccourcis et l'assemblage de l'écran.
//! Chaque zone est dessinée dans son fichier (issue privée 99).

use std::collections::BTreeMap;
use std::path::PathBuf;

use arcanum_audio::{AudioDirector, AudioPlayer, SilentPlayer, SoundCategory};
use arcanum_i18n::Catalog;
use arcanum_persistance::preferences::Volumes;
use eframe::egui::{
    self, Color32, Frame, Modifiers, Pos2, Rect, TextureFilter, TextureOptions, Vec2,
    load::SizeHint, load::SizedTexture, load::TexturePoll, pos2,
};

use crate::{
    BOARD_BACKGROUND, BoardFraming, ClientSession, DummyFlip, Illustration, IllustrationIndex,
    ImageId, ImageLoad, ImagePaint, ImageWarnings, KEY_BINDINGS, KeyModifier, SourceLine,
    WALK_STEP_SECONDS, WindowRequest, animation_repaint, animation_time, button_clicks,
    catalog_or_empty, dummy_flip_animated, dummy_flip_pending, dummy_section_at,
    illustration_paint, image_paint, image_uri, svg_size,
};

/// Fixe le thème sombre, celui pour lequel le jeu est dessiné, quel que soit celui du système :
/// egui suit sinon le système, d'où un fond blanc sous Windows en mode clair (issue #66).
pub fn apply_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    // Spec #472 : le gras de la bulle du tutoriel, Ubuntu Bold (UFL), et ses replis.
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "ubuntu_bold".into(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../../fonts/Ubuntu-Bold.ttf"
        ))),
    );
    let mut bold = vec!["ubuntu_bold".to_string()];
    bold.extend(
        fonts.families[&egui::FontFamily::Proportional]
            .iter()
            .cloned(),
    );
    fonts
        .families
        .insert(egui::FontFamily::Name(BOLD.into()), bold);
    ctx.set_fonts(fonts);
}

/// La police grasse des bulles du tutoriel.
const BOLD: &str = "bold";

/// Textures des illustrations à dessiner dans une fenêtre (spec 072) : seulement celles chargées.
type Thumbnails = BTreeMap<Illustration, SizedTexture>;

mod action_bar;
mod ai_moves;
mod board;
mod bottom_panel;
mod combat;
mod duel;
mod icons;
mod menu_bar;
mod new_game;
mod played;
mod score_detail;
mod scores;
mod side_panel;
mod tutorial;
mod unit_card;
mod widgets;
mod window_cards;
mod windows;

const SIDE_PANEL_WIDTH: f32 = 340.0;
const CHOICE_STROKE: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x4C);
/// Les bandeaux du dernier tour, de la manche (spec #369) et de la partie (issue #470).
const LAST_TURN_FILL: Color32 = Color32::from_rgb(0xB8, 0x5C, 0x00);
const SWATCH_STROKE: Color32 = Color32::from_rgb(0x9A, 0xA0, 0xA6);
const TILE_STROKE: Color32 = Color32::from_rgb(0x2B, 0x22, 0x1A);
/// Anneau d'un pas qui provoque un ennemi errant (spec 030, C24).
const PROVOKE_STROKE: Color32 = Color32::from_rgb(0xF2, 0x8C, 0x28);
/// Texte des repères d'éléments et de résistances (spec 032) : gris bleuté, comme la maquette.
const RESISTANCE_TEXT: Color32 = Color32::from_rgb(0x9a, 0xa7, 0xb4);

/// Application eframe : fait avancer la partie, puis dessine l'écran.
/// Aucune logique ici : tout est dans `ClientSession`, `GameSession`, `game_screen`,
/// `new_game_screen`, `BoardCamera` et `board_screen`, testés sans fenêtre.
pub struct IterArcanumApp {
    client: ClientSession,
    /// Partie dont le plateau de jeu est cadré : une autre partie le recadre (spec 065).
    framed_generation: u64,
    /// Hauteur du bandeau du choix à l'image précédente : l'écran de combat la laisse libre en
    /// bas de son défilement, pour que le bandeau ne cache rien (issue privée 177).
    banner_height: f32,
    catalog: Catalog,
    /// Calculé à la première image, quand la taille de la zone est connue.
    camera: Option<BoardFraming>,
    /// Spec #472 : l'étape du tutoriel dont la case a été amenée à l'écran.
    looked_at: Option<usize>,
    /// Tuiles déjà posées à la dernière image, pour cadrer la nouvelle (issue #182).
    seen_tiles: Vec<arcanum_core::TilePosition>,
    recenter_requested: bool,
    images_dir: Option<PathBuf>,
    image_warnings: ImageWarnings,
    /// Les illustrations présentes, lues au lancement (spec 072, C4).
    illustrations: IllustrationIndex,
    /// Essai d'animation (spec 075, C35) : le déplacement en cours de glissement, par son numéro,
    /// et l'instant où il a commencé.
    walk_start: Option<(u64, f64)>,
    /// Spec #523 : depuis quand chaque héros est posé sur sa case, et ceux dont les pièces sont
    /// déjà chargées.
    hero_arrivals: crate::HeroArrivals,
    /// La partie que suivent les horloges d'animation (`ClientSession::shown_game`).
    clocked_game: (u64, u64),
    preloaded_heroes: std::collections::BTreeSet<arcanum_core::Hero>,
    /// Spec #531 : les fondus entre terrains, calculés une fois par carte.
    blends: crate::TerrainBlends,
    /// Spec #531 (C18) : les images des scènes sont lues ; d'ici là, les images entières.
    scenes_ready: bool,
    /// Spec #5 : la dernière disparition vue et l'instant où son effacement a commencé.
    departure_start: Option<(u64, f64)>,
    /// Spec #101 : les boutons de site vus à l'image d'avant et le début de leur appel.
    site_call: crate::SiteCall,
    /// Spec #21 : le dernier tour du fantôme vu et l'instant où son retournement a commencé.
    dummy_flip_start: Option<(u64, f64)>,
    /// Issue #50 : facteur de ralenti des animations du plateau, 1 par défaut.
    animation_scale: f64,
    /// Dossiers des ressources candidats : le catalogue d'une autre langue y est relu (spec 080).
    assets_candidates: Vec<PathBuf>,
    /// Spec 081 : le lecteur (Kira, ou muet) et le directeur qui lui donne ses ordres.
    audio: Box<dyn AudioPlayer>,
    director: AudioDirector,
    /// Spec 081 : instant où enregistrer un volume réglé au clavier (C21).
    volume_save_at: Option<f64>,
    /// Spec #74 : l'heure d'egui et l'état de la fenêtre à l'image précédente, pour le temps de jeu.
    play_clock: Option<(f64, bool)>,
    /// Spec #98 : la place des cartes de la main à l'image précédente et à celle-ci, les cartes de
    /// la zone de jeu déjà vues, et la carte en vol de la main vers la zone de jeu.
    hand_rects_before: Vec<(arcanum_core::CardId, egui::Rect)>,
    hand_rects: Vec<(arcanum_core::CardId, egui::Rect)>,
    played_seen: Vec<arcanum_core::CardId>,
    flight: Option<crate::CardFlight>,
    /// Spec #277 (C17) : le libellé du bouton principal du combat et l'instant où il a changé ;
    /// rien hors de l'écran de combat.
    primary_guard: Option<(String, f64)>,
    /// Spec #277 (C28) : l'unité visée par le bouton d'assignation survolé.
    damage_hover: Option<arcanum_core::UnitCard>,
    /// Spec #277 (C30, C31) : la place des cartes d'ennemi à l'image précédente, les ennemis qui
    /// viennent de frapper et l'instant du coup.
    enemy_rects: Vec<(arcanum_core::EnemyToken, egui::Rect)>,
    struck_seen: (Vec<arcanum_core::EnemyToken>, f64),
    /// Spec #277 (C31) : les cartes de la main déjà vues, et les Blessures en vol vers elle.
    hand_seen: Vec<arcanum_core::CardId>,
    wound_flights: Vec<crate::CardFlight>,
    /// Spec #200 (C15 à C19) : les places des animations de l'ordinateur à cette image, le
    /// dernier coup animé vu et l'instant où ses animations ont commencé, et le facteur de durée
    /// du vol de carte en cours.
    ai_targets: ai_moves::AiTargets,
    ai_move_start: Option<(u64, f64)>,
    flight_scale: f64,
}

impl IterArcanumApp {
    pub fn new(mut client: ClientSession, catalog: Catalog, images_dir: Option<PathBuf>) -> Self {
        client.set_ai_names(&catalog);
        let illustrations = images_dir
            .as_deref()
            .map(IllustrationIndex::load)
            .unwrap_or_default();
        Self {
            framed_generation: client.generation(),
            banner_height: 0.0,
            client,
            catalog,
            camera: None,
            looked_at: None,
            seen_tiles: Vec::new(),
            recenter_requested: false,
            images_dir,
            image_warnings: ImageWarnings::default(),
            illustrations,
            walk_start: None,
            hero_arrivals: Default::default(),
            clocked_game: Default::default(),
            preloaded_heroes: Default::default(),
            blends: Default::default(),
            scenes_ready: false,
            departure_start: None,
            site_call: crate::SiteCall::default(),
            dummy_flip_start: None,
            animation_scale: 1.0,
            assets_candidates: Vec::new(),
            audio: Box::new(SilentPlayer),
            director: AudioDirector::new(std::time::Duration::from_secs_f64(WALK_STEP_SECONDS)),
            volume_save_at: None,
            play_clock: None,
            hand_rects_before: Vec::new(),
            hand_rects: Vec::new(),
            played_seen: Vec::new(),
            flight: None,
            primary_guard: None,
            damage_hover: None,
            enemy_rects: Vec::new(),
            struck_seen: (Vec::new(), f64::NEG_INFINITY),
            hand_seen: Vec::new(),
            wound_flights: Vec::new(),
            ai_targets: ai_moves::AiTargets::default(),
            ai_move_start: None,
            flight_scale: 1.0,
        }
    }

    /// Issue #50 : les animations du plateau ralenties de ce facteur (`ARCANUM_ANIMATION_SCALE`).
    pub fn with_animation_scale(mut self, scale: f64) -> Self {
        self.animation_scale = scale;
        // Issue #311 : la cadence de l'ordinateur suit le même ralenti.
        self.client.set_ai_slow_motion(scale);
        self
    }

    /// Spec 081 : le lecteur créé au lancement, réglé aux volumes des préférences.
    pub fn with_audio(mut self, audio: Box<dyn AudioPlayer>, volumes: Volumes) -> Self {
        self.audio = audio;
        self.apply_volumes(volumes);
        self
    }

    /// Transmet les quatre volumes au lecteur.
    fn apply_volumes(&mut self, volumes: Volumes) {
        for (category, volume) in [
            (SoundCategory::Master, volumes.master),
            (SoundCategory::Music, volumes.music),
            (SoundCategory::Ambience, volumes.ambience),
            (SoundCategory::Effects, volumes.effects),
        ] {
            for command in self.director.set_volume(category, volume) {
                self.audio.execute(&command);
            }
        }
    }

    /// Spec 081 : les événements nouveaux et la situation de l'image, traduits en ordres de son.
    fn direct_sound(&mut self) {
        let events = self.client.take_heard_events();
        let situation = self.client.sound_situation();
        self.director.set_listener(self.client.screen_player());
        self.director.set_shared_screen(self.client.shared_screen());
        self.director
            .set_combat_outcome(self.client.combat_outcome());
        self.director
            .set_damage_waiting(self.client.damage_waiting());
        for command in self.director.update(situation, &events) {
            self.audio.execute(&command);
        }
    }

    /// Les dossiers où relire un catalogue quand le joueur change de langue (spec 080).
    pub fn with_assets_candidates(mut self, candidates: Vec<PathBuf>) -> Self {
        self.assets_candidates = candidates;
        self
    }

    /// Raccourcis clavier : Échap quitte le mode en cours (specs 013 et 016), Fin ouvre le mode
    /// fin du tour, Entrée le confirme (spec 016) ; la session décide quand chacune agit.
    fn shortcuts(&mut self, ui: &egui::Ui) {
        if !ui.ctx().egui_wants_keyboard_input() {
            // La table des touches (spec 071, C25) : Ctrl+… consommées, pour qu'egui n'en fasse
            // rien d'autre ; O sans modificateur (Ctrl+O charge).
            let mut shortcuts = ui.input_mut(|input| {
                KEY_BINDINGS
                    .iter()
                    .filter(|binding| binding.modifier == KeyModifier::Ctrl)
                    .filter(|binding| input.consume_key(Modifiers::COMMAND, binding.key))
                    .map(|binding| binding.shortcut)
                    .collect::<Vec<_>>()
            });
            shortcuts.extend(ui.input(|input| {
                let plain = input.modifiers.is_none();
                KEY_BINDINGS
                    .iter()
                    .filter(|binding| match binding.modifier {
                        KeyModifier::Ctrl => false,
                        KeyModifier::None => plain,
                        KeyModifier::Any => true,
                    })
                    .filter(|binding| input.key_pressed(binding.key))
                    .map(|binding| binding.shortcut)
                    .collect::<Vec<_>>()
            }));
            // Spec #277 (C17) : Entrée attend, comme le clic, que le bouton principal ait gardé
            // son sens un instant.
            let now = ui.input(|input| input.time);
            let disarmed = self
                .primary_guard
                .as_ref()
                .is_some_and(|(_, changed_at)| !crate::primary_armed(*changed_at, now));
            for shortcut in shortcuts {
                if disarmed && shortcut == crate::Shortcut::Confirm {
                    continue;
                }
                self.client.shortcut(shortcut);
                ui.ctx().request_repaint();
            }
        }
    }

    /// Une illustration ronde dans `rect`, ou un disque de sa couleur de repli.
    fn paint_image(&mut self, ui: &egui::Ui, image: ImageId, fallback: Color32, rect: Rect) {
        let pixels_per_point = ui.ctx().pixels_per_point();
        match self.paint_of(ui, image, fallback, rect, pixels_per_point) {
            ImagePaint::Texture(texture) => {
                ui.painter().image(texture, rect, full_uv(), Color32::WHITE);
            }
            ImagePaint::Fallback(color) | ImagePaint::Pending(color) => {
                ui.painter()
                    .circle_filled(rect.center(), rect.width() / 2.0, color);
            }
        }
    }

    /// Image convertie à une taille de la série (spec 011), sinon couleur de repli.
    fn paint_of(
        &mut self,
        ui: &egui::Ui,
        image: ImageId,
        fallback: Color32,
        rect: Rect,
        pixels_per_point: f32,
    ) -> ImagePaint {
        let ctx = ui.ctx().clone();
        self.paint_in(&ctx, image, fallback, rect, pixels_per_point)
    }

    /// `paint_of`, depuis le contexte seul (dessin par-dessus l'écran, hors d'un `Ui`).
    fn paint_in(
        &mut self,
        ctx: &egui::Context,
        image: ImageId,
        fallback: Color32,
        rect: Rect,
        pixels_per_point: f32,
    ) -> ImagePaint {
        let Some(images_dir) = &self.images_dir else {
            return ImagePaint::Fallback(fallback);
        };
        let path = image.path(images_dir);
        let uri = image_uri(&path);
        let height = svg_size(rect.height() * pixels_per_point);
        let load =
            match ctx.try_load_texture(&uri, TextureOptions::LINEAR, SizeHint::Height(height)) {
                Ok(TexturePoll::Ready { texture }) => ImageLoad::Ready(texture.id),
                Ok(TexturePoll::Pending { .. }) => ImageLoad::Pending,
                Err(error) => ImageLoad::Failed(error.to_string()),
            };
        image_paint(load, image, fallback, &path, &mut self.image_warnings)
    }
}

impl IterArcanumApp {
    /// La texture d'une illustration, si son PNG est présent et chargé (spec 072). Une image
    /// absente n'est jamais demandée : rien dans les logs (C9).
    fn illustration_texture(
        &mut self,
        ctx: &egui::Context,
        illustration: Illustration,
    ) -> Option<SizedTexture> {
        if !self.illustrations.contains(illustration) {
            return None;
        }
        let path = illustration.path(self.images_dir.as_ref()?);
        let uri = image_uri(&path);
        // Mipmaps : le PNG de 512 px reste net réduit en vignette.
        let options = TextureOptions {
            mipmap_mode: Some(TextureFilter::Linear),
            ..TextureOptions::LINEAR
        };
        // Spec #9 : la taille de l'image décide de son recadrage dans la bande.
        let mut size = Vec2::ZERO;
        let load = match ctx.try_load_texture(&uri, options, SizeHint::default()) {
            Ok(TexturePoll::Ready { texture }) => {
                size = texture.size;
                ImageLoad::Ready(texture.id)
            }
            Ok(TexturePoll::Pending { .. }) => ImageLoad::Pending,
            Err(error) => ImageLoad::Failed(error.to_string()),
        };
        illustration_paint(load, &path, &mut self.image_warnings)
            .map(|id| SizedTexture::new(id, size))
    }

    /// Les textures chargées de ces illustrations, pour une fenêtre dessinée hors de l'application.
    fn thumbnails(
        &mut self,
        ctx: &egui::Context,
        illustrations: impl IntoIterator<Item = Illustration>,
    ) -> Thumbnails {
        illustrations
            .into_iter()
            .filter_map(|illustration| {
                let texture = self.illustration_texture(ctx, illustration)?;
                Some((illustration, texture))
            })
            .collect()
    }
}

impl IterArcanumApp {
    /// Spec #74 (Q2) : l'intervalle depuis l'image précédente compte si la fenêtre était active à
    /// ses deux bouts ; le retour au premier plan ne compte pas le temps passé en arrière-plan.
    fn count_play_time(&mut self, ctx: &egui::Context) {
        let (now, focused) = ctx.input(|input| {
            let minimized = input.viewport().minimized.unwrap_or(false);
            (input.time, input.focused && !minimized)
        });
        if let Some((before, was_focused)) = self.play_clock {
            let elapsed = std::time::Duration::from_secs_f64((now - before).max(0.0));
            self.client
                .advance_play_time(elapsed, was_focused && focused);
        }
        self.play_clock = Some((now, focused));
    }
}

fn full_uv() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), Pos2::new(1.0, 1.0))
}

impl eframe::App for IterArcanumApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.count_play_time(ctx);
        if self.client.run_frame() {
            ctx.request_repaint();
        }
        self.direct_sound();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Spec #27 : les icônes des repères, pour les textes qui en portent.
        self.store_marker_icons(ui);
        // Spec 074 : l'état de la fenêtre pour la case Plein écran, et la croix qui fait comme
        // Quitter (C16).
        let (fullscreen, close) = ctx.input(|input| {
            let viewport = input.viewport();
            (viewport.fullscreen, viewport.close_requested())
        });
        if let Some(fullscreen) = fullscreen {
            self.client.set_fullscreen(fullscreen);
        }
        if close && !self.client.window_close_requested() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.screen(ui);
        // Spec #17 (Q4) : les boutons cliqués de l'image sonnent à la suivante, avec les
        // événements qu'ils ont produits.
        if ctx.output(|output| button_clicks(&output.events)) > 0 {
            self.director.clicked();
        }
        // Les demandes de la session, transmises à la fenêtre (C11 à C13).
        for request in self.client.take_window_requests() {
            match request {
                WindowRequest::Recenter => self.recenter_requested = true,
                WindowRequest::Fullscreen(on) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
                }
                WindowRequest::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                // Spec 080 : le catalogue de la langue choisie, et le titre de la fenêtre.
                WindowRequest::Language(language) => {
                    self.catalog = catalog_or_empty(&self.assets_candidates, &language);
                    self.client.set_ai_names(&self.catalog);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                        self.catalog.text("app.title"),
                    ));
                }
                // Spec 081 : les volumes au lecteur, l'échantillon du curseur tenu.
                WindowRequest::Volumes(volumes) => self.apply_volumes(volumes),
                WindowRequest::Preview(category) => {
                    for command in self.director.preview(category) {
                        self.audio.execute(&command);
                    }
                }
            }
            ctx.request_repaint();
        }
    }
}

impl IterArcanumApp {
    /// Une autre partie à l'écran : les horloges d'animation repartent, car elle a les siennes
    /// (spec #523, L2 et C10) et ses numéros recommencent à 1 (issue #526).
    fn follow_shown_game(&mut self) {
        if self.client.shown_game() != self.clocked_game {
            self.clocked_game = self.client.shown_game();
            self.hero_arrivals = Default::default();
            self.walk_start = None;
            self.departure_start = None;
            self.dummy_flip_start = None;
            self.ai_move_start = None;
            self.site_call = Default::default();
        }
    }

    /// L'écran d'une image : lancement, ou partie avec sa barre, ses panneaux et ses fenêtres.
    fn screen(&mut self, ui: &mut egui::Ui) {
        self.shortcuts(ui);
        // Une autre partie : le plateau de jeu est recadré sur elle (spec 065).
        if self.client.generation() != self.framed_generation {
            self.framed_generation = self.client.generation();
            self.camera = None;
        }
        self.follow_shown_game();
        let ctx = ui.ctx().clone();
        // Au lancement : l'écran de nouvelle partie seul (spec 078), sans plateau ni panneau.
        if self.client.game().is_none() {
            self.new_game_central(ui);
            self.windows(&ctx);
            return;
        }
        // Spec 078, Q4 : en cours de partie, l'écran de nouvelle partie prend toute la place sous
        // la barre de menu ; le plateau et les panneaux ne sont pas dessinés.
        if self.client.new_game_page(&self.catalog).is_some() {
            // L3 : la barre sans la Source, comme le plateau et les panneaux.
            self.menu_bar_panel(ui, None);
            self.new_game_central(ui);
            self.windows(&ctx);
            return;
        }
        let Some(game) = self.client.game() else {
            return;
        };
        // Spec #156 : la bulle de l'étape ; ses cibles se relèvent pendant le dessin.
        let bubble = game.tutorial_bubble(&self.catalog);
        tutorial::begin(
            &ctx,
            bubble
                .as_ref()
                .map(|bubble| bubble.targets.clone())
                .unwrap_or_default(),
        );
        let combat = game.combat_screen(&self.catalog);
        // Calculé une fois par image, pour les panneaux, le plateau et le bandeau (issues privées 204 et 212).
        let Some(mut game_screen) = self.client.game_screen(&self.catalog) else {
            return;
        };
        // Spec #21 : pendant le retournement, les cartes pas encore passées restent au deck.
        let time = animation_time(ctx.input(|input| input.time), self.animation_scale);
        let flip = game.last_dummy_turn().map(|(id, cards)| {
            let started = match self.dummy_flip_start {
                Some((known, started)) if known == id => started,
                _ => {
                    self.dummy_flip_start = Some((id, time));
                    time
                }
            };
            DummyFlip { cards, started }
        });
        let animations = self.client.preferences().animations;
        let pending = dummy_flip_pending(flip, time, animations);
        if pending > 0 {
            game_screen.dummy = dummy_section_at(&game.view(), &self.catalog, pending);
        }
        let flipping = dummy_flip_animated(flip, time, animations);
        if let Some(delay) = animation_repaint(flipping, ctx.input(|input| input.focused)) {
            ctx.request_repaint_after(delay);
        }
        self.menu_bar_panel(ui, Some(&game_screen.source));
        // Spec #369, C1 : une bande sous la barre de menu, qui prend sa place, en combat aussi ;
        // issue #470 : une autre pour la fin de la partie.
        // Spec #439 : au même endroit, ce que demande le portail, derrière le dernier tour.
        for (id, line) in [
            ("last_turn_next", &game_screen.last_turn_next),
            (
                "last_turn",
                if game_screen.last_turn.is_some() {
                    &game_screen.last_turn
                } else {
                    &game_screen.portal_note
                },
            ),
            ("round_last_turn", &game_screen.round_last_turn),
        ] {
            let Some(line) = line else { continue };
            egui::Panel::top(id)
                .resizable(false)
                .frame(Frame::NONE.fill(LAST_TURN_FILL).inner_margin(5.0))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(line)
                                .size(17.0)
                                .strong()
                                .color(Color32::WHITE),
                        )
                    })
                });
        }
        // Spec 073 : le panneau du bas sur toute la largeur, le panneau de droite au-dessus.
        egui::Panel::bottom("bottom_panel")
            .resizable(false)
            .show(ui, |ui| self.bottom_panel(ui, &game_screen));
        egui::Panel::right("side_panel")
            .resizable(false)
            .exact_size(SIDE_PANEL_WIDTH)
            .show(ui, |ui| self.side_panel(ui, &game_screen));
        // Spec 031, Q11 : pendant un combat, l'écran de combat prend la place du plateau de jeu.
        let central = egui::CentralPanel::default()
            .frame(Frame::NONE.fill(BOARD_BACKGROUND))
            .show(ui, |ui| match &combat {
                // Spec #194 : le combat entre joueurs prend la place du plateau de jeu.
                _ if game_screen.duel.is_some() => {
                    if let Some(duel) = &game_screen.duel {
                        if duel.viewing_board {
                            // Spec #252 (C16) : le plateau, « Retour au combat » au-dessus.
                            self.board_toggle(ui, &duel.board_toggle);
                            self.board(ui, &game_screen, false);
                        } else {
                            self.duel_area(ui, duel, &game_screen);
                        }
                    }
                }
                Some(combat) if !combat.viewing_board => {
                    self.combat_area(ui, combat, &game_screen);
                }
                Some(combat) => {
                    self.board_toggle(ui, &combat.board_toggle);
                    // Spec 075 : pas de bouton d'action du plateau sous « Voir le plateau ».
                    self.board(ui, &game_screen, false);
                }
                None => {
                    // Spec #252 (C31) : le défenseur en défense complète, guidé après le combat.
                    if let Some(line) = &game_screen.duel_aftermath {
                        self.duel_aftermath(ui, line);
                    }
                    self.board(ui, &game_screen, true);
                }
            })
            .response
            .rect;
        // Spec #277 (C23) : sur l'écran de combat, le bandeau du choix est dans la barre d'action.
        // Spec #284 (C11) : de même dans la barre du combat entre joueurs.
        let combat_shown = match &game_screen.duel {
            Some(duel) => !duel.viewing_board,
            None => combat.as_ref().is_some_and(|combat| !combat.viewing_board),
        };
        if combat_shown {
            self.banner_height = 0.0;
        } else {
            self.primary_guard = None;
            self.choice_overlay(&ctx, central, &game_screen);
        }
        self.paint_ai_move(&ctx, &game_screen);
        self.windows(&ctx);
        if let Some(bubble) = &bubble {
            let animations = self.client.preferences().animations;
            if let Some(command) = tutorial::paint(&ctx, bubble, animations, &self.catalog) {
                self.client.command(command);
                ctx.request_repaint();
            }
        }
    }
}

impl IterArcanumApp {
    /// Spec 074 : la barre de menu sur toute la largeur, au-dessus des panneaux ; spec #10 : avec
    /// la Source de l'écran de la partie, dont un dé cliqué rend sa commande comme le Menu.
    fn menu_bar_panel(&mut self, ui: &mut egui::Ui, source: Option<&SourceLine>) {
        if let Some(bar) = self.client.menu_bar(&self.catalog) {
            let clicked = egui::Panel::top("menu_bar")
                .resizable(false)
                .show(ui, |ui| self.menu_bar(ui, &bar, source))
                .inner;
            if let Some(command) = clicked {
                self.client.command(command);
                ui.ctx().request_repaint();
            }
        }
    }

    /// L'écran de nouvelle partie dans la place qui reste (spec 078) ; sans lui, un fond uni.
    fn new_game_central(&mut self, ui: &mut egui::Ui) {
        let page = self.client.new_game_page(&self.catalog);
        let clicked = egui::CentralPanel::default()
            .frame(Frame::NONE.fill(BOARD_BACKGROUND))
            .show(ui, |ui| {
                page.and_then(|(screen, enabled)| self.new_game_page(ui, &screen, enabled))
            })
            .inner;
        if let Some(command) = clicked {
            self.client.command(command);
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Issue #66 : Windows en mode clair donnait le fond blanc d'egui ; le jeu est dessiné en sombre.
    #[test]
    fn theme_stays_dark_when_system_is_light() {
        let ctx = egui::Context::default();
        apply_theme(&ctx);
        let input = egui::RawInput {
            system_theme: Some(egui::Theme::Light),
            ..Default::default()
        };
        let mut output = ctx.run_pass(input, |_| {});
        // Aucune texture à envoyer : pas de rendu dans ce test.
        output.textures_delta.clear();
        assert_eq!(ctx.theme(), egui::Theme::Dark);
    }

    fn french() -> Catalog {
        Catalog::load(
            &crate::repository_assets_dir().join("i18n"),
            &arcanum_i18n::Language("fr".into()),
        )
        .expect("fr.json du dépôt")
    }

    // Issue #526 : les numéros d'animation repartent de 1 à chaque partie, nouvelle ou chargée ; une
    // heure gardée de la précédente ferait passer la première animation pour finie.
    #[test]
    fn animation_clocks_restart_with_each_shown_game() {
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let client = ClientSession::launch(Some(dir.path().to_path_buf()));
        let mut app = IterArcanumApp::new(client, french(), None);
        let set_clocks = |app: &mut IterArcanumApp| {
            app.walk_start = Some((1, 2.0));
            app.departure_start = Some((1, 2.0));
            app.dummy_flip_start = Some((1, 2.0));
            app.ai_move_start = Some((1, 2.0));
            app.site_call = crate::SiteCall::called_at(2.0);
        };
        let assert_restarted = |app: &IterArcanumApp| {
            assert_eq!(app.walk_start, None, "marche");
            assert_eq!(app.departure_start, None, "ennemis vaincus");
            assert_eq!(app.dummy_flip_start, None, "joueur fantôme");
            assert_eq!(app.ai_move_start, None, "coup de l'ordinateur");
            assert_eq!(app.site_call, crate::SiteCall::default(), "appel des sites");
        };
        let run = |app: &mut IterArcanumApp, command| {
            app.client.command(command);
            app.client.run_frame();
        };

        set_clocks(&mut app);
        run(&mut app, crate::Command::StartNewGame);
        app.follow_shown_game();
        assert_restarted(&app);

        // Tant que la même partie reste à l'écran, les horloges avancent.
        set_clocks(&mut app);
        app.follow_shown_game();
        assert_eq!(app.departure_start, Some((1, 2.0)), "même partie");

        // Charger par-dessus la partie en cours.
        run(&mut app, crate::Command::OpenLoad);
        run(&mut app, crate::Command::Load(0));
        app.follow_shown_game();
        assert_restarted(&app);
    }
}
