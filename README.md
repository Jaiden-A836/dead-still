# dead-still

An endless, arcade-style horror shooter that runs in your terminal. Time only moves when you do: stand still and the bullets crawl.

Descend through procedurally generated floors by lantern light, scavenge and throw weapons, parry shots back with a blade, and take a perk at every hatch. Music and sound effects are synthesized while the game runs, from each floor's seed.

## Run

```sh
cargo run --release
```

Options: `--mute`, `--seed N`, `--help`. Build without audio using `cargo build --no-default-features`.

Needs a terminal of at least 60×20. A terminal with 24-bit color and key-release reporting (kitty, WezTerm, Ghostty, iTerm2) plays best; others work with 256 colors and timed key holds.

## Controls

| Key | Action |
| --- | --- |
| `W A S D` | move |
| arrows or `I J K L` | attack in that direction (aim snaps to nearby enemies) |
| mouse | aim; left click fires, right click throws |
| `space` | dash |
| `F` | throw your weapon |
| `E` | grab or swap a weapon |
| `P` / `Esc` | pause |
| `M` | mute |

More in [docs/](docs/README.md).

## License

MIT
