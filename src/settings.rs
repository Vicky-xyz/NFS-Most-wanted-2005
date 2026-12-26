use crate::gfx::Quality;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const PATH: &str = "settings.ron";

#[derive(Resource, Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
    pub quality: Quality,
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master: 0.8,
            music: 0.6,
            sfx: 0.8,
            quality: Quality::default(),
            fullscreen: false,
        }
    }
}

impl Settings {
    /// Never panics: a missing or broken file gives the defaults.
    pub fn load() -> Self {
        match std::fs::read_to_string(PATH) {
            Ok(s) => ron::from_str::<Settings>(&s).unwrap_or_else(|e| {
                warn!("settings unreadable ({e}), using defaults");
                Settings::default()
            }),
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self) {
        match ron::to_string(self) {
            Ok(s) => {
                if let Err(e) = std::fs::write(PATH, s) {
                    warn!("could not write settings: {e}");
                }
            }
            Err(e) => warn!("could not serialize settings: {e}"),
        }
    }
}
