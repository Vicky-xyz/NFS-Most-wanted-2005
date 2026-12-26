# Highline Pursuit

Open-world arcade racing + police pursuit game in Rust (Bevy 0.15).
Original game: original names, cars and content.

## Run
```
cargo run --release
```
Run from the project folder so `assets/` is found.

## Controls
W/S gas-brake, A/D steer, Left Shift nitro, R toggle rain, Esc menu.
Menus: number keys, arrows, Enter, Esc.

## Graphics (v0.3)
F1 cycles Low / Medium (default) / High. Medium suits a laptop RTX 3050.
- Procedural noise textures (sand, rock) generated in code, no image files
- Normal mapping (cracked boulders, dunes), metallic-roughness map (chrome vs rust car paint)
- SSAO, cascaded soft shadows, ACES filmic tone mapping, HDR bloom on emissive lights
- Fresnel rim light (custom WGSL shader `assets/shaders/rim.wgsl`) on boulders and spikes
- Diffuse-transmission flags (backlit cloth, an SSS stand-in)
- Glossy road that gets wetter in rain
- Lakes with animated caustics over sunken rocks
- Volumetric dust fog (High only)

## Features (v0.4)
- **Looping circuit map** (original layout, ~4 km, spline-generated) with guard rails, boulders, buildings, cliffs, lakes and a minimap
- **Physics**: velocity separate from heading (slides and drifts), handbrake, speed-sensitive steering, tyre grip, off-road drag,
  damage that cuts top speed, impulse collisions with rails, rocks, buildings, cops and roadblocks
- **Races**: Sprint, Circuit (laps), Tollbooth, Speedtrap. A 15-rival Blacklist with cash and car rewards
- **Safe house** (save, sleep, wait for night), **tuning shop** (4 upgrades x 3 levels, paint, repairs), **dealership** (buy/select cars)
  Park in the glowing ring (no heat, no race) and press E
- **Police**: heat 1-7, rubber-band chasers, roadblocks, spike strips, bounty, cooldown, busted/escape
- Nitro, day/night, rain, save/load (`save.ron`), data-driven cars and rivals (`assets/data/*.ron`)

- **Pursuit breakers**: 8 orange pads along the loop; drive over one while wanted and the pylon topples across the road, wrecking cops and paying bounty
- **Helicopter** (heat 5+): hovers over you with a searchlight and keeps you "in sight"; outrun it with nitro for ~8 s to shake it
- **Procedural audio**: gear-shifting engine, tyre screech, sirens, rotor thump, crash thuds (all synthesised in code; M mutes)
- **Car models** built from parts: cabin glass, wheels, rear wing, light bars

- **Background music** (original, synthesised): calm menu loop, driving loop, faster chase loop that fades in when you're wanted
- **Rival collisions**: shove, bounce, damage; the rival stumbles, drifts sideways and can be rear-ended forward
- **First-run polish**: title screen, controls help (shown once, then under Menu > Controls), Settings (master/music/effects volume, graphics quality, fullscreen; saved to `settings.ron`), F11 fullscreen

## Not yet built
Imported 3D models, multiplayer, cop-vs-rival interaction.
(Planar road reflections were dropped with the straight road: they need the ground cut away under the road.)

## Crash-safety rules
No `unwrap()`/`expect()` in gameplay code; every file load/save handles errors and falls back.
