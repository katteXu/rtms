mod anatomy;
mod coil;
use anatomy::{AnatomyView, ScalpSurface, spawn_anatomy, update_anatomy};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
};
use serde::Deserialize;
use std::{
    f32::consts::{PI, TAU},
    net::UdpSocket,
    time::Instant,
};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "NEURO / TMS · 3D Treatment Monitor".into(),
                resolution: (1440, 900).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.89, 0.93, 0.95)))
        .init_resource::<Treatment>()
        .init_resource::<Orbit>()
        .init_resource::<AnatomyView>()
        .insert_resource(Feed {
            socket: UdpSocket::bind("127.0.0.1:19780").ok().inspect(|s| {
                let _ = s.set_nonblocking(true);
            }),
            last: None,
            error: String::new(),
        })
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                receive,
                controls,
                tick,
                update_anatomy,
                scene,
                camera,
                hud,
                capture,
            )
                .chain(),
        )
        .run();
}

#[derive(Resource)]
struct Treatment {
    running: bool,
    elapsed: f32,
    phase: f32,
    field_time: f32,
    hz: f32,
    intensity: f32,
    pulses: u32,
    remainder: f32,
    target: Vec3,
    angle: f32,
    field: bool,
}
impl Default for Treatment {
    fn default() -> Self {
        Self {
            running: true,
            elapsed: 0.,
            phase: 0.,
            field_time: 0.,
            hz: 10.,
            intensity: 65.,
            pulses: 0,
            remainder: 0.,
            target: Vec3::new(-0.72, 0.85, 0.60),
            angle: 0.,
            field: true,
        }
    }
}
#[derive(Resource)]
struct Orbit {
    yaw: f32,
    pitch: f32,
    radius: f32,
    focus: Vec3,
}
impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: -0.45,
            pitch: 0.18,
            radius: 5.3,
            focus: Vec3::new(-0.48, -0.25, 0.),
        }
    }
}
#[derive(Resource)]
struct Feed {
    socket: Option<UdpSocket>,
    last: Option<Instant>,
    error: String,
}
#[derive(Deserialize)]
struct Telemetry {
    running: bool,
    frequency_hz: f32,
    intensity_percent: f32,
    pulses: u32,
    elapsed_seconds: f32,
    target: [f32; 3],
    angle_degrees: f32,
}
#[derive(Component)]
struct Coil;
#[derive(Component)]
struct Target;
#[derive(Component)]
struct Dashboard;

fn ellipsoid(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    scale: Vec3,
) -> Entity {
    commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(pos).with_scale(scale),
        ))
        .id()
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut anatomy: ResMut<AnatomyView>,
    mut gizmo_config: ResMut<GizmoConfigStore>,
) {
    gizmo_config
        .config_mut::<DefaultGizmoConfigGroup>()
        .0
        .line
        .width = 2.2;
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        bevy::pbr::ScreenSpaceAmbientOcclusion::default(),
        bevy::anti_alias::taa::TemporalAntiAliasing::default(),
        Transform::from_xyz(-3., 2., 6.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        PointLight {
            intensity: 430_000.,
            color: Color::srgb(1., 0.90, 0.80),
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(-4., 5., 4.),
    ));
    commands.spawn((
        PointLight {
            intensity: 450_000.,
            color: Color::srgb(0.60, 0.78, 1.),
            ..default()
        },
        Transform::from_xyz(3., 2., -3.),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 2500.,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.6, -0.5, 0.)),
    ));
    let sphere = meshes.add(Sphere::new(1.).mesh().uv(64, 48));
    spawn_anatomy(&mut commands, &mut meshes, &mut materials, &mut anatomy);
    coil::spawn_coil(&mut commands, &mut meshes, &mut materials);
    let hot = materials.add(StandardMaterial {
        base_color: Color::srgba(1., 0.66, 0.44, 0.50),
        emissive: LinearRgba::new(0.35, 0.12, 0.04, 1.),
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let id = ellipsoid(&mut commands, sphere, hot, Vec3::ZERO, Vec3::splat(0.12));
    commands.entity(id).insert(Target);
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 16.,
            ..default()
        },
        TextColor(Color::srgb(0.18, 0.29, 0.35)),
        Node {
            position_type: PositionType::Absolute,
            left: px(28),
            top: px(25),
            padding: UiRect::all(px(24)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.98, 0.99, 1., 0.94)),
        Dashboard,
    ));
    commands.spawn((Text::new("DRAG  Orbit    RIGHT DRAG  Pan    SCROLL  Zoom\n1 / 2 / 3  Head views    4  Surface    5  Brain detail\nH  Skin layers    K  Skull    C  Brain atlas    L  Open left hemisphere\nF  Field    SPACE  Pause    ARROWS + W/S  Coil    Q/E  Angle"), TextFont { font_size: 15., ..default() }, TextColor(Color::srgb(0.31, 0.43, 0.49)), Node { position_type: PositionType::Absolute, left: px(30), bottom: px(28), ..default() }));
    commands.spawn((
        Text::new("BodyParts3D / DBCLS · CC BY-SA 2.1 JP | Field illustration"),
        TextFont {
            font_size: 13.,
            ..default()
        },
        TextColor(Color::srgb(0.45, 0.53, 0.56)),
        Node {
            position_type: PositionType::Absolute,
            right: px(24),
            bottom: px(24),
            ..default()
        },
    ));
}

fn receive(mut feed: ResMut<Feed>, mut t: ResMut<Treatment>) {
    let mut buf = [0u8; 4096];
    for _ in 0..64 {
        let result = feed.socket.as_ref().map(|s| s.recv(&mut buf));
        match result {
            Some(Ok(n)) => match serde_json::from_slice::<Telemetry>(&buf[..n]) {
                Ok(v)
                    if v.frequency_hz.is_finite()
                        && v.intensity_percent.is_finite()
                        && v.elapsed_seconds.is_finite()
                        && v.angle_degrees.is_finite()
                        && v.target.iter().all(|x| x.is_finite()) =>
                {
                    t.running = v.running;
                    t.hz = v.frequency_hz.clamp(1., 50.);
                    t.intensity = v.intensity_percent.clamp(0., 100.);
                    t.pulses = v.pulses;
                    t.elapsed = v.elapsed_seconds.max(0.);
                    t.target =
                        Vec3::from_array(v.target).clamp(Vec3::splat(-1.3), Vec3::splat(1.3));
                    t.angle = v.angle_degrees.to_radians();
                    feed.last = Some(Instant::now());
                    feed.error.clear();
                }
                _ => feed.error = "Invalid telemetry packet".into(),
            },
            _ => break,
        }
    }
}
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut t: ResMut<Treatment>,
    feed: Res<Feed>,
    mut orbit: ResMut<Orbit>,
    mut anatomy: ResMut<AnatomyView>,
) {
    if std::env::var_os("TMS_CAPTURE").is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::Digit1)
        || keys.just_pressed(KeyCode::Digit2)
        || keys.just_pressed(KeyCode::Digit3)
    {
        anatomy.brain_only = false;
        orbit.focus = Vec3::new(-0.48, -0.25, 0.);
        orbit.radius = 5.3;
        orbit.yaw = if keys.just_pressed(KeyCode::Digit2) {
            -PI / 2.
        } else {
            0.
        };
        orbit.pitch = if keys.just_pressed(KeyCode::Digit3) {
            1.4
        } else {
            0.1
        };
    }
    if keys.just_pressed(KeyCode::Digit4) {
        anatomy.brain_only = false;
        anatomy.skin = 0;
        *orbit = Orbit::default();
    }
    if keys.just_pressed(KeyCode::Digit5) {
        anatomy.brain_only = true;
        orbit.focus = Vec3::new(-0.4, 0., 0.);
        orbit.radius = 4.8;
        orbit.yaw = -0.65;
        orbit.pitch = 0.25;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        anatomy.skin = (anatomy.skin + 1) % 3;
    }
    if keys.just_pressed(KeyCode::KeyK) {
        anatomy.skull = !anatomy.skull;
    }
    if keys.just_pressed(KeyCode::KeyC) {
        anatomy.atlas = !anatomy.atlas;
    }
    if keys.just_pressed(KeyCode::KeyL) {
        anatomy.left_open = !anatomy.left_open;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        t.field = !t.field;
    }
    if feed.last.is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        t.running = !t.running;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        *t = Treatment::default();
    }
    let step = time.delta_secs() * 0.5;
    if keys.pressed(KeyCode::ArrowLeft) {
        t.target.x -= step;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        t.target.x += step;
    }
    if keys.pressed(KeyCode::ArrowUp) {
        t.target.z -= step;
    }
    if keys.pressed(KeyCode::ArrowDown) {
        t.target.z += step;
    }
    if keys.pressed(KeyCode::KeyW) {
        t.target.y += step;
    }
    if keys.pressed(KeyCode::KeyS) {
        t.target.y -= step;
    }
    t.target.y = t.target.y.clamp(-0.2, 1.3);
    t.target.x = t.target.x.clamp(-0.85, 0.85);
    t.target.z = t.target.z.clamp(-0.7, 0.85);
    if keys.pressed(KeyCode::KeyQ) {
        t.angle += step;
    }
    if keys.pressed(KeyCode::KeyE) {
        t.angle -= step;
    }
    if keys.just_pressed(KeyCode::Equal) {
        t.intensity = (t.intensity + 5.).min(100.);
    }
    if keys.just_pressed(KeyCode::Minus) {
        t.intensity = (t.intensity - 5.).max(0.);
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        t.hz = (t.hz + 1.).min(50.);
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        t.hz = (t.hz - 1.).max(1.);
    }
}
fn tick(time: Res<Time>, feed: Res<Feed>, mut t: ResMut<Treatment>) {
    let live = feed
        .last
        .is_some_and(|last| last.elapsed().as_secs_f32() < 2.);
    if t.running && (feed.last.is_none() || live) {
        t.field_time += time.delta_secs();
        t.phase = (t.phase + time.delta_secs() * t.hz.min(3.)) % 1.;
        if feed.last.is_none() {
            t.elapsed += time.delta_secs();
            t.remainder += time.delta_secs() * t.hz;
            let count = t.remainder.floor() as u32;
            t.pulses += count;
            t.remainder -= count as f32;
        }
    }
    if std::env::var_os("TMS_CAPTURE").is_some() {
        if let Ok(seconds) = std::env::var("TMS_FIELD_TIME") {
            if let Ok(seconds) = seconds.parse::<f32>() {
                t.field_time = seconds;
            }
        }
    }
}
fn scene(
    t: Res<Treatment>,
    scalp: Res<ScalpSurface>,
    anatomy: Res<AnatomyView>,
    mut cached_contact: Local<Option<(Vec3, Vec3, Vec3)>>,
    mut coils: Query<(&mut Transform, &mut Visibility), (With<Coil>, Without<Target>)>,
    mut targets: Query<(&mut Transform, &mut Visibility), (With<Target>, Without<Coil>)>,
    mut gizmos: Gizmos,
) {
    if cached_contact.is_none_or(|(request, _, _)| request != t.target) {
        let (position, normal) = scalp.contact(t.target).unwrap_or((t.target, Vec3::Y));
        *cached_contact = Some((t.target, position, normal));
    }
    let (_, contact, normal) = cached_contact.unwrap();
    let rotation = Quat::from_rotation_arc(Vec3::Y, normal) * Quat::from_rotation_y(t.angle);
    let center = contact + normal * 0.10;
    for (mut tr, mut visibility) in &mut coils {
        *visibility = if anatomy.brain_only {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        tr.translation = center;
        tr.rotation = rotation;
    }
    for (mut tr, mut visibility) in &mut targets {
        *visibility = if anatomy.brain_only {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        tr.translation = contact - normal * 0.18;
        tr.scale = Vec3::splat(0.10 + (1. - t.phase) * t.intensity / 900.);
    }
    if !t.field || anatomy.brain_only {
        return;
    }
    // Continuous circulating tracers and tapered moving trails on paired loops.
    // These illustrate the pulse flow; they are not a physical field solution.
    let gain = 0.35 + t.intensity / 160.;
    for side in [-1., 1.] {
        for band in 0..5 {
            let radius = 0.23 + band as f32 * 0.077;
            let depth = (band as f32 - 2.) * 0.085;
            let path = |u: f32| {
                let a = u * TAU;
                center
                    + rotation
                        * Vec3::new(
                            side * (0.27 + radius * a.cos()),
                            radius * 0.90 * a.sin() - 0.08,
                            depth * a.sin(),
                        )
            };
            let color = if band % 2 == 0 {
                Color::srgba(0.31, 0.64, 0.70, 0.45 * gain)
            } else {
                Color::srgba(0.55, 0.57, 0.78, 0.42 * gain)
            };
            gizmos.linestrip((0..=96).map(|i| path(i as f32 / 96.)), color);
            for tracer in 0..3 {
                let progress =
                    (t.field_time * 0.38 + tracer as f32 / 3. + band as f32 * 0.07).fract();
                let direction = side;
                for segment in 0..14 {
                    let u = direction * (progress - segment as f32 * 0.004);
                    let alpha = (1. - segment as f32 / 14.) * gain;
                    gizmos.line(
                        path(u),
                        path(u - direction * 0.004),
                        Color::srgba(0.15, 0.55, 0.62, alpha),
                    );
                }
                let u = direction * progress;
                let point = path(u);
                gizmos.sphere(
                    Isometry3d::from_translation(point),
                    0.013,
                    Color::srgba(0.29, 0.68, 0.71, 0.85 * gain),
                );
                let tangent = (point - path(u - direction * 0.008)).normalize_or_zero();
                let wing = normal.cross(tangent).normalize_or_zero() * 0.018;
                gizmos.line(
                    point,
                    point - tangent * 0.045 + wing,
                    Color::srgba(0.16, 0.53, 0.61, 0.8),
                );
                gizmos.line(
                    point,
                    point - tangent * 0.045 - wing,
                    Color::srgba(0.16, 0.53, 0.61, 0.8),
                );
            }
        }
    }
    // Three soft waves travel from the coil plane into the target tissue.
    for layer in 0..3 {
        let p = (t.field_time * 0.72 + layer as f32 / 3.).fract();
        let wave_center = contact - normal * (0.04 + p * 0.37);
        let radius = 0.09 + p * 0.29;
        gizmos.circle(
            Isometry3d::new(wave_center, Quat::from_rotation_arc(Vec3::Z, normal)),
            radius,
            Color::srgba(0.87, 0.60, 0.42, (1. - p) * 0.50 * gain),
        );
    }
}
fn camera(
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut orbit: ResMut<Orbit>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    let interactive = std::env::var_os("TMS_CAPTURE").is_none();
    if interactive && mouse.pressed(MouseButton::Left) {
        orbit.yaw -= motion.delta.x * 0.006;
        orbit.pitch = (orbit.pitch + motion.delta.y * 0.006).clamp(-1.35, 1.45);
    }
    if interactive {
        orbit.radius = (orbit.radius - scroll.delta.y * 0.25).clamp(2.5, 9.);
    }
    if interactive && mouse.pressed(MouseButton::Right) {
        let rotation = Quat::from_euler(EulerRot::YXZ, orbit.yaw, -orbit.pitch, 0.);
        let pan = rotation * Vec3::new(-motion.delta.x, motion.delta.y, 0.) * orbit.radius * 0.001;
        orbit.focus += pan;
    }
    for mut tr in &mut cameras {
        let focus = orbit.focus;
        tr.translation = focus
            + Vec3::new(
                orbit.yaw.sin() * orbit.pitch.cos(),
                orbit.pitch.sin(),
                orbit.yaw.cos() * orbit.pitch.cos(),
            ) * orbit.radius;
        tr.look_at(focus, Vec3::Y);
    }
}
fn hud(
    t: Res<Treatment>,
    feed: Res<Feed>,
    anatomy: Res<AnatomyView>,
    mut text: Query<&mut Text, With<Dashboard>>,
) {
    let source = match feed.last {
        Some(last) if last.elapsed().as_secs_f32() < 2. => "LIVE / UDP",
        Some(_) => "SIGNAL LOST / HOLD",
        None => "DEMO / SIMULATED",
    };
    let status = if t.running { "RUNNING" } else { "PAUSED" };
    for mut text in &mut text {
        **text = format!(
            "N E U R O   /   T M S\n3D TREATMENT MONITOR\n\n{source}\n\nSESSION    {status}\nTIME       {:02}:{:02}\nPULSES     {:05}\nFREQUENCY  {:.0} Hz\nINTENSITY  {:.0} %\n\nCOIL POSITION\nX {:+.2}  Y {:+.2}  Z {:+.2}\nANGLE      {:.0} deg\n\nANATOMY / BodyParts3D\n{} structures / {}k triangles\nSkin: {}\nAtlas: {}  |  Skull: {}\n\nVisual pulse capped at 3 Hz\n{}",
            t.elapsed as u32 / 60,
            t.elapsed as u32 % 60,
            t.pulses,
            t.hz,
            t.intensity,
            t.target.x,
            t.target.y,
            t.target.z,
            t.angle.to_degrees(),
            anatomy.count,
            anatomy.triangles / 1000,
            ["Surface", "Transparent", "Hidden"][anatomy.skin as usize],
            if anatomy.atlas { "ON" } else { "OFF" },
            if anatomy.skull { "ON" } else { "OFF" },
            if feed.socket.is_none() {
                "UDP port unavailable"
            } else {
                &feed.error
            }
        );
    }
}

// Capture the application render for visual regression checks without OS automation.
fn capture(
    mut commands: Commands,
    mut frames: Local<u32>,
    mut exit: MessageWriter<AppExit>,
    mut orbit: ResMut<Orbit>,
    mut anatomy: ResMut<AnatomyView>,
) {
    let Ok(path) = std::env::var("TMS_CAPTURE") else {
        return;
    };
    *frames += 1;
    if *frames < 90 {
        match std::env::var("TMS_VIEW").as_deref() {
            Ok("surface") => {
                *orbit = Orbit::default();
                anatomy.skin = 0;
            }
            Ok("brain") => {
                anatomy.brain_only = true;
                anatomy.atlas = true;
                orbit.focus = Vec3::new(-0.4, 0., 0.);
                orbit.radius = 4.8;
            }
            _ => {
                *orbit = Orbit::default();
            }
        }
    }
    if *frames == 90 {
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(path));
    }
    if *frames == 140 {
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod animation_tests {
    use super::*;
    use std::time::Duration;

    fn advance(running: bool, last: Option<Instant>) -> (f32, u32) {
        let mut app = App::new();
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_millis(100));
        app.insert_resource(time)
            .insert_resource(Treatment {
                running,
                ..default()
            })
            .insert_resource(Feed {
                socket: None,
                last,
                error: String::new(),
            })
            .add_systems(Update, tick);
        app.update();
        let state = app.world().resource::<Treatment>();
        (state.field_time, state.pulses)
    }

    #[test]
    fn field_motion_advances_with_simulation() {
        let (motion, pulses) = advance(true, None);
        assert!((motion - 0.1).abs() < 1e-6);
        assert_eq!(pulses, 1);
    }

    #[test]
    fn paused_or_disconnected_field_stays_frozen() {
        assert_eq!(advance(false, None), (0., 0));
        assert_eq!(
            advance(true, Some(Instant::now() - Duration::from_secs(3))),
            (0., 0)
        );
    }
}
