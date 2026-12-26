use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const SAVE_PATH: &str = "save.ron";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Upgrades {
    pub engine: u8,
    pub tires: u8,
    pub brakes: u8,
    pub nitro: u8,
}

impl Upgrades {
    pub fn level_mut(&mut self, i: usize) -> &mut u8 {
        match i {
            0 => &mut self.engine,
            1 => &mut self.tires,
            2 => &mut self.brakes,
            _ => &mut self.nitro,
        }
    }
}

#[derive(Resource, Serialize, Deserialize, Clone, Debug)]
pub struct Profile {
    pub money: u32,
    pub rep: u32,
    pub selected: usize,
    pub owned: Vec<bool>,
    pub upgrades: Vec<Upgrades>,
    pub defeated: usize,
    /// Paint per car: 0 = stock, 1..=8 = palette entry.
    #[serde(default)]
    pub paint: Vec<u8>,
    /// True when no save file existed at launch (shows the controls help once).
    #[serde(skip)]
    pub first_run: bool,
}

impl Profile {
    fn fresh() -> Self {
        Self {
            money: 3000,
            rep: 0,
            selected: 0,
            owned: vec![],
            upgrades: vec![],
            defeated: 0,
            paint: vec![],
            first_run: true,
        }
    }

    pub fn load(car_count: usize) -> Self {
        let mut p = match std::fs::read_to_string(SAVE_PATH) {
            Ok(s) => ron::from_str::<Profile>(&s).unwrap_or_else(|e| {
                warn!("save file unreadable ({e}), starting fresh");
                Profile::fresh()
            }),
            Err(_) => Profile::fresh(),
        };
        p.owned.resize(car_count, false);
        p.upgrades.resize(car_count, Upgrades::default());
        p.paint.resize(car_count, 0);
        if p.selected >= car_count {
            p.selected = 0;
        }
        if let Some(first) = p.owned.first_mut() {
            *first = true;
        }
        p
    }

    pub fn save(&self) {
        match ron::to_string(self) {
            Ok(s) => {
                if let Err(e) = std::fs::write(SAVE_PATH, s) {
                    warn!("could not write save: {e}");
                }
            }
            Err(e) => warn!("could not serialize save: {e}"),
        }
    }
}
