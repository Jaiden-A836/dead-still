# Handoff

State: builds, `cargo test` (47 tests) and `cargo clippy --all-targets` are clean. The game itself has not been played in a terminal since these changes.

## Systems added
- **Map** (`src/game/map.rs`, `world.rs`): doors, spike traps, snares, crates, room types, decorations, candles, blood trails.
- **Upgrades** (`perks.rs`): 22 hand-made perks; offers are ~90% generated (stat effects, rarity, names).
- **Rarity** (`rarity.rs`): shared scale for enemies, floors, weapons, upgrades.
- **Weapons** (`weapon.rs`): frame + material + up to 2 traits + rarity. Weapon numbers come from `Held::spec()`.
- **Enemies** (`genome.rs`, `ai.rs`): ~25% presets, rest generated (mover, attack, quirks). Enemies carry weapons and drop them when hit hard.
- **Melee** (`combat.rs`): 3-hit combo with finisher, lunge, hit-freeze (`hitstop`), wall slams, dash cut. Dash gives ~0.35s real-time invulnerability (`dash_ghost`).

## Not done / ideas
- No non-weapon items yet (healing, ammo, grenades); weapons are the only item type.
- Nothing balances the new rarity/budget numbers; expect tuning (`Genome::generate`, `Rarity::roll`, `Held::mods`).
- Melee feel and dash grace need playtesting.
- Old `.ai/tasks` entries are still drafts.
