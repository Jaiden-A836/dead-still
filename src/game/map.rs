//! Floor plans: generating a ward of rooms and corridors, collision against
//! its walls, line of sight, and the distance field enemies follow.

use std::collections::VecDeque;

use crate::math::Vec2;
use crate::rng::Rng;

/// What one map tile is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Wall,
    Floor,
    Hatch,
}

/// A rectangular room, in tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Room {
    /// The room's middle tile.
    pub const fn center(self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    const fn overlaps(self, o: Self, margin: i32) -> bool {
        self.x - margin < o.x + o.w
            && o.x - margin < self.x + self.w
            && self.y - margin < o.y + o.h
            && o.y - margin < self.y + self.h
    }
}

/// One floor: its tiles, blood, memory of what was seen, rooms, start and hatch.
pub struct Map {
    pub width: i32,
    pub height: i32,
    tiles: Vec<Tile>,
    /// A per-tile number used to vary glyphs.
    pub variant: Vec<u8>,
    /// How much blood has soaked each tile, `0.0..=1.0`.
    pub blood: Vec<f32>,
    /// Tiles the player has seen at least once.
    pub seen: Vec<bool>,
    pub rooms: Vec<Room>,
    pub spawn: (i32, i32),
    pub hatch: (i32, i32),
}

impl Map {
    /// Builds a connected floor of rooms joined by corridors. The player
    /// starts in the first room; the hatch sits in the room farthest away.
    pub fn generate(rng: &mut Rng, width: i32, height: i32) -> Self {
        let len = (width * height) as usize;
        let mut map = Self {
            width,
            height,
            tiles: vec![Tile::Wall; len],
            variant: (0..len).map(|_| (rng.next_u64() & 0xff) as u8).collect(),
            blood: vec![0.0; len],
            seen: vec![false; len],
            rooms: Vec::new(),
            spawn: (0, 0),
            hatch: (0, 0),
        };
        map.place_rooms(rng);
        map.connect_rooms(rng);
        map.decorate_rooms(rng);
        map.spawn = map.rooms[0].center();
        map.set(map.spawn.0, map.spawn.1, Tile::Floor);
        let field = map.distance_field(map.spawn);
        let farthest = map
            .rooms
            .iter()
            .skip(1)
            .map(|r| r.center())
            .filter(|&c| map.is_floor(c.0, c.1))
            .max_by_key(|&(x, y)| field[map.index(x, y)]);
        map.hatch = farthest.unwrap_or(map.spawn);
        map
    }

    /// Scatters non-overlapping rooms.
    fn place_rooms(&mut self, rng: &mut Rng) {
        let target = ((self.width * self.height) / 140).clamp(6, 18);
        let mut attempts = 0;
        while self.rooms.len() < target as usize && attempts < 600 {
            attempts += 1;
            let w = rng.range(5, 13);
            let h = rng.range(4, 9);
            let room = Room {
                x: rng.range(1, self.width - w - 1),
                y: rng.range(1, self.height - h - 1),
                w,
                h,
            };
            if self.rooms.iter().any(|r| r.overlaps(room, 2)) {
                continue;
            }
            self.carve_room(rng, room);
            self.rooms.push(room);
        }
        if self.rooms.is_empty() {
            let room = Room {
                x: 2,
                y: 2,
                w: (self.width - 4).max(3),
                h: (self.height - 4).max(3),
            };
            self.carve_room(rng, room);
            self.rooms.push(room);
        }
    }

    /// Turns a room's area into floor.
    fn carve_room(&mut self, rng: &mut Rng, room: Room) {
        let rounded = rng.chance(0.35);
        for y in room.y..room.y + room.h {
            for x in room.x..room.x + room.w {
                let corner_x = x == room.x || x == room.x + room.w - 1;
                let corner_y = y == room.y || y == room.y + room.h - 1;
                if rounded && corner_x && corner_y {
                    continue;
                }
                self.set(x, y, Tile::Floor);
            }
        }
    }

    /// Joins every room to its nearest earlier neighbor, then adds a few loops
    /// so there is always more than one way around.
    fn connect_rooms(&mut self, rng: &mut Rng) {
        for i in 1..self.rooms.len() {
            let (cx, cy) = self.rooms[i].center();
            let nearest = (0..i)
                .min_by_key(|&j| {
                    let (ox, oy) = self.rooms[j].center();
                    (ox - cx).abs() + (oy - cy).abs()
                })
                .unwrap_or(0);
            let other = self.rooms[nearest].center();
            self.corridor(rng, (cx, cy), other);
        }
        let loops = (self.rooms.len() / 4).max(1);
        for _ in 0..loops {
            if self.rooms.len() < 3 {
                break;
            }
            let a = self.rooms[rng.index(self.rooms.len())].center();
            let b = self.rooms[rng.index(self.rooms.len())].center();
            if a != b {
                self.corridor(rng, a, b);
            }
        }
    }

    /// An L-shaped corridor two tiles wide, so nothing gets stuck in it.
    fn corridor(&mut self, rng: &mut Rng, a: (i32, i32), b: (i32, i32)) {
        let horizontal_first = rng.chance(0.5);
        let corner = if horizontal_first {
            (b.0, a.1)
        } else {
            (a.0, b.1)
        };
        self.carve_line(a, corner);
        self.carve_line(corner, b);
    }

    /// Carves a two-wide straight path between two tiles.
    fn carve_line(&mut self, a: (i32, i32), b: (i32, i32)) {
        let (mut x, mut y) = a;
        loop {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (tx, ty) = (x + dx, y + dy);
                if tx > 0 && ty > 0 && tx < self.width - 1 && ty < self.height - 1 {
                    self.set(tx, ty, Tile::Floor);
                }
            }
            if (x, y) == b {
                break;
            }
            x += (b.0 - x).signum();
            if x == b.0 {
                y += (b.1 - y).signum();
            }
        }
    }

    /// Puts pillars in some large rooms for cover.
    fn decorate_rooms(&mut self, rng: &mut Rng) {
        for i in 1..self.rooms.len() {
            let room = self.rooms[i];
            if room.w < 8 || room.h < 6 || !rng.chance(0.55) {
                continue;
            }
            let pillars = rng.range(1, 4);
            for _ in 0..pillars {
                let x = rng.range(room.x + 2, room.x + room.w - 3);
                let y = rng.range(room.y + 2, room.y + room.h - 2);
                if (x, y) != room.center() {
                    self.set(x, y, Tile::Wall);
                    if rng.chance(0.5) {
                        self.set(x + 1, y, Tile::Wall);
                    }
                }
            }
        }
        // Pillars must never cut the floor in two.
        let start = self.rooms[0].center();
        let field = self.distance_field(start);
        for (i, &steps) in field.iter().enumerate() {
            if self.tiles[i] == Tile::Floor && steps == u16::MAX {
                let (x, y) = (i as i32 % self.width, i as i32 / self.width);
                self.carve_line((x, y), start);
            }
        }
    }

    /// Index of a tile in the per-tile arrays.
    pub fn index(&self, x: i32, y: i32) -> usize {
        (y * self.width + x) as usize
    }

    /// Whether a tile is on the map.
    pub const fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    /// The tile at a position; off-map is wall.
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if self.in_bounds(x, y) {
            self.tiles[self.index(x, y)]
        } else {
            Tile::Wall
        }
    }

    /// Changes a tile.
    pub fn set(&mut self, x: i32, y: i32, tile: Tile) {
        if self.in_bounds(x, y) {
            let i = self.index(x, y);
            self.tiles[i] = tile;
        }
    }

    /// Whether a tile blocks movement and sight.
    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        self.tile(x, y) == Tile::Wall
    }

    /// Whether a tile can be walked on.
    pub fn is_floor(&self, x: i32, y: i32) -> bool {
        !self.is_wall(x, y)
    }

    /// Whether a square body of half-size `r` centered on `pos` touches a wall.
    pub fn blocked(&self, pos: Vec2, r: f32) -> bool {
        let x0 = (pos.x - r).floor() as i32;
        let x1 = (pos.x + r).floor() as i32;
        let y0 = (pos.y - r).floor() as i32;
        let y1 = (pos.y + r).floor() as i32;
        (y0..=y1).any(|y| (x0..=x1).any(|x| self.is_wall(x, y)))
    }

    /// Moves a body by `delta`, sliding along walls. Returns the new position
    /// and whether a wall stopped it.
    pub fn move_slide(&self, pos: Vec2, delta: Vec2, r: f32) -> (Vec2, bool) {
        let mut p = pos;
        let mut hit = false;
        let steps = (delta.length() / 0.3).ceil().max(1.0) as i32;
        let step = delta * (1.0 / steps as f32);
        for _ in 0..steps {
            let nx = Vec2::new(p.x + step.x, p.y);
            if self.blocked(nx, r) {
                hit = true;
            } else {
                p = nx;
            }
            let ny = Vec2::new(p.x, p.y + step.y);
            if self.blocked(ny, r) {
                hit = true;
            } else {
                p = ny;
            }
        }
        (p, hit)
    }

    /// Whether nothing solid lies on the line between two tiles. The end tile
    /// itself may be a wall, so walls can be seen.
    pub fn los_tiles(&self, a: (i32, i32), b: (i32, i32)) -> bool {
        let (mut x, mut y) = a;
        let dx = (b.0 - a.0).abs();
        let dy = -(b.1 - a.1).abs();
        let sx = (b.0 - a.0).signum();
        let sy = (b.1 - a.1).signum();
        let mut err = dx + dy;
        while (x, y) != b {
            if (x, y) != a && self.is_wall(x, y) {
                return false;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
        true
    }

    /// Line of sight between two points.
    pub fn los(&self, a: Vec2, b: Vec2) -> bool {
        self.los_tiles(a.tile(), b.tile())
    }

    /// Steps from `from` to every reachable tile, `u16::MAX` where unreachable.
    pub fn distance_field(&self, from: (i32, i32)) -> Vec<u16> {
        let mut field = vec![u16::MAX; self.tiles.len()];
        if !self.in_bounds(from.0, from.1) || self.is_wall(from.0, from.1) {
            return field;
        }
        let mut queue = VecDeque::new();
        field[self.index(from.0, from.1)] = 0;
        queue.push_back(from);
        while let Some((x, y)) = queue.pop_front() {
            let d = field[self.index(x, y)];
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if self.is_floor(nx, ny) {
                    let i = self.index(nx, ny);
                    if field[i] == u16::MAX {
                        field[i] = d + 1;
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
        field
    }

    /// The direction to step from `pos` to go downhill on `field`, or zero.
    pub fn downhill(&self, field: &[u16], pos: Vec2) -> Vec2 {
        let (tx, ty) = pos.tile();
        if !self.in_bounds(tx, ty) {
            return Vec2::ZERO;
        }
        let here = field[self.index(tx, ty)];
        let mut best = (here, (tx, ty));
        for (dx, dy) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let (nx, ny) = (tx + dx, ty + dy);
            if !self.is_floor(nx, ny) {
                continue;
            }
            // No cutting corners past a wall.
            if dx != 0 && dy != 0 && (self.is_wall(tx + dx, ty) || self.is_wall(tx, ty + dy)) {
                continue;
            }
            let d = field[self.index(nx, ny)];
            if d < best.0 {
                best = (d, (nx, ny));
            }
        }
        if best.1 == (tx, ty) {
            return Vec2::ZERO;
        }
        (Vec2::center_of(best.1) - pos).normalized()
    }

    /// Opens the hatch.
    pub fn open_hatch(&mut self) {
        self.set(self.hatch.0, self.hatch.1, Tile::Hatch);
    }

    /// Floor tiles inside a room, away from walls.
    pub fn room_floor(&self, rng: &mut Rng, room: Room) -> Option<(i32, i32)> {
        for _ in 0..30 {
            let x = rng.range(room.x + 1, room.x + room.w - 1);
            let y = rng.range(room.y + 1, room.y + room.h - 1);
            if self.is_floor(x, y) && !self.blocked(Vec2::center_of((x, y)), 0.45) {
                return Some((x, y));
            }
        }
        None
    }

    /// Soaks a tile with blood.
    pub fn add_blood(&mut self, pos: Vec2, amount: f32) {
        let (x, y) = pos.tile();
        if self.in_bounds(x, y) {
            let i = self.index(x, y);
            self.blood[i] = (self.blood[i] + amount).min(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_floor_tile_is_reachable() {
        for seed in 0..40 {
            let mut rng = Rng::new(seed);
            let map = Map::generate(&mut rng, 60, 34);
            let field = map.distance_field(map.spawn);
            for y in 0..map.height {
                for x in 0..map.width {
                    if map.is_floor(x, y) {
                        assert_ne!(field[map.index(x, y)], u16::MAX, "seed {seed} ({x},{y})");
                    }
                }
            }
            assert_ne!(map.spawn, map.hatch, "seed {seed}");
            assert!(map.is_floor(map.hatch.0, map.hatch.1));
        }
    }

    #[test]
    fn border_is_solid() {
        let mut rng = Rng::new(3);
        let map = Map::generate(&mut rng, 50, 30);
        for x in 0..map.width {
            assert!(map.is_wall(x, 0));
            assert!(map.is_wall(x, map.height - 1));
        }
    }

    #[test]
    fn sliding_stops_at_walls() {
        let mut rng = Rng::new(9);
        let map = Map::generate(&mut rng, 50, 30);
        let start = Vec2::center_of(map.spawn);
        let (end, _) = map.move_slide(start, Vec2::new(-100.0, 0.0), 0.3);
        assert!(!map.blocked(end, 0.3));
        assert!(end.x > 0.0);
    }

    #[test]
    fn downhill_leads_to_source() {
        let mut rng = Rng::new(11);
        let map = Map::generate(&mut rng, 60, 34);
        let field = map.distance_field(map.spawn);
        let mut pos = Vec2::center_of(map.hatch);
        for _ in 0..4000 {
            let dir = map.downhill(&field, pos);
            if dir.is_zero() {
                break;
            }
            pos = map.move_slide(pos, dir * 0.25, 0.3).0;
        }
        assert_eq!(pos.tile(), map.spawn);
    }
}
