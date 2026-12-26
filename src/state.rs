use bevy::prelude::*;

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameState {
    #[default]
    Title,
    Menu,
    /// Car dealership (buy / select cars).
    Garage,
    Career,
    Driving,
    Results,
    SafeHouse,
    /// Tuning shop (upgrades, paint, repairs).
    Tuning,
    Help,
    Options,
}

/// Where Esc leads from a shop screen (the map when entered in-world, else the menu).
#[derive(Resource)]
pub struct ReturnTo(pub GameState);

impl Default for ReturnTo {
    fn default() -> Self {
        ReturnTo(GameState::Menu)
    }
}
