//! The look of each floor: its name, wall and floor colors and glyphs. Each
//! depth picks a theme and shifts its colors a little, so no two floors match.

use crate::color::{Rgb, rgb};
use crate::rng::Rng;

/// Colors, glyphs and a name for one floor.
#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
    pub wall: Rgb,
    pub wall_dark: Rgb,
    pub floor: Rgb,
    pub wall_glyphs: [char; 3],
    pub floor_glyphs: [char; 4],
}

struct Base {
    name: &'static str,
    wall: Rgb,
    floor: Rgb,
    wall_glyphs: [char; 3],
    floor_glyphs: [char; 4],
}

const BASES: [Base; 6] = [
    Base {
        name: "the ward",
        wall: rgb(150, 156, 150),
        floor: rgb(84, 90, 92),
        wall_glyphs: ['█', '█', '▓'],
        floor_glyphs: ['·', ' ', ' ', '˙'],
    },
    Base {
        name: "the morgue",
        wall: rgb(130, 150, 170),
        floor: rgb(70, 80, 96),
        wall_glyphs: ['█', '▓', '█'],
        floor_glyphs: ['┼', ' ', ' ', '·'],
    },
    Base {
        name: "the ossuary",
        wall: rgb(190, 176, 140),
        floor: rgb(96, 84, 66),
        wall_glyphs: ['▓', '█', '▒'],
        floor_glyphs: ['∙', ' ', '¸', ' '],
    },
    Base {
        name: "the drowned halls",
        wall: rgb(70, 120, 120),
        floor: rgb(40, 70, 76),
        wall_glyphs: ['█', '▓', '▓'],
        floor_glyphs: ['~', ' ', ' ', '≈'],
    },
    Base {
        name: "the furnace",
        wall: rgb(150, 80, 50),
        floor: rgb(80, 50, 36),
        wall_glyphs: ['█', '▓', '█'],
        floor_glyphs: ['·', ' ', '\'', ' '],
    },
    Base {
        name: "the flesh",
        wall: rgb(150, 50, 70),
        floor: rgb(84, 30, 40),
        wall_glyphs: ['▓', '█', '▒'],
        floor_glyphs: ['°', ' ', ' ', '·'],
    },
];

/// Words for naming the deeper floors once the base themes repeat.
const DEEP_WORDS: [&str; 10] = [
    "lower",
    "hollow",
    "weeping",
    "silent",
    "rotten",
    "black",
    "sunken",
    "last",
    "bleeding",
    "forgotten",
];

impl Theme {
    /// The theme for a depth, with small random shifts.
    pub fn for_depth(depth: u32, rng: &mut Rng) -> Self {
        let index = (depth.saturating_sub(1) as usize) % BASES.len();
        let base = &BASES[index];
        let lap = depth.saturating_sub(1) as usize / BASES.len();
        let name = if lap == 0 {
            base.name.to_owned()
        } else {
            let word = rng.pick(&DEEP_WORDS).copied().unwrap_or("lower");
            format!("the {word} {}", base.name.trim_start_matches("the "))
        };
        // Deeper laps drain color toward blood.
        let rot = (lap as f32 * 0.18).min(0.6);
        let jitter = |c: Rgb, rng: &mut Rng| {
            Rgb::new(
                c.r * rng.range_f32(0.9, 1.1),
                c.g * rng.range_f32(0.9, 1.1),
                c.b * rng.range_f32(0.9, 1.1),
            )
            .lerp(rgb(120, 20, 24), rot)
        };
        let wall = jitter(base.wall, rng);
        Self {
            name,
            wall,
            wall_dark: wall.scale(0.55),
            floor: jitter(base.floor, rng),
            wall_glyphs: base.wall_glyphs,
            floor_glyphs: base.floor_glyphs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_floors_get_new_names() {
        let mut rng = Rng::new(1);
        assert_eq!(Theme::for_depth(1, &mut rng).name, "the ward");
        let deep = Theme::for_depth(7, &mut rng);
        assert!(deep.name.ends_with("ward") && deep.name != "the ward");
    }
}
