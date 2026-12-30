//! Couche Bevy : fenêtre, clavier et souris, HUD. Toute la logique de jeu est dans
//! `recidive::sim`, avancée ici à pas fixe (60 Hz) ; le dessin est dans
//! `render`.

mod render;
#[cfg_attr(target_arch = "wasm32", path = "sound_web.rs")]
mod sound;

use bevy::camera::ScalingMode;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow, WindowResolution};
#[cfg(not(target_arch = "wasm32"))]
use bevy::window::{MonitorSelection, WindowMode};

use recidive::audio::music::Cue;
use recidive::sim::{DT, Game, HALF_H, HALF_W, Input, Mode};

use render::Viewport;

/// Demi-dimensions de la vue, plus petite que la salle. Une fenêtre plus
/// large ou plus haute que 4:3 en montre davantage, jamais moins.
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
    bomb: bool,
    add_time: bool,
}

/// Ce que le joueur a coupé.
#[derive(Resource, Default)]
struct Muted {
    music: bool,
    sounds: bool,
}

/// Point visé par la souris, en coordonnées de l'arène.
#[derive(Resource, Default)]
struct Aim(Vec2);

/// Centre de la vue dans la salle, sans le tremblement d'écran.
#[derive(Resource, Default)]
struct Focus(Vec2);

/// Demi-dimensions de la salle visibles dans la fenêtre actuelle.
#[derive(Resource)]
struct View(Vec2);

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
        .init_resource::<Muted>()
        .init_resource::<Aim>()
        .init_resource::<Focus>()
        .insert_resource(View(VIEW_HALF))
        .add_systems(Startup, (setup, start_audio))
        .add_systems(
            Update,
            (
                #[cfg(not(target_arch = "wasm32"))]
                toggle_fullscreen,
                latch_input,
                fit_view,
                follow_archer,
                track_cursor,
                draw,
                update_hud,
                conduct,
            )
                .chain(),
        )
        .add_systems(FixedUpdate, step)
        .run();
}

/// DejaVu Serif (licence Bitstream Vera, voir `assets/fonts`) : la police par
/// défaut de Bevy n'a pas les lettres accentuées.
const FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSerif.ttf");

fn setup(
    mut commands: Commands,
    mut gizmo_store: ResMut<GizmoConfigStore>,
    mut fonts: ResMut<Assets<Font>>,
) {
    // Elle remplace la police par défaut, pour tous les textes.
    fonts
        .insert(&Handle::<Font>::default(), Font::from_bytes(FONT.to_vec()))
        .expect("la poignée de la police par défaut est valide");
    let (config, _) = gizmo_store.config_mut::<DefaultGizmoConfigGroup>();
    config.line.width = 2.0;

    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: VIEW_HALF.x * 2.0,
                min_height: VIEW_HALF.y * 2.0,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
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
    "P : pause    M : musique    B : bruitages    F11 : plein écran"
} else {
    "P : pause    M : musique    B : bruitages\nF11 : plein écran    Échap : quitter"
};

/// Déplacement : flèches, ou ZQSD en AZERTY (WASD en QWERTY : ce sont les
/// mêmes touches physiques). Tir : clic gauche. Lent : clic droit ou Maj.
/// Arme : Espace, E ou molette. Bombe : F ou clic du milieu.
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
) {
    latch.switch_weapon |= keys.any_just_pressed(SWITCH_KEYS) || scroll.delta.y != 0.0;
    latch.start |= mouse.just_pressed(MouseButton::Left)
        || keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::Space);
    latch.bomb |= keys.just_pressed(KeyCode::KeyF) || mouse.just_pressed(MouseButton::Middle);
    latch.pause |= keys.just_pressed(KeyCode::KeyP);
    latch.add_time |= keys.just_pressed(KeyCode::KeyT);
}

/// F11 bascule en plein écran. Échap en sort, puis quitte le jeu. Dans le
/// navigateur, c'est la page (`web/index.html`) qui s'en charge, et on ne
/// quitte pas : cela laisserait une page figée.
#[cfg(not(target_arch = "wasm32"))]
fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (toggle, escape) = (
        keys.just_pressed(KeyCode::F11),
        keys.just_pressed(KeyCode::Escape),
    );
    if !toggle && !escape {
        return;
    }
    let Ok(mut window) = window.single_mut() else {
        return;
    };
    if window.mode != WindowMode::Windowed {
        window.mode = WindowMode::Windowed;
    } else if toggle {
        window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
    } else {
        exit.write(AppExit::Success);
    }
}

/// Adapte la vue et la taille des textes à la fenêtre ; même règle que le
/// `ScalingMode::AutoMin` de la caméra.
fn fit_view(
    window: Query<&Window, With<PrimaryWindow>>,
    mut view: ResMut<View>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = window.single() else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    // Fenêtre réduite : rien à cadrer.
    if size.min_element() < 1.0 {
        return;
    }
    let zoom = (size / (2.0 * VIEW_HALF)).min_element();
    view.0 = size / (2.0 * zoom);
    if ui_scale.0 != zoom {
        ui_scale.0 = zoom;
    }
}

/// La caméra suit l'archer en douceur, sans jamais montrer l'extérieur de
/// la salle.
fn follow_archer(sim: Res<Sim>, time: Res<Time>, view: Res<View>, mut focus: ResMut<Focus>) {
    let game = &sim.0;
    let goal = match game.mode {
        Mode::Title => Vec2::ZERO,
        _ => game.player.pos,
    };
    let blend = 1.0 - (-CAMERA_FOLLOW * time.delta_secs()).exp();
    // Écran très large : la salle entière tient, la vue reste centrée.
    let limit = (Vec2::new(HALF_W, HALF_H) - view.0).max(Vec2::ZERO);
    focus.0 = focus.0.lerp(goal, blend).clamp(-limit, limit);
}

/// Convertit la position du curseur en coordonnées de la salle, à partir du
/// centre de la vue (tremblement exclu). Hors fenêtre, la dernière visée est
/// conservée.
fn track_cursor(
    window: Query<&Window, With<PrimaryWindow>>,
    focus: Res<Focus>,
    view: Res<View>,
    mut aim: ResMut<Aim>,
) {
    let Ok(window) = window.single() else {
        return;
    };
    if let Some(cursor) = window.cursor_position() {
        let size = Vec2::new(window.width(), window.height());
        let offset = (cursor - size / 2.0) * (2.0 * view.0 / size);
        aim.0 = focus.0 + Vec2::new(offset.x, -offset.y);
    }
}

fn step(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    aim: Res<Aim>,
    muted: Res<Muted>,
    audio: Option<Res<sound::Audio>>,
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
        bomb: std::mem::take(&mut latch.bomb),
        pause: std::mem::take(&mut latch.pause),
        add_time: std::mem::take(&mut latch.add_time),
    };
    sim.0.step(DT, &input);
    if let Some(audio) = audio.filter(|_| !muted.sounds) {
        for &s in &sim.0.sounds {
            audio.send(sound::Order::Play(s));
        }
    }
}

fn draw(
    sim: Res<Sim>,
    time: Res<Time>,
    aim: Res<Aim>,
    focus: Res<Focus>,
    visible: Res<View>,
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
        half: visible.0,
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
                "BOUGIE {:4.1}\nBUTIN {}\n{} · mue {}\n{}\nBOMBES {}",
                game.clock,
                game.score,
                game.genome.stage_name(),
                game.generation(),
                game.player.weapon.label(),
                match game.bombs {
                    0 => "—".to_string(),
                    n => "●".repeat(n as usize),
                }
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
                Espace / molette : arc ou arbalète    F / clic du milieu : bombe\n\
                Potions : +10 s de bougie\n\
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

fn start_audio(mut commands: Commands) {
    match sound::start() {
        Some(audio) => commands.insert_resource(audio),
        None => warn!("ni pw-cat ni aplay : le jeu sera muet"),
    }
}

/// Le morceau qui va avec l'état du jeu. M coupe ou remet la musique, B les
/// bruitages ; la musique baisse pendant la pause.
fn conduct(
    sim: Res<Sim>,
    keys: Res<ButtonInput<KeyCode>>,
    audio: Option<Res<sound::Audio>>,
    mut muted: ResMut<Muted>,
    mut sent: Local<Option<(Cue, f32)>>,
) {
    // La touche marquée M : KeyM en QWERTY, Semicolon en AZERTY.
    muted.music ^= keys.any_just_pressed([KeyCode::KeyM, KeyCode::Semicolon]);
    muted.sounds ^= keys.just_pressed(KeyCode::KeyB);
    let Some(audio) = audio else {
        return;
    };
    let game = &sim.0;
    let cue = match game.mode {
        Mode::Title => Cue::Title,
        Mode::Fight => Cue::Fight(game.generation()),
        Mode::Interlude { .. } => Cue::Moult,
        Mode::Over => Cue::Over,
    };
    let volume = match (muted.music, game.paused) {
        (true, _) => 0.0,
        (false, true) => 0.35,
        (false, false) => 1.0,
    };
    if *sent != Some((cue, volume)) {
        audio.send(sound::Order::Cue(cue));
        audio.send(sound::Order::Volume(volume));
        *sent = Some((cue, volume));
    }
}
