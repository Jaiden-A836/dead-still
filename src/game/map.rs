//! Floor plans: generating a ward of rooms and corridors, doors, traps and
//! dressing, collision against its walls, line of sight, and the distance
//! field enemies follow.

use std::collections::VecDeque;

use crate::math::Vec2;
use crate::rng::Rng;

/// What one map tile is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Wall,
    Floor,
    Hatch,
    /// A shut door: solid until something comes near.
    Door,
    /// A door that has swung open.
    DoorOpen,
    /// A floor trap that rises and sinks on a timer.
    Spikes,
    /// A hidden-in-plain-sight trap that fires once.
    Snare,
    /// A crate: solid cover.
    Crate,
}

/// What lies on a floor tile without blocking it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deco {
    None,
    Bones,
    Skull,
    Rubble,
    Web,
    Corpse,
    Candle,
}

/// The state of a spike trap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spike {
    Down,
    Warn,
    Up,
}

/// Seconds for one spike cycle.
const SPIKE_PERIOD: f32 = 3.0;
/// Seconds the spikes stay up.
const SPIKE_UP: f32 = 1.1;
/// Seconds of warning before they rise.
const SPIKE_WARN: f32 = 0.7;

/// What a room is for, which decides how it is dressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomKind {
    Plain,
    Morgue,
    Slaughter,
    Shrine,
    Storage,
    Trapped,
}

/// The outline of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Rect,
    Rounded,
    Ellipse,
    Cross,
}

/// A rectangular room, in tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub kind: RoomKind,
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

    const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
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
    /// Loose dressing on each tile.
    pub deco: Vec<Deco>,
    /// Tiles the player has seen at least once.
    pub seen: Vec<bool>,
    pub rooms: Vec<Room>,
    pub spawn: (i32, i32),
    pub hatch: (i32, i32),
    /// Doors that are still shut.
    pub doors: Vec<(i32, i32)>,
    /// Tiles holding a candle, which give light.
    pub candles: Vec<(i32, i32)>,
    /// World seconds the traps have been running.
    pub trap_time: f32,
}

impl Map {
    /// Builds a first-depth floor; see [`Map::generate_at`].
    pub fn generate(rng: &mut Rng, width: i32, height: i32) -> Self {
        Self::generate_at(rng, width, height, 1)
    }

    /// Builds a connected floor of rooms joined by corridors, then dresses it
    /// with doors, traps, cover and gore. The player starts in the first room;
    /// the hatch sits in the room farthest away. Deeper floors are nastier.
    pub fn generate_at(rng: &mut Rng, width: i32, height: i32, depth: u32) -> Self {
        let len = (width * height) as usize;
        let mut map = Self {
            width,
            height,
            tiles: vec![Tile::Wall; len],
            variant: (0..len).map(|_| (rng.next_u64() & 0xff) as u8).collect(),
            blood: vec![0.0; len],
            deco: vec![Deco::None; len],
            seen: vec![false; len],
            rooms: Vec::new(),
            spawn: (0, 0),
            hatch: (0, 0),
            doors: Vec::new(),
            candles: Vec::new(),
            trap_time: 0.0,
        };
        map.place_rooms(rng);
        map.connect_rooms(rng);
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
        map.dress_rooms(rng, depth);
        map.dress_corridors(rng, depth);
        map.sprinkle(rng);
        map.place_doors(rng, depth);
        map.repair();
        let doors: Vec<_> = map
            .doors
            .iter()
            .copied()
            .filter(|&(x, y)| map.tile(x, y) == Tile::Door)
            .collect();
        map.doors = doors;
        map
    }

    /// Scatters non-overlapping rooms.
    fn place_rooms(&mut self, rng: &mut Rng) {
        let target = ((self.width * self.height) / 140).clamp(6, 18);
        let mut attempts = 0;
        while self.rooms.len() < target as usize && attempts < 600 {
            attempts += 1;
            let w = if rng.chance(0.15) {
                rng.range(13, 19)
            } else {
                rng.range(5, 13)
            };
            let h = if rng.chance(0.15) {
                rng.range(9, 13)
            } else {
                rng.range(4, 9)
            };
            let room = Room {
                x: rng.range(1, self.width - w - 1),
                y: rng.range(1, self.height - h - 1),
                w,
                h,
                kind: RoomKind::Plain,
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
                kind: RoomKind::Plain,
            };
            self.carve_room(rng, room);
            self.rooms.push(room);
        }
    }

    /// Turns a room's area into floor, in one of a few outlines.
    fn carve_room(&mut self, rng: &mut Rng, room: Room) {
        let roll = rng.f32();
        let shape = if roll < 0.35 {
            Shape::Rect
        } else if roll < 0.60 {
            Shape::Rounded
        } else if roll < 0.80 && room.w >= 7 && room.h >= 5 {
            Shape::Ellipse
        } else if room.w >= 8 && room.h >= 6 {
            Shape::Cross
        } else {
            Shape::Rect
        };
        let (cx, cy) = (room.w as f32 / 2.0, room.h as f32 / 2.0);
        for y in room.y..room.y + room.h {
            for x in room.x..room.x + room.w {
                let (lx, ly) = (x - room.x, y - room.y);
                let inside = match shape {
                    Shape::Rect => true,
                    Shape::Rounded => {
                        let corner_x = lx == 0 || lx == room.w - 1;
                        let corner_y = ly == 0 || ly == room.h - 1;
                        !(corner_x && corner_y)
                    }
                    Shape::Ellipse => {
                        let nx = (lx as f32 + 0.5 - cx) / cx;
                        let ny = (ly as f32 + 0.5 - cy) / cy;
                        nx * nx + ny * ny <= 1.08
                    }
                    Shape::Cross => {
                        let in_row = ly >= room.h / 3 && ly < room.h - room.h / 3;
                        let in_col = lx >= room.w / 3 && lx < room.w - room.w / 3;
                        in_row || in_col
                    }
                };
                if inside {
                    self.set(x, y, Tile::Floor);
                }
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

    /// A two-wide corridor, either L-shaped or with a Z-bend, so nothing gets
    /// stuck in it.
    fn corridor(&mut self, rng: &mut Rng, a: (i32, i32), b: (i32, i32)) {
        if rng.chance(0.3) && (a.0 - b.0).abs() > 6 {
            let mid = (a.0 + b.0) / 2 + rng.range(-2, 3);
            self.carve_line(a, (mid, a.1));
            self.carve_line((mid, a.1), (mid, b.1));
            self.carve_line((mid, b.1), b);
            return;
        }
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

    /// A random tile inside a room, `margin` tiles in from its edge.
    fn spot(&self, rng: &mut Rng, room: Room, margin: i32) -> (i32, i32) {
        (
            rng.range(room.x + margin, room.x + room.w - margin),
            rng.range(room.y + margin, room.y + room.h - margin),
        )
    }

    /// Whether a tile is too near a room's middle to hold anything solid.
    fn near_center(room: Room, x: i32, y: i32, reach: i32) -> bool {
        let (cx, cy) = room.center();
        (x - cx).abs() <= reach && (y - cy).abs() <= reach
    }

    /// Lays loose dressing on a bare floor tile.
    fn put_deco(&mut self, x: i32, y: i32, deco: Deco) {
        if self.tile(x, y) == Tile::Floor && self.deco[self.index(x, y)] == Deco::None {
            let i = self.index(x, y);
            self.deco[i] = deco;
            if deco == Deco::Candle {
                self.candles.push((x, y));
            }
        }
    }

    /// Soaks a tile and, more lightly, its neighbors.
    fn pool(&mut self, x: i32, y: i32, radius: i32, amount: f32) {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                if d > radius as f32 + 0.3 || !self.is_floor(x + dx, y + dy) {
                    continue;
                }
                let i = self.index(x + dx, y + dy);
                self.blood[i] =
                    (self.blood[i] + amount * (1.0 - d / (radius as f32 + 1.5))).min(1.0);
            }
        }
    }

    /// Picks what a room is for.
    fn pick_kind(rng: &mut Rng, room: Room, depth: u32) -> RoomKind {
        let big = room.w >= 7 && room.h >= 5;
        let roll = rng.f32();
        let trap_odds = if depth >= 2 { 0.14 } else { 0.0 };
        if roll < 0.28 {
            RoomKind::Plain
        } else if roll < 0.40 && big {
            RoomKind::Morgue
        } else if roll < 0.52 {
            RoomKind::Slaughter
        } else if roll < 0.62 && big {
            RoomKind::Shrine
        } else if roll < 0.62 + trap_odds && big {
            RoomKind::Trapped
        } else if roll < 0.90 {
            RoomKind::Storage
        } else {
            RoomKind::Plain
        }
    }

    /// Gives each room a purpose and dresses it to match. The first room and
    /// the hatch room stay clear of anything solid or dangerous.
    fn dress_rooms(&mut self, rng: &mut Rng, depth: u32) {
        for i in 0..self.rooms.len() {
            let room = self.rooms[i];
            let safe = i == 0 || room.center() == self.hatch;
            let kind = if safe {
                RoomKind::Plain
            } else {
                Self::pick_kind(rng, room, depth)
            };
            self.rooms[i].kind = kind;
            match kind {
                RoomKind::Plain => self.dress_plain(rng, room, safe),
                RoomKind::Morgue => self.dress_morgue(rng, room),
                RoomKind::Slaughter => self.dress_slaughter(rng, room),
                RoomKind::Shrine => self.dress_shrine(rng, room),
                RoomKind::Storage => self.dress_storage(rng, room),
                RoomKind::Trapped => self.dress_trapped(rng, room, depth),
            }
        }
    }

    /// Pillars in big rooms, plus a little litter.
    fn dress_plain(&mut self, rng: &mut Rng, room: Room, safe: bool) {
        if !safe && room.w >= 8 && room.h >= 6 && rng.chance(0.55) {
            let pillars = rng.range(1, 4);
            for _ in 0..pillars {
                let (x, y) = self.spot(rng, room, 2);
                if !Self::near_center(room, x, y, 0) && self.is_floor(x, y) {
                    self.set(x, y, Tile::Wall);
                    if rng.chance(0.5) && self.is_floor(x + 1, y) {
                        self.set(x + 1, y, Tile::Wall);
                    }
                }
            }
        }
        for _ in 0..rng.range(0, 3) {
            let (x, y) = self.spot(rng, room, 1);
            let deco = *rng
                .pick(&[Deco::Bones, Deco::Rubble, Deco::Rubble, Deco::Skull])
                .unwrap_or(&Deco::Rubble);
            self.put_deco(x, y, deco);
        }
    }

    /// Slabs, corpses and cold, pooled blood.
    fn dress_morgue(&mut self, rng: &mut Rng, room: Room) {
        let slabs = rng.range(2, 5);
        for _ in 0..slabs {
            let (x, y) = self.spot(rng, room, 1);
            if Self::near_center(room, x, y, 1) {
                continue;
            }
            for dx in 0..2 {
                if self.is_floor(x + dx, y) && !Self::near_center(room, x + dx, y, 1) {
                    self.set(x + dx, y, Tile::Crate);
                }
            }
        }
        for _ in 0..rng.range(3, 6) {
            let (x, y) = self.spot(rng, room, 1);
            self.put_deco(x, y, Deco::Corpse);
            self.pool(x, y, 1, 0.5);
        }
        for _ in 0..2 {
            let (x, y) = self.spot(rng, room, 1);
            self.put_deco(x, y, Deco::Bones);
        }
    }

    /// A room that was a slaughter: blood everywhere and what is left.
    fn dress_slaughter(&mut self, rng: &mut Rng, room: Room) {
        for _ in 0..rng.range(4, 8) {
            let (x, y) = self.spot(rng, room, 0);
            self.pool(x, y, rng.range(1, 4), rng.range_f32(0.5, 1.0));
        }
        for _ in 0..rng.range(2, 6) {
            let (x, y) = self.spot(rng, room, 1);
            self.put_deco(x, y, Deco::Corpse);
        }
        for _ in 0..rng.range(2, 5) {
            let (x, y) = self.spot(rng, room, 1);
            let deco = if rng.chance(0.3) {
                Deco::Skull
            } else {
                Deco::Bones
            };
            self.put_deco(x, y, deco);
        }
    }

    /// Candles around an offering of bones.
    fn dress_shrine(&mut self, rng: &mut Rng, room: Room) {
        let (cx, cy) = room.center();
        for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
            self.put_deco(cx + dx, cy + dy, Deco::Candle);
        }
        self.put_deco(cx, cy, Deco::Skull);
        for (dx, dy) in [(-1, 0), (1, 1), (0, -1)] {
            if rng.chance(0.6) {
                self.put_deco(cx + dx, cy + dy, Deco::Bones);
            }
        }
        self.pool(cx, cy, 1, 0.6);
        for (x, y) in [
            (room.x + 1, room.y + 1),
            (room.x + room.w - 2, room.y + room.h - 2),
        ] {
            if rng.chance(0.7) {
                self.put_deco(x, y, Deco::Candle);
            }
        }
    }

    /// Crates stacked for cover.
    fn dress_storage(&mut self, rng: &mut Rng, room: Room) {
        for _ in 0..rng.range(2, 5) {
            let (x, y) = self.spot(rng, room, 1);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
                if rng.chance(0.55)
                    && self.is_floor(x + dx, y + dy)
                    && self.tile(x + dx, y + dy) == Tile::Floor
                    && !Self::near_center(room, x + dx, y + dy, 1)
                    && room.contains(x + dx, y + dy)
                {
                    self.set(x + dx, y + dy, Tile::Crate);
                }
            }
        }
        for _ in 0..rng.range(1, 4) {
            let (x, y) = self.spot(rng, room, 1);
            self.put_deco(x, y, Deco::Rubble);
        }
    }

    /// Spike patches and snares, with the bones of whoever tried them.
    fn dress_trapped(&mut self, rng: &mut Rng, room: Room, depth: u32) {
        let patches = rng.range(2, 4) + (depth as i32 / 4).min(3);
        for _ in 0..patches {
            let (x, y) = self.spot(rng, room, 1);
            if Self::near_center(room, x, y, 2) {
                continue;
            }
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if self.tile(x + dx, y + dy) == Tile::Floor && room.contains(x + dx, y + dy) {
                    self.set(x + dx, y + dy, Tile::Spikes);
                }
            }
            self.put_deco(x - 1, y, Deco::Bones);
        }
        for _ in 0..rng.range(1, 3) {
            let (x, y) = self.spot(rng, room, 1);
            if !Self::near_center(room, x, y, 1) && self.tile(x, y) == Tile::Floor {
                self.set(x, y, Tile::Snare);
            }
        }
    }

    /// Floor tiles that belong to a corridor rather than a room.
    fn corridor_tiles(&self) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for y in 1..self.height - 1 {
            for x in 1..self.width - 1 {
                if self.tile(x, y) == Tile::Floor
                    && !self.rooms.iter().any(|r| r.contains(x, y))
                    && self.deco[self.index(x, y)] == Deco::None
                {
                    out.push((x, y));
                }
            }
        }
        out
    }

    /// Spike gauntlets, snares, litter and blood trails in the passages.
    fn dress_corridors(&mut self, rng: &mut Rng, depth: u32) {
        let tiles = self.corridor_tiles();
        if tiles.is_empty() {
            return;
        }
        let spawn = self.spawn;
        let far = |x: i32, y: i32| (x - spawn.0).abs() + (y - spawn.1).abs() > 12;
        let is_corr = |map: &Self, x: i32, y: i32| {
            map.tile(x, y) == Tile::Floor && !map.rooms.iter().any(|r| r.contains(x, y))
        };
        if depth >= 2 {
            let gauntlets = rng.range(0, 2 + (depth as i32 / 3).min(3));
            for _ in 0..gauntlets {
                let (x, y) = tiles[rng.index(tiles.len())];
                let block = [(0, 0), (1, 0), (0, 1), (1, 1)];
                if far(x, y) && block.iter().all(|&(dx, dy)| is_corr(self, x + dx, y + dy)) {
                    for (dx, dy) in block {
                        self.set(x + dx, y + dy, Tile::Spikes);
                    }
                    self.put_deco(x - 1, y, Deco::Bones);
                }
            }
        }
        if depth >= 2 {
            for _ in 0..rng.range(0, 3) {
                let (x, y) = tiles[rng.index(tiles.len())];
                if far(x, y) && self.tile(x, y) == Tile::Floor {
                    self.set(x, y, Tile::Snare);
                }
            }
        }
        for _ in 0..(tiles.len() / 45).max(2) {
            let (x, y) = tiles[rng.index(tiles.len())];
            let deco = *rng
                .pick(&[Deco::Bones, Deco::Rubble, Deco::Rubble, Deco::Skull])
                .unwrap_or(&Deco::Rubble);
            self.put_deco(x, y, deco);
        }
        // Blood trails: something was dragged this way.
        for _ in 0..rng.range(2, 5) {
            let (mut x, mut y) = tiles[rng.index(tiles.len())];
            let (dx, dy) = *rng
                .pick(&[(1, 0), (-1, 0), (0, 1), (0, -1)])
                .unwrap_or(&(1, 0));
            let mut amount = rng.range_f32(0.5, 0.9);
            for _ in 0..rng.range(6, 14) {
                if !self.is_floor(x, y) {
                    break;
                }
                let i = self.index(x, y);
                self.blood[i] = self.blood[i].max(amount);
                amount = (amount - 0.04).max(0.15);
                x += dx;
                y += dy;
            }
        }
    }

    /// Webs in corners, anywhere.
    fn sprinkle(&mut self, rng: &mut Rng) {
        for y in 1..self.height - 1 {
            for x in 1..self.width - 1 {
                if self.tile(x, y) != Tile::Floor || self.deco[self.index(x, y)] != Deco::None {
                    continue;
                }
                let side = self.is_wall(x - 1, y) || self.is_wall(x + 1, y);
                let end = self.is_wall(x, y - 1) || self.is_wall(x, y + 1);
                if side && end && rng.chance(0.18) {
                    self.put_deco(x, y, Deco::Web);
                }
            }
        }
    }

    /// Hangs a door in some of the narrow openings into each room.
    fn place_doors(&mut self, rng: &mut Rng, depth: u32) {
        let chance = (0.55 + depth as f32 * 0.02).min(0.8);
        for r in 0..self.rooms.len() {
            let room = self.rooms[r];
            let sides = [
                ((room.x, room.y - 1), (1, 0), room.w, (0, 1)),
                ((room.x, room.y + room.h), (1, 0), room.w, (0, -1)),
                ((room.x - 1, room.y), (0, 1), room.h, (1, 0)),
                ((room.x + room.w, room.y), (0, 1), room.h, (-1, 0)),
            ];
            for ((sx, sy), (ax, ay), len, (ix, iy)) in sides {
                let mut run: Vec<(i32, i32)> = Vec::new();
                for k in 0..=len {
                    let (x, y) = (sx + ax * k, sy + ay * k);
                    let opening = k < len
                        && self.tile(x, y) == Tile::Floor
                        && self.deco[self.index(x, y)] == Deco::None
                        && self.is_floor(x + ix, y + iy)
                        && self.is_floor(x - ix, y - iy)
                        && room.contains(x + ix, y + iy);
                    if opening {
                        run.push((x, y));
                        continue;
                    }
                    if (1..=2).contains(&run.len()) {
                        let first = run[0];
                        let last = run[run.len() - 1];
                        let capped = !self.is_floor(first.0 - ax, first.1 - ay)
                            && !self.is_floor(last.0 + ax, last.1 + ay);
                        if capped && rng.chance(chance) {
                            for &(dx, dy) in &run {
                                self.set(dx, dy, Tile::Door);
                                self.doors.push((dx, dy));
                            }
                        }
                    }
                    run.clear();
                }
            }
        }
    }

    /// Reconnects any walkable tile that dressing cut off from the start.
    fn repair(&mut self) {
        let start = self.spawn;
        let field = self.distance_field(start);
        for (i, &steps) in field.iter().enumerate() {
            let (x, y) = (i as i32 % self.width, i as i32 / self.width);
            if self.passable(x, y) && steps == u16::MAX {
                self.carve_line((x, y), start);
            }
        }
    }

    /// Whether a tile can be walked through once any door on it is open.
    pub fn passable(&self, x: i32, y: i32) -> bool {
        !matches!(self.tile(x, y), Tile::Wall | Tile::Crate)
    }

    /// Where a spike trap is in its cycle.
    pub fn spike_state(&self, x: i32, y: i32) -> Spike {
        let t = self.spike_clock(x, y) % SPIKE_PERIOD;
        if t < SPIKE_UP {
            Spike::Up
        } else if t > SPIKE_PERIOD - SPIKE_WARN {
            Spike::Warn
        } else {
            Spike::Down
        }
    }

    /// Which rise of the spikes a tile is on, so each rise hurts once.
    pub fn spike_cycle(&self, x: i32, y: i32) -> i64 {
        (self.spike_clock(x, y) / SPIKE_PERIOD) as i64
    }

    fn spike_clock(&self, x: i32, y: i32) -> f32 {
        let phase = ((x >> 1) * 7 + (y >> 1) * 13).rem_euclid(10) as f32 / 10.0;
        self.trap_time + phase * SPIKE_PERIOD
    }

    /// Swings a door open. Returns whether it was shut.
    pub fn open_door(&mut self, x: i32, y: i32) -> bool {
        if self.tile(x, y) == Tile::Door {
            self.set(x, y, Tile::DoorOpen);
            true
        } else {
            false
        }
    }

    /// Lays something on the floor where a body fell.
    pub fn add_deco(&mut self, pos: Vec2, deco: Deco) {
        let (x, y) = pos.tile();
        if self.in_bounds(x, y) {
            self.put_deco(x, y, deco);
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
        matches!(self.tile(x, y), Tile::Wall | Tile::Door | Tile::Crate)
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
        if !self.in_bounds(from.0, from.1) || !self.passable(from.0, from.1) {
            return field;
        }
        let mut queue = VecDeque::new();
        field[self.index(from.0, from.1)] = 0;
        queue.push_back(from);
        while let Some((x, y)) = queue.pop_front() {
            let d = field[self.index(x, y)];
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if self.passable(nx, ny) {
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
            if !self.passable(nx, ny) {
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
            if self.tile(x, y) == Tile::Floor && !self.blocked(Vec2::center_of((x, y)), 0.45) {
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
                    if map.passable(x, y) {
                        assert_ne!(field[map.index(x, y)], u16::MAX, "seed {seed} ({x},{y})");
                    }
                }
            }
            assert_ne!(map.spawn, map.hatch, "seed {seed}");
            assert!(map.is_floor(map.hatch.0, map.hatch.1));
        }
    }

    #[test]
    fn floors_have_variety_and_stay_connected() {
        let (mut doors, mut spikes, mut crates, mut deco) = (0, 0, 0, 0);
        for seed in 0..40 {
            let mut rng = Rng::new(seed);
            let map = Map::generate_at(&mut rng, 70, 36, 6);
            let field = map.distance_field(map.spawn);
            doors += map.doors.len();
            for y in 0..map.height {
                for x in 0..map.width {
                    match map.tile(x, y) {
                        Tile::Spikes => spikes += 1,
                        Tile::Crate => crates += 1,
                        _ => {}
                    }
                    if map.deco[map.index(x, y)] != Deco::None {
                        deco += 1;
                    }
                    if map.passable(x, y) {
                        assert_ne!(field[map.index(x, y)], u16::MAX, "seed {seed}");
                    }
                }
            }
            assert_eq!(
                map.tile(map.hatch.0, map.hatch.1),
                Tile::Floor,
                "seed {seed}"
            );
        }
        assert!(doors > 0 && spikes > 0 && crates > 0 && deco > 0);
    }

    #[test]
    fn doors_open_and_spikes_cycle() {
        let mut rng = Rng::new(4);
        let mut map = Map::generate_at(&mut rng, 70, 36, 3);
        if let Some(&(x, y)) = map.doors.first() {
            assert!(map.is_wall(x, y));
            assert!(map.open_door(x, y));
            assert!(!map.is_wall(x, y));
        }
        let mut seen = [false; 3];
        for step in 0..40 {
            map.trap_time = step as f32 * 0.1;
            seen[match map.spike_state(2, 2) {
                Spike::Down => 0,
                Spike::Warn => 1,
                Spike::Up => 2,
            }] = true;
        }
        assert!(seen.iter().all(|&s| s));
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
        let mut map = Map::generate(&mut rng, 60, 34);
        for (x, y) in map.doors.clone() {
            map.open_door(x, y);
        }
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
