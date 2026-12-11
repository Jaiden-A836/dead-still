//! Lighting: the player's lantern, flashes and glowing things, cast against
//! the walls so darkness hides what it should.

use crate::color::Rgb;
use crate::math::Vec2;

use super::map::Map;

/// A light to cast this frame.
pub struct Source {
    pub pos: Vec2,
    pub radius: f32,
    pub color: Rgb,
}

/// Light per tile, and which tiles the player can see.
pub struct LightMap {
    width: i32,
    height: i32,
    rgb: Vec<Rgb>,
    visible: Vec<bool>,
}

impl LightMap {
    pub fn new(width: i32, height: i32) -> Self {
        let len = (width * height).max(0) as usize;
        Self {
            width,
            height,
            rgb: vec![Rgb::default(); len],
            visible: vec![false; len],
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            None
        } else {
            Some((y * self.width + x) as usize)
        }
    }

    /// Recomputes every tile's light. The first source is the player's
    /// lantern: what it reaches is marked visible and remembered on the map.
    pub fn compute(&mut self, map: &mut Map, sources: &[Source]) {
        self.rgb.fill(Rgb::default());
        self.visible.fill(false);
        for (n, source) in sources.iter().enumerate() {
            let lantern = n == 0;
            let origin = source.pos.tile();
            let r = source.radius;
            let reach = r.ceil() as i32 + 1;
            for y in origin.1 - reach..=origin.1 + reach {
                for x in origin.0 - reach..=origin.0 + reach {
                    let Some(i) = self.index(x, y) else {
                        continue;
                    };
                    let d = Vec2::center_of((x, y)).distance(source.pos);
                    if d > r + 0.5 {
                        continue;
                    }
                    if !map.los_tiles(origin, (x, y)) {
                        continue;
                    }
                    let falloff = (1.0 - d / (r + 0.5)).clamp(0.0, 1.0).powf(1.25);
                    self.rgb[i] = self.rgb[i].add(source.color.scale(falloff));
                    if lantern {
                        self.visible[i] = true;
                        map.seen[i] = true;
                    }
                }
            }
        }
    }

    /// The light on a tile.
    pub fn at(&self, x: i32, y: i32) -> Rgb {
        self.index(x, y).map_or(Rgb::default(), |i| self.rgb[i])
    }

    /// How brightly a tile is lit, `0.0` and up.
    pub fn level(&self, x: i32, y: i32) -> f32 {
        self.at(x, y).max_channel()
    }

    /// Whether the player can see a tile.
    pub fn visible(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some_and(|i| self.visible[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn lantern_lights_its_own_tile_and_marks_it_seen() {
        let mut map = Map::generate(&mut Rng::new(2), 50, 30);
        let mut light = LightMap::new(map.width, map.height);
        let pos = Vec2::center_of(map.spawn);
        light.compute(
            &mut map,
            &[Source {
                pos,
                radius: 6.0,
                color: Rgb::new(1.0, 1.0, 1.0),
            }],
        );
        assert!(light.level(map.spawn.0, map.spawn.1) > 0.8);
        assert!(light.visible(map.spawn.0, map.spawn.1));
        assert!(map.seen[map.index(map.spawn.0, map.spawn.1)]);
        assert!(light.level(0, 0) < 0.01);
    }
}
