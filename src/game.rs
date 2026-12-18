//! The game state and its per-frame update. The rule at its heart: the world
//! only runs at full speed while the player moves or acts.

pub mod actors;
mod ai;
mod combat;
pub mod fx;
pub mod genome;
pub mod light;
pub mod map;
pub mod perks;
pub mod rarity;
pub mod theme;
pub mod weapon;
mod world;

use crate::color::{BLOOD, EMBER, Rgb, rgb};
use crate::math::{Vec2, approach};
use crate::rng::Rng;
use crate::save::Record;
use crate::sound::{Cue, MusicCue, Sfx};
use crate::term::input::{Action, Controls};

use actors::{Beam, Bullet, Enemy, Kind, Pickup, Player, SupplyDrop, Thrown};
use fx::Fx;
use light::{LightMap, Source};
use map::Map;
use perks::{Perk, Perks, Upgrade};
use theme::Theme;
use weapon::{Held, Weapon};

/// Rows taken by the HUD above and below the map.
pub const HUD_TOP: i32 = 1;
/// Terminal columns per tile.
pub const TILE_COLS: i32 = 4;
/// Terminal rows per tile.
pub const TILE_ROWS: i32 = 2;
pub const HUD_BOTTOM: i32 = 1;

/// Which screen the game is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Title,
    Playing,
    Paused,
    Choosing,
    Dead,
}

/// A line of text across the screen that fades out.
pub struct Banner {
    pub title: String,
    pub subtitle: String,
    pub life: f32,
}

/// The whole game: the run, the current floor and everything on it.
pub struct Game {
    pub phase: Phase,
    rng: Rng,
    pub depth: u32,
    pub map: Map,
    pub theme: Theme,
    pub light: LightMap,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub bullets: Vec<Bullet>,
    pub thrown: Vec<Thrown>,
    pub pickups: Vec<Pickup>,
    pub supplies: Vec<SupplyDrop>,
    pub beams: Vec<Beam>,
    pub fx: Fx,
    pub perks: Perks,
    /// How fast the world runs, `0.0..=1.0`.
    pub time_scale: f32,
    pub score: u64,
    pub kills: u32,
    pub combo: u32,
    combo_timer: f32,
    pub record: Record,
    pub new_record: bool,
    pub banner: Option<Banner>,
    pub whisper: Option<(String, f32)>,
    pub sounds: Vec<Cue>,
    pub clock: f32,
    pub camera: Vec2,
    player_prev: Vec2,
    cam_vel: Vec2,
    /// Map columns and rows that fit on screen.
    pub view: (i32, i32),
    /// Screen size in cells.
    pub screen: (i32, i32),
    flow: Vec<u16>,
    flow_from: (i32, i32),
    pub hatch_open: bool,
    breed_timer: f32,
    breed_waves: u8,
    heartbeat: f32,
    pub cause: String,
    pub hitstop: f32,
    pub floor_rarity: rarity::Rarity,
    death_timer: f32,
    pub offer: Vec<Upgrade>,
    pub cursor: usize,
    pub floor_seed: u64,
    next_id: u32,
    /// Killing blows already survived on this floor.
    wind_used: u8,
    pub quit: bool,
    empty_nag: f32,
}

impl Game {
    pub fn new(seed: u64, record: Record) -> Self {
        let mut rng = Rng::new(seed);
        let floor_seed = rng.next_u64();
        let mut floor_rng = Rng::new(floor_seed);
        let map = Map::generate(&mut floor_rng, 60, 32);
        let theme = Theme::for_depth(1, &mut floor_rng);
        let light = LightMap::new(map.width, map.height);
        let player = Player::new(Vec2::center_of(map.spawn), Held::FISTS);
        Self {
            phase: Phase::Title,
            rng,
            depth: 0,
            camera: player.pos,
            player_prev: player.pos,
            cam_vel: Vec2::ZERO,
            map,
            theme,
            light,
            player,
            enemies: Vec::new(),
            bullets: Vec::new(),
            thrown: Vec::new(),
            pickups: Vec::new(),
            supplies: Vec::new(),
            beams: Vec::new(),
            fx: Fx::new(seed ^ 0xF00D),
            perks: Perks::default(),
            time_scale: 1.0,
            score: 0,
            kills: 0,
            combo: 0,
            combo_timer: 0.0,
            record,
            new_record: false,
            banner: None,
            whisper: None,
            sounds: Vec::new(),
            clock: 0.0,
            view: (40, 20),
            screen: (160, 42),
            flow: Vec::new(),
            flow_from: (-1, -1),
            hatch_open: false,
            breed_timer: 0.0,
            breed_waves: 0,
            heartbeat: 0.0,
            cause: String::new(),
            hitstop: 0.0,
            floor_rarity: rarity::Rarity::Common,
            death_timer: 0.0,
            offer: Vec::new(),
            cursor: 0,
            floor_seed,
            next_id: 1,
            wind_used: 0,
            quit: false,
            empty_nag: 0.0,
        }
    }

    /// What the music should follow.
    pub fn mood(&self) -> crate::sound::Mood {
        if self.phase == Phase::Title {
            return crate::sound::Mood::default();
        }
        let p = &self.player;
        let frac = p.hp as f32 / p.max_hp.max(1) as f32;
        let low_hp = if !p.alive {
            0.0
        } else if p.hp <= 1 {
            1.0
        } else {
            ((0.67 - frac) * 3.0).clamp(0.0, 0.6)
        };
        crate::sound::Mood {
            tension: self.tension(),
            low_hp,
            hit: self.fx.hurt.clamp(0.0, 1.0),
            action: if p.effort > 0.0 || self.combo >= 2 {
                1.0
            } else {
                0.0
            },
        }
    }

    /// How threatened the player is, `0.0..=1.0`, for the music to follow.
    fn tension(&self) -> f32 {
        if self.phase != Phase::Playing || !self.player.alive {
            return 0.0;
        }
        let near = self
            .enemies
            .iter()
            .filter(|e| e.mind == actors::Mind::Hunting && e.pos.distance(self.player.pos) < 14.0)
            .count();
        let boss = self.enemies.iter().any(|e| e.g.boss);
        (near as f32 * 0.22 + if boss { 0.5 } else { 0.0 }).min(1.0)
    }

    /// The music that fits the current screen.
    pub fn music(&self) -> Option<MusicCue> {
        match self.phase {
            Phase::Title => Some(MusicCue {
                seed: 0xDEAD,
                depth: 0,
            }),
            Phase::Dead => None,
            _ => Some(MusicCue {
                seed: self.floor_seed,
                depth: self.depth,
            }),
        }
    }

    fn cue(&mut self, sfx: Sfx) {
        self.sounds.push(Cue::new(sfx));
    }

    /// Queues a sound placed in the world: quieter and panned with distance.
    fn cue_at(&mut self, sfx: Sfx, pos: Vec2) {
        let d = pos - self.player.pos;
        self.sounds.push(Cue {
            sfx,
            gain_db: -(d.length() * 0.7).min(20.0),
            pan: (d.x / 18.0).clamp(-0.9, 0.9),
        });
    }

    fn id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    /// Starts a fresh run from the first floor.
    pub fn start_run(&mut self) {
        self.depth = 0;
        self.score = 0;
        self.kills = 0;
        self.combo = 0;
        self.perks = Perks::default();
        self.new_record = false;
        self.player = Player::new(Vec2::ZERO, Held::full(Weapon::Pistol));
        self.descend();
    }

    /// Builds the next floor and drops the player into it.
    fn descend(&mut self) {
        self.depth += 1;
        self.floor_seed = self.rng.next_u64();
        let mut frng = Rng::new(self.floor_seed);
        let w = 56 + (self.depth as i32 * 3).min(30);
        let h = 30 + (self.depth as i32).min(14);
        self.map = Map::generate_at(&mut frng, w, h, self.depth);
        self.wind_used = 0;
        self.floor_rarity = if self.depth > 1 {
            rarity::Rarity::roll(&mut frng, self.depth, 0.0)
        } else {
            rarity::Rarity::Common
        };
        self.theme = Theme::for_depth(self.depth, &mut frng);
        self.light = LightMap::new(w, h);
        self.enemies.clear();
        self.bullets.clear();
        self.thrown.clear();
        self.pickups.clear();
        self.supplies.clear();
        self.beams.clear();
        self.fx.clear();
        self.player.pos = Vec2::center_of(self.map.spawn);
        self.player.push = Vec2::ZERO;
        self.player.max_hp = (3 + self.perks.max_hp_bonus()).max(1);
        self.player.hp = (self.player.hp + 1).min(self.player.max_hp).max(1);
        self.player.alive = true;
        self.camera = self.player.pos;
        self.player_prev = self.player.pos;
        self.cam_vel = Vec2::ZERO;
        self.hatch_open = false;
        self.breed_timer = 0.0;
        self.breed_waves = 0;
        self.flow_from = (-1, -1);
        self.time_scale = 0.0;
        self.populate(&mut frng);
        self.phase = Phase::Playing;
        let boss = self.depth.is_multiple_of(5);
        self.banner = Some(Banner {
            title: format!("DEPTH {}", self.depth),
            subtitle: {
                let word = self.floor_rarity.floor_word();
                let place = if word.is_empty() {
                    self.theme.name.clone()
                } else {
                    format!("{word} · {}", self.theme.name)
                };
                if boss {
                    format!("{place} · the warden waits")
                } else {
                    place
                }
            },
            life: 3.0,
        });
        let whisper = whisper(&mut frng);
        self.whisper = Some((whisper, 6.0));
    }

    /// Fills the floor with enemies and weapons from a spawn budget.
    fn populate(&mut self, frng: &mut Rng) {
        let rooms = self.map.rooms.clone();
        let spawn = Vec2::center_of(self.map.spawn);
        let far_rooms: Vec<_> = rooms
            .iter()
            .skip(1)
            .copied()
            .filter(|r| Vec2::center_of(r.center()).distance(spawn) > 10.0)
            .collect();
        let rooms_for_enemies = if far_rooms.is_empty() {
            rooms[1.min(rooms.len() - 1)..].to_vec()
        } else {
            far_rooms
        };
        let boss = self.depth.is_multiple_of(5);
        let d = self.depth as f32;
        let mut budget = 2.6 + d * 0.9 + d * d * 0.04;
        if boss {
            budget *= 0.4;
            let room = rooms_for_enemies[rooms_for_enemies.len() - 1];
            let pos = Vec2::center_of(room.center());
            let id = self.id();
            self.enemies.push(Enemy::new(
                id,
                Kind::Warden,
                pos,
                self.depth,
                Held::FISTS,
                0.0,
            ));
        }
        let floor_luck = (self.floor_rarity.power() - 1.0) * 0.12;
        budget *= self.floor_rarity.power().powf(0.6);
        let mut guard = 0;
        while budget >= 1.0 && guard < 300 {
            guard += 1;
            let g = genome::Genome::random(frng, self.depth, floor_luck);
            if g.cost > budget {
                continue;
            }
            let Some(&room) = frng.pick(&rooms_for_enemies) else {
                break;
            };
            for _ in 0..g.pack {
                if let Some(tile) = self.map.room_floor(frng, room) {
                    let id = self.id();
                    let phase = frng.f32();
                    self.enemies.push(Enemy::from_genome(
                        id,
                        g.clone(),
                        Vec2::center_of(tile),
                        self.depth,
                        phase,
                    ));
                }
            }
            budget -= g.cost * (1.0 + 0.4 * (g.pack as f32 - 1.0));
        }
        for _ in 0..1 + frng.range(0, 3) {
            let Some(&room) = frng.pick(&rooms) else {
                break;
            };
            if let Some(tile) = self.map.room_floor(frng, room) {
                let kind = *frng
                    .pick(&actors::Supply::ALL)
                    .unwrap_or(&actors::Supply::Medkit);
                self.supplies.push(SupplyDrop {
                    pos: Vec2::center_of(tile),
                    kind,
                });
            }
        }
        let weapons = 2 + frng.range(0, 3) + self.floor_rarity.tier() as i32 / 2;
        let luck = floor_luck + self.perks.luck();
        for _ in 0..weapons {
            let Some(&room) = frng.pick(&rooms) else {
                break;
            };
            if let Some(tile) = self.map.room_floor(frng, room) {
                self.pickups.push(Pickup {
                    pos: Vec2::center_of(tile),
                    held: Held::roll(frng, self.depth, luck),
                    age: 0.0,
                });
            }
        }
    }

    /// Advances one frame of `dt` real seconds.
    pub fn update(&mut self, controls: &Controls, dt: f32) {
        self.clock += dt;
        if let Some(b) = &mut self.banner {
            b.life -= dt;
            if b.life <= 0.0 {
                self.banner = None;
            }
        }
        if let Some((_, life)) = &mut self.whisper {
            *life -= dt;
            if *life <= 0.0 {
                self.whisper = None;
            }
        }
        match self.phase {
            Phase::Title => {
                if controls.pressed(Action::Confirm) || controls.pressed(Action::Dash) {
                    self.cue(Sfx::Descend);
                    self.start_run();
                } else if controls.pressed(Action::Quit) {
                    self.quit = true;
                }
                self.fx.update(dt, dt, &mut self.map);
            }
            Phase::Paused => {
                if controls.pressed(Action::Pause) || controls.pressed(Action::Confirm) {
                    self.phase = Phase::Playing;
                } else if controls.pressed(Action::Quit) {
                    self.finish_run();
                    self.phase = Phase::Title;
                }
            }
            Phase::Choosing => self.choose(controls),
            Phase::Dead => {
                self.fx.update(dt * 0.1, dt, &mut self.map);
                if controls.pressed(Action::Restart) || controls.pressed(Action::Confirm) {
                    self.cue(Sfx::Descend);
                    self.start_run();
                } else if controls.pressed(Action::Quit) {
                    self.phase = Phase::Title;
                }
            }
            Phase::Playing => self.play(controls, dt),
        }
    }

    /// Handles the perk choice between floors.
    fn choose(&mut self, controls: &Controls) {
        let n = self.offer.len();
        if n == 0 {
            self.cue(Sfx::Descend);
            self.descend();
            return;
        }
        let mut pick = None;
        for action in &controls.actions {
            match *action {
                Action::Left | Action::Up => {
                    self.cursor = (self.cursor + n - 1) % n;
                    self.sounds.push(Cue::new(Sfx::Menu));
                }
                Action::Right | Action::Down => {
                    self.cursor = (self.cursor + 1) % n;
                    self.sounds.push(Cue::new(Sfx::Menu));
                }
                Action::Choice(i) if usize::from(i) < n => pick = Some(usize::from(i)),
                Action::Confirm | Action::Dash => pick = Some(self.cursor),
                _ => {}
            }
        }
        if let Some(i) = pick {
            let upgrade = self.offer[i].clone();
            self.perks.take(&upgrade);
            let max_hp = (3 + self.perks.max_hp_bonus()).max(1);
            if upgrade == Upgrade::Base(Perk::IronLungs) {
                self.player.hp = max_hp;
            } else if max_hp > self.player.max_hp {
                self.player.hp += max_hp - self.player.max_hp;
            }
            self.player.max_hp = max_hp;
            self.player.hp = self.player.hp.min(max_hp);
            self.cue(Sfx::Perk);
            self.descend();
        }
    }

    /// Runs one frame of play.
    fn play(&mut self, controls: &Controls, dt: f32) {
        if controls.pressed(Action::Pause) {
            self.phase = Phase::Paused;
            return;
        }
        let alive = self.player.alive;
        let acting = if alive {
            self.control_player(controls, dt)
        } else {
            false
        };

        // The time rule.
        let target = if !alive {
            0.18
        } else if acting || self.player.effort > 0.0 || self.enemies.is_empty() {
            1.0
        } else {
            self.perks.idle_time()
        };
        let rate = if target > self.time_scale { 30.0 } else { 9.0 };
        self.time_scale = approach(self.time_scale, target, rate, dt).clamp(0.0, 1.0);
        let wdt = if self.hitstop > 0.0 {
            self.hitstop = (self.hitstop - dt).max(0.0);
            0.0
        } else {
            dt * self.time_scale
        };

        let p = &mut self.player;
        p.effort = (p.effort - dt).max(0.0);
        p.cooldown = (p.cooldown - wdt).max(0.0);
        p.iframes = (p.iframes - wdt).max(0.0);
        p.dash_cooldown = (p.dash_cooldown - wdt).max(0.0);
        p.swing = (p.swing - dt).max(0.0);
        p.dash_ghost = (p.dash_ghost - dt).max(0.0);
        p.combo_time = (p.combo_time - dt).max(0.0);

        let tile = self.player.pos.tile();
        if tile != self.flow_from {
            self.flow = self.map.distance_field(tile);
            self.flow_from = tile;
        }
        self.update_enemies(wdt);
        self.update_bullets(wdt);
        self.update_thrown(wdt);
        self.update_beams(wdt);
        self.update_traps(wdt);
        self.update_doors();
        self.collect_supplies();
        self.sweep_dead();
        for pk in &mut self.pickups {
            pk.age += dt;
        }
        self.fx.update(wdt, dt, &mut self.map);

        self.combo_timer -= wdt;
        if self.combo_timer <= 0.0 {
            self.combo = 0;
        }
        self.update_floor(wdt, dt);
        self.cast_light();
        // Lead the player by the lag of the smoothing, so at a steady pace the
        // camera sits right on them and they never wobble between cells.
        let seen = (self.player.pos - self.player_prev) * (1.0 / dt.max(0.001));
        self.player_prev = self.player.pos;
        self.cam_vel = self.cam_vel + (seen - self.cam_vel) * (1.0 - (-dt * 18.0).exp());
        let lead = self.cam_vel * (1.0 / 12.0);
        let lead = if lead.length() > 1.0 {
            lead.normalized()
        } else {
            lead
        };
        let target = self.player.pos + lead;
        self.camera.x = approach(self.camera.x, target.x, 12.0, dt);
        self.camera.y = approach(self.camera.y, target.y, 12.0, dt);

        if !self.player.alive {
            self.death_timer -= dt;
            if self.death_timer <= 0.0 {
                self.finish_run();
                self.phase = Phase::Dead;
            }
        }
    }

    /// Hatch, breeding stragglers and the low-health heartbeat.
    fn update_floor(&mut self, wdt: f32, dt: f32) {
        if !self.hatch_open && self.enemies.is_empty() && self.player.alive {
            self.hatch_open = true;
            self.map.open_hatch();
            self.cue(Sfx::HatchOpen);
            self.banner = Some(Banner {
                title: "THE HATCH OPENS".into(),
                subtitle: "go down".into(),
                life: 2.2,
            });
        }
        if self.hatch_open {
            if self.rng.chance(dt * 6.0) {
                self.fx.motes(Vec2::center_of(self.map.hatch), BLOOD, 1);
            }
            if self.player.pos.tile() == self.map.hatch && self.player.alive {
                self.offer = self.perks.offer(&mut self.rng, 3, self.depth);
                self.cursor = 0;
                self.phase = Phase::Choosing;
                self.cue(Sfx::Descend);
            }
        } else {
            // The dark breeds: stragglers crawl in if you dawdle.
            self.breed_timer += wdt;
            if self.breed_timer > 28.0 && self.breed_waves < 3 {
                self.breed_timer = 0.0;
                self.breed_waves += 1;
                self.breed();
            }
        }
        if self.player.alive && self.player.hp == 1 {
            self.heartbeat -= dt;
            if self.heartbeat <= 0.0 {
                self.heartbeat = 0.9;
                self.cue(Sfx::Heartbeat);
            }
        }
    }

    /// Spawns a pair of crawlers in an unseen room.
    fn breed(&mut self) {
        let unseen: Vec<(i32, i32)> = self
            .map
            .rooms
            .iter()
            .map(|r| r.center())
            .filter(|&(x, y)| !self.light.visible(x, y))
            .filter(|&c| Vec2::center_of(c).distance(self.player.pos) > 12.0)
            .collect();
        let Some(&at) = self.rng.pick(&unseen) else {
            return;
        };
        for i in 0..2 {
            let id = self.id();
            let pos = Vec2::center_of(at) + Vec2::new(i as f32 * 0.6, 0.0);
            let mut e = Enemy::new(id, Kind::Crawler, pos, self.depth, Held::FISTS, 0.3);
            e.mind = actors::Mind::Hunting;
            self.enemies.push(e);
        }
        self.whisper = Some(("something new crawls out of the dark".into(), 4.0));
        self.cue_at(Sfx::Scream, Vec2::center_of(at));
    }

    /// Movement, aiming, attacking, throwing and dashing. Returns whether the
    /// player is doing anything that should make time run.
    fn control_player(&mut self, c: &Controls, dt: f32) -> bool {
        let mut acting = false;
        // Aim: the mouse if it is in use, else the aim keys, else movement.
        if let Some((col, row)) = c.mouse {
            let (cx, cy) = self.camera_corner();
            let world = Vec2::new(
                cx + (f32::from(col) + 0.5) / TILE_COLS as f32,
                cy + (f32::from(row) - HUD_TOP as f32 + 0.5) / TILE_ROWS as f32,
            );
            let d = world - self.player.pos;
            if d.length() > 0.2 {
                self.player.aim = d.normalized();
            }
        } else if !c.aim_keys.is_zero() {
            self.player.aim = self.assist_aim(c.aim_keys);
        } else if !c.movement.is_zero() && self.player.cooldown <= 0.0 {
            self.player.aim = c.movement;
        }

        // Movement in real time: the player is never slowed.
        let speed = actors::PLAYER_SPEED * self.perks.speed_mult();
        let mut delta = c.movement * speed * dt;
        if self.player.dashing() {
            self.player.dash_time -= dt;
            delta = self.player.dash_dir * actors::DASH_SPEED * dt;
            acting = true;
            self.dash_cut();
            if self.rng.chance(0.6) {
                self.fx.smoke(self.player.pos, -self.player.dash_dir, 1);
            }
        }
        delta += self.player.push * dt;
        self.player.push = self.player.push * (-10.0 * dt).exp();
        if !c.movement.is_zero() {
            acting = true;
        }
        let (pos, _) = self
            .map
            .move_slide(self.player.pos, delta, actors::PLAYER_RADIUS);
        self.player.pos = pos;

        if c.pressed(Action::Dash) && self.player.dash_cooldown <= 0.0 {
            let dir = if c.movement.is_zero() {
                self.player.aim
            } else {
                c.movement
            };
            self.player.dash_dir = dir;
            self.player.dash_time = actors::DASH_TIME;
            self.player.dash_cooldown = self.perks.dash_cooldown();
            self.player.iframes = self.player.iframes.max(actors::DASH_TIME + 0.05);
            self.player.dash_ghost = actors::DASH_TIME + 0.22;
            self.player.dash_hit.clear();
            self.player.effort = 0.15;
            self.cue(Sfx::Dash);
            acting = true;
        }
        if c.pressed(Action::Throw) {
            acting |= self.throw_weapon();
        }
        if c.pressed(Action::Pickup) {
            acting |= self.pick_up(true);
        } else if self.player.held.is_fists() {
            self.pick_up(false);
        }
        if c.firing() {
            acting |= self.attack();
        }
        self.empty_nag = (self.empty_nag - dt).max(0.0);
        acting
    }

    /// Snaps keyboard aim onto a visible enemy close to the pressed direction.
    fn assist_aim(&self, dir: Vec2) -> Vec2 {
        let mut best: Option<(f32, Vec2)> = None;
        for e in &self.enemies {
            let to = e.pos - self.player.pos;
            let d = to.length();
            if d > 16.0 || !self.light.visible(e.pos.tile().0, e.pos.tile().1) {
                continue;
            }
            let n = to.normalized();
            let dot = n.dot(dir);
            if dot > 0.86 && best.is_none_or(|(bd, _)| dot > bd) {
                best = Some((dot, n));
            }
        }
        best.map_or(dir, |(_, n)| n)
    }

    /// Grabs a weapon underfoot; with `swap`, drops the one in hand.
    fn pick_up(&mut self, swap: bool) -> bool {
        let pos = self.player.pos;
        let Some(i) = self
            .pickups
            .iter()
            .position(|p| p.pos.distance(pos) < 0.9 && p.age > 0.4)
        else {
            return false;
        };
        let mut got = self.pickups.swap_remove(i);
        if !got.held.weapon.is_melee() && got.held.ammo == got.held.spec().ammo {
            got.held.ammo = (f32::from(got.held.ammo) * self.perks.ammo_mult()) as u16;
        }
        let old = std::mem::replace(&mut self.player.held, got.held);
        if swap && !old.is_fists() {
            self.pickups.push(Pickup {
                pos,
                held: old,
                age: 0.0,
            });
        }
        self.fx.floater(pos, got.held.name(), got.held.name_color());
        self.cue(Sfx::Pickup);
        true
    }

    fn finish_run(&mut self) {
        if self.score > self.record.best_score {
            self.new_record = self.score > 0;
            self.record.best_score = self.score;
        }
        self.record.best_depth = self.record.best_depth.max(self.depth);
        self.record.runs += 1;
        self.record.save();
    }

    /// The world position of the screen's top-left corner, in tiles, with the
    /// camera exactly in the middle of the map area.
    pub fn camera_corner(&self) -> (f32, f32) {
        let (w, h) = self.screen;
        let rows = (h - HUD_TOP - HUD_BOTTOM) as f32;
        (
            self.camera.x - (w as f32 / 2.0) / TILE_COLS as f32,
            self.camera.y - (rows / 2.0) / TILE_ROWS as f32,
        )
    }

    /// The map tile under the top-left of the screen.
    pub fn camera_origin(&self) -> (i32, i32) {
        let (x, y) = self.camera_corner();
        (x.floor() as i32, y.floor() as i32)
    }

    /// How many cells the tile grid is shifted left and up, so the camera
    /// scrolls smoothly between whole tiles.
    pub fn camera_shift(&self) -> (i32, i32) {
        let (x, y) = self.camera_corner();
        (
            -((x - x.floor()) * TILE_COLS as f32).round() as i32,
            -((y - y.floor()) * TILE_ROWS as f32).round() as i32,
        )
    }

    /// Recomputes the floor's lighting.
    fn cast_light(&mut self) {
        let flicker = (self.clock * 9.0).sin() * 0.15 + (self.clock * 23.0).sin() * 0.1;
        let hurt = if self.player.hp <= 1 { 0.8 } else { 1.0 };
        let mut sources = vec![Source {
            pos: self.player.pos,
            radius: (self.perks.light_radius() + flicker) * hurt,
            color: rgb(255, 214, 160),
        }];
        for l in &self.fx.lights {
            let t = l.life / l.max;
            sources.push(Source {
                pos: l.pos,
                radius: l.radius * t.sqrt(),
                color: l.color.scale(t),
            });
        }
        let here = self.player.pos;
        for p in &self.pickups {
            if p.held.rarity >= rarity::Rarity::Rare && p.pos.distance(here) < 26.0 {
                sources.push(Source {
                    pos: p.pos,
                    radius: 2.4,
                    color: p.held.rarity.color().scale(0.4),
                });
            }
        }
        for &(x, y) in &self.map.candles {
            let pos = Vec2::center_of((x, y));
            if pos.distance(here) < 26.0 {
                let k = 0.85 + 0.15 * (self.clock * 11.0 + x as f32 * 1.7).sin();
                sources.push(Source {
                    pos,
                    radius: 3.4,
                    color: rgb(255, 170, 80).scale(0.55 * k),
                });
            }
        }
        for b in &self.bullets {
            if !b.from_player {
                sources.push(Source {
                    pos: b.pos,
                    radius: 1.6,
                    color: b.kind.color(false).scale(0.6),
                });
            }
        }
        if self.hatch_open {
            let pulse = 0.6 + 0.3 * (self.clock * 3.0).sin();
            sources.push(Source {
                pos: Vec2::center_of(self.map.hatch),
                radius: 3.5,
                color: BLOOD.scale(pulse * 1.6),
            });
        }
        self.light.compute(&mut self.map, &sources);
    }

    /// The color score popups use for a combo.
    pub fn combo_color(&self) -> Rgb {
        if self.combo >= 5 { BLOOD } else { EMBER }
    }
}

/// A line of dread, assembled from parts.
fn whisper(rng: &mut Rng) -> String {
    const WHO: [&str; 8] = [
        "something",
        "a voice",
        "the floor",
        "someone you knew",
        "a thing with too many hands",
        "the dark",
        "your own breath",
        "a child",
    ];
    const DOES: [&str; 8] = [
        "is breathing",
        "whispers your name",
        "drags itself",
        "is waiting",
        "scratches",
        "is counting",
        "laughs softly",
        "is weeping",
    ];
    const WHERE: [&str; 8] = [
        "below you",
        "behind the walls",
        "just out of the light",
        "where you came from",
        "in the next room",
        "under the floor",
        "very close",
        "everywhere at once",
    ];
    let pick = |rng: &mut Rng, list: &[&'static str]| *rng.pick(list).unwrap_or(&"");
    format!(
        "{} {} {}",
        pick(rng, &WHO),
        pick(rng, &DOES),
        pick(rng, &WHERE)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::Record;

    /// Plays many frames with shifting inputs and checks nothing breaks.
    #[test]
    fn long_random_session_survives() {
        let mut game = Game::new(77, Record::default());
        let mut rng = Rng::new(5);
        let mut controls = Controls {
            actions: vec![Action::Confirm],
            ..Controls::default()
        };
        game.update(&controls, 0.016);
        assert_eq!(game.phase, Phase::Playing);
        for frame in 0..20_000 {
            controls.actions.clear();
            if frame % 30 == 0 {
                controls.movement = Vec2::from_angle(rng.f32() * std::f32::consts::TAU);
                controls.aim_keys = if rng.chance(0.5) {
                    Vec2::from_angle(rng.f32() * std::f32::consts::TAU)
                } else {
                    Vec2::ZERO
                };
                for action in [Action::Throw, Action::Pickup, Action::Dash, Action::Confirm] {
                    if rng.chance(0.2) {
                        controls.actions.push(action);
                    }
                }
            }
            if game.phase == Phase::Dead {
                controls.actions.push(Action::Restart);
            }
            game.update(&controls, 0.016);
            game.sounds.clear();
            for e in &game.enemies {
                assert!(e.pos.x.is_finite() && e.pos.y.is_finite());
                assert!(!game.map.blocked(e.pos, e.radius() * 0.9));
            }
        }
    }

    #[test]
    fn standing_still_freezes_time() {
        let mut game = Game::new(3, Record::default());
        game.start_run();
        let idle = Controls::default();
        for _ in 0..120 {
            game.update(&idle, 0.016);
        }
        assert!(game.time_scale < 0.1);
        let moving = Controls {
            movement: Vec2::new(1.0, 0.0),
            ..Controls::default()
        };
        for _ in 0..30 {
            game.update(&moving, 0.016);
        }
        assert!(game.time_scale > 0.9);
    }

    #[test]
    fn a_dash_makes_the_player_untouchable() {
        let mut game = Game::new(3, Record::default());
        game.start_run();
        let hp = game.player.hp;
        game.player.dash_ghost = 0.3;
        game.hurt_player(1, Vec2::ZERO, "test");
        assert_eq!(game.player.hp, hp);
        game.player.dash_ghost = 0.0;
        game.hurt_player(1, Vec2::ZERO, "test");
        assert!(game.player.hp < hp || game.perks.dodge() > 0.0);
    }

    #[test]
    fn floors_are_populated_sanely_at_every_depth() {
        let (mut total, mut rare) = (0, 0);
        for seed in 0..6 {
            let mut game = Game::new(seed, Record::default());
            game.start_run();
            for depth in 1..=20 {
                game.depth = depth - 1;
                game.descend();
                let n = game.enemies.len();
                assert!((2..=70).contains(&n), "depth {depth}: {n}");
                assert!(game.pickups.len() >= 2);
                total += n;
                rare += game
                    .enemies
                    .iter()
                    .filter(|e| e.g.rarity >= rarity::Rarity::Epic)
                    .count();
            }
        }
        let share = rare as f32 / total as f32;
        eprintln!("epic+ share {share:.3} of {total}");
        assert!(share < 0.2, "epic+ share {share}");
    }

    /// A scripted player that chases the nearest enemy, swings or shoots and
    /// dashes, to see the new combat systems run end to end.
    #[test]
    fn a_bot_can_fight_through_floors() {
        let mut totals = (0u32, 0u32, 0usize, 0u32);
        for seed in 0..4 {
            let mut game = Game::new(seed, Record::default());
            let mut c = Controls {
                actions: vec![Action::Confirm],
                ..Controls::default()
            };
            game.update(&c, 0.016);
            let mut max_depth = 0;
            for frame in 0..30_000 {
                c.actions.clear();
                if let Some(e) = game.enemies.iter().min_by(|a, b| {
                    a.pos
                        .distance(game.player.pos)
                        .total_cmp(&b.pos.distance(game.player.pos))
                }) {
                    let to = (e.pos - game.player.pos).normalized();
                    c.movement = if e.pos.distance(game.player.pos) > 1.4 {
                        to
                    } else {
                        Vec2::ZERO
                    };
                    c.aim_keys = to;
                    c.mouse_fire = true;
                    if frame % 40 == 0 {
                        c.actions.push(Action::Dash);
                    }
                } else {
                    c.movement = Vec2::from_angle(frame as f32 * 0.01);
                    c.mouse_fire = false;
                }
                c.actions.push(Action::Pickup);
                if game.phase == Phase::Choosing {
                    c.actions.push(Action::Confirm);
                }
                if game.phase == Phase::Dead {
                    totals.1 += 1;
                    c.actions.push(Action::Restart);
                }
                game.update(&c, 0.016);
                game.sounds.clear();
                max_depth = max_depth.max(game.depth);
                for e in &game.enemies {
                    assert!(e.pos.x.is_finite() && e.pos.y.is_finite());
                }
            }
            totals.0 += game.kills;
            totals.2 += game.supplies.len();
            totals.3 = totals.3.max(max_depth);
        }
        eprintln!(
            "bot: kills {} deaths {} supplies left {} best depth {}",
            totals.0, totals.1, totals.2, totals.3
        );
        assert!(totals.0 > 0, "the bot never killed anything");
    }

    #[test]
    fn the_player_holds_one_screen_cell_while_running() {
        let mut game = Game::new(8, Record::default());
        game.start_run();
        game.enemies.clear();
        let (_, ty) = game.player.pos.tile();
        for x in 1..game.map.width - 1 {
            for y in ty - 1..=ty + 1 {
                game.map.set(x, y, super::map::Tile::Floor);
            }
        }
        game.player.pos.x = 3.5;
        game.camera.x = 3.5;
        let run = Controls {
            movement: Vec2::new(1.0, 0.0),
            ..Controls::default()
        };
        let mut cells = Vec::new();
        for frame in 0..90 {
            let before = game.player.pos.x;
            game.update(&run, 0.016);
            if frame > 50 && game.player.pos.x > before {
                let (cx, cy) = game.camera_corner();
                cells.push((
                    ((game.player.pos.x - cx) * TILE_COLS as f32).floor() as i32,
                    ((game.player.pos.y - cy) * TILE_ROWS as f32).floor() as i32,
                ));
            }
        }
        assert!(cells.len() > 10, "the player never ran");
        let (min, max) = (
            cells.iter().map(|c| c.0).min(),
            cells.iter().map(|c| c.0).max(),
        );
        assert!(max.unwrap() - min.unwrap() <= 1, "{min:?}..{max:?}");
    }

    #[test]
    fn whispers_are_sentences() {
        let mut rng = Rng::new(1);
        assert!(whisper(&mut rng).split(' ').count() >= 3);
    }
}
