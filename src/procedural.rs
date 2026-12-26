//! Procedurally generated textures: no image files needed.
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    smooth(((x - a) / (b - a)).clamp(0.0, 1.0))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Tileable value noise: lattice wraps every `period` cells.
fn vnoise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = smooth(x - xi);
    let fy = smooth(y - yi);
    let (x0, y0) = (xi as i32, yi as i32);
    let h = |a: i32, b: i32| hash(a.rem_euclid(period), b.rem_euclid(period), seed);
    let top = lerp(h(x0, y0), h(x0 + 1, y0), fx);
    let bot = lerp(h(x0, y0 + 1), h(x0 + 1, y0 + 1), fx);
    lerp(top, bot, fy)
}

/// Tileable fractal noise in 0..1. u,v in 0..1 (or slightly beyond).
pub fn fbm(u: f32, v: f32, base: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut p) = (0.0, 0.5, 0.0, base);
    for o in 0..octaves {
        sum += amp * vnoise(u * p as f32, v * p as f32, p, seed + o);
        norm += amp;
        amp *= 0.5;
        p *= 2;
    }
    sum / norm
}

fn make_image(size: u32, data: Vec<u8>, srgb: bool) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        if srgb {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        },
        RenderAssetUsages::default(),
    );
    let mut d = ImageSamplerDescriptor::linear();
    d.address_mode_u = ImageAddressMode::Repeat;
    d.address_mode_v = ImageAddressMode::Repeat;
    d.address_mode_w = ImageAddressMode::Repeat;
    img.sampler = ImageSampler::Descriptor(d);
    img
}

fn paint(size: u32, srgb: bool, f: impl Fn(f32, f32) -> [f32; 4]) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let c = f(x as f32 / size as f32, y as f32 / size as f32);
            for ch in c {
                data.push((ch.clamp(0.0, 1.0) * 255.0) as u8);
            }
        }
    }
    make_image(size, data, srgb)
}

/// Height field -> tangent-space normal map (wraps, so it tiles).
fn normal_map(size: u32, strength: f32, h: impl Fn(f32, f32) -> f32) -> Image {
    let n = size as i32;
    let heights: Vec<f32> = (0..size * size)
        .map(|i| h((i % size) as f32 / size as f32, (i / size) as f32 / size as f32))
        .collect();
    let at = |x: i32, y: i32| heights[(y.rem_euclid(n) * n + x.rem_euclid(n)) as usize];
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let dx = at(x + 1, y) - at(x - 1, y);
            let dy = at(x, y + 1) - at(x, y - 1);
            let v = Vec3::new(-dx * strength, -dy * strength, 1.0).normalize();
            data.push(((v.x * 0.5 + 0.5) * 255.0) as u8);
            data.push(((v.y * 0.5 + 0.5) * 255.0) as u8);
            data.push(((v.z * 0.5 + 0.5) * 255.0) as u8);
            data.push(255);
        }
    }
    make_image(size, data, false)
}

/// Procedural noise: flat orange becomes sand.
pub fn sand_color() -> Image {
    paint(512, true, |u, v| {
        let n = smoothstep(0.3, 0.7, fbm(u, v, 4, 5, 1));
        let grain = fbm(u, v, 64, 2, 2);
        let k = 0.9 + 0.2 * grain;
        [
            lerp(0.86, 0.95, n) * k,
            lerp(0.45, 0.82, n) * k,
            lerp(0.16, 0.55, n) * k,
            1.0,
        ]
    })
}

pub fn sand_normal() -> Image {
    normal_map(256, 6.0, |u, v| {
        let dunes = fbm(u, v, 16, 4, 3);
        let ripples = (u * 40.0 + dunes * 6.0).sin() * 0.04;
        dunes * 0.3 + ripples
    })
}

fn crack_depth(u: f32, v: f32) -> f32 {
    let r = (2.0 * fbm(u, v, 6, 4, 5) - 1.0).abs();
    1.0 - smoothstep(0.0, 0.08, r)
}

pub fn rock_color() -> Image {
    paint(512, true, |u, v| {
        let tone = 0.6 + 0.6 * fbm(u, v, 8, 5, 6);
        let crack = crack_depth(u, v);
        let k = tone * (1.0 - 0.7 * crack);
        [0.5 * k, 0.4 * k, 0.32 * k, 1.0]
    })
}

/// Normal mapping: cuts cracks in the boulders.
pub fn rock_normal() -> Image {
    normal_map(256, 5.0, |u, v| {
        fbm(u, v, 8, 5, 6) * 0.6 - crack_depth(u, v) * 0.8
    })
}

/// Roughness map: green = roughness, blue = metallic. Chrome where smooth, rust where noisy.
pub fn car_metal_rough() -> Image {
    paint(256, false, |u, v| {
        let rust = smoothstep(0.52, 0.62, fbm(u, v, 6, 5, 7));
        [1.0, lerp(0.12, 0.9, rust), lerp(1.0, 0.15, rust), 1.0]
    })
}

/// Bright network of lines, scrolled over lake floors for water caustics.
pub fn caustics() -> Image {
    paint(256, true, |u, v| {
        let a = fbm(u, v, 5, 3, 8);
        let b = fbm(u + 0.37, v + 0.11, 5, 3, 9);
        let c1 = 1.0 - smoothstep(0.0, 0.07, (a - 0.5).abs());
        let c2 = 1.0 - smoothstep(0.0, 0.07, (b - 0.5).abs());
        let l = (c1 + c2).min(1.0).powf(1.5);
        [l * 0.8, l, l, 1.0]
    })
}
