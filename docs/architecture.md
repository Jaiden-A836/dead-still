# Architecture

| Path | Role |
| --- | --- |
| `src/main.rs` | arguments, the frame loop |
| `src/term/` | terminal session, double-buffered cell screen, input to controls |
| `src/game.rs` | game state, phases, the time rule, floors, player control |
| `src/game/ai.rs` | enemy behavior and attacks |
| `src/game/combat.rs` | shooting, melee, throwing, bullets, damage and kills |
| `src/game/map.rs` | floor generation, collision, line of sight, distance field |
| `src/game/light.rs` | lantern and dynamic lighting |
| `src/game/fx.rs` | particles, lights, floating text, shake |
| `src/game/{actors,weapon,perks,theme}.rs` | data for bodies, weapons, perks and floor looks |
| `src/render.rs`, `src/render/screens.rs` | drawing the world, HUD and menus |
| `src/sound.rs` | sound cues the game queues |
| `src/audio/` | synthesizer, effects, seeded music, kira playback (`audio` feature) |
| `src/save.rs` | the saved record |

The game never touches the terminal or the audio device: it reads `Controls`, writes `Cue`s and exposes state that `render` draws. Simulation runs on world time (`dt × time_scale`); the player and the UI run on real time.

Checks: `cargo test`, `cargo clippy --all-targets`, `cargo fmt --check`.
