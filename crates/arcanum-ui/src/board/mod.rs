//! Affichage du plateau de jeu (spec 011) : tout ce qui se calcule sans egui.
//! L'application ne fait que lire les entrées, appeler ces fonctions et dessiner le résultat.

mod animation;
mod camera;
mod critters;
mod fog;
mod geometry;
mod hero_arrivals;
mod hero_pose;
mod images;
mod overlays;
mod scene;
mod screen;
mod seams;
mod site_call;
mod site_scenes;

pub(crate) use animation::WALK_STEP;
pub use animation::{
    ANIMATION_SCALE_ENV_VAR, BREATHING_AMPLITUDE, BREATHING_PERIOD, BoardDeparture,
    DEPARTURE_SECONDS, DepartingEnemy, HeroWalk, WALK_STEP_SECONDS, animation_repaint,
    animation_scale, animation_time, board_animated,
};
pub use camera::{
    ARROW_SCROLL_SPEED, BOARD_TILT, BoardCamera, BoardFraming, CameraBounds, DEFAULT_ZOOM,
    FIT_ZOOM_OUT, MAX_SCROLL_SECONDS, MAX_ZOOM, MIN_ZOOM, STANDING_HEIGHT, ZOOM_STEP,
};
pub use critters::{CRITTER_PERIOD, critter_scene};
pub use geometry::{hex_center, hex_corners, point_to_hex};
pub use hero_arrivals::{HeroArrival, HeroArrivals};
pub use hero_pose::{FIGURE_CANVAS, HeroMotion, HeroPart, hero_parts, hero_piece_images};
pub use images::{
    BOARD_ACTION_KINDS, BOARD_BACKGROUND, FOG_IMAGE, FORBIDDEN_COLOR, FORBIDDEN_IMAGE, ImageId,
    ImageLoad, ImagePaint, ImageWarnings, MONASTERY_BURNED_IMAGE, MegapolisSide, SVG_SIZES,
    board_action_image, board_images, enemy_color, feature_color, feature_image, figure_image,
    flag_image, hero_color, hero_figure_image, hero_image, illustration_paint, image_paint,
    image_uri, megapolis_image, night_veil, relief_image, svg_size, terrain_color, terrain_image,
    time_of_day_image,
};
pub use overlays::{Overlay, OverlayKind};
pub use scene::{
    HexScene, ScenePart, ScenePoint, Sprite, scene_images, scene_sprites, scenes_animated,
};
pub use screen::{
    BOARD_ACTION_DIAMETER, BoardAction, BoardInput, BoardMovement, BoardPlayer, BoardScreen,
    EnemyAlert, ExploreGhost, HexDrawing, Hovered, MoveMark, OVERLAY_MIN_ZOOM, RecruitMark,
    RuinPip, RuinTokenMark, SLAB_DEPTH, Slab, TileOutline, board_players, board_screen,
};
pub(crate) use screen::{feature_key, terrain_key};
pub use seams::{
    BlendMesh, SeamGround, SeamKind, TerrainBlends, TerrainSeam, blend_mesh, seam_shares,
    shore_images,
};
pub use site_call::{SITE_CALL_SECONDS, SiteCall};
