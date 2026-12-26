//! Car bodies built from simple parts: cabin glass, wheels, optional spoiler.
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

pub struct CarModelPlugin;

impl Plugin for CarModelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, make_kit.before(crate::car::spawn_player));
    }
}

#[derive(Resource, Clone)]
pub struct CarKit {
    cabin: Handle<Mesh>,
    glass: Handle<StandardMaterial>,
    wheel: Handle<Mesh>,
    tire: Handle<StandardMaterial>,
    wing: Handle<Mesh>,
    post: Handle<Mesh>,
    trim: Handle<StandardMaterial>,
}

fn make_kit(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(CarKit {
        cabin: meshes.add(Cuboid::new(1.5, 0.5, 2.1)),
        glass: materials.add(StandardMaterial {
            base_color: Color::srgb(0.03, 0.05, 0.1),
            metallic: 0.9,
            perceptual_roughness: 0.1,
            ..default()
        }),
        wheel: meshes.add(Cylinder::new(0.36, 0.3)),
        tire: materials.add(StandardMaterial {
            base_color: Color::srgb(0.03, 0.03, 0.03),
            perceptual_roughness: 0.9,
            ..default()
        }),
        wing: meshes.add(Cuboid::new(1.7, 0.05, 0.5)),
        post: meshes.add(Cuboid::new(0.06, 0.3, 0.1)),
        trim: materials.add(StandardMaterial {
            base_color: Color::srgb(0.08, 0.08, 0.1),
            metallic: 0.6,
            perceptual_roughness: 0.4,
            ..default()
        }),
    });
}

impl CarKit {
    /// Adds cabin, wheels and (optionally) a rear wing as children of a car body.
    pub fn attach(&self, p: &mut ChildBuilder, spoiler: bool) {
        p.spawn((
            Mesh3d(self.cabin.clone()),
            MeshMaterial3d(self.glass.clone()),
            Transform::from_xyz(0.0, 0.5, 0.35),
        ));
        for (x, z) in [(-0.98_f32, -1.35_f32), (0.98, -1.35), (-0.98, 1.35), (0.98, 1.35)] {
            p.spawn((
                Mesh3d(self.wheel.clone()),
                MeshMaterial3d(self.tire.clone()),
                Transform::from_xyz(x, -0.22, z).with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
            ));
        }
        if spoiler {
            p.spawn((
                Mesh3d(self.wing.clone()),
                MeshMaterial3d(self.trim.clone()),
                Transform::from_xyz(0.0, 0.62, 1.95),
            ));
            for x in [-0.6_f32, 0.6] {
                p.spawn((
                    Mesh3d(self.post.clone()),
                    MeshMaterial3d(self.trim.clone()),
                    Transform::from_xyz(x, 0.45, 1.95),
                ));
            }
        }
    }
}
