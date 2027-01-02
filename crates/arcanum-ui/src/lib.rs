//! Client du jeu : affichage et saisie uniquement (spec 002).
//! Tout ce qui se teste sans fenêtre est ici ; `main.rs` ne fait que lancer eframe.

mod about;
mod ai_animation;
mod app;
mod assets;
mod board;
mod card_flight;
mod client;
mod controls;
mod departure;
mod desktop_entry;
mod dummy_turn;
mod enemy_text;
mod explanation;
mod frame;
mod human;
mod icon;
mod icons;
mod illustrations;
mod keys;
mod language;
mod layout;
pub(crate) use keys::{take_label, take_label_of};
mod logging;
mod menu_bar;
mod new_game;
mod preferences;
mod prepared;
mod saves;
mod screen;
mod session;
mod sound;
mod tutorial;

pub use about::{
    AboutWindow, REPOSITORY_URL, SOUND_CREDITS_FILE, about_window, build_version_label,
    short_commit, version_label,
};
pub use ai_animation::{
    AI_CARD_FLIGHT, AI_DEPARTURE, AI_PULSE, AI_WALK_STEP, AI_WOUND_STAGGER, AiAnimation,
    AiAnimationKind, AiMoveRecord, AiPace, GainTarget, ai_animations_end, ai_move_animations,
};
pub use app::{IterArcanumApp, apply_theme};
pub use assets::{
    ASSETS_ENV_VAR, AssetsError, assets_candidates, catalog_or_empty, find_assets_dir,
    load_catalog, repository_assets_dir,
};
pub use board::{
    ANIMATION_SCALE_ENV_VAR, ARROW_SCROLL_SPEED, BOARD_ACTION_DIAMETER, BOARD_ACTION_KINDS,
    BOARD_BACKGROUND, BOARD_TILT, BREATHING_AMPLITUDE, BREATHING_PERIOD, BlendMesh, BoardAction,
    BoardCamera, BoardDeparture, BoardFraming, BoardInput, BoardMovement, BoardPlayer, BoardScreen,
    CRITTER_PERIOD, CameraBounds, DEFAULT_ZOOM, DEPARTURE_SECONDS, DepartingEnemy, EnemyAlert,
    ExploreGhost, FIGURE_CANVAS, FIT_ZOOM_OUT, FOG_IMAGE, FORBIDDEN_COLOR, FORBIDDEN_IMAGE,
    HeroArrival, HeroArrivals, HeroMotion, HeroPart, HeroWalk, HexDrawing, HexScene, Hovered,
    ImageId, ImageLoad, ImagePaint, ImageWarnings, MAX_SCROLL_SECONDS, MAX_ZOOM, MIN_ZOOM,
    MONASTERY_BURNED_IMAGE, MegapolisSide, MoveMark, OVERLAY_MIN_ZOOM, Overlay, OverlayKind,
    RecruitMark, RuinPip, RuinTokenMark, SITE_CALL_SECONDS, SLAB_DEPTH, STANDING_HEIGHT, SVG_SIZES,
    ScenePart, ScenePoint, SeamGround, SeamKind, SiteCall, Slab, Sprite, TerrainBlends,
    TerrainSeam, TileOutline, WALK_STEP_SECONDS, ZOOM_STEP, animation_repaint, animation_scale,
    animation_time, blend_mesh, board_action_image, board_animated, board_images, board_players,
    board_screen, critter_scene, enemy_color, feature_color, feature_image, figure_image,
    flag_image, hero_color, hero_figure_image, hero_image, hero_parts, hero_piece_images,
    hex_center, hex_corners, illustration_paint, image_paint, image_uri, megapolis_image,
    night_veil, point_to_hex, relief_image, scene_images, scene_sprites, scenes_animated,
    seam_shares, shore_images, svg_size, terrain_color, terrain_image, time_of_day_image,
};
pub use card_flight::{
    CARD_FLIGHT_SECONDS, CardFlight, card_flight, flight_progress, wound_flights,
};
pub use client::{ClientSession, QuitWindow, WindowRequest, clock_seed};
pub use controls::{
    ControlButton, Controls, LoadLine, LoadWindow, Notice, controls_screen, load_window_screen,
};
pub use desktop_entry::{
    DESKTOP_MARK, DesktopError, DesktopInstall, desktop_entry, desktop_file_path,
    install_desktop_entry, theme_icon_path,
};
pub use enemy_text::{token_lines, token_name, token_names, token_values};
pub use explanation::{EXPLANATIONS, Explanation};
pub use frame::{FrameOutcome, FrameReport, MAX_STEPS_PER_FRAME, run_frame, run_frame_limited};
pub use human::{HumanHandle, HumanPlayer, HumanRequest, human_player};
pub use icon::{
    APP_ID, ICO_SIZES, ICON_SVG, IconError, WINDOW_ICON_SIZE, fullscreen_launch_size,
    icon_ico_path, render_icon, viewport, window_icon,
};
pub use icons::{
    COLOR_TAGS, CRYSTAL_EMPTY_IMAGE, ICON_MARKERS, Icon, IconButton, IconValue, TOKEN_EMPTY_IMAGE,
    ValuePiece, attack_icon, block_icon, colored_text, crystal_image, die_image, enemy_icon_value,
    hero_emblem, icon_pieces, icon_value, plain_text, token_image, ui_images,
};
pub use illustrations::{
    Illustration, IllustrationFamily, IllustrationIndex, card_illustration, hero_illustration,
    known_illustrations, unit_illustration,
};
pub use keys::{
    KEY_BINDINGS, KeyBinding, KeyModifier, KeyPlatform, hover_text, key_label, key_label_on,
    shortcut_label,
};
#[cfg(windows)]
pub use language::windows_system_language;
pub use language::{
    FALLBACK_LANGUAGE, UNIX_LOCALE_VARIABLES, apple_system_language, launch_catalog,
    locale_to_code, requested_language, system_language, unix_system_language,
    windows_language_id_to_code,
};
#[cfg(target_os = "macos")]
pub use language::{macos_preferred_language, macos_system_language};
pub use layout::{
    BandUv, CARD_GAP, CARD_HEIGHT, CARD_WIDTH, FanLayout, MIN_SECTION_WIDTH, SECTION_GAP,
    SKILLS_WIDTH, band_uv, bottom_section_widths, card_height, cards_per_row, fan_layout,
    row_width, section_gap, section_widths,
};
pub use logging::{
    ArcanumLogger, KEPT_PREVIOUS_LOGS, LOG_DIR_ENV_VAR, LOG_FILE_NAME, LOG_LEVEL_ENV_VAR,
    LevelChoice, LogDirChoice, LogDirSource, PreparedLogFile, choose_logs_dir, format_line,
    init_logging, install_panic_hook, is_enabled, macos_logs_dir, parse_level, prepare_log_file,
    rotate_log_files, startup_message, user_base_dir, user_logs_dir,
};
pub use menu_bar::{
    MenuBar, MenuEntry, MenuItem, MenuState, TurnProgress, TurnStep, TurnStepState, menu_bar,
};
pub use new_game::{
    AiLevelOption, CheckedOption, CityLevelButton, CityLevelOption, DummyHeroItem, DummyOption,
    HeroChoice, HeroSheet, InvalidSeed, MAX_PLAYERS, MegapolisLevel, MegapolisOption,
    NAME_MAX_CHARS, NewGameContext, NewGameForm, NewGameScreen, NewGameSheet, NewGameStep,
    OptionsSheet, OwnCardSheet, PlayerChip, PlayerCountButton, PlayerEntry, PlayerRow, PlayersStep,
    SEED_MAX_CHARS, ScenarioChoice, ScenarioSheet, SeatButtons, SeatChoice, SeatToggle, SheetFact,
    SheetSection, StartButton, StepTab, TutorialOption, dummy_hero, form_config, form_of,
    hero_sheet, name_ai_seats, new_game_screen, parse_seed, scenario_sheet, sheet_keys_of_hero,
    sheet_keys_of_scenario, sheet_keys_of_scenario_several, tutorial_applies,
};
pub use preferences::{
    AiSpeedOption, CONFIG_DIR_ENV_VAR, LanguageChoices, LanguageOption, PreferencesWindow,
    VolumeSlider, choose_config_dir, launch_preferences, preferences_window, user_config_dir,
    volume_value_label,
};
pub use prepared::{PreparedGame, PreparedGameError, prepare_game, take_load_argument};
pub use saves::{
    SAVE_DIR_ENV_VAR, SCORES_DIR_ENV_VAR, choose_saves_dir, choose_scores_dir, display_date,
    save_stem, saved_at, user_data_dir,
};
pub use screen::{
    AbilityButton, ActionButton, AiBanner, AiPauseBanner, AltarWindow, AnnouncePrompt,
    ArtifactPlay, AttendanceOption, AttendanceWindow, AwaitingConversion, BannerTag,
    BoardActionButton, BoardActionKind, BoostChoice, Button, CardChoiceWindow, CardInfo,
    CastChoice, CastDestination, CastPicks, CellMark, ChoiceCard, Clock, CombatChoice,
    CombatScreen, Command, CooperativeBanner, CooperativeDraft, CooperativeInvite,
    CooperativePanel, CrystalButton, CrystalChoice, CrystalGroup, DUMMY_FLIP_SECONDS, DamageButton,
    DamageGroup, DestinationChoice, DetailCell, DetailColumn, DetailConquest, DetailRow,
    DiscardChoice, DiscardPrompt, DiscardToggle, DuelAction, DuelFighter, DuelResult, DuelScreen,
    DuelTargetRow, DummyCrystals, DummyFlip, DummyPile, DummySection, EffectButton,
    EffectCondition, EffectFace, EndTurnChoice, EndTurnPrompt, EnemyCard, FameBar, GainChoice,
    GameScreen, GladeMenu, GladeOption, HandCard, HandOver, HealingButton, HeroPortrait, HeroSide,
    HistorySection, IconLine, InProgressPanel, InventoryLine, LevelChoiceWindow, LevelRow,
    MANA_MARK, ManaChoice, ManaPrompt, MeditationCard, MeditationWindow, OfferCardView,
    OfferColumn, OfferedSkillLine, OfferedSkills, OffersWindow, PILE_CELL_GAP,
    PILE_CELL_MIN_VISIBLE, PILE_CELL_WIDTH, PRIMARY_GUARD_SECONDS, PaidMana, PhaseStep,
    PickerColor, PileCell, PlayedLine, PreviousTurnWindow, PrimaryButton, ProposalRow,
    ProposalWindow, PurchaseButton, ReclaimLine, ReclaimMenu, ReclaimWindow, RecruitLine,
    RecruitPlace, RepetitionWindow, ReputationNote, RivalEffectLine, RivalEffects, RivalWindow,
    ScoreColumn, ScoreDetail, ScoreHeader, ScoreRow, ScoreTable, ScoreTableRow, ScoreWindow,
    ScoresWindow, ScreenMode, ScreenPhase, SetDiceChoice, SetDicePrompt, ShownHandView, SiteMenu,
    SkillChoice, SkillLine, SkillOffer, SkillsSection, SourceDie, SourceLine, StepState,
    StrongButton, SufferedNote, TacticCard, TacticDecision, TacticLine, TacticWindow, TokenButton,
    TokenChoice, TokenLine, TokenPicker, TokenView, TurnOrderCard, TurnOrderSection, UnitChip,
    UnitFace, UnitLine, UnitRow, UnitsSection, combat_screen, cooperative_entry_city,
    cooperative_hand_over, discard_window, duel_effect_targets, duel_shown_actions,
    dummy_discard_window, dummy_flip_animated, dummy_flip_pending, dummy_section_at, effect_text,
    game_screen, offers_window, offers_window_in, pile_cell_step, primary_armed,
    proposing_cooperative_assault, struck_enemies,
};
pub use session::{GameSession, Shortcut};
pub use sound::{button_clicks, combat_outcome, damage_waiting, game_outcome, situation_of};
pub use tutorial::{
    BubbleWord, StepKind, TUTORIAL_DUMMY, TUTORIAL_HERO, TUTORIAL_SCRIPT, TUTORIAL_SEED,
    TutorialBubble, TutorialStep, TutorialTarget, bubble_words, tutorial_config,
};
