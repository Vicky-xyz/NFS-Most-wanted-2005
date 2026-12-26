//! Graphics: quality presets, procedural material setup, rim light, reflections, caustics.
use crate::camera::MainCam;
use crate::car::Player;
use crate::procedural;
use crate::world::Sun;
use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::fxaa::Fxaa;
use bevy::math::Affine2;
use bevy::pbr::{
    DirectionalLightShadowMap, ExtendedMaterial, FogVolume, MaterialExtension, MaterialPlugin,
    NotShadowCaster, ScreenSpaceAmbientOcclusion, VolumetricFog, VolumetricLight,
};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};

pub struct GfxPlugin;

impl Plugin for GfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<RimMat>::default())
            .init_resource::<Quality>()
            .insert_resource(DirectionalLightShadowMap { size: 2048 })
            .add_systems(
                Startup,
                (make_gfx.before(crate::car::spawn_player).before(crate::world::build_world),
                 spawn_dust),
            )
            .add_systems(Update, (apply_quality, animate_water, follow_dust));
    }
}

/// F1 cycles Low -> Medium -> High. Medium suits a laptop RTX 3050; High adds volumetric dust.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Default for Quality {
    fn default() -> Self {
        Quality::Medium
    }
}

impl Quality {
    pub fn next(self) -> Self {
        match self {
            Quality::Low => Quality::Medium,
            Quality::Medium => Quality::High,
            Quality::High => Quality::Low,
        }
    }
}

// ---- Fresnel rim-light material -------------------------------------------------

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct RimExt {
    /// rgb = rim colour, w = intensity
    #[uniform(100)]
    pub rim: Vec4,
}

impl MaterialExtension for RimExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/rim.wgsl".into()
    }
}

pub type RimMat = ExtendedMaterial<StandardMaterial, RimExt>;

// ---- Shared handles -------------------------------------------------------------

#[derive(Resource, Clone)]
pub struct Tex {
    pub sand: Handle<Image>,
    pub sand_n: Handle<Image>,
    pub rock: Handle<Image>,
    pub rock_n: Handle<Image>,
    pub car_mr: Handle<Image>,
    pub caustic: Handle<Image>,
}

#[derive(Resource, Clone)]
pub struct RimMats {
    pub rock: Handle<RimMat>,
    pub spike: Handle<RimMat>,
}

#[derive(Resource, Clone)]
pub struct WaterMats {
    pub floor: Handle<StandardMaterial>,
    pub water: Handle<StandardMaterial>,
}

pub fn make_gfx(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    mut rim_assets: ResMut<Assets<RimMat>>,
) {
    let tex = Tex {
        sand: images.add(procedural::sand_color()),
        sand_n: images.add(procedural::sand_normal()),
        rock: images.add(procedural::rock_color()),
        rock_n: images.add(procedural::rock_normal()),
        car_mr: images.add(procedural::car_metal_rough()),
        caustic: images.add(procedural::caustics()),
    };

    let rock_base = StandardMaterial {
        base_color_texture: Some(tex.rock.clone()),
        normal_map_texture: Some(tex.rock_n.clone()),
        perceptual_roughness: 0.85,
        uv_transform: Affine2::from_scale(Vec2::splat(3.0)),
        ..default()
    };
    let spike_base = StandardMaterial {
        base_color: Color::srgb(0.6, 0.6, 0.65),
        metallic: 0.9,
        perceptual_roughness: 0.3,
        ..default()
    };
    let rims = RimMats {
        rock: rim_assets.add(RimMat {
            base: rock_base,
            extension: RimExt {
                rim: Vec4::new(1.0, 0.55, 0.2, 1.5),
            },
        }),
        spike: rim_assets.add(RimMat {
            base: spike_base,
            extension: RimExt {
                rim: Vec4::new(0.4, 0.8, 1.0, 3.0),
            },
        }),
    };

    let water = WaterMats {
        floor: std_mats.add(StandardMaterial {
            base_color: Color::srgb(0.35, 0.28, 0.2),
            emissive: LinearRgba::rgb(1.2, 1.8, 1.9),
            emissive_texture: Some(tex.caustic.clone()),
            perceptual_roughness: 0.9,
            uv_transform: Affine2::from_scale(Vec2::splat(6.0)),
            ..default()
        }),
        water: std_mats.add(StandardMaterial {
            base_color: Color::srgba(0.1, 0.35, 0.5, 0.55),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.05,
            normal_map_texture: Some(tex.sand_n.clone()),
            uv_transform: Affine2::from_scale(Vec2::splat(10.0)),
            ..default()
        }),
    };

    commands.insert_resource(tex);
    commands.insert_resource(rims);
    commands.insert_resource(water);
}

// ---- Quality presets ------------------------------------------------------------

fn apply_quality(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut quality: ResMut<Quality>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    cam: Query<Entity, With<MainCam>>,
    sun: Query<Entity, With<Sun>>,
    mut dust: Query<&mut Visibility, With<DustVolume>>,
) {
    if keys.just_pressed(KeyCode::F1) {
        *quality = quality.next();
    }
    if !quality.is_changed() {
        return;
    }
    let Ok(cam) = cam.get_single() else { return };
    let q = *quality;
    {
        let mut c = commands.entity(cam);
        match q {
            Quality::Low => {
                c.remove::<Bloom>()
                    .remove::<ScreenSpaceAmbientOcclusion>()
                    .remove::<VolumetricFog>()
                    .remove::<Fxaa>();
                shadow_map.size = 1024;
            }
            Quality::Medium => {
                c.insert((
                    Bloom::NATURAL,
                    ScreenSpaceAmbientOcclusion::default(),
                    Fxaa::default(),
                ))
                .remove::<VolumetricFog>();
                shadow_map.size = 2048;
            }
            Quality::High => {
                c.insert((
                    Bloom::NATURAL,
                    ScreenSpaceAmbientOcclusion::default(),
                    Fxaa::default(),
                    VolumetricFog {
                        ambient_intensity: 0.1,
                        ..default()
                    },
                ));
                shadow_map.size = 4096;
            }
        }
    }
    if let Ok(s) = sun.get_single() {
        let mut sc = commands.entity(s);
        if q == Quality::High {
            sc.insert(VolumetricLight);
        } else {
            sc.remove::<VolumetricLight>();
        }
    }
    for mut v in &mut dust {
        *v = if q == Quality::High {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

// ---- Volumetric dust ------------------------------------------------------------

#[derive(Component)]
struct DustVolume;

fn spawn_dust(mut commands: Commands) {
    commands.spawn((
        FogVolume {
            fog_color: Color::srgb(0.95, 0.65, 0.35),
            density_factor: 0.04,
            ..default()
        },
        Transform::from_xyz(0.0, 20.0, 0.0).with_scale(Vec3::new(500.0, 60.0, 500.0)),
        Visibility::Hidden,
        DustVolume,
    ));
}

fn follow_dust(
    player: Query<&Transform, (With<Player>, Without<DustVolume>)>,
    mut dust: Query<&mut Transform, (With<DustVolume>, Without<Player>)>,
) {
    let (Ok(p), Ok(mut d)) = (player.get_single(), dust.get_single_mut()) else {
        return;
    };
    d.translation.x = p.translation.x;
    d.translation.z = p.translation.z;
}

// ---- Water caustics -------------------------------------------------------------

fn animate_water(
    time: Res<Time>,
    mats: Option<Res<WaterMats>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(mats) = mats else { return };
    let t = time.elapsed_secs();
    if let Some(m) = materials.get_mut(&mats.floor) {
        m.uv_transform = Affine2::from_scale_angle_translation(
            Vec2::splat(6.0),
            0.3 * (t * 0.2).sin(),
            Vec2::new(t * 0.05, t * 0.03),
        );
    }
    if let Some(m) = materials.get_mut(&mats.water) {
        m.uv_transform = Affine2::from_scale_angle_translation(
            Vec2::splat(10.0),
            0.0,
            Vec2::new(t * 0.04, -t * 0.03),
        );
    }
}

// ---- Planar reflection (mirrored geometry under a glossy, translucent road) ------

/// Marks an entity that should be mirrored in the road.
#[derive(Component)]
pub struct Reflected;

#[derive(Component)]
struct MirrorOf(Entity);

fn spawn_mirrors(
    mut commands: Commands,
    new: Query<(Entity, &Mesh3d, &MeshMaterial3d<StandardMaterial>), Added<Reflected>>,
) {
    for (e, mesh, mat) in &new {
        commands.spawn((
            Mesh3d(mesh.0.clone()),
            MeshMaterial3d(mat.0.clone()),
            Transform::default(),
            NotShadowCaster,
            MirrorOf(e),
        ));
    }
}

/// Mirror about the road plane (y = 0.02). Cars only yaw, so flipping Y scale is exact.
fn sync_mirrors(
    mut commands: Commands,
    mut mirrors: Query<(Entity, &MirrorOf, &mut Transform)>,
    sources: Query<&Transform, Without<MirrorOf>>,
) {
    for (e, m, mut t) in &mut mirrors {
        match sources.get(m.0) {
            Ok(s) => {
                t.translation = Vec3::new(s.translation.x, 0.04 - s.translation.y, s.translation.z);
                t.rotation = s.rotation;
                t.scale = Vec3::new(s.scale.x, -s.scale.y, s.scale.z);
            }
            Err(_) => commands.entity(e).despawn(),
        }
    }
}
