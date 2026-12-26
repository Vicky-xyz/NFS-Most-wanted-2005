use crate::car::{Car, Player};
use crate::carmodel::CarKit;
use crate::data::{Garage, RaceKind, Rivals};
use crate::gfx::Reflected;
use crate::profile::Profile;
use crate::state::GameState;
use crate::track::{right, yaw_of, Track};
use bevy::prelude::*;

pub struct RacePlugin;

impl Plugin for RacePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Race>()
            .add_systems(OnExit(GameState::Driving), cleanup)
            .add_systems(Update, career_input.run_if(in_state(GameState::Career)))
            .add_systems(Update, results_input.run_if(in_state(GameState::Results)))
            .add_systems(
                Update,
                (rival_move, rival_collide, race_update)
                    .chain()
                    .run_if(in_state(GameState::Driving)),
            );
    }
}

/// All distances are metres travelled along the track from the start line.
#[derive(Resource, Default)]
pub struct Race {
    pub active: bool,
    pub rival: usize,
    pub kind: RaceKind,
    pub countdown: f32,
    pub next_cp: u32,
    pub total: u32,
    pub gap: f32,
    pub dist: f32,
    pub laps: u32,
    pub prog: f32,
    pub prev_s: f32,
    pub time_left: f32,
    pub time_per_cp: f32,
    pub speed_sum: f32,
    pub target_speed: f32,
    pub result: Option<bool>,
    pub message: String,
    pub reward: u32,
}

impl Race {
    pub fn lose(&mut self, msg: &str) {
        self.active = false;
        self.result = Some(false);
        self.message = msg.to_string();
        self.reward = 0;
    }
}

#[derive(Component)]
struct Checkpoint(u32);

#[derive(Component)]
struct RivalCar {
    speed: f32,
    prog: f32,
    lane: f32,
    /// Lane the rival settles back to after being shoved.
    home: f32,
    /// Seconds of slowdown left after contact.
    slow: f32,
}

#[allow(clippy::too_many_arguments)]
fn career_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    profile: Res<Profile>,
    rivals: Res<Rivals>,
    track: Res<Track>,
    kit: Res<CarKit>,
    mut race: ResMut<Race>,
    mut next: ResMut<NextState<GameState>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut player: Query<(&mut Transform, &mut Car), With<Player>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(GameState::Menu);
        return;
    }
    if !keys.just_pressed(KeyCode::Enter) {
        return;
    }
    let Some(rival) = rivals.0.get(profile.defeated) else {
        return; // Blacklist cleared
    };

    let laps = rival.laps.max(1);
    let (total, gap, dist, race_laps) = match rival.kind {
        RaceKind::Circuit => (8 * laps, track.length / 8.0, laps as f32 * track.length, laps),
        _ => {
            let n = rival.checkpoints.max(1);
            (n, 150.0, n as f32 * 150.0, 0)
        }
    };

    // Grid: player on the left, rival on the right of the start line.
    let (p0, t0) = track.at(0.0);
    let r0 = right(t0);
    let player_pos = p0 - r0 * 2.0;
    let rot = Quat::from_rotation_y(yaw_of(t0));
    if let Ok((mut t, mut car)) = player.get_single_mut() {
        *t = Transform::from_xyz(player_pos.x, 0.6, player_pos.y).with_rotation(rot);
        car.speed = 0.0;
        car.vel = Vec2::ZERO;
        car.yaw_rate = 0.0;
        car.nitro = 1.0;
    }

    *race = Race {
        active: true,
        rival: profile.defeated,
        kind: rival.kind,
        countdown: 3.0,
        next_cp: 0,
        total,
        gap,
        dist,
        laps: race_laps,
        prog: 0.0,
        prev_s: track.nearest(player_pos).s,
        time_left: rival.time_per_cp * 2.5,
        time_per_cp: rival.time_per_cp,
        speed_sum: 0.0,
        target_speed: rival.target_speed,
        result: None,
        message: String::new(),
        reward: 0,
    };

    let gate_mesh = meshes.add(Cuboid::new(16.0, 6.0, 0.4));
    let gate_mat = materials.add(StandardMaterial {
        // Values above 1.0 are HDR, so the gates bloom.
        base_color: Color::linear_rgba(0.3, 4.0, 0.8, 0.35),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for i in 1..=total {
        let (p, t) = track.at(i as f32 * gap);
        commands.spawn((
            Mesh3d(gate_mesh.clone()),
            MeshMaterial3d(gate_mat.clone()),
            Transform::from_xyz(p.x, 3.0, p.y).with_rotation(Quat::from_rotation_y(yaw_of(t))),
            Checkpoint(i),
        ));
    }

    if matches!(rival.kind, RaceKind::Sprint | RaceKind::Circuit) {
        let (r, g, b) = rival.color;
        let rp = p0 + r0 * 2.0;
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.84, 0.5, 4.3))),
            MeshMaterial3d(materials.add(Color::srgb(r, g, b))),
            Transform::from_xyz(rp.x, 0.6, rp.y).with_rotation(rot),
            RivalCar {
                speed: rival.top_speed,
                prog: 0.0,
                lane: 2.0,
                home: 2.0,
                slow: 0.0,
            },
            Reflected,
        ))
        .with_children(|p| kit.attach(p, true));
    }
    next.set(GameState::Driving);
}

/// Rival follows the racing line at a set speed, with rubber-banding.
fn rival_move(
    time: Res<Time>,
    race: Res<Race>,
    track: Res<Track>,
    mut rivals: Query<(&mut Transform, &mut RivalCar)>,
) {
    if !race.active || race.countdown > 0.0 {
        return;
    }
    let dt = time.delta_secs();
    for (mut t, mut r) in &mut rivals {
        let lead = r.prog - race.prog; // >0: rival is ahead
        let mult = if lead > 80.0 {
            0.92
        } else if lead < -80.0 {
            1.08
        } else {
            1.0
        };
        let mult = if r.slow > 0.0 { mult * 0.75 } else { mult };
        r.slow = (r.slow - dt).max(0.0);
        r.lane += (r.home - r.lane) * (1.0 - (-0.8 * dt).exp());
        r.prog += r.speed * mult * dt;
        let (p, tan) = track.at(r.prog);
        let pos = p + right(tan) * r.lane;
        *t = Transform::from_xyz(pos.x, 0.6, pos.y)
            .with_rotation(Quat::from_rotation_y(yaw_of(tan)));
    }
}

/// Player vs rival: shove, bounce and damage. The rival stumbles and gets pushed sideways.
fn rival_collide(
    mut player: Query<(&mut Transform, &mut Car), With<Player>>,
    mut rivals: Query<(&Transform, &mut RivalCar), Without<Player>>,
) {
    let Ok((mut pt, mut car)) = player.get_single_mut() else {
        return;
    };
    for (rt, mut r) in &mut rivals {
        let d = Vec2::new(
            pt.translation.x - rt.translation.x,
            pt.translation.z - rt.translation.z,
        );
        let dist = d.length();
        if dist < 3.6 && dist > 1e-4 {
            let n = d / dist;
            pt.translation.x += n.x * (3.6 - dist);
            pt.translation.z += n.y * (3.6 - dist);
            let f3 = Vec3::from(rt.forward());
            let f = Vec2::new(f3.x, f3.z);
            let r_right = Vec2::new(-f.y, f.x);
            let vn = (car.vel - f * r.speed).dot(n);
            if vn < 0.0 {
                car.vel -= n * vn * 1.2;
                car.damage = (car.damage + (-vn) * 0.003).min(1.0);
                r.slow = 1.0;
                r.lane = (r.lane - n.dot(r_right).clamp(-1.0, 1.0) * 1.5).clamp(-8.0, 8.0);
                if n.dot(f) < -0.5 {
                    r.prog += (-vn) * 0.1; // rear-ended: nudged forward
                }
            }
        }
    }
}

fn award(race: &mut Race, profile: &mut Profile, rivals: &Rivals, garage: &Garage) {
    race.active = false;
    race.result = Some(true);
    let Some(r) = rivals.0.get(race.rival) else {
        return;
    };
    race.reward = r.reward_money;
    profile.money += r.reward_money;
    profile.rep += 100 + race.rival as u32 * 20;
    let mut msg = format!("Victory! +${}", r.reward_money);
    if race.rival == profile.defeated {
        profile.defeated += 1;
    }
    if let Some(name) = &r.reward_car {
        if let Some(i) = garage.0.iter().position(|c| &c.name == name) {
            if let Some(o) = profile.owned.get_mut(i) {
                *o = true;
                msg.push_str(&format!("\nNew car unlocked: {name}"));
            }
        }
    }
    race.message = msg;
    profile.save();
}

#[allow(clippy::too_many_arguments)]
fn race_update(
    time: Res<Time>,
    mut commands: Commands,
    mut race: ResMut<Race>,
    mut profile: ResMut<Profile>,
    rivals: Res<Rivals>,
    garage: Res<Garage>,
    track: Res<Track>,
    mut next: ResMut<NextState<GameState>>,
    player: Query<(&Transform, &Car), With<Player>>,
    rival_cars: Query<&RivalCar>,
    gates: Query<(Entity, &Checkpoint)>,
) {
    if !race.active {
        return;
    }
    let dt = time.delta_secs();
    if race.countdown > 0.0 {
        race.countdown -= dt;
        return;
    }
    let Ok((p, car)) = player.get_single() else {
        return;
    };
    let kind = race.kind;

    // Progress along the loop, unwrapped so it keeps counting across laps.
    let hit = track.nearest(Vec2::new(p.translation.x, p.translation.z));
    let l = track.length;
    let delta = (hit.s - race.prev_s + l * 0.5).rem_euclid(l) - l * 0.5;
    race.prog += delta;
    race.prev_s = hit.s;

    if kind == RaceKind::Tollbooth {
        race.time_left -= dt;
        if race.time_left <= 0.0 {
            race.lose("Out of time at the tollbooth");
            next.set(GameState::Results);
            return;
        }
    }
    if rival_cars.iter().any(|r| r.prog >= race.dist) {
        race.lose("Your rival crossed the line first");
        next.set(GameState::Results);
        return;
    }

    let id = race.next_cp + 1;
    if race.prog >= id as f32 * race.gap {
        match kind {
            RaceKind::Tollbooth => race.time_left += race.time_per_cp,
            RaceKind::Speedtrap => race.speed_sum += car.speed,
            _ => {}
        }
        for (e, c) in &gates {
            if c.0 == id {
                commands.entity(e).despawn();
            }
        }
        race.next_cp += 1;
        if race.next_cp >= race.total {
            let mut won = true;
            if kind == RaceKind::Speedtrap {
                let avg = race.speed_sum / race.total as f32;
                if avg < race.target_speed {
                    won = false;
                    let msg = format!(
                        "Average speed {:.0} km/h, needed {:.0} km/h",
                        avg * 3.6,
                        race.target_speed * 3.6
                    );
                    race.lose(&msg);
                }
            }
            if won {
                award(&mut race, &mut profile, &rivals, &garage);
            }
            next.set(GameState::Results);
        }
    }
}

fn cleanup(
    mut commands: Commands,
    mut race: ResMut<Race>,
    q: Query<Entity, Or<(With<Checkpoint>, With<RivalCar>)>>,
) {
    for e in &q {
        commands.entity(e).despawn();
    }
    race.active = false;
}

fn results_input(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<GameState>>) {
    if keys.just_pressed(KeyCode::Enter) {
        next.set(GameState::Career);
    } else if keys.just_pressed(KeyCode::Escape) {
        next.set(GameState::Menu);
    }
}
