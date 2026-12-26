use crate::profile::Upgrades;
use bevy::prelude::*;
use serde::de::DeserializeOwned;
use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct CarSpec {
    pub name: String,
    pub price: u32,
    pub top_speed: f32,
    pub accel: f32,
    pub brake: f32,
    pub handling: f32,
    pub nitro: f32,
    pub color: (f32, f32, f32),
}

impl Default for CarSpec {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            price: 0,
            top_speed: 55.0,
            accel: 20.0,
            brake: 38.0,
            handling: 2.0,
            nitro: 1.4,
            color: (0.8, 0.1, 0.1),
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum RaceKind {
    #[default]
    Sprint,
    Tollbooth,
    Speedtrap,
    /// Laps of the looping track.
    Circuit,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Rival {
    pub name: String,
    pub kind: RaceKind,
    pub checkpoints: u32,
    pub color: (f32, f32, f32),
    pub reward_money: u32,
    #[serde(default)]
    pub laps: u32,
    #[serde(default)]
    pub top_speed: f32,
    #[serde(default)]
    pub time_per_cp: f32,
    #[serde(default)]
    pub target_speed: f32,
    #[serde(default)]
    pub reward_car: Option<String>,
}

/// Paint choices at the tuning shop (index 0 = stock colour).
pub const PALETTE: [(f32, f32, f32); 8] = [
    (0.9, 0.1, 0.1),
    (0.1, 0.4, 0.9),
    (0.1, 0.7, 0.3),
    (0.95, 0.6, 0.05),
    (0.9, 0.9, 0.92),
    (0.05, 0.05, 0.08),
    (0.6, 0.1, 0.8),
    (0.0, 0.8, 0.8),
];

#[derive(Resource)]
pub struct Garage(pub Vec<CarSpec>);

#[derive(Resource)]
pub struct Rivals(pub Vec<Rival>);

fn load_ron<T: DeserializeOwned>(path: &str) -> Option<T> {
    match std::fs::read_to_string(path) {
        Ok(text) => match ron::from_str::<T>(&text) {
            Ok(v) => Some(v),
            Err(e) => {
                warn!("{path}: parse error: {e}");
                None
            }
        },
        Err(e) => {
            warn!("{path}: cannot read: {e}");
            None
        }
    }
}

/// Never panics: bad or missing data falls back to a default car.
pub fn load_garage() -> Garage {
    match load_ron::<Vec<CarSpec>>("assets/data/cars.ron") {
        Some(cars) if !cars.is_empty() => Garage(cars),
        _ => Garage(vec![CarSpec::default()]),
    }
}

pub fn load_rivals() -> Rivals {
    Rivals(load_ron::<Vec<Rival>>("assets/data/rivals.ron").unwrap_or_default())
}

/// Base car stats with the owner's upgrades applied.
pub fn effective(base: &CarSpec, up: &Upgrades) -> CarSpec {
    let mut s = base.clone();
    s.top_speed *= 1.0 + 0.05 * up.engine as f32;
    s.accel *= 1.0 + 0.08 * up.engine as f32;
    s.handling *= 1.0 + 0.06 * up.tires as f32;
    s.brake *= 1.0 + 0.08 * up.brakes as f32;
    s.nitro *= 1.0 + 0.05 * up.nitro as f32;
    s
}
