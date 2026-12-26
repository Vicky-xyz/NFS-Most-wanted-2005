//! Safe house, tuning shop and dealership: drive into the glowing ring and press E.
use crate::car::{Car, Player};
use crate::police::Heat;
use crate::race::Race;
use crate::state::{GameState, ReturnTo};
use crate::track::{right, yaw_of, Track};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaceKind {
    SafeHouse,
    TuneShop,
    Dealer,
}

impl PlaceKind {
    pub fn name(self) -> &'static str {
        match self {
            PlaceKind::SafeHouse => "Safe House",
            PlaceKind::TuneShop => "Tuning Shop",
            PlaceKind::Dealer => "Dealership",
        }
    }
    pub fn color(self) -> (f32, f32, f32) {
        match self {
            PlaceKind::SafeHouse => (0.2, 0.9, 0.4),
            PlaceKind::TuneShop => (1.0, 0.55, 0.1),
            PlaceKind::Dealer => (0.2, 0.5, 1.0),
        }
    }
}

pub struct Place {
    pub kind: PlaceKind,
    pub s: f32,
    pub marker: Vec2,
    pub building: Vec2,
    pub yaw: f32,
}

#[derive(Resource)]
pub struct Places(pub Vec<Place>);

impl Places {
    pub fn build(track: &Track) -> Self {
        let mut v = Vec::new();
        for (kind, frac) in [
            (PlaceKind::SafeHouse, 0.25),
            (PlaceKind::TuneShop, 0.5),
            (PlaceKind::Dealer, 0.75),
        ] {
            let s = track.length * frac;
            let (p, t) = track.at(s);
            let r = right(t);
            v.push(Place {
                kind,
                s,
                marker: p + r * 13.0,
                building: p + r * 20.0,
                yaw: yaw_of(t),
            });
        }
        Places(v)
    }
}

/// The place the player is currently parked at, if any.
#[derive(Resource, Default)]
pub struct Nearby(pub Option<PlaceKind>);

pub struct PlacesPlugin;

impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Nearby>().add_systems(
            Update,
            (detect, enter)
                .chain()
                .run_if(in_state(GameState::Driving)),
        );
    }
}

/// Slow down inside the ring, with no heat and no race running.
fn detect(
    race: Res<Race>,
    heat: Res<Heat>,
    places: Res<Places>,
    mut near: ResMut<Nearby>,
    player: Query<(&Transform, &Car), With<Player>>,
) {
    near.0 = None;
    let Ok((t, car)) = player.get_single() else {
        return;
    };
    if race.active || heat.level > 0 || car.speed.abs() > 12.0 {
        return;
    }
    let p = Vec2::new(t.translation.x, t.translation.z);
    for pl in &places.0 {
        if pl.marker.distance(p) < 7.0 {
            near.0 = Some(pl.kind);
        }
    }
}

fn enter(
    keys: Res<ButtonInput<KeyCode>>,
    near: Res<Nearby>,
    mut ret: ResMut<ReturnTo>,
    mut next: ResMut<NextState<GameState>>,
) {
    if !keys.just_pressed(KeyCode::KeyE) {
        return;
    }
    if let Some(kind) = near.0 {
        ret.0 = GameState::Driving;
        next.set(match kind {
            PlaceKind::SafeHouse => GameState::SafeHouse,
            PlaceKind::TuneShop => GameState::Tuning,
            PlaceKind::Dealer => GameState::Garage,
        });
    }
}
