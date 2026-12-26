use crate::car::{Car, Player};
use crate::data::{Garage, RaceKind, Rivals};
use crate::gfx::Quality;
use crate::places::{Nearby, PlaceKind, Places};
use crate::police::{Heat, Spiked};
use crate::profile::Profile;
use crate::race::Race;
use crate::state::{GameState, ReturnTo};
use crate::settings::Settings;
use crate::track::Track;
use crate::world::DayNight;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GarageCursor>()
            .init_resource::<OptionsCursor>()
            .init_resource::<ReturnTo>()
            .add_systems(Startup, (setup_ui, setup_minimap))
            .add_systems(
                Update,
                (
                    menu_input.run_if(in_state(GameState::Menu)),
                    garage_input.run_if(in_state(GameState::Garage)),
                    tune_input.run_if(in_state(GameState::Tuning)),
                    safehouse_input.run_if(in_state(GameState::SafeHouse)),
                    drive_escape.run_if(in_state(GameState::Driving)),
                    title_input.run_if(in_state(GameState::Title)),
                    help_input.run_if(in_state(GameState::Help)),
                    options_input.run_if(in_state(GameState::Options)),
                    toggle_fullscreen,
                    apply_fullscreen,
                    update_text,
                    update_minimap,
                ),
            );
    }
}

#[derive(Resource, Default)]
struct GarageCursor(usize);

#[derive(Component)]
struct ScreenText;

fn setup_ui(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 22.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Px(12.0),
            ..default()
        },
        ScreenText,
    ));
}

// ---- Minimap --------------------------------------------------------------------

#[derive(Resource)]
struct MiniMap {
    min: Vec2,
    scale: f32,
}
#[derive(Component)]
struct MiniRoot;
#[derive(Component)]
struct MiniPlayer;

fn setup_minimap(mut commands: Commands, track: Res<Track>, places: Res<Places>) {
    let mut min = Vec2::splat(f32::MAX);
    let mut max = Vec2::splat(f32::MIN);
    for p in &track.pts {
        min = min.min(*p);
        max = max.max(*p);
    }
    let size = max - min;
    let scale = 186.0 / size.x.max(size.y).max(1.0);
    commands.insert_resource(MiniMap { min, scale });

    let dot = |q: Vec2, px: f32, color: Color| {
        (
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(q.x + 7.0 - px * 0.5),
                top: Val::Px(q.y + 7.0 - px * 0.5),
                width: Val::Px(px),
                height: Val::Px(px),
                ..default()
            },
            BackgroundColor(color),
        )
    };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(12.0),
                top: Val::Px(12.0),
                width: Val::Px(200.0),
                height: Val::Px(200.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
            Visibility::Hidden,
            MiniRoot,
        ))
        .with_children(|root| {
            for (i, p) in track.pts.iter().enumerate() {
                if i % 4 == 0 {
                    root.spawn(dot((*p - min) * scale, 3.0, Color::srgb(0.8, 0.8, 0.8)));
                }
            }
            for pl in &places.0 {
                let (r, g, b) = pl.kind.color();
                root.spawn(dot((pl.marker - min) * scale, 7.0, Color::srgb(r, g, b)));
            }
            root.spawn((dot(Vec2::ZERO, 8.0, Color::srgb(1.0, 0.1, 0.1)), MiniPlayer));
        });
}

fn update_minimap(
    state: Res<State<GameState>>,
    mm: Option<Res<MiniMap>>,
    player: Query<&Transform, With<Player>>,
    mut dot: Query<&mut Node, With<MiniPlayer>>,
    mut root: Query<&mut Visibility, With<MiniRoot>>,
) {
    for mut v in &mut root {
        *v = if *state.get() == GameState::Driving {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    let (Some(mm), Ok(p), Ok(mut n)) = (mm, player.get_single(), dot.get_single_mut()) else {
        return;
    };
    let q = (Vec2::new(p.translation.x, p.translation.z) - mm.min) * mm.scale;
    n.left = Val::Px(q.x + 3.0);
    n.top = Val::Px(q.y + 3.0);
}

// ---- Input ----------------------------------------------------------------------

fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<GameState>>,
    mut ret: ResMut<ReturnTo>,
    mut race: ResMut<Race>,
    mut exit: EventWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Digit1) {
        next.set(GameState::Career);
    } else if keys.just_pressed(KeyCode::Digit2) {
        race.active = false;
        next.set(GameState::Driving);
    } else if keys.just_pressed(KeyCode::Digit3) {
        ret.0 = GameState::Menu;
        next.set(GameState::Garage);
    } else if keys.just_pressed(KeyCode::Digit4) {
        next.set(GameState::Options);
    } else if keys.just_pressed(KeyCode::Digit5) {
        next.set(GameState::Help);
    } else if keys.just_pressed(KeyCode::Digit6) {
        exit.send(AppExit::Success);
    }
}

/// Dealership: browse, buy, select.
fn garage_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<GameState>>,
    ret: Res<ReturnTo>,
    mut cursor: ResMut<GarageCursor>,
    mut profile: ResMut<Profile>,
    garage: Res<Garage>,
) {
    let n = garage.0.len();
    if keys.just_pressed(KeyCode::Escape) || n == 0 {
        next.set(ret.0);
        return;
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        cursor.0 = (cursor.0 + 1) % n;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) {
        cursor.0 = (cursor.0 + n - 1) % n;
    }
    let i = cursor.0.min(n - 1);
    let owned = profile.owned.get(i).copied().unwrap_or(false);
    if keys.just_pressed(KeyCode::Enter) {
        if owned {
            profile.selected = i;
            profile.save();
        } else if profile.money >= garage.0[i].price {
            profile.money -= garage.0[i].price;
            if let Some(o) = profile.owned.get_mut(i) {
                *o = true;
            }
            profile.selected = i;
            profile.save();
        }
    }
}

fn upgrade_cost(level: u8) -> u32 {
    800 * (level as u32 + 1)
}

fn repair_cost(damage: f32) -> u32 {
    (damage * 1500.0) as u32
}

/// Tuning shop: upgrades, paint, repairs for the selected car.
fn tune_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<GameState>>,
    ret: Res<ReturnTo>,
    mut profile: ResMut<Profile>,
    mut cars: Query<&mut Car, With<Player>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(ret.0);
        return;
    }
    let i = profile.selected;
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ];
    for (slot, key) in digits.iter().enumerate() {
        if !keys.just_pressed(*key) {
            continue;
        }
        let money = profile.money;
        let Some(up) = profile.upgrades.get_mut(i) else {
            continue;
        };
        let lvl = up.level_mut(slot);
        if *lvl >= 3 {
            continue;
        }
        let cost = upgrade_cost(*lvl);
        if money >= cost {
            *lvl += 1;
            profile.money -= cost;
            profile.save();
        }
    }
    if keys.just_pressed(KeyCode::Digit5) && profile.money >= 300 {
        if let Some(p) = profile.paint.get_mut(i) {
            *p = (*p + 1) % 9;
            profile.money -= 300;
            profile.save();
        }
    }
    if keys.just_pressed(KeyCode::Digit6) {
        if let Ok(mut car) = cars.get_single_mut() {
            let cost = repair_cost(car.damage);
            if car.damage > 0.01 && profile.money >= cost {
                profile.money -= cost;
                car.damage = 0.0;
                profile.save();
            }
        }
    }
}

fn safehouse_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<GameState>>,
    ret: Res<ReturnTo>,
    profile: Res<Profile>,
    mut env: ResMut<DayNight>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(ret.0);
    } else if keys.just_pressed(KeyCode::Digit1) {
        profile.save();
    } else if keys.just_pressed(KeyCode::Digit2) {
        env.hour = 7.0;
    } else if keys.just_pressed(KeyCode::Digit3) {
        env.hour = 21.0;
    }
}

fn drive_escape(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<GameState>>) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(GameState::Menu);
    }
}

// ---- Text -----------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn update_text(
    state: Res<State<GameState>>,
    profile: Res<Profile>,
    garage: Res<Garage>,
    rivals: Res<Rivals>,
    race: Res<Race>,
    heat: Res<Heat>,
    spiked: Res<Spiked>,
    env: Res<DayNight>,
    cursor: Res<GarageCursor>,
    quality: Res<Quality>,
    nearby: Res<Nearby>,
    track: Res<Track>,
    settings: Res<Settings>,
    ocursor: Res<OptionsCursor>,
    player: Query<&Car, With<Player>>,
    mut text: Query<&mut Text, With<ScreenText>>,
) {
    let Ok(mut t) = text.get_single_mut() else {
        return;
    };
    let damage = player.get_single().map(|c| c.damage).unwrap_or(0.0);
    t.0 = match state.get() {
        GameState::Menu => menu_text(&profile, &rivals),
        GameState::Garage => garage_text(&profile, &garage, cursor.0),
        GameState::Tuning => tuning_text(&profile, &garage, damage),
        GameState::SafeHouse => safehouse_text(&profile, &env),
        GameState::Title => title_text(),
        GameState::Help => help_text(),
        GameState::Options => options_text(&settings, &quality, ocursor.0),
        GameState::Career => career_text(&profile, &rivals),
        GameState::Results => results_text(&race),
        GameState::Driving => hud_text(
            &player,
            &race,
            &heat,
            &spiked,
            &env,
            &quality,
            &nearby,
            track.length,
        ),
    };
}

fn menu_text(profile: &Profile, rivals: &Rivals) -> String {
    let rank = rivals.0.len().saturating_sub(profile.defeated);
    format!(
        "HIGHLINE PURSUIT\n\nCash ${}    Rep {}    Blacklist rank #{}\n\n[1] Career (Blacklist)\n[2] Free Roam\n[3] Dealership\n[4] Settings\n[5] Controls\n[6] Quit\n\nIn free roam, find the Safe House (green), Tuning Shop (orange)\nand Dealership (blue) on the minimap. Park in the ring, press E.",
        profile.money,
        profile.rep,
        rank.max(1)
    )
}

fn garage_text(profile: &Profile, garage: &Garage, cursor: usize) -> String {
    let Some(car) = garage.0.get(cursor) else {
        return "No cars found in assets/data/cars.ron".into();
    };
    let owned = profile.owned.get(cursor).copied().unwrap_or(false);
    let status = if profile.selected == cursor {
        "SELECTED".to_string()
    } else if owned {
        "Owned - Enter to select".to_string()
    } else {
        format!("${} - Enter to buy", car.price)
    };
    format!(
        "DEALERSHIP   Cash ${}\n\n< {} >  ({}/{})\n{}\n\nTop {:.0} km/h   Accel {:.0}   Handling {:.1}   Brakes {:.0}\n\nUpgrades and paint are at the Tuning Shop.\n\nLeft/Right browse    Esc back",
        profile.money,
        car.name,
        cursor + 1,
        garage.0.len(),
        status,
        car.top_speed * 3.6,
        car.accel,
        car.handling,
        car.brake
    )
}

fn tuning_text(profile: &Profile, garage: &Garage, damage: f32) -> String {
    let i = profile.selected;
    let name = garage.0.get(i).map(|c| c.name.as_str()).unwrap_or("?");
    let up = profile.upgrades.get(i).cloned().unwrap_or_default();
    let line = |key: u8, label: &str, lvl: u8| {
        if lvl >= 3 {
            format!("[{key}] {label}  MAX\n")
        } else {
            format!("[{key}] {label}  Lv {lvl}/3  (${})\n", upgrade_cost(lvl))
        }
    };
    let paint = profile.paint.get(i).copied().unwrap_or(0);
    let mut s = format!("TUNING SHOP   Cash ${}\n\nCar: {name}\n\n", profile.money);
    s.push_str(&line(1, "Engine", up.engine));
    s.push_str(&line(2, "Tires ", up.tires));
    s.push_str(&line(3, "Brakes", up.brakes));
    s.push_str(&line(4, "Nitro ", up.nitro));
    s.push_str(&format!(
        "[5] Respray  (current: {})  $300\n",
        if paint == 0 {
            "stock".to_string()
        } else {
            format!("colour {paint}")
        }
    ));
    s.push_str(&format!(
        "[6] Repair  damage {:.0}%  (${})\n\n[Esc] Leave",
        damage * 100.0,
        repair_cost(damage)
    ));
    s
}

fn safehouse_text(profile: &Profile, env: &DayNight) -> String {
    format!(
        "SAFE HOUSE\n\nCash ${}    Rep {}\nTime {:02}:00\n\nThe cops lost you here. Take a breather.\n\n[1] Save game\n[2] Sleep until morning\n[3] Wait for night\n[Esc] Leave",
        profile.money, profile.rep, env.hour as u32
    )
}

fn career_text(profile: &Profile, rivals: &Rivals) -> String {
    let n = rivals.0.len();
    if n == 0 {
        return "No rivals found in assets/data/rivals.ron\n\nEsc back".into();
    }
    let mut s = String::from("THE BLACKLIST\n\n");
    for (i, r) in rivals.0.iter().enumerate() {
        let mark = if i < profile.defeated {
            "[x]"
        } else if i == profile.defeated {
            ">> "
        } else {
            "[ ]"
        };
        s.push_str(&format!("{mark} #{:<2} {}\n", n - i, r.name));
    }
    s.push('\n');
    match rivals.0.get(profile.defeated) {
        Some(r) => {
            let desc = match r.kind {
                RaceKind::Sprint => {
                    format!("Sprint: beat {} over {} gates", r.name, r.checkpoints)
                }
                RaceKind::Circuit => format!("Circuit: {} lap(s) against {}", r.laps.max(1), r.name),
                RaceKind::Tollbooth => format!(
                    "Tollbooth run: {} gates, +{:.1}s per gate",
                    r.checkpoints, r.time_per_cp
                ),
                RaceKind::Speedtrap => format!(
                    "Speedtrap: average {:.0} km/h over {} gates",
                    r.target_speed * 3.6,
                    r.checkpoints
                ),
            };
            s.push_str(&format!(
                "Next: {desc}\nReward ${}{}\n\n[Enter] Start    [Esc] Back",
                r.reward_money,
                r.reward_car
                    .as_ref()
                    .map(|c| format!(" + {c}"))
                    .unwrap_or_default()
            ));
        }
        None => s.push_str("You are #1. The city is yours!\n\n[Esc] Back"),
    }
    s
}

fn results_text(race: &Race) -> String {
    let head = match race.result {
        Some(true) => "RACE WON",
        Some(false) => "RACE LOST",
        None => "RESULT",
    };
    format!("{head}\n\n{}\n\n[Enter] Blacklist    [Esc] Menu", race.message)
}

#[allow(clippy::too_many_arguments)]
fn hud_text(
    player: &Query<&Car, With<Player>>,
    race: &Race,
    heat: &Heat,
    spiked: &Spiked,
    env: &DayNight,
    quality: &Quality,
    nearby: &Nearby,
    track_len: f32,
) -> String {
    let Ok(car) = player.get_single() else {
        return String::new();
    };
    let filled = ((car.nitro * 10.0).round() as usize).min(10);
    let bar = format!("{}{}", "#".repeat(filled), "-".repeat(10 - filled));
    let mut s = format!(
        "{} {:>3.0} km/h   Nitro [{}]   Damage {:.0}%\nHeat {}   Bounty ${:.0}{}\n",
        car.spec.name,
        car.speed.abs() * 3.6,
        bar,
        car.damage * 100.0,
        heat.level,
        heat.bounty,
        if spiked.0 > 0.0 { "   TIRES SPIKED!" } else { "" }
    );
    if race.active {
        if race.countdown > 0.0 {
            s.push_str(&format!("GET READY  {:.0}\n", race.countdown.ceil()));
        } else {
            if race.kind == RaceKind::Circuit && track_len > 0.0 {
                let lap = ((race.prog / track_len).floor() as i32 + 1).clamp(1, race.laps as i32);
                s.push_str(&format!("Lap {}/{}   ", lap, race.laps));
            }
            s.push_str(&format!("Gate {}/{}", race.next_cp, race.total));
            match race.kind {
                RaceKind::Tollbooth => {
                    s.push_str(&format!("   Time {:.1}s", race.time_left.max(0.0)))
                }
                RaceKind::Speedtrap => {
                    let avg = if race.next_cp > 0 {
                        race.speed_sum / race.next_cp as f32 * 3.6
                    } else {
                        0.0
                    };
                    s.push_str(&format!(
                        "   Avg {:.0} / {:.0} km/h",
                        avg,
                        race.target_speed * 3.6
                    ));
                }
                _ => {}
            }
            s.push('\n');
        }
    }
    if let Some(kind) = nearby.0 {
        let name = match kind {
            PlaceKind::SafeHouse => "Safe House",
            PlaceKind::TuneShop => "Tuning Shop",
            PlaceKind::Dealer => "Dealership",
        };
        s.push_str(&format!(">> Press E: {name}\n"));
    }
    s.push_str(&format!(
        "{:02}:00  {}   [R] weather   [F1] graphics: {:?}\nW/S gas-brake  A/D steer  Space handbrake  Shift nitro  Backspace respawn  M mute  Esc menu",
        env.hour as u32,
        if env.rain { "Rain" } else { "Clear" },
        quality
    ));
    s
}

// ---- Title, controls help, settings ---------------------------------------------

#[derive(Resource, Default)]
struct OptionsCursor(usize);

fn title_text() -> String {
    "H I G H L I N E   P U R S U I T\n\nOpen-road street racing. Outrun the law. Climb the Blacklist.\n\n\nPress ENTER to start".into()
}

fn help_text() -> String {
    "CONTROLS\n\nDriving\n  W / S        gas / brake and reverse\n  A / D        steer\n  Space        handbrake (drift)\n  Left Shift   nitro\n  Backspace    put the car back on the road (free roam)\n  Esc          pause to menu\n\nWorld\n  E            enter safe house / tuning shop / dealership\n               (park in the glowing ring, no heat, no race)\n  R            rain on/off        F1  graphics quality\n  F11          fullscreen         M   mute\n\nTips\n  Speeding raises heat: roadblocks at 3, spikes at 4, helicopter at 5.\n  Orange pads are pursuit breakers: drive over one to topple a pylon on the cops.\n  Win races to climb the Blacklist and unlock cars.\n\n[Enter] Continue".into()
}

fn bar(v: f32) -> String {
    let n = ((v * 10.0).round() as usize).min(10);
    format!("[{}{}] {:>3.0}%", "#".repeat(n), "-".repeat(10 - n), v * 100.0)
}

fn options_text(settings: &Settings, quality: &Quality, row: usize) -> String {
    let mark = |i: usize| if i == row { ">" } else { " " };
    format!(
        "SETTINGS\n\n{} Master volume   {}\n{} Music           {}\n{} Effects         {}\n{} Graphics        {:?}\n{} Fullscreen      {}\n\nUp/Down select   Left/Right change   Esc save and back",
        mark(0),
        bar(settings.master),
        mark(1),
        bar(settings.music),
        mark(2),
        bar(settings.sfx),
        mark(3),
        quality,
        mark(4),
        if settings.fullscreen { "On" } else { "Off" },
    )
}

fn title_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<GameState>>,
    mut profile: ResMut<Profile>,
) {
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
        if profile.first_run {
            profile.first_run = false;
            profile.save(); // creates the save file, so the help shows only once
            next.set(GameState::Help);
        } else {
            next.set(GameState::Menu);
        }
    }
}

fn help_input(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<GameState>>) {
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Escape) {
        next.set(GameState::Menu);
    }
}

fn step(v: f32, dir: f32) -> f32 {
    (((v + dir * 0.1) * 10.0).round() / 10.0).clamp(0.0, 1.0)
}

fn options_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<GameState>>,
    mut settings: ResMut<Settings>,
    mut quality: ResMut<Quality>,
    mut cursor: ResMut<OptionsCursor>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        settings.quality = *quality;
        settings.save();
        next.set(GameState::Menu);
        return;
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        cursor.0 = (cursor.0 + 1) % 5;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        cursor.0 = (cursor.0 + 4) % 5;
    }
    let dir = keys.just_pressed(KeyCode::ArrowRight) as i32 as f32
        - keys.just_pressed(KeyCode::ArrowLeft) as i32 as f32;
    let enter = keys.just_pressed(KeyCode::Enter);
    if dir == 0.0 && !enter {
        return;
    }
    match cursor.0 {
        0 => settings.master = step(settings.master, dir),
        1 => settings.music = step(settings.music, dir),
        2 => settings.sfx = step(settings.sfx, dir),
        3 => {
            *quality = if dir < 0.0 {
                quality.next().next() // previous of three
            } else {
                quality.next()
            };
        }
        _ => settings.fullscreen = !settings.fullscreen,
    }
}

/// F11 works anywhere.
fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<Settings>) {
    if keys.just_pressed(KeyCode::F11) {
        settings.fullscreen = !settings.fullscreen;
        settings.save();
    }
}

fn apply_fullscreen(settings: Res<Settings>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if !settings.is_changed() {
        return;
    }
    for mut w in &mut windows {
        w.mode = if settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
        } else {
            WindowMode::Windowed
        };
    }
}
