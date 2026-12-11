//! Visual effects: blood, gibs, sparks, smoke, short-lived lights, floating
//! score text, screen shake and the red flash of being hurt.

use crate::color::{BLOOD, BONE, EMBER, GORE, Rgb, rgb};
use crate::math::Vec2;
use crate::rng::Rng;

use super::map::Map;

const MAX_PARTICLES: usize = 900;

/// One drop, chunk, spark or puff.
pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max: f32,
    pub glyphs: &'static [char],
    pub color: Rgb,
    pub drag: f32,
    /// Shows even in darkness.
    pub glow: bool,
    /// Leaves blood on the floor where it lands.
    pub stains: bool,
}

impl Particle {
    /// The glyph for its current age.
    pub fn glyph(&self) -> char {
        let t = 1.0 - (self.life / self.max).clamp(0.0, 1.0);
        let i = ((t * self.glyphs.len() as f32) as usize).min(self.glyphs.len() - 1);
        self.glyphs[i]
    }

    /// Remaining life, `1.0` new to `0.0` gone.
    pub fn fade(&self) -> f32 {
        (self.life / self.max).clamp(0.0, 1.0)
    }
}

/// A short-lived point light, such as a muzzle flash.
pub struct Light {
    pub pos: Vec2,
    pub radius: f32,
    pub color: Rgb,
    pub life: f32,
    pub max: f32,
}

/// Rising text such as a score popup.
pub struct Floater {
    pub pos: Vec2,
    pub text: String,
    pub color: Rgb,
    pub life: f32,
}

/// All active effects.
pub struct Fx {
    pub particles: Vec<Particle>,
    pub lights: Vec<Light>,
    pub floaters: Vec<Floater>,
    pub shake: f32,
    /// Red screen flash from damage, `0.0..=1.0`.
    pub hurt: f32,
    /// White screen flash, `0.0..=1.0`.
    pub flash: f32,
    rng: Rng,
}

const BLOOD_GLYPHS: &[char] = &['•', '•', '∙', '·', ','];
const MIST_GLYPHS: &[char] = &['▒', '░', '░', '·'];
const GIB_GLYPHS: &[char] = &['%', '&', '§', '~', ';'];
const SPARK_GLYPHS: &[char] = &['*', '+', '·'];
const SMOKE_GLYPHS: &[char] = &['░', '░', '·', ' '];
const EMBER_GLYPHS: &[char] = &['•', '∙', '·'];

impl Fx {
    pub fn new(seed: u64) -> Self {
        Self {
            particles: Vec::new(),
            lights: Vec::new(),
            floaters: Vec::new(),
            shake: 0.0,
            hurt: 0.0,
            flash: 0.0,
            rng: Rng::new(seed),
        }
    }

    /// Removes every effect, for a new floor.
    pub fn clear(&mut self) {
        self.particles.clear();
        self.lights.clear();
        self.floaters.clear();
    }

    fn push(&mut self, p: Particle) {
        if self.particles.len() >= MAX_PARTICLES {
            self.particles.swap_remove(0);
        }
        self.particles.push(p);
    }

    fn spray(&mut self, dir: Vec2, spread: f32, speed: (f32, f32)) -> Vec2 {
        let base = if dir.is_zero() {
            self.rng.range_f32(0.0, std::f32::consts::TAU)
        } else {
            dir.angle()
        };
        let a = base + self.rng.signed() * spread;
        Vec2::from_angle(a) * self.rng.range_f32(speed.0, speed.1)
    }

    /// A spray of blood thrown in `dir`.
    pub fn blood(&mut self, pos: Vec2, dir: Vec2, amount: usize) {
        for _ in 0..amount {
            let vel = self.spray(dir, 0.9, (2.0, 13.0));
            let max = self.rng.range_f32(0.25, 0.8);
            let shade = self.rng.f32();
            self.push(Particle {
                pos,
                vel,
                life: max,
                max,
                glyphs: BLOOD_GLYPHS,
                color: BLOOD.lerp(GORE, shade),
                drag: 5.0,
                glow: false,
                stains: true,
            });
        }
        for _ in 0..amount / 3 {
            let vel = self.spray(dir, 1.4, (0.5, 3.0));
            let max = self.rng.range_f32(0.4, 0.9);
            self.push(Particle {
                pos,
                vel,
                life: max,
                max,
                glyphs: MIST_GLYPHS,
                color: GORE,
                drag: 3.0,
                glow: false,
                stains: false,
            });
        }
    }

    /// Chunks flung outward when something dies badly.
    pub fn gibs(&mut self, pos: Vec2, dir: Vec2, color: Rgb, amount: usize) {
        for _ in 0..amount {
            let vel = self.spray(dir, 1.6, (4.0, 16.0));
            let max = self.rng.range_f32(0.4, 1.0);
            let flesh = color.lerp(BLOOD, self.rng.range_f32(0.3, 0.8));
            self.push(Particle {
                pos,
                vel,
                life: max,
                max,
                glyphs: GIB_GLYPHS,
                color: flesh,
                drag: 4.0,
                glow: false,
                stains: true,
            });
        }
        self.blood(pos, dir, amount * 2);
    }

    /// Hot sparks off metal or stone.
    pub fn sparks(&mut self, pos: Vec2, dir: Vec2, amount: usize) {
        for _ in 0..amount {
            let vel = self.spray(dir, 1.2, (3.0, 11.0));
            let max = self.rng.range_f32(0.1, 0.3);
            self.push(Particle {
                pos,
                vel,
                life: max,
                max,
                glyphs: SPARK_GLYPHS,
                color: EMBER,
                drag: 6.0,
                glow: true,
                stains: false,
            });
        }
    }

    /// A puff of smoke.
    pub fn smoke(&mut self, pos: Vec2, dir: Vec2, amount: usize) {
        for _ in 0..amount {
            let vel = self.spray(dir, 0.6, (0.5, 3.0));
            let max = self.rng.range_f32(0.3, 0.7);
            self.push(Particle {
                pos,
                vel,
                life: max,
                max,
                glyphs: SMOKE_GLYPHS,
                color: rgb(110, 100, 96),
                drag: 3.0,
                glow: false,
                stains: false,
            });
        }
    }

    /// Glowing motes, used for bile and the hatch.
    pub fn motes(&mut self, pos: Vec2, color: Rgb, amount: usize) {
        for _ in 0..amount {
            let vel = self.spray(Vec2::ZERO, 0.0, (0.3, 2.5));
            let max = self.rng.range_f32(0.3, 0.9);
            self.push(Particle {
                pos,
                vel,
                life: max,
                max,
                glyphs: EMBER_GLYPHS,
                color,
                drag: 2.0,
                glow: true,
                stains: false,
            });
        }
    }

    /// The white arc of a melee swing.
    pub fn swing(&mut self, pos: Vec2, dir: Vec2, reach: f32) {
        for i in 0..7 {
            let a = dir.angle() + (i as f32 - 3.0) * 0.22;
            let p = pos + Vec2::from_angle(a) * reach * 0.8;
            let glyphs: &'static [char] = match (
                (a.cos() * 2.0).round() as i32,
                (a.sin() * 2.0).round() as i32,
            ) {
                (0, _) => &['|', '¦'],
                (_, 0) => &['─', '-'],
                (x, y) if (x > 0) == (y > 0) => &['\\', '`'],
                _ => &['/', '´'],
            };
            self.push(Particle {
                pos: p,
                vel: dir * 2.0,
                life: 0.12,
                max: 0.12,
                glyphs,
                color: BONE,
                drag: 8.0,
                glow: true,
                stains: false,
            });
        }
    }

    /// Adds a short-lived light.
    pub fn light(&mut self, pos: Vec2, radius: f32, color: Rgb, life: f32) {
        self.lights.push(Light {
            pos,
            radius,
            color,
            life,
            max: life,
        });
    }

    /// Adds rising text.
    pub fn floater(&mut self, pos: Vec2, text: impl Into<String>, color: Rgb) {
        self.floaters.push(Floater {
            pos,
            text: text.into(),
            color,
            life: 1.1,
        });
    }

    /// Shakes the screen at least this hard.
    pub fn kick(&mut self, shake: f32) {
        self.shake = self.shake.max(shake);
    }

    /// Advances particles by world time and the screen effects by real time.
    pub fn update(&mut self, world_dt: f32, real_dt: f32, map: &mut Map) {
        for p in &mut self.particles {
            let (next, hit) = map.move_slide(p.pos, p.vel * world_dt, 0.05);
            p.pos = next;
            if hit {
                p.vel = p.vel * -0.2;
            }
            p.vel = p.vel * (-p.drag * world_dt).exp();
            p.life -= world_dt;
            if p.life <= 0.0 && p.stains {
                map.add_blood(p.pos, 0.18);
            }
        }
        self.particles.retain(|p| p.life > 0.0);
        for l in &mut self.lights {
            l.life -= world_dt.max(real_dt * 0.25);
        }
        self.lights.retain(|l| l.life > 0.0);
        for f in &mut self.floaters {
            f.life -= real_dt;
            f.pos.y -= real_dt * 1.2;
        }
        self.floaters.retain(|f| f.life > 0.0);
        self.shake = (self.shake - real_dt * 9.0).max(0.0);
        self.hurt = (self.hurt - real_dt * 1.6).max(0.0);
        self.flash = (self.flash - real_dt * 4.0).max(0.0);
    }

    /// A random screen offset for the current shake.
    pub fn shake_offset(&mut self) -> (i32, i32) {
        if self.shake < 0.05 {
            return (0, 0);
        }
        let s = self.shake.min(3.0);
        (
            (self.rng.signed() * s * 2.0).round() as i32,
            (self.rng.signed() * s).round() as i32,
        )
    }
}
