//! Procedural sound and music: every sample is synthesised in code, no audio files needed.
//! M mutes; volumes live in the Settings screen.
use crate::car::{Car, Player};
use crate::helicopter::Heli;
use crate::police::Heat;
use crate::settings::Settings;
use crate::state::GameState;
use bevy::audio::{
    AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackMode, PlaybackSettings, Volume,
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const RATE: u32 = 22_050;

pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Muted>()
            .add_systems(Startup, setup_audio)
            .add_systems(Update, (update_audio, crash_sound));
    }
}

#[derive(Resource, Default)]
struct Muted(bool);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Voice {
    Engine,
    Screech,
    Siren,
    Rotor,
    MusicMenu,
    MusicDrive,
    MusicChase,
}

#[derive(Resource)]
struct Sounds {
    crash: Handle<AudioSource>,
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + samples.len() * 2);
    v.extend(b"RIFF");
    v.extend((36 + data_len).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(1u16.to_le_bytes()); // PCM
    v.extend(1u16.to_le_bytes()); // mono
    v.extend(RATE.to_le_bytes());
    v.extend((RATE * 2).to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend(16u16.to_le_bytes());
    v.extend(b"data");
    v.extend(data_len.to_le_bytes());
    for s in samples {
        v.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    v
}

/// Deterministic white noise in -1..1.
fn noise(i: u32) -> f32 {
    let mut h = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    h = (h >> 22) ^ h;
    (h & 0xffff) as f32 / 32767.5 - 1.0
}

fn engine() -> Vec<f32> {
    (0..RATE)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let mut s = 0.0;
            for k in 1..=6 {
                s += (TAU * 55.0 * k as f32 * t).sin() / k as f32;
            }
            s * (1.0 + 0.3 * (TAU * 11.0 * t).sin()) * 0.35
        })
        .collect()
}

fn screech() -> Vec<f32> {
    (0..RATE)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            noise(i) * 0.4 + (TAU * 1200.0 * t).sin() * 0.25 + (TAU * 1810.0 * t).sin() * 0.15
        })
        .collect()
}

fn siren() -> Vec<f32> {
    (0..RATE)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = if t < 0.5 { 960.0 } else { 770.0 };
            (TAU * f * t).sin() * 0.5
        })
        .collect()
}

fn rotor() -> Vec<f32> {
    (0..RATE)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let env = (PI * 12.0 * t).sin().max(0.0).powi(4);
            (noise(i) * 0.6 + (TAU * 40.0 * t).sin() * 0.6) * env
        })
        .collect()
}

fn crash() -> Vec<f32> {
    let n = (RATE as f32 * 0.35) as u32;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            noise(i) * (-t * 12.0).exp() * 0.8 + (TAU * 90.0 * t).sin() * (-t * 8.0).exp() * 0.6
        })
        .collect()
}

fn midi(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

/// An original 8-bar loop in A minor (Am - F - C - G, twice).
/// Bass on eighths, 16th-note arpeggio, optional pad and drums.
fn music(bpm: f32, drums: bool, arp: f32, pad: f32, bass: f32) -> Vec<f32> {
    const CHORDS: [(f32, [f32; 3]); 4] = [
        (45.0, [57.0, 60.0, 64.0]),
        (41.0, [53.0, 57.0, 60.0]),
        (48.0, [60.0, 64.0, 67.0]),
        (43.0, [55.0, 59.0, 62.0]),
    ];
    const PAT: [usize; 8] = [0, 1, 2, 1, 0, 2, 1, 2];
    let rate = RATE as f32;
    let beat = (rate * 60.0 / bpm) as usize;
    let step = (beat / 4).max(1);
    let half = (beat / 2).max(1);
    let bar_len = beat * 4;
    let total = bar_len * 8;

    let mut out: Vec<f32> = (0..total)
        .map(|i| {
            let (root, tones) = CHORDS[(i / bar_len) % 4];
            let bar_pos = (i % bar_len) as f32 / bar_len as f32;
            let bar_t = (i % bar_len) as f32 / rate;
            let s16 = i / step;
            let t16 = (i % step) as f32 / rate;
            let t8 = (i % half) as f32 / rate;
            let in_beat = (i % beat) as f32 / rate;
            let mut s = 0.0;

            s += bass * (TAU * midi(root) * t8).sin() * (-t8 * 5.0).exp();

            let octave = if (s16 / 8) % 2 == 1 { 12.0 } else { 0.0 };
            let f = midi(tones[PAT[s16 % 8] % 3] + octave);
            let a = (TAU * f * t16).sin() + 0.4 * (TAU * 2.0 * f * t16).sin();
            s += arp * a * (-t16 * 14.0).exp();

            if pad > 0.0 {
                let env = (PI * bar_pos).sin().max(0.0).sqrt();
                let mut p = 0.0;
                for n in tones {
                    p += (TAU * midi(n - 12.0) * bar_t).sin();
                }
                s += pad * 0.35 * p * env;
            }

            if drums {
                let phase = TAU * (45.0 * in_beat + 75.0 * (1.0 - (-30.0 * in_beat).exp()) / 30.0);
                s += 0.8 * phase.sin() * (-in_beat * 12.0).exp();
                if (i / half) % 2 == 1 {
                    s += 0.15 * noise(i as u32) * (-t8 * 60.0).exp();
                }
            }
            s * 0.5
        })
        .collect();

    // Short fades so the loop point doesn't click.
    let n = out.len();
    let fade = 220.min(n / 2);
    for k in 0..fade {
        let g = k as f32 / fade as f32;
        out[k] *= g;
        out[n - 1 - k] *= g;
    }
    out
}

fn setup_audio(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let mut make = |s: Vec<f32>| {
        sources.add(AudioSource {
            bytes: wav(&s).into(),
        })
    };
    let loops = [
        (Voice::Engine, make(engine())),
        (Voice::Screech, make(screech())),
        (Voice::Siren, make(siren())),
        (Voice::Rotor, make(rotor())),
        (Voice::MusicMenu, make(music(84.0, false, 0.12, 0.5, 0.15))),
        (Voice::MusicDrive, make(music(124.0, true, 0.22, 0.0, 0.3))),
        (Voice::MusicChase, make(music(144.0, true, 0.3, 0.0, 0.35))),
    ];
    let crash = make(crash());
    for (voice, handle) in loops {
        commands.spawn((
            AudioPlayer(handle),
            PlaybackSettings {
                mode: PlaybackMode::Loop,
                volume: Volume::new(0.0),
                ..default()
            },
            voice,
        ));
    }
    commands.insert_resource(Sounds { crash });
}

#[allow(clippy::too_many_arguments)]
fn update_audio(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    settings: Res<Settings>,
    mut muted: ResMut<Muted>,
    state: Res<State<GameState>>,
    heat: Res<Heat>,
    player: Query<(&Transform, &Car), With<Player>>,
    helis: Query<&Transform, (With<Heli>, Without<Player>)>,
    sinks: Query<(&AudioSink, &Voice)>,
) {
    if keys.just_pressed(KeyCode::KeyM) {
        muted.0 = !muted.0;
    }
    let driving = *state.get() == GameState::Driving;
    let loud = if muted.0 { 0.0 } else { settings.master };
    let sfx_master = if driving { loud * settings.sfx } else { 0.0 };
    let music_master = loud * settings.music * 0.4;

    let want_music = if !driving {
        Voice::MusicMenu
    } else if heat.level > 0 {
        Voice::MusicChase
    } else {
        Voice::MusicDrive
    };

    let (mut pitch, mut engine_vol, mut screech_vol, mut rotor_vol) = (1.0, 0.0, 0.0, 0.0);
    if let Ok((t, car)) = player.get_single() {
        // Five "gears": pitch climbs, drops at each shift.
        let ratio = (car.speed.abs() / car.spec.top_speed.max(1.0)).clamp(0.0, 1.2);
        let g = (ratio * 5.0).floor().min(4.0);
        let within = (ratio * 5.0 - g).clamp(0.0, 1.0);
        pitch = 0.7 + within * 0.9 + g * 0.1;
        engine_vol = 0.2 + 0.25 * ratio.min(1.0);

        let f3 = Vec3::from(t.forward());
        let r = Vec2::new(-f3.z, f3.x).normalize_or_zero();
        let slip = car.vel.dot(r).abs();
        screech_vol = ((slip - 3.0) / 9.0).clamp(0.0, 1.0) * 0.4;

        if let Some(h) = helis.iter().next() {
            let d = h.translation.distance(t.translation);
            rotor_vol = (1.0 - d / 200.0).clamp(0.0, 1.0) * 0.5;
        }
    }
    let siren_vol = if heat.level > 0 { 0.12 } else { 0.0 };
    let fade = (time.delta_secs() * 2.0).min(1.0);

    for (sink, voice) in &sinks {
        match voice {
            Voice::Engine => {
                sink.set_speed(pitch);
                sink.set_volume(engine_vol * sfx_master);
            }
            Voice::Screech => sink.set_volume(screech_vol * sfx_master),
            Voice::Siren => sink.set_volume(siren_vol * sfx_master),
            Voice::Rotor => sink.set_volume(rotor_vol * sfx_master),
            m => {
                // Music crossfades between menu, driving and chase tracks.
                let target = if *m == want_music { music_master } else { 0.0 };
                let cur = sink.volume();
                sink.set_volume(cur + (target - cur) * fade);
            }
        }
    }
}

/// One-shot thud whenever the car takes new damage.
fn crash_sound(
    mut commands: Commands,
    state: Res<State<GameState>>,
    muted: Res<Muted>,
    settings: Res<Settings>,
    sounds: Option<Res<Sounds>>,
    player: Query<&Car, With<Player>>,
    mut last: Local<f32>,
) {
    let (Some(sounds), Ok(car)) = (sounds, player.get_single()) else {
        return;
    };
    if car.damage > *last + 0.0005 && *state.get() == GameState::Driving && !muted.0 {
        commands.spawn((
            AudioPlayer(sounds.crash.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::new(settings.master * settings.sfx)),
        ));
    }
    *last = car.damage;
}
