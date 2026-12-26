use crate::carmodel::CarKit;
use crate::data::{effective, CarSpec, Garage, PALETTE};
use crate::gfx::{Reflected, Tex};
use crate::police::Spiked;
use crate::profile::Profile;
use crate::race::Race;
use crate::state::GameState;
use crate::track::{start_transform, yaw_of, Track};
use crate::world::Obstacles;
use bevy::math::Affine2;
use bevy::prelude::*;

/// Half-width of the drivable corridor; guard rails sit here.
const RAIL: f32 = 24.0;
const CAR_R: f32 = 1.7;

pub struct CarPlugin;

impl Plugin for CarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player)
            .add_systems(Update, sync_player_car)
            .add_systems(
                Update,
                (drive, collide_world, respawn)
                    .chain()
                    .run_if(in_state(GameState::Driving)),
            );
    }
}

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct Car {
    /// Signed speed along the car's heading (m/s). Other systems may edit it.
    pub speed: f32,
    pub nitro: f32,
    /// World-space velocity on the XZ plane (x, z).
    pub vel: Vec2,
    pub yaw_rate: f32,
    /// 0..1; reduces top speed by up to 25%.
    pub damage: f32,
    pub spec: CarSpec,
}

pub fn spawn_player(
    mut commands: Commands,
    tex: Res<Tex>,
    track: Res<Track>,
    kit: Res<CarKit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Chrome vs rust comes from the procedural metallic-roughness map.
    let body = materials.add(StandardMaterial {
        base_color: Color::srgb(0.8, 0.1, 0.1),
        metallic: 1.0,
        perceptual_roughness: 1.0,
        metallic_roughness_texture: Some(tex.car_mr.clone()),
        uv_transform: Affine2::from_scale(Vec2::splat(2.0)),
        clearcoat: 0.6,
        ..default()
    });
    // Emissive lights glow through bloom.
    let head = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(10.0, 10.0, 8.0),
        ..default()
    });
    let tail = materials.add(StandardMaterial {
        base_color: Color::srgb(0.8, 0.0, 0.0),
        emissive: LinearRgba::rgb(8.0, 0.2, 0.2),
        ..default()
    });
    let lamp = meshes.add(Cuboid::new(1.4, 0.15, 0.1));
    commands
        .spawn((
            Mesh3d(meshes.add(Cuboid::new(1.84, 0.5, 4.3))),
            MeshMaterial3d(body),
            start_transform(&track),
            Car {
                speed: 0.0,
                nitro: 1.0,
                vel: Vec2::ZERO,
                yaw_rate: 0.0,
                damage: 0.0,
                spec: CarSpec::default(),
            },
            Player,
            Reflected,
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(lamp.clone()),
                MeshMaterial3d(head),
                Transform::from_xyz(0.0, 0.1, -2.12),
            ));
            p.spawn((
                Mesh3d(lamp),
                MeshMaterial3d(tail),
                Transform::from_xyz(0.0, 0.1, 2.12),
            ));
            kit.attach(p, true);
        });
}

/// Keeps the player car's stats and paint in sync with the saved profile.
fn sync_player_car(
    profile: Res<Profile>,
    garage: Res<Garage>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(&mut Car, &MeshMaterial3d<StandardMaterial>), With<Player>>,
) {
    if !profile.is_changed() {
        return;
    }
    let Some(base) = garage.0.get(profile.selected) else {
        return;
    };
    let up = profile
        .upgrades
        .get(profile.selected)
        .cloned()
        .unwrap_or_default();
    let paint = profile.paint.get(profile.selected).copied().unwrap_or(0) as usize;
    let (r, g, b) = if paint == 0 {
        base.color
    } else {
        PALETTE[(paint - 1).min(PALETTE.len() - 1)]
    };
    for (mut car, mat) in &mut q {
        car.spec = effective(base, &up);
        if let Some(m) = materials.get_mut(&mat.0) {
            m.base_color = Color::srgb(r, g, b);
        }
    }
}

fn heading(t: &Transform) -> (Vec2, Vec2) {
    let f3 = Vec3::from(t.forward());
    let f = Vec2::new(f3.x, f3.z).normalize_or_zero();
    (f, Vec2::new(-f.y, f.x)) // forward, right
}

/// Arcade-sim driving: velocity is separate from heading, so cars slide and drift.
/// W/S gas-brake, A/D steer, Space handbrake, Shift nitro.
fn drive(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    race: Res<Race>,
    spiked: Res<Spiked>,
    track: Res<Track>,
    mut q: Query<(&mut Transform, &mut Car), With<Player>>,
) {
    let dt = time.delta_secs().min(0.05);
    let frozen = race.active && race.countdown > 0.0;
    for (mut t, mut car) in &mut q {
        let (f, r) = heading(&t);
        // Pick up outside edits to car.speed (spikes, resets, collisions).
        let cur = car.vel.dot(f);
        let speed_correction = f * (car.speed - cur);
        car.vel += speed_correction;
        if frozen {
            car.vel = Vec2::ZERO;
            car.speed = 0.0;
            car.yaw_rate = 0.0;
            continue;
        }

        let throttle = keys.pressed(KeyCode::KeyW) as i32 as f32
            - keys.pressed(KeyCode::KeyS) as i32 as f32;
        let steer = keys.pressed(KeyCode::KeyA) as i32 as f32
            - keys.pressed(KeyCode::KeyD) as i32 as f32;
        let handbrake = keys.pressed(KeyCode::Space);

        let using_nitro = keys.pressed(KeyCode::ShiftLeft) && car.nitro > 0.0 && throttle > 0.0;
        if using_nitro {
            car.nitro = (car.nitro - 0.25 * dt).max(0.0);
        } else {
            car.nitro = (car.nitro + 0.06 * dt).min(1.0);
        }

        let spec = car.spec.clone();
        let boost = if using_nitro { spec.nitro } else { 1.0 };
        let handicap = if spiked.0 > 0.0 { 0.6 } else { 1.0 };
        let top = spec.top_speed * boost * handicap * (1.0 - 0.25 * car.damage);

        let pos = Vec2::new(t.translation.x, t.translation.z);
        let off_road = track.nearest(pos).lateral.abs() > 8.5;

        let mut v_f = car.vel.dot(f);
        let mut v_l = car.vel.dot(r);

        // Longitudinal forces
        if throttle > 0.0 {
            let room = (1.0 - v_f / top).clamp(0.0, 1.0);
            v_f += spec.accel * boost * room.max(0.05) * dt;
        } else if throttle < 0.0 {
            if v_f > 0.5 {
                v_f = (v_f - spec.brake * dt).max(0.0);
            } else {
                v_f -= spec.accel * 0.5 * dt;
            }
        } else {
            let c = (0.8 + 0.012 * v_f.abs()) * dt;
            v_f -= v_f.signum() * c.min(v_f.abs());
        }
        v_f -= v_f * v_f.abs() * 0.0004 * dt; // aero drag
        if off_road {
            v_f -= v_f * 0.6 * dt;
        }
        if handbrake {
            v_f -= v_f * 0.4 * dt;
        }
        v_f = v_f.clamp(-top / 3.0, top);

        // Tyre grip: sideways velocity bleeds off; some of it turns into forward speed.
        let grip = if handbrake {
            1.2
        } else if off_road {
            3.5
        } else {
            9.0
        };
        let decay = (-grip * dt).exp();
        let lost = v_l * (1.0 - decay);
        v_l *= decay;
        v_f += lost.abs() * 0.75 * if v_f >= 0.0 { 1.0 } else { -1.0 };

        // Steering: less lock at speed, more bite on the handbrake.
        let sp = v_f.abs();
        let mut gain = spec.handling * (sp / 8.0).clamp(0.0, 1.0) / (1.0 + (sp / 45.0).powi(2));
        if handbrake {
            gain *= 1.5;
        }
        let dir = if v_f >= 0.0 { 1.0 } else { -1.0 };
        let target = steer * gain * dir;
        car.yaw_rate += (target - car.yaw_rate) * (1.0 - (-10.0 * dt).exp());

        car.vel = f * v_f + r * v_l; // old basis: heading turns, velocity keeps going
        t.translation += Vec3::new(car.vel.x, 0.0, car.vel.y) * dt;
        t.rotate_y(car.yaw_rate * dt);

        let (f2, _) = heading(&t);
        car.speed = car.vel.dot(f2);
    }
}

pub fn bounce(vel: &mut Vec2, n: Vec2) -> f32 {
    let vn = vel.dot(n);
    if vn < 0.0 {
        *vel -= n * vn * 1.35;
        *vel *= 0.97;
        -vn
    } else {
        0.0
    }
}

/// Guard rails, boulders and buildings: push out, bounce, take damage.
fn collide_world(
    track: Res<Track>,
    obs: Res<Obstacles>,
    mut q: Query<(&mut Transform, &mut Car), With<Player>>,
) {
    for (mut t, mut car) in &mut q {
        let mut p = Vec2::new(t.translation.x, t.translation.z);
        let mut impact = 0.0_f32;

        let hit = track.nearest(p);
        if hit.lateral.abs() > RAIL {
            let n_out = (p - hit.closest).normalize_or_zero();
            p -= n_out * (hit.lateral.abs() - RAIL);
            impact = impact.max(bounce(&mut car.vel, n_out));
        }
        for (c, rad) in &obs.circles {
            let d = p - *c;
            let dist = d.length();
            let min = rad + CAR_R;
            if dist < min && dist > 1e-4 {
                let n = d / dist;
                p += n * (min - dist);
                impact = impact.max(bounce(&mut car.vel, n));
            }
        }
        for (c, half) in &obs.boxes {
            let rel = p - *c;
            let diff = rel - rel.clamp(-*half, *half);
            let dist = diff.length();
            if dist < CAR_R {
                let n = if dist > 1e-4 {
                    diff / dist
                } else {
                    rel.normalize_or_zero()
                };
                p += n * (CAR_R - dist);
                impact = impact.max(bounce(&mut car.vel, n));
            }
        }
        if impact > 0.0 {
            car.damage = (car.damage + impact * 0.004).min(1.0);
        }
        t.translation.x = p.x;
        t.translation.z = p.y;
        let (f, _) = heading(&t);
        car.speed = car.vel.dot(f);
    }
}

/// Backspace: put the car back on the road, facing along it (free roam only).
fn respawn(
    keys: Res<ButtonInput<KeyCode>>,
    race: Res<Race>,
    track: Res<Track>,
    mut q: Query<(&mut Transform, &mut Car), With<Player>>,
) {
    if race.active || !keys.just_pressed(KeyCode::Backspace) {
        return;
    }
    for (mut t, mut c) in &mut q {
        let hit = track.nearest(Vec2::new(t.translation.x, t.translation.z));
        t.translation = Vec3::new(hit.closest.x, 0.6, hit.closest.y);
        t.rotation = Quat::from_rotation_y(yaw_of(hit.tangent));
        c.vel = Vec2::ZERO;
        c.speed = 0.0;
        c.yaw_rate = 0.0;
    }
}
