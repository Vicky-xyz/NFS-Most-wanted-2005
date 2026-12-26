//! Police helicopter (heat 5+): hovers over you with a searchlight and keeps the cops on you.
//! Outrun it (nitro) for ~8 seconds to shake it.
use crate::car::{Car, Player};
use crate::police::Heat;
use crate::state::GameState;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

pub struct HeliPlugin;

impl Plugin for HeliPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeliState>()
            .add_systems(Startup, setup_assets)
            .add_systems(OnExit(GameState::Driving), clear_helis)
            .add_systems(
                Update,
                (spawn_heli, move_heli)
                    .chain()
                    .run_if(in_state(GameState::Driving)),
            );
    }
}

#[derive(Component)]
pub struct Heli {
    angle: f32,
    lost: f32,
}

#[derive(Component)]
struct Rotor;

#[derive(Resource, Default)]
struct HeliState {
    cd: f32,
}

#[derive(Resource)]
struct HeliAssets {
    body: Handle<Mesh>,
    tail: Handle<Mesh>,
    blade: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
}

fn setup_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(HeliAssets {
        body: meshes.add(Cuboid::new(2.4, 2.0, 5.0)),
        tail: meshes.add(Cuboid::new(0.5, 0.5, 4.5)),
        blade: meshes.add(Cuboid::new(13.0, 0.08, 0.5)),
        mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.08, 0.08, 0.1),
            metallic: 0.6,
            perceptual_roughness: 0.4,
            ..default()
        }),
    });
}

fn clear_helis(mut commands: Commands, q: Query<Entity, With<Heli>>) {
    for e in &q {
        commands.entity(e).despawn_recursive();
    }
}

fn spawn_heli(
    mut commands: Commands,
    time: Res<Time>,
    heat: Res<Heat>,
    mut st: ResMut<HeliState>,
    assets: Option<Res<HeliAssets>>,
    player: Query<&Transform, With<Player>>,
    helis: Query<(), With<Heli>>,
) {
    st.cd -= time.delta_secs();
    let (Some(assets), Ok(p)) = (assets, player.get_single()) else {
        return;
    };
    if heat.level < 5 || !helis.is_empty() || st.cd > 0.0 {
        return;
    }
    let back = p.translation - Vec3::from(p.forward()) * 150.0;
    commands
        .spawn((
            Transform::from_xyz(back.x, 28.0, back.z),
            Visibility::default(),
            Heli {
                angle: 0.0,
                lost: 0.0,
            },
        ))
        .with_children(|c| {
            c.spawn((
                Mesh3d(assets.body.clone()),
                MeshMaterial3d(assets.mat.clone()),
                Transform::default(),
            ));
            c.spawn((
                Mesh3d(assets.tail.clone()),
                MeshMaterial3d(assets.mat.clone()),
                Transform::from_xyz(0.0, 0.3, 4.5),
            ));
            for k in 0..2 {
                c.spawn((
                    Mesh3d(assets.blade.clone()),
                    MeshMaterial3d(assets.mat.clone()),
                    Transform::from_xyz(0.0, 1.3, 0.0)
                        .with_rotation(Quat::from_rotation_y(k as f32 * FRAC_PI_2)),
                    Rotor,
                ));
            }
            // Searchlight pointing straight down.
            c.spawn((
                SpotLight {
                    intensity: 4_000_000.0,
                    range: 120.0,
                    outer_angle: 0.22,
                    inner_angle: 0.1,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, -1.2, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn move_heli(
    mut commands: Commands,
    time: Res<Time>,
    heat: Res<Heat>,
    mut st: ResMut<HeliState>,
    mut helis: Query<(Entity, &mut Transform, &mut Heli)>,
    mut rotors: Query<&mut Transform, (With<Rotor>, Without<Heli>, Without<Player>)>,
    player: Query<(&Transform, &Car), (With<Player>, Without<Heli>)>,
) {
    let dt = time.delta_secs();
    for mut r in &mut rotors {
        r.rotate_y(dt * 35.0);
    }
    let Ok((p, car)) = player.get_single() else {
        return;
    };
    for (e, mut t, mut h) in &mut helis {
        if heat.level < 5 {
            st.cd = 10.0;
            commands.entity(e).despawn_recursive();
            continue;
        }
        h.angle += dt * 0.8;
        let target = Vec3::new(
            p.translation.x + car.vel.x * 0.8 + h.angle.cos() * 6.0,
            26.0,
            p.translation.z + car.vel.y * 0.8 + h.angle.sin() * 6.0,
        );
        let delta = target - t.translation;
        let dist = delta.length();
        if dist > 0.01 {
            let step = (dist * 2.0).min(48.0) * dt; // max 48 m/s: nitro outruns it
            t.translation += delta / dist * step.min(dist);
        }
        let look = Vec3::new(p.translation.x, t.translation.y, p.translation.z);
        if look.distance(t.translation) > 1.0 {
            t.look_at(look, Vec3::Y);
        }

        let flat = Vec2::new(
            t.translation.x - p.translation.x,
            t.translation.z - p.translation.z,
        );
        if flat.length() > 120.0 {
            h.lost += dt;
        } else {
            h.lost = 0.0;
        }
        if h.lost > 8.0 {
            st.cd = 30.0;
            commands.entity(e).despawn_recursive();
        }
    }
}
