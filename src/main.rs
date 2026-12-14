//! Couche Bevy : fenêtre, clavier et souris, HUD. Toute la logique de jeu est dans
//! `recidive::sim`, avancée ici à pas fixe (60 Hz) ; le dessin est dans
//! `render`.

mod render;

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow, WindowResolution};

use recidive::sim::{DT, Game, HALF_H, HALF_W, Input, Mode};

use render::Viewport;

/// Demi-dimensions de la fenêtre, plus petite que la salle.
const VIEW_HALF: Vec2 = Vec2::new(480.0, 360.0);
/// Raideur du suivi de caméra (par seconde).
const CAMERA_FOLLOW: f32 = 8.0;

const PARCHMENT: Color = Color::srgb(0.93, 0.87, 0.72);

#[derive(Resource)]
struct Sim(Game);

/// Fronts montants captés à chaque image, consommés au pas fixe suivant
/// (une image peut ne contenir aucun pas fixe, ou plusieurs).
#[derive(Resource, Default)]
struct Latch {
    switch_weapon: bool,
    start: bool,
    pause: bool,
    add_time: bool,
}

/// Point visé par la souris, en coordonnées de l'arène.
#[derive(Resource, Default)]
struct Aim(Vec2);

/// Centre de la vue dans la salle, sans le tremblement d'écran.
#[derive(Resource, Default)]
struct Focus(Vec2);

#[derive(Component)]
struct HudText;

#[derive(Component)]
struct CenterText;

/// Filtre du texte de HUD : les deux textes sont disjoints pour Bevy.
type HudOnly = (With<HudText>, Without<CenterText>);

/// Le mode développeur s'active avec `--dev` ou la variable `RECIDIVE_DEV`.
fn new_game(seed: u64) -> Game {
    let mut game = Game::new(seed);
    game.dev_mode =
        std::env::args().any(|a| a == "--dev") || std::env::var_os("RECIDIVE_DEV").is_some();
    game
}

/// Graine de la partie, tirée de l'horloge.
#[cfg(not(target_arch = "wasm32"))]
fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

/// `SystemTime::now` n'existe pas dans le navigateur : on prend
/// `Date.now()`, en millisecondes.
#[cfg(target_arch = "wasm32")]
fn seed() -> u64 {
    js_sys::Date::now() as u64
}

fn main() {
    let seed = seed();
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Récidive".into(),
                resolution: WindowResolution::new(
                    (VIEW_HALF.x * 2.0) as u32,
                    (VIEW_HALF.y * 2.0) as u32,
                ),
                resizable: false,
                // Web : le jeu dessine dans le <canvas> de `web/index.html`.
                #[cfg(target_arch = "wasm32")]
                canvas: Some("#recidive".into()),
                ..default()
            }),
            // Le curseur système est remplacé par un réticule dessiné.
            primary_cursor_options: Some(CursorOptions {
                visible: false,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(render::BACKGROUND))
        .insert_resource(Time::<Fixed>::from_hz(f64::from(1.0 / DT)))
        .insert_resource(Sim(new_game(seed)))
        .init_resource::<Latch>()
        .init_resource::<Aim>()
        .init_resource::<Focus>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (latch_input, follow_archer, track_cursor, draw, update_hud).chain(),
        )
        .add_systems(FixedUpdate, step)
        .run();
}

fn setup(mut commands: Commands, mut gizmo_store: ResMut<GizmoConfigStore>) {
    let (config, _) = gizmo_store.config_mut::<DefaultGizmoConfigGroup>();
    config.line.width = 2.0;

    commands.spawn(Camera2d);
    commands.spawn((
        HudText,
        Text::new(""),
        TextFont::from_font_size(17.0),
        TextColor(PARCHMENT),
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            left: px(40),
            ..default()
        },
    ));
    commands.spawn((
        CenterText,
        Text::new(""),
        TextFont::from_font_size(20.0),
        TextColor(PARCHMENT),
        TextLayout::justify(Justify::Center),
        Node {
            position_type: PositionType::Absolute,
            top: percent(30),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
}

/// On ne quitte pas un jeu dans le navigateur : seule la pause reste.
const PAUSE_QUIT: &str = if cfg!(target_arch = "wasm32") {
    "P : pause"
} else {
    "P : pause    Échap : quitter"
};

/// Déplacement : flèches, ou ZQSD en AZERTY (WASD en QWERTY : ce sont les
/// mêmes touches physiques). Tir : clic gauche. Lent : clic droit ou Maj.
/// Arme : Espace, E ou molette.
const LEFT: [KeyCode; 2] = [KeyCode::ArrowLeft, KeyCode::KeyA];
const RIGHT: [KeyCode; 2] = [KeyCode::ArrowRight, KeyCode::KeyD];
const UP: [KeyCode; 2] = [KeyCode::ArrowUp, KeyCode::KeyW];
const DOWN: [KeyCode; 2] = [KeyCode::ArrowDown, KeyCode::KeyS];
const FOCUS_KEYS: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
const SWITCH_KEYS: [KeyCode; 2] = [KeyCode::Space, KeyCode::KeyE];

fn latch_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    mut latch: ResMut<Latch>,
    mut exit: MessageWriter<AppExit>,
) {
    // Pas dans le navigateur : arrêter le jeu y laisserait une page figée.
    if cfg!(not(target_arch = "wasm32")) && keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    latch.switch_weapon |= keys.any_just_pressed(SWITCH_KEYS) || scroll.delta.y != 0.0;
    latch.start |= mouse.just_pressed(MouseButton::Left)
        || keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::Space);
    latch.pause |= keys.just_pressed(KeyCode::KeyP);
    latch.add_time |= keys.just_pressed(KeyCode::KeyT);
}

/// La caméra suit l'archer en douceur, sans jamais montrer l'extérieur de
/// la salle.
fn follow_archer(sim: Res<Sim>, time: Res<Time>, mut focus: ResMut<Focus>) {
    let game = &sim.0;
    let goal = match game.mode {
        Mode::Title => Vec2::ZERO,
        _ => game.player.pos,
    };
    let blend = 1.0 - (-CAMERA_FOLLOW * time.delta_secs()).exp();
    let limit = Vec2::new(HALF_W, HALF_H) - VIEW_HALF;
    focus.0 = focus.0.lerp(goal, blend).clamp(-limit, limit);
}

/// Convertit la position du curseur en coordonnées de la salle, à partir du
/// centre de la vue (tremblement exclu). Hors fenêtre, la dernière visée est
/// conservée.
fn track_cursor(
    window: Query<&Window, With<PrimaryWindow>>,
    focus: Res<Focus>,
    mut aim: ResMut<Aim>,
) {
    let Ok(window) = window.single() else {
        return;
    };
    if let Some(cursor) = window.cursor_position() {
        let size = Vec2::new(window.width(), window.height());
        let offset = (cursor - size / 2.0) * (2.0 * VIEW_HALF / size);
        aim.0 = focus.0 + Vec2::new(offset.x, -offset.y);
    }
}

fn step(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    aim: Res<Aim>,
    mut latch: ResMut<Latch>,
    mut sim: ResMut<Sim>,
) {
    let axis = Vec2::new(
        f32::from(keys.any_pressed(RIGHT)) - f32::from(keys.any_pressed(LEFT)),
        f32::from(keys.any_pressed(UP)) - f32::from(keys.any_pressed(DOWN)),
    );
    let input = Input {
        axis,
        aim: aim.0,
        fire: mouse.pressed(MouseButton::Left),
        focus: mouse.pressed(MouseButton::Right) || keys.any_pressed(FOCUS_KEYS),
        switch_weapon: std::mem::take(&mut latch.switch_weapon),
        start: std::mem::take(&mut latch.start),
        pause: std::mem::take(&mut latch.pause),
        add_time: std::mem::take(&mut latch.add_time),
    };
    sim.0.step(DT, &input);
}

fn draw(
    sim: Res<Sim>,
    time: Res<Time>,
    aim: Res<Aim>,
    focus: Res<Focus>,
    mut gizmos: Gizmos,
    mut camera: Query<&mut Transform, With<Camera2d>>,
) {
    let game = &sim.0;
    let t = time.elapsed_secs();
    if let Ok(mut cam) = camera.single_mut() {
        let shake = Vec2::new((t * 91.0).sin(), (t * 77.0).cos()) * game.shake.min(20.0);
        cam.translation = (focus.0 + shake).extend(cam.translation.z);
    }
    let view = Viewport {
        center: focus.0,
        half: VIEW_HALF,
    };
    render::draw_scene(&mut gizmos, game, t, &view);
    render::draw_crosshair(&mut gizmos, aim.0, game.player.weapon);
}

fn update_hud(
    sim: Res<Sim>,
    mut hud: Query<(&mut Text, &mut TextColor), HudOnly>,
    mut center: Query<&mut Text, (With<CenterText>, Without<HudText>)>,
) {
    let game = &sim.0;
    if let Ok((mut text, mut color)) = hud.single_mut() {
        text.0 = match game.mode {
            Mode::Title => format!("RECORD {}", game.best),
            _ => format!(
                "BOUGIE {:4.1}\nBUTIN {}\n{} · mue {}\n{}",
                game.clock,
                game.score,
                game.genome.stage_name(),
                game.generation(),
                game.player.weapon.label()
            ),
        };
        if game.dev_mode {
            text.0
                .push_str("\n\nMODE DÉVELOPPEUR\nT : +15 s (hors record)");
        }
        color.0 = if game.clock < 15.0 && game.mode == Mode::Fight {
            render::WARNING
        } else {
            PARCHMENT
        };
    }
    if let Ok(mut text) = center.single_mut() {
        text.0 = match &game.mode {
            Mode::Title => format!(
                "RÉCIDIVE\n\n\
                Au fond du donjon, l'Araignée revient toujours,\n\
                plus forte là où vous l'avez blessée.\n\
                Tenez tant que brûle la bougie.\n\n\
                ZQSD / flèches : se déplacer    Souris : viser\n\
                Clic gauche : tirer    Clic droit / Maj : pas lent\n\
                Espace / molette : arc ou arbalète\n\
                {PAUSE_QUIT}\n\n\
                Cliquez pour prendre les armes"
            ),
            Mode::Interlude {
                mutations,
                kill_time,
                ..
            } => {
                let mut s = format!(
                    "L'ARAIGNÉE EST TOMBÉE EN {kill_time:.1} s\n\n\
                     Elle mue et revient : {} (mue {})\n\n",
                    game.genome.stage_name().to_uppercase(),
                    game.generation()
                );
                for m in mutations {
                    s.push_str(&format!("{m}\n"));
                }
                s
            }
            Mode::Over => format!(
                "LA BOUGIE S'EST ÉTEINTE\n\n\
                 L'Araignée a atteint le stade : {} (mue {})\nButin : {}\nRecord : {}\n\n\
                 Cliquez pour reprendre la garde",
                game.genome.stage_name(),
                game.generation(),
                game.score,
                game.best
            ),
            Mode::Fight if game.paused => "PAUSE".to_string(),
            Mode::Fight => String::new(),
        };
    }
}
