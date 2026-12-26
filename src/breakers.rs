//! Pursuit breakers: drive over the orange pad while wanted and the pylon topples across the road.
use crate::car::{bounce, Car, Player};
use crate::police::{Cop, Heat};
use crate::state::GameState;
use crate::track::{right, Track};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

const PYLON_LEN: f32 = 28.0;

pub struct BreakerPlugin;

impl Plugin for BreakerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_breakers)
            .add_systems(OnEnter(GameState::Driving), reset_breakers)
            .add_systems(Update, breaker_update.run_if(in_state(GameState::Driving)));
    }
}

#[derive(Clone, Copy)]
enum BState {
    Idle,
    Falling(f32),
    Fallen(f32),
}

#[derive(Component)]
struct Breaker {
    base: Vec2,
    dir: Vec2,
    axis: Vec3,
    pad: Vec2,
    state: BState,
}

fn spawn_breakers(
    mut commands: Commands,
    track: Res<Track>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let pylon = meshes.add(Cuboid::new(3.0, PYLON_LEN, 3.0));
    let stripe = meshes.add(Cuboid::new(3.2, 1.0, 3.2));
    let ring = meshes.add(Cylinder::new(3.0, 0.08));
    let pylon_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.75, 0.7, 0.65),
        perceptual_roughness: 0.8,
        ..default()
    });
    let glow = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.4, 0.05),
        emissive: LinearRgba::rgb(6.0, 1.8, 0.1),
        ..default()
    });
    for k in 0..8 {
        let s = (k as f32 + 0.5) / 8.0 * track.length;
        let side = if k % 2 == 0 { 1.0_f32 } else { -1.0 };
        let (p, t) = track.at(s);
        let r = right(t);
        let base = p + r * side * 16.0;
        let pad = p + r * side * 10.5;
        let dir = -r * side; // falls toward the road
        let dir3 = Vec3::new(dir.x, 0.0, dir.y);
        let axis = Vec3::Y.cross(dir3).normalize_or_zero();
        commands
            .spawn((
                Transform::from_xyz(base.x, 0.0, base.y),
                Visibility::default(),
                Breaker {
                    base,
                    dir,
                    axis,
                    pad,
                    state: BState::Idle,
                },
            ))
            .with_children(|c| {
                c.spawn((
                    Mesh3d(pylon.clone()),
                    MeshMaterial3d(pylon_mat.clone()),
                    Transform::from_xyz(0.0, PYLON_LEN * 0.5, 0.0),
                ));
                c.spawn((
                    Mesh3d(stripe.clone()),
                    MeshMaterial3d(glow.clone()),
                    Transform::from_xyz(0.0, 3.0, 0.0),
                ));
            });
        commands.spawn((
            Mesh3d(ring.clone()),
            MeshMaterial3d(glow.clone()),
            Transform::from_xyz(pad.x, 0.07, pad.y),
        ));
    }
}

fn reset_breakers(mut q: Query<(&mut Transform, &mut Breaker)>) {
    for (mut t, mut b) in &mut q {
        t.rotation = Quat::IDENTITY;
        b.state = BState::Idle;
    }
}

/// Distance from `p` to segment `a`-`b`, plus the closest point.
fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> (f32, Vec2) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    let c = a + ab * t;
    (p.distance(c), c)
}

fn breaker_update(
    time: Res<Time>,
    mut commands: Commands,
    mut heat: ResMut<Heat>,
    mut breakers: Query<(&mut Transform, &mut Breaker)>,
    cops: Query<(Entity, &Transform), (With<Cop>, Without<Breaker>, Without<Player>)>,
    mut player: Query<(&mut Transform, &mut Car), (With<Player>, Without<Breaker>, Without<Cop>)>,
) {
    let dt = time.delta_secs();
    let Ok((mut pt, mut car)) = player.get_single_mut() else {
        return;
    };
    let pp = Vec2::new(pt.translation.x, pt.translation.z);

    for (mut t, mut b) in &mut breakers {
        let end = b.base + b.dir * PYLON_LEN;
        match b.state {
            BState::Idle => {
                if heat.level > 0 && pp.distance(b.pad) < 6.0 {
                    b.state = BState::Falling(0.0);
                    heat.bounty += 100.0;
                }
            }
            BState::Falling(x) => {
                let x2 = x + dt / 0.9;
                let eased = x2.min(1.0).powi(2); // accelerates as it falls
                t.rotation = Quat::from_axis_angle(b.axis, eased * FRAC_PI_2);
                if x2 >= 1.0 {
                    // Landing: wreck every cop near the pylon.
                    let mut wrecked = 0;
                    for (e, ct) in &cops {
                        let c = Vec2::new(ct.translation.x, ct.translation.z);
                        if seg_dist(c, b.base, end).0 < 9.0 {
                            commands.entity(e).despawn();
                            wrecked += 1;
                        }
                    }
                    heat.bounty += 250.0 * wrecked as f32;
                    b.state = BState::Fallen(0.0);
                } else {
                    b.state = BState::Falling(x2);
                }
            }
            BState::Fallen(tm) => {
                for (e, ct) in &cops {
                    let c = Vec2::new(ct.translation.x, ct.translation.z);
                    if seg_dist(c, b.base, end).0 < 4.0 {
                        commands.entity(e).despawn();
                        heat.bounty += 250.0;
                    }
                }
                // The fallen pylon is solid for the player too.
                let (d, c) = seg_dist(pp, b.base, end);
                if d < 2.5 && d > 1e-4 {
                    let n = (pp - c) / d;
                    pt.translation.x += n.x * (2.5 - d);
                    pt.translation.z += n.y * (2.5 - d);
                    let impact = bounce(&mut car.vel, n);
                    car.damage = (car.damage + impact * 0.004).min(1.0);
                }
                if tm > 30.0 {
                    t.rotation = Quat::IDENTITY;
                    b.state = BState::Idle;
                } else {
                    b.state = BState::Fallen(tm + dt);
                }
            }
        }
    }
}
