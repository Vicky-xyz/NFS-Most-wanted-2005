use crate::gfx::{RimMats, Tex, WaterMats};
use crate::places::Places;
use crate::track::{right, yaw_of, Track};
use bevy::math::Affine2;
use bevy::pbr::{CascadeShadowConfigBuilder, DistanceFog, FogFalloff};
use bevy::prelude::*;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.45, 0.6, 0.85)))
            .insert_resource(AmbientLight {
                color: Color::WHITE,
                brightness: 400.0,
                ..default()
            })
            .insert_resource(DayNight {
                hour: 17.0,
                rain: false,
            })
            .init_resource::<Obstacles>()
            .add_systems(Startup, build_world)
            .add_systems(Update, (update_environment, wave_flags));
    }
}

/// Time of day (0..24) and weather.
#[derive(Resource)]
pub struct DayNight {
    pub hour: f32,
    pub rain: bool,
}

/// Static collision shapes on the XZ plane: circles (centre, radius), boxes (centre, half size).
#[derive(Resource, Default)]
pub struct Obstacles {
    pub circles: Vec<(Vec2, f32)>,
    pub boxes: Vec<(Vec2, Vec2)>,
}

#[derive(Component)]
pub struct Sun;

#[derive(Component)]
struct Flag {
    phase: f32,
    yaw: f32,
}

#[derive(Resource)]
struct RoadMat(Handle<StandardMaterial>);

/// Cheap deterministic 0..1 value from an integer (no RNG crate needed).
fn rnd(i: i32, salt: i32) -> f32 {
    let mut h = (i.wrapping_mul(73_856_093) ^ salt.wrapping_mul(19_349_663)) as u32;
    h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
    h ^= h >> 13;
    (h & 0xffff) as f32 / 65535.0
}

#[allow(clippy::too_many_arguments)]
pub fn build_world(
    mut commands: Commands,
    tex: Res<Tex>,
    rims: Res<RimMats>,
    water: Res<WaterMats>,
    track: Res<Track>,
    places: Res<Places>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut obstacles = Obstacles::default();

    // Soft cascaded sun shadows put the cars on the ground.
    commands.spawn((
        DirectionalLight {
            shadows_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 25.0,
            maximum_distance: 300.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(60.0, 120.0, 40.0).looking_at(Vec3::ZERO, Vec3::Y),
        Sun,
    ));

    // Desert ground: procedural sand + normal map.
    let sand = materials.add(StandardMaterial {
        base_color_texture: Some(tex.sand.clone()),
        normal_map_texture: Some(tex.sand_n.clone()),
        perceptual_roughness: 0.95,
        uv_transform: Affine2::from_scale(Vec2::splat(750.0)),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(6000.0, 6000.0))),
        MeshMaterial3d(sand),
        Transform::from_xyz(-50.0, 0.0, -500.0),
    ));

    // Road, dashed line and guard rails, one piece per track segment.
    let n = track.pts.len();
    let road = materials.add(StandardMaterial {
        base_color: Color::srgb(0.1, 0.1, 0.12),
        perceptual_roughness: 0.35,
        reflectance: 0.5,
        ..default()
    });
    commands.insert_resource(RoadMat(road.clone()));
    let road_mesh = meshes.add(Cuboid::new(16.0, 0.04, track.spacing + 0.7));
    let dash_mesh = meshes.add(Cuboid::new(0.3, 0.02, 4.0));
    let dash_mat = materials.add(Color::srgb(0.9, 0.9, 0.3));
    let rail_mesh = meshes.add(Cuboid::new(0.3, 1.0, track.spacing * 2.0 + 0.8));
    let rail_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.6, 0.6, 0.65),
        metallic: 0.8,
        perceptual_roughness: 0.4,
        ..default()
    });
    for i in 0..n {
        let a = track.pts[i];
        let b = track.pts[(i + 1) % n];
        let mid = (a + b) * 0.5;
        let tan = (b - a).normalize_or_zero();
        let rot = Quat::from_rotation_y(yaw_of(tan));
        commands.spawn((
            Mesh3d(road_mesh.clone()),
            MeshMaterial3d(road.clone()),
            Transform::from_xyz(mid.x, 0.02, mid.y).with_rotation(rot),
        ));
        if i % 3 == 0 {
            commands.spawn((
                Mesh3d(dash_mesh.clone()),
                MeshMaterial3d(dash_mat.clone()),
                Transform::from_xyz(mid.x, 0.05, mid.y).with_rotation(rot),
            ));
        }
        if i % 2 == 0 {
            for side in [-1.0_f32, 1.0] {
                let p = mid + right(tan) * side * 24.0;
                commands.spawn((
                    Mesh3d(rail_mesh.clone()),
                    MeshMaterial3d(rail_mat.clone()),
                    Transform::from_xyz(p.x, 0.5, p.y).with_rotation(rot),
                ));
            }
        }
    }

    // Start / finish banner.
    {
        let (p, t) = track.at(0.0);
        let rot = Quat::from_rotation_y(yaw_of(t));
        let banner = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(3.0, 3.0, 3.0),
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(18.0, 1.2, 0.4))),
            MeshMaterial3d(banner),
            Transform::from_xyz(p.x, 7.0, p.y).with_rotation(rot),
        ));
    }

    // Sandstone buildings along the loop.
    let building = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.72, 0.6),
        base_color_texture: Some(tex.sand.clone()),
        normal_map_texture: Some(tex.sand_n.clone()),
        perceptual_roughness: 0.9,
        uv_transform: Affine2::from_scale(Vec2::splat(2.0)),
        ..default()
    });
    for i in (0..n).step_by(6) {
        let tan = (track.pts[(i + 1) % n] - track.pts[i]).normalize_or_zero();
        for (k, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let salt = i as i32 * 2 + k as i32;
            let w = 12.0 + rnd(salt, 21) * 8.0;
            let h = 10.0 + rnd(salt, 22) * 40.0;
            let off = 34.0 + rnd(salt, 23) * 18.0 + w * 0.5;
            let c = track.pts[i] + right(tan) * side * off;
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(w, h, w))),
                MeshMaterial3d(building.clone()),
                Transform::from_xyz(c.x, h / 2.0, c.y),
            ));
            obstacles.boxes.push((c, Vec2::splat(w * 0.5)));
        }
    }

    // Boulders: cracked rock (normal map) with a fresnel rim light. Close ones are solid.
    let boulder = meshes.add(Sphere::new(1.0).mesh().uv(24, 16));
    for k in 0..170 {
        let s = rnd(k, 1) * track.length;
        if places.0.iter().any(|p| (p.s - s).abs() < 30.0) {
            continue;
        }
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let near = k % 3 != 0;
        let lateral = if near {
            11.0 + rnd(k, 2) * 11.0
        } else {
            26.0 + rnd(k, 2) * 40.0
        };
        let (p, tan) = track.at(s);
        let c = p + right(tan) * side * lateral;
        let sc = Vec3::new(
            1.2 + rnd(k, 3) * 2.2,
            1.0 + rnd(k, 4) * 2.0,
            1.2 + rnd(k, 5) * 2.2,
        );
        commands.spawn((
            Mesh3d(boulder.clone()),
            MeshMaterial3d(rims.rock.clone()),
            Transform::from_xyz(c.x, sc.y * 0.6, c.y)
                .with_rotation(Quat::from_rotation_y(rnd(k, 6) * 6.28))
                .with_scale(sc),
        ));
        if near {
            obstacles.circles.push((c, sc.x.max(sc.z) * 0.9));
        }
    }

    // Cliffs far to each side (they vanish into the dust).
    let cliff_mat = materials.add(StandardMaterial {
        base_color_texture: Some(tex.rock.clone()),
        normal_map_texture: Some(tex.rock_n.clone()),
        perceptual_roughness: 0.9,
        uv_transform: Affine2::from_scale(Vec2::new(6.0, 10.0)),
        ..default()
    });
    for i in (0..n).step_by(5) {
        let tan = (track.pts[(i + 1) % n] - track.pts[i]).normalize_or_zero();
        for (k, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let salt = i as i32 * 2 + k as i32;
            let h = 50.0 + rnd(salt, 7) * 90.0;
            let c = track.pts[i] + right(tan) * side * (130.0 + rnd(salt, 8) * 50.0);
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(60.0, h, 55.0))),
                MeshMaterial3d(cliff_mat.clone()),
                Transform::from_xyz(c.x, h / 2.0, c.y),
            ));
        }
    }

    // Flags: backlit cloth uses diffuse transmission (an SSS stand-in).
    let pole_mesh = meshes.add(Cuboid::new(0.2, 6.0, 0.2));
    let pole_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.7, 0.7, 0.75),
        metallic: 0.9,
        perceptual_roughness: 0.3,
        ..default()
    });
    let flag_mesh = meshes.add(Cuboid::new(0.04, 1.6, 2.6));
    let flag_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.25, 0.1),
        diffuse_transmission: 0.85,
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.8,
        ..default()
    });
    for i in (0..n).step_by(25) {
        let tan = (track.pts[(i + 1) % n] - track.pts[i]).normalize_or_zero();
        let yaw = yaw_of(tan);
        for side in [-1.0_f32, 1.0] {
            let c = track.pts[i] + right(tan) * side * 10.5;
            let f = c + tan * 1.4;
            commands.spawn((
                Mesh3d(pole_mesh.clone()),
                MeshMaterial3d(pole_mat.clone()),
                Transform::from_xyz(c.x, 3.0, c.y),
            ));
            commands.spawn((
                Mesh3d(flag_mesh.clone()),
                MeshMaterial3d(flag_mat.clone()),
                Transform::from_xyz(f.x, 5.2, f.y).with_rotation(Quat::from_rotation_y(yaw)),
                Flag {
                    phase: i as f32 + side,
                    yaw,
                },
            ));
        }
    }

    // Safe house, tuning shop and dealership: building, glowing sign, floor ring.
    let ring = meshes.add(Cylinder::new(4.0, 0.08));
    let bld_mesh = meshes.add(Cuboid::new(9.0, 6.0, 9.0));
    let sign_mesh = meshes.add(Cuboid::new(6.0, 0.8, 0.3));
    let bld_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.7, 0.7, 0.72),
        perceptual_roughness: 0.6,
        ..default()
    });
    for pl in &places.0 {
        let (r, g, b) = pl.kind.color();
        let glow = materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            emissive: LinearRgba::rgb(r * 6.0, g * 6.0, b * 6.0),
            ..default()
        });
        let rot = Quat::from_rotation_y(pl.yaw);
        commands.spawn((
            Mesh3d(bld_mesh.clone()),
            MeshMaterial3d(bld_mat.clone()),
            Transform::from_xyz(pl.building.x, 3.0, pl.building.y).with_rotation(rot),
        ));
        commands.spawn((
            Mesh3d(sign_mesh.clone()),
            MeshMaterial3d(glow.clone()),
            Transform::from_xyz(pl.building.x, 6.7, pl.building.y).with_rotation(rot),
        ));
        commands.spawn((
            Mesh3d(ring.clone()),
            MeshMaterial3d(glow),
            Transform::from_xyz(pl.marker.x, 0.07, pl.marker.y),
        ));
        obstacles.boxes.push((pl.building, Vec2::splat(5.5)));
    }

    // Lakes inside the loop, with sunken rocks and animated caustics.
    let lake_plane = meshes.add(Plane3d::default().mesh().size(70.0, 100.0));
    for (cx, cz) in [(0.0_f32, -500.0_f32), (-300.0, -600.0)] {
        commands.spawn((
            Mesh3d(lake_plane.clone()),
            MeshMaterial3d(water.floor.clone()),
            Transform::from_xyz(cx, 0.04, cz),
        ));
        commands.spawn((
            Mesh3d(lake_plane.clone()),
            MeshMaterial3d(water.water.clone()),
            Transform::from_xyz(cx, 0.3, cz),
        ));
        for r in 0..7 {
            let dx = (rnd(r, 11) - 0.5) * 50.0;
            let dz = (rnd(r, 12) - 0.5) * 80.0;
            let s = 1.0 + rnd(r, 13) * 2.0;
            commands.spawn((
                Mesh3d(boulder.clone()),
                MeshMaterial3d(rims.rock.clone()),
                Transform::from_xyz(cx + dx, 0.08, cz + dz).with_scale(Vec3::new(s, 0.18, s)),
            ));
        }
    }

    commands.insert_resource(obstacles);
}

fn wave_flags(time: Res<Time>, mut flags: Query<(&mut Transform, &Flag)>) {
    let t = time.elapsed_secs();
    for (mut tr, f) in &mut flags {
        tr.rotation = Quat::from_rotation_y(f.yaw + (t * 2.0 + f.phase).sin() * 0.25);
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Day/night cycle (a full day takes 4 minutes) and rain toggle (R).
fn update_environment(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut env: ResMut<DayNight>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    road: Option<Res<RoadMat>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sun: Query<(&mut Transform, &mut DirectionalLight), With<Sun>>,
    mut fog: Query<&mut DistanceFog>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        env.rain = !env.rain;
    }
    env.hour = (env.hour + time.delta_secs() * 0.1) % 24.0;
    let ang = (env.hour - 6.0) / 24.0 * std::f32::consts::TAU;
    let day = ang.sin().max(0.0);
    let grey = if env.rain { 0.55 } else { 1.0 };
    let sky = Color::srgb(
        lerp(0.02, 0.45, day) * grey,
        lerp(0.03, 0.60, day) * grey,
        lerp(0.08, 0.85, day) * grey,
    );
    clear.0 = sky;
    ambient.brightness = 60.0 + 450.0 * day * grey;
    for (mut t, mut l) in &mut sun {
        t.rotation = Quat::from_euler(EulerRot::XYZ, -ang, 0.4, 0.0);
        l.illuminance = 9500.0 * day * grey;
    }
    for mut f in &mut fog {
        f.color = sky;
        f.falloff = FogFalloff::Exponential {
            density: if env.rain { 0.006 } else { 0.0007 },
        };
    }
    // Wet road: glossier in the rain.
    if let Some(road) = road {
        if let Some(m) = materials.get_mut(&road.0) {
            m.perceptual_roughness = if env.rain { 0.08 } else { 0.35 };
        }
    }
}
