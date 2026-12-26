use crate::car::Player;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::{DistanceFog, FogFalloff, ShadowFilteringMethod};
use bevy::prelude::*;

pub struct ChasePlugin;

impl Plugin for ChasePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera)
            .add_systems(PostUpdate, follow.before(TransformSystem::TransformPropagate));
    }
}

#[derive(Component)]
pub struct MainCam;

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        // HDR is required for bloom; ACES filmic tone mapping balances it all.
        Camera {
            hdr: true,
            ..default()
        },
        Tonemapping::AcesFitted,
        Msaa::Off, // required by SSAO; FXAA is added by the quality preset
        ShadowFilteringMethod::Gaussian,
        Transform::from_xyz(0.0, 5.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
        DistanceFog {
            color: Color::srgb(0.5, 0.6, 0.8),
            falloff: FogFalloff::Exponential { density: 0.0007 },
            ..default()
        },
        MainCam,
    ));
}

fn follow(
    time: Res<Time>,
    player: Query<&Transform, (With<Player>, Without<MainCam>)>,
    mut cam: Query<&mut Transform, With<MainCam>>,
) {
    let (Ok(p), Ok(mut c)) = (player.get_single(), cam.get_single_mut()) else {
        return;
    };
    let target = p.translation - p.forward() * 9.0 + Vec3::Y * 4.0;
    let k = 1.0 - (-6.0 * time.delta_secs()).exp();
    c.translation = c.translation.lerp(target, k);
    c.look_at(p.translation + Vec3::Y, Vec3::Y);
}
