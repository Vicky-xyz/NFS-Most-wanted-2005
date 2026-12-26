use crate::car::{Car, Player};
use crate::carmodel::CarKit;
use crate::helicopter::Heli;
use crate::gfx::{Reflected, RimMats};
use crate::track::{right, start_transform, yaw_of, Track};
use crate::profile::Profile;
use crate::race::Race;
use crate::state::GameState;
use bevy::prelude::*;

pub struct PolicePlugin;

impl Plugin for PolicePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Heat>()
            .init_resource::<Spiked>()
            .add_systems(Startup, setup_assets)
            .add_systems(OnEnter(GameState::Driving), reset_heat)
            .add_systems(OnExit(GameState::Driving), clear_police)
            .add_systems(
                Update,
                (
                    raise_heat,
                    spawn_cops,
                    spawn_obstacles,
                    chase,
                    collide,
                    spikes,
                    cull,
                    resolve,
                )
                    .chain()
                    .run_if(in_state(GameState::Driving)),
            );
    }
}

/// Pursuit state. Heat level 0 = clean, 7 = maximum response.
#[derive(Resource, Default)]
pub struct Heat {
    pub level: u8,
    pub bounty: f32,
    speeding: f32,
    escape: f32,
    busted: f32,
    spawn_cd: f32,
    block_cd: f32,
    spike_cd: f32,
}

/// Seconds left of spiked-tyre slowdown.
#[derive(Resource, Default)]
pub struct Spiked(pub f32);

#[derive(Component)]
pub struct Cop {
    pub speed: f32,
}
#[derive(Component)]
struct Roadblock;
#[derive(Component)]
struct SpikeStrip;

#[derive(Resource)]
struct PoliceAssets {
    car_mesh: Handle<Mesh>,
    car_mat: Handle<StandardMaterial>,
    spike_mesh: Handle<Mesh>,
    tip_mesh: Handle<Mesh>,
    bar_mesh: Handle<Mesh>,
    bar_mat: Handle<StandardMaterial>,
}

fn setup_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(PoliceAssets {
        car_mesh: meshes.add(Cuboid::new(1.9, 0.55, 4.4)),
        car_mat: materials.add(Color::srgb(0.05, 0.05, 0.4)),
        spike_mesh: meshes.add(Cuboid::new(10.0, 0.08, 1.5)),
        tip_mesh: meshes.add(Cuboid::new(0.25, 0.9, 0.25)),
        bar_mesh: meshes.add(Cuboid::new(1.2, 0.2, 0.4)),
        bar_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.1, 0.1),
            emissive: LinearRgba::rgb(8.0, 0.3, 0.3),
            ..default()
        }),
    });
}

fn reset_heat(mut heat: ResMut<Heat>, mut spiked: ResMut<Spiked>) {
    *heat = Heat::default();
    spiked.0 = 0.0;
}

fn clear_police(
    mut commands: Commands,
    q: Query<Entity, Or<(With<Cop>, With<Roadblock>, With<SpikeStrip>)>>,
) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// Driving fast for a while raises heat (max 7).
fn raise_heat(
    time: Res<Time>,
    race: Res<Race>,
    mut heat: ResMut<Heat>,
    player: Query<&Car, With<Player>>,
) {
    let Ok(car) = player.get_single() else { return };
    if race.active && race.countdown > 0.0 {
        return;
    }
    let dt = time.delta_secs();
    if car.speed > 30.0 {
        heat.speeding += dt;
        if heat.speeding > 8.0 && heat.level < 7 {
            heat.level += 1;
            heat.speeding = 0.0;
        }
    } else {
        heat.speeding = (heat.speeding - dt).max(0.0);
    }
}

fn spawn_cops(
    mut commands: Commands,
    time: Res<Time>,
    mut heat: ResMut<Heat>,
    assets: Option<Res<PoliceAssets>>,
    track: Res<Track>,
    kit: Res<CarKit>,
    player: Query<&Transform, (With<Player>, Without<Cop>)>,
    cops: Query<(), With<Cop>>,
) {
    let (Some(assets), Ok(p)) = (assets, player.get_single()) else {
        return;
    };
    heat.spawn_cd -= time.delta_secs();
    let wanted = (heat.level as usize * 2).min(12);
    if heat.level == 0 || cops.iter().count() >= wanted || heat.spawn_cd > 0.0 {
        return;
    }
    heat.spawn_cd = 2.0;
    let side = (time.elapsed_secs() * 7.0).sin() * 8.0;
    // Cops join from behind, along the road.
    let hit = track.nearest(Vec2::new(p.translation.x, p.translation.z));
    let (bp, bt) = track.at(hit.s - 90.0);
    let bpos = bp + right(bt) * side;
    let pos = Vec3::new(bpos.x, 0.6, bpos.y);
    commands.spawn((
        Mesh3d(assets.car_mesh.clone()),
        MeshMaterial3d(assets.car_mat.clone()),
        Transform::from_xyz(pos.x, 0.6, pos.z).looking_at(p.translation.with_y(0.6), Vec3::Y),
        Cop {
            speed: 38.0 + heat.level as f32 * 4.0,
        },
        Reflected,
    ))
    .with_children(|c| {
        c.spawn((
            Mesh3d(assets.bar_mesh.clone()),
            MeshMaterial3d(assets.bar_mat.clone()),
            Transform::from_xyz(0.0, 0.85, 0.0),
        ));
        kit.attach(c, false);
    });
}

/// Heat 3+: roadblocks ahead. Heat 4+: spike strips ahead. Both follow the road.
fn spawn_obstacles(
    mut commands: Commands,
    time: Res<Time>,
    mut heat: ResMut<Heat>,
    assets: Option<Res<PoliceAssets>>,
    rims: Res<RimMats>,
    track: Res<Track>,
    kit: Res<CarKit>,
    player: Query<&Transform, (With<Player>, Without<Cop>)>,
) {
    let (Some(assets), Ok(p)) = (assets, player.get_single()) else {
        return;
    };
    let dt = time.delta_secs();
    heat.block_cd -= dt;
    heat.spike_cd -= dt;
    let s = track
        .nearest(Vec2::new(p.translation.x, p.translation.z))
        .s;

    if heat.level >= 3 && heat.block_cd <= 0.0 {
        heat.block_cd = 25.0;
        let (c, t) = track.at(s + 240.0);
        let rot = Quat::from_rotation_y(yaw_of(t) + std::f32::consts::FRAC_PI_2);
        for off in [-4.0_f32, 4.0] {
            let pos = c + right(t) * off;
            commands.spawn((
                Mesh3d(assets.car_mesh.clone()),
                MeshMaterial3d(assets.car_mat.clone()),
                Transform::from_xyz(pos.x, 0.6, pos.y).with_rotation(rot),
                Roadblock,
                Reflected,
            ))
            .with_children(|c| kit.attach(c, false));
        }
    }
    if heat.level >= 4 && heat.spike_cd <= 0.0 {
        heat.spike_cd = 30.0;
        let (c, t) = track.at(s + 300.0);
        // Strip with a row of spikes; the rim material traces every spike.
        commands
            .spawn((
                Mesh3d(assets.spike_mesh.clone()),
                MeshMaterial3d(rims.spike.clone()),
                Transform::from_xyz(c.x, 0.05, c.y)
                    .with_rotation(Quat::from_rotation_y(yaw_of(t))),
                SpikeStrip,
            ))
            .with_children(|ch| {
                for k in 0..14 {
                    ch.spawn((
                        Mesh3d(assets.tip_mesh.clone()),
                        MeshMaterial3d(rims.spike.clone()),
                        Transform::from_xyz(-4.5 + k as f32 * 0.7, 0.4, 0.0),
                    ));
                }
            });
    }
}

fn chase(
    time: Res<Time>,
    player: Query<&Transform, (With<Player>, Without<Cop>)>,
    mut cops: Query<(&mut Transform, &Cop), Without<Player>>,
) {
    let Ok(p) = player.get_single() else { return };
    let dt = time.delta_secs();
    for (mut t, cop) in &mut cops {
        let target = p.translation.with_y(0.6);
        let mut look = *t;
        look.look_at(target, Vec3::Y);
        t.rotation = t.rotation.slerp(look.rotation, 1.0 - (-3.0 * dt).exp());
        let gap = (target - t.translation).length();
        // Rubber-band: cops catch up when far behind, capped so you can escape.
        let boost = (gap / 80.0).clamp(0.8, 1.3);
        let step = (cop.speed * boost).min(gap * 4.0) * dt;
        let fwd = t.forward();
        t.translation += fwd * step;
    }
}

/// Ramming police or roadblocks: shove the player out and bounce (real impulse, with damage).
fn collide(
    mut player: Query<(&mut Transform, &mut Car), With<Player>>,
    obstacles: Query<
        (&Transform, Option<&Cop>),
        (Or<(With<Cop>, With<Roadblock>)>, Without<Player>),
    >,
) {
    let Ok((mut pt, mut car)) = player.get_single_mut() else {
        return;
    };
    for (o, cop) in &obstacles {
        let d = Vec2::new(pt.translation.x - o.translation.x, pt.translation.z - o.translation.z);
        let dist = d.length();
        if dist < 3.4 && dist > 1e-4 {
            let n = d / dist;
            pt.translation.x += n.x * (3.4 - dist);
            pt.translation.z += n.y * (3.4 - dist);
            let ov = cop
                .map(|c| {
                    let f = Vec3::from(o.forward());
                    Vec2::new(f.x, f.z) * c.speed * 0.8
                })
                .unwrap_or(Vec2::ZERO);
            let vn = (car.vel - ov).dot(n);
            if vn < 0.0 {
                car.vel -= n * vn * 1.2;
                car.damage = (car.damage + (-vn) * 0.003).min(1.0);
            }
        }
    }
}

fn spikes(
    mut commands: Commands,
    time: Res<Time>,
    mut spiked: ResMut<Spiked>,
    mut player: Query<(&Transform, &mut Car), With<Player>>,
    strips: Query<(Entity, &Transform), With<SpikeStrip>>,
) {
    spiked.0 = (spiked.0 - time.delta_secs()).max(0.0);
    let Ok((pt, mut car)) = player.get_single_mut() else {
        return;
    };
    for (e, st) in &strips {
        let d = st.translation - pt.translation;
        let local = st.rotation.inverse() * d;
        if local.x.abs() < 6.0 && local.z.abs() < 3.0 {
            spiked.0 = 4.0;
            car.speed *= 0.4;
            commands.entity(e).despawn();
        }
    }
}

/// Remove roadblocks and strips once you've passed them.
fn cull(
    mut commands: Commands,
    player: Query<&Transform, With<Player>>,
    obs: Query<(Entity, &Transform), Or<(With<Roadblock>, With<SpikeStrip>)>>,
) {
    let Ok(p) = player.get_single() else { return };
    let fwd = Vec3::from(p.forward());
    for (e, t) in &obs {
        if fwd.dot(t.translation - p.translation) < -80.0 {
            commands.entity(e).despawn();
        }
    }
}

/// Bounty, busted, cooldown and escape.
fn resolve(
    mut commands: Commands,
    time: Res<Time>,
    mut heat: ResMut<Heat>,
    mut profile: ResMut<Profile>,
    mut race: ResMut<Race>,
    mut next: ResMut<NextState<GameState>>,
    track: Res<Track>,
    mut player: Query<(&mut Transform, &mut Car), With<Player>>,
    cops: Query<(Entity, &Transform), (With<Cop>, Without<Player>)>,
    blocks: Query<Entity, With<Roadblock>>,
    strips: Query<Entity, With<SpikeStrip>>,
    helis: Query<(), With<Heli>>,
) {
    let Ok((mut pt, mut car)) = player.get_single_mut() else {
        return;
    };
    if heat.level == 0 {
        return;
    }
    let dt = time.delta_secs();
    let nearest = cops
        .iter()
        .map(|(_, t)| t.translation.distance(pt.translation))
        .fold(f32::MAX, f32::min);
    // A helicopter overhead keeps you "in sight".
    let nearest = if helis.is_empty() {
        nearest
    } else {
        nearest.min(60.0)
    };

    if nearest < 100.0 {
        heat.bounty += heat.level as f32 * 15.0 * dt;
    }
    if nearest < 6.0 && car.speed.abs() < 15.0 {
        heat.busted += dt;
    } else {
        heat.busted = (heat.busted - dt).max(0.0);
    }

    // Cooldown: staying clear of cops lowers heat one level at a time.
    if nearest > 100.0 {
        heat.escape += dt;
    } else {
        heat.escape = 0.0;
    }
    if heat.escape > 6.0 {
        heat.escape = 0.0;
        heat.level -= 1;
        if heat.level == 0 {
            let bounty = heat.bounty as u32;
            profile.money += bounty;
            profile.rep += bounty / 20;
            profile.save();
            heat.bounty = 0.0;
            for (e, _) in &cops {
                commands.entity(e).despawn();
            }
            for e in blocks.iter().chain(strips.iter()) {
                commands.entity(e).despawn();
            }
        }
    }

    if heat.busted > 3.0 {
        let fine = profile.money / 20;
        profile.money -= fine;
        profile.save();
        *heat = Heat::default();
        for (e, _) in &cops {
            commands.entity(e).despawn();
        }
        for e in blocks.iter().chain(strips.iter()) {
            commands.entity(e).despawn();
        }
        if race.active {
            race.lose("Busted by the police during the race");
            next.set(GameState::Results);
        } else {
            *pt = start_transform(&track);
            car.speed = 0.0;
            car.vel = Vec2::ZERO;
        }
    }
}
