use bevy::prelude::*;

mod audio;
mod breakers;
mod camera;
mod car;
mod carmodel;
mod data;
mod gfx;
mod helicopter;
mod places;
mod police;
mod procedural;
mod profile;
mod race;
mod settings;
mod state;
mod track;
mod ui;
mod world;

fn main() {
    let garage = data::load_garage();
    let rivals = data::load_rivals();
    let profile = profile::Profile::load(garage.0.len());
    let track = track::Track::build();
    let places = places::Places::build(&track);
    let settings = settings::Settings::load();

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Highline Pursuit".into(),
                ..default()
            }),
            ..default()
        }))
        .init_state::<state::GameState>()
        .insert_resource(garage)
        .insert_resource(rivals)
        .insert_resource(profile)
        .insert_resource(track)
        .insert_resource(places)
        .insert_resource(settings.quality)
        .insert_resource(settings)
        .add_plugins((
            gfx::GfxPlugin,
            carmodel::CarModelPlugin,
            breakers::BreakerPlugin,
            helicopter::HeliPlugin,
            audio::GameAudioPlugin,
            world::WorldPlugin,
            car::CarPlugin,
            camera::ChasePlugin,
            police::PolicePlugin,
            race::RacePlugin,
            places::PlacesPlugin,
            ui::UiPlugin,
        ))
        .run();
}
