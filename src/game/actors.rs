//! Everything that moves on a floor: the player, the things hunting them,
//! bullets, thrown weapons and weapons lying on the ground.

use crate::color::{BILE, BLOOD, BONE, RUST, Rgb, SICK, VIOLET, rgb};
use crate::math::Vec2;

use super::genome::Genome;
use super::weapon::{Held, Rider};

pub const PLAYER_RADIUS: f32 = 0.3;
pub const PLAYER_SPEED: f32 = 7.5;
pub const DASH_SPEED: f32 = 24.0;
pub const DASH_TIME: f32 = 0.13;

/// The one being hunted.
pub struct Player {
    pub pos: Vec2,
    /// Extra velocity from dashes and knockback, decaying each frame.
    pub push: Vec2,
    pub hp: i32,
    pub max_hp: i32,
    pub held: Held,
    pub aim: Vec2,
    pub cooldown: f32,
    /// Time left without taking damage.
    pub iframes: f32,
    pub dash_cooldown: f32,
    pub dash_time: f32,
    pub dash_dir: Vec2,
    /// Time left on the melee swing animation.
    pub swing: f32,
    pub swing_dir: Vec2,
    /// Recent effort, which keeps time running for a moment after acting.
    pub effort: f32,
    pub alive: bool,
    /// Real seconds of invulnerability left from a dash, with a grace after it.
    pub dash_ghost: f32,
    /// Where the melee combo stands: 0, 1, then the finisher at 2.
    pub combo_step: u8,
    /// Real seconds left to chain the next swing.
    pub combo_time: f32,
    /// Enemies the current dash already cut.
    pub dash_hit: Vec<u32>,
}

impl Player {
    pub fn new(pos: Vec2, held: Held) -> Self {
        Self {
            pos,
            push: Vec2::ZERO,
            hp: 3,
            max_hp: 3,
            held,
            aim: Vec2::new(1.0, 0.0),
            cooldown: 0.0,
            iframes: 0.0,
            dash_cooldown: 0.0,
            dash_time: 0.0,
            dash_dir: Vec2::ZERO,
            swing: 0.0,
            swing_dir: Vec2::new(1.0, 0.0),
            effort: 0.0,
            alive: true,
            dash_ghost: 0.0,
            combo_step: 0,
            combo_time: 0.0,
            dash_hit: Vec::new(),
        }
    }

    /// Whether nothing can hurt the player right now.
    pub fn invulnerable(&self) -> bool {
        self.iframes > 0.0 || self.dash_ghost > 0.0
    }

    /// Whether a dash is underway.
    pub fn dashing(&self) -> bool {
        self.dash_time > 0.0
    }
}

/// Every kind of enemy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Crawler,
    Hollow,
    Shambler,
    Wretch,
    Stalker,
    Brute,
    Warden,
}

/// Fixed numbers for one kind of enemy.
pub struct KindSpec {
    pub glyph: char,
    pub color: Rgb,
    pub hp: i32,
    pub speed: f32,
    pub radius: f32,
    /// Spawn budget cost; zero means never spawned by the budget.
    pub cost: f32,
    pub min_depth: u32,
    pub sight: f32,
    pub score: u64,
    /// Finishes "killed by ..." on the death screen.
    pub cause: &'static str,
}

impl Kind {
    pub const SPAWNABLE: [Self; 6] = [
        Self::Crawler,
        Self::Hollow,
        Self::Shambler,
        Self::Wretch,
        Self::Stalker,
        Self::Brute,
    ];

    /// The kind's name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Crawler => "Crawler",
            Self::Hollow => "Hollow",
            Self::Shambler => "Shambler",
            Self::Wretch => "Wretch",
            Self::Stalker => "Stalker",
            Self::Brute => "Brute",
            Self::Warden => "Warden",
        }
    }

    /// The kind's fixed numbers.
    pub const fn spec(self) -> KindSpec {
        match self {
            Self::Crawler => KindSpec {
                glyph: 'c',
                color: rgb(200, 40, 36),
                hp: 1,
                speed: 5.0,
                radius: 0.28,
                cost: 1.0,
                min_depth: 1,
                sight: 11.0,
                score: 10,
                cause: "torn open by a crawler",
            },
            Self::Hollow => KindSpec {
                glyph: 'h',
                color: rgb(220, 120, 110),
                hp: 2,
                speed: 3.1,
                radius: 0.32,
                cost: 2.0,
                min_depth: 1,
                sight: 14.0,
                score: 25,
                cause: "shot down by a hollow",
            },
            Self::Shambler => KindSpec {
                glyph: 'Z',
                color: SICK,
                hp: 6,
                speed: 2.0,
                radius: 0.38,
                cost: 2.0,
                min_depth: 2,
                sight: 10.0,
                score: 30,
                cause: "pulled apart by a shambler",
            },
            Self::Wretch => KindSpec {
                glyph: 'w',
                color: BILE,
                hp: 3,
                speed: 2.6,
                radius: 0.32,
                cost: 2.5,
                min_depth: 3,
                sight: 13.0,
                score: 35,
                cause: "dissolved in a wretch's bile",
            },
            Self::Stalker => KindSpec {
                glyph: 's',
                color: VIOLET,
                hp: 2,
                speed: 3.6,
                radius: 0.3,
                cost: 3.0,
                min_depth: 4,
                sight: 15.0,
                score: 45,
                cause: "taken by something you never saw",
            },
            Self::Brute => KindSpec {
                glyph: 'B',
                color: RUST,
                hp: 11,
                speed: 2.4,
                radius: 0.44,
                cost: 5.0,
                min_depth: 6,
                sight: 13.0,
                score: 90,
                cause: "flattened by a brute",
            },
            Self::Warden => KindSpec {
                glyph: 'W',
                color: BONE,
                hp: 50,
                speed: 1.8,
                radius: 0.55,
                cost: 0.0,
                min_depth: 5,
                sight: 30.0,
                score: 600,
                cause: "judged by the Warden",
            },
        }
    }
}

/// Whether an enemy knows where the player is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mind {
    /// Wandering, has not noticed the player.
    Idle,
    Hunting,
}

/// One enemy on the floor.
pub struct Enemy {
    pub id: u32,
    pub g: Genome,
    pub pos: Vec2,
    pub push: Vec2,
    pub hp: i32,
    pub max_hp: i32,
    pub speed: f32,
    pub held: Held,
    pub mind: Mind,
    /// Time until it may attack again.
    pub cooldown: f32,
    /// Time left winding up an attack; the attack lands when it reaches zero.
    pub windup: f32,
    /// Direction the winding attack will go.
    pub aim: Vec2,
    pub stun: f32,
    /// Time left flashing white after a hit.
    pub flash: f32,
    /// Time left showing the "!" of noticing the player.
    pub alert: f32,
    /// Time left in a charge or lunge.
    pub charge: f32,
    pub wander: Vec2,
    pub wander_time: f32,
    /// Which attack the Warden uses next.
    pub pattern: u8,
    pub dead: bool,
    /// The last spike rise that cut it, so one rise cuts once.
    pub trap: i64,
    /// Seconds of bleeding left.
    pub bleed: f32,
    pub bleed_tick: f32,
    /// Seconds toward the next point of regrown health.
    pub regrow: f32,
    /// Animation phase, so a group does not move in lockstep.
    pub phase: f32,
}

impl Enemy {
    /// A hand-made enemy.
    pub fn new(id: u32, kind: Kind, pos: Vec2, depth: u32, held: Held, phase: f32) -> Self {
        let mut g = Genome::preset(kind);
        g.held = held;
        Self::from_genome(id, g, pos, depth, phase)
    }

    /// An enemy built from a genome, tougher on deeper floors.
    pub fn from_genome(id: u32, g: Genome, pos: Vec2, depth: u32, phase: f32) -> Self {
        let bonus = if g.boss {
            depth as i32 * 4
        } else {
            depth as i32 / 5
        };
        let hp = g.hp + bonus;
        Self {
            id,
            pos,
            push: Vec2::ZERO,
            hp,
            max_hp: hp,
            speed: g.speed * (1.0 + (depth as f32 * 0.02).min(0.3)),
            held: g.held,
            mind: Mind::Idle,
            cooldown: 1.0 + phase,
            windup: 0.0,
            aim: Vec2::new(1.0, 0.0),
            stun: 0.0,
            flash: 0.0,
            alert: 0.0,
            charge: 0.0,
            wander: pos,
            wander_time: 0.0,
            pattern: 0,
            dead: false,
            trap: -1,
            bleed: 0.0,
            bleed_tick: 0.0,
            regrow: 0.0,
            phase,
            g,
        }
    }

    /// Body half-size in tiles.
    pub fn radius(&self) -> f32 {
        self.g.radius
    }
}

/// What a bullet is made of, which sets its look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletKind {
    Slug,
    Pellet,
    Bile,
    Bone,
}

impl BulletKind {
    /// Bullet color, by who fired it.
    pub const fn color(self, from_player: bool) -> Rgb {
        match self {
            _ if from_player => rgb(255, 210, 120),
            Self::Slug | Self::Pellet => rgb(255, 60, 40),
            Self::Bile => BILE,
            Self::Bone => BLOOD,
        }
    }
}

/// A projectile in flight.
pub struct Bullet {
    pub pos: Vec2,
    pub vel: Vec2,
    pub damage: i32,
    pub kind: BulletKind,
    pub from_player: bool,
    pub pierce: u8,
    pub bounces: u8,
    pub life: f32,
    /// Enemies already hit, so a piercing round hits each body once.
    pub hits: Vec<u32>,
    /// What its hits do besides damage.
    pub rider: Rider,
    pub dead: bool,
}

/// A weapon spinning through the air.
pub struct Thrown {
    pub pos: Vec2,
    pub vel: Vec2,
    pub held: Held,
    pub from_player: bool,
    pub spin: f32,
    /// Whether it has already hit a body, after which it only falls.
    pub spent: bool,
    pub dead: bool,
}

/// A weapon lying on the floor.
pub struct Pickup {
    pub pos: Vec2,
    pub held: Held,
    pub age: f32,
}

/// The line left by a lance shot.
pub struct Beam {
    pub from: Vec2,
    pub to: Vec2,
    pub life: f32,
    pub max: f32,
}

/// A one-use item picked up by walking over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Supply {
    Medkit,
    AmmoBox,
    Stim,
}

impl Supply {
    pub const ALL: [Self; 3] = [Self::Medkit, Self::AmmoBox, Self::Stim];

    pub const fn glyph(self) -> char {
        match self {
            Self::Medkit => '+',
            Self::AmmoBox => '▪',
            Self::Stim => '¡',
        }
    }

    pub const fn color(self) -> Rgb {
        match self {
            Self::Medkit => BLOOD,
            Self::AmmoBox => rgb(255, 210, 120),
            Self::Stim => rgb(120, 220, 200),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Medkit => "medkit",
            Self::AmmoBox => "ammo box",
            Self::Stim => "stim",
        }
    }
}

/// A supply lying on the floor.
pub struct SupplyDrop {
    pub pos: Vec2,
    pub kind: Supply,
}
