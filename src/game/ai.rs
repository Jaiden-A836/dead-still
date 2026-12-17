//! How each enemy hunts, driven by its genome. Every attack winds up first,
//! so the player can read it in frozen time and answer it.

use crate::math::Vec2;
use crate::sound::Sfx;

use super::Game;
use super::actors::{Bullet, BulletKind, Enemy, Kind, Mind};
use super::combat::How;
use super::genome::{Attack, Mover, Quirk};
use super::weapon::{Held, Rider};

/// What an enemy decided to do this frame, applied after the loop so the
/// enemy list is not borrowed while the world changes.
enum Deed {
    Melee { damage: i32, reach: f32 },
    Shoot { held: Held },
    Spit,
    Ring { count: usize },
    Summon,
}

impl Game {
    /// Runs every enemy's senses, movement and attacks.
    pub(super) fn update_enemies(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let player = self.player.pos;
        let alive = self.player.alive;
        let mut deeds: Vec<(usize, Deed)> = Vec::new();
        let mut screams: Vec<Vec2> = Vec::new();
        let mut charges: Vec<Vec2> = Vec::new();
        let mut slams: Vec<(usize, Vec2)> = Vec::new();
        let mut bleeds: Vec<usize> = Vec::new();
        for i in 0..self.enemies.len() {
            let e = &mut self.enemies[i];
            e.flash = (e.flash - dt).max(0.0);
            e.alert = (e.alert - dt).max(0.0);
            e.cooldown -= dt;
            if e.bleed > 0.0 {
                e.bleed -= dt;
                e.bleed_tick += dt;
                if e.bleed_tick >= 0.5 {
                    e.bleed_tick = 0.0;
                    bleeds.push(i);
                }
            }
            if e.g.has(Quirk::Regrowing) && e.hp < e.max_hp {
                e.regrow += dt;
                if e.regrow >= 3.0 {
                    e.regrow = 0.0;
                    e.hp += 1;
                }
            }
            // Knockback and stun.
            let push = e.push * dt;
            let force = e.push.length();
            e.push = e.push * (-8.0 * dt).exp();
            let r = e.radius();
            let (pos, bumped) = self.map.move_slide(e.pos, push, r);
            e.pos = pos;
            if bumped && force > 6.0 && !e.g.boss {
                slams.push((i, e.push.normalized()));
                e.push = Vec2::ZERO;
            }
            if e.stun > 0.0 {
                e.stun -= dt;
                continue;
            }
            let to = player - e.pos;
            let dist = to.length();
            let sees = alive && dist < e.g.sight && self.map.los(e.pos, player);
            if e.mind == Mind::Idle {
                if sees {
                    e.mind = Mind::Hunting;
                    e.alert = 0.8;
                    screams.push(e.pos);
                } else {
                    wander(e, &self.map, dt, &mut self.rng);
                    continue;
                }
            }
            // Finish a wind-up.
            if e.windup > 0.0 {
                e.windup -= dt;
                if e.windup <= 0.0
                    && let Some(deed) = strike(e)
                {
                    deeds.push((i, deed));
                }
                continue;
            }
            // A charge or lunge in progress.
            if e.charge > 0.0 {
                e.charge -= dt;
                let heavy = e.g.attack == Attack::Charge;
                let speed = if heavy { 13.0 } else { 15.0 };
                let (pos, hit) = self.map.move_slide(e.pos, e.aim * speed * dt, r);
                e.pos = pos;
                if hit && heavy {
                    e.charge = 0.0;
                    e.stun = 1.2;
                    self.fx.kick(1.5);
                    self.fx.sparks(e.pos, -e.aim, 8);
                }
                if e.pos.distance(player) < r + 0.5 {
                    e.charge = 0.0;
                    deeds.push((
                        i,
                        Deed::Melee {
                            damage: e.g.damage,
                            reach: 1.5,
                        },
                    ));
                }
                continue;
            }
            let dir = to.normalized();
            let chase = if sees && dist < 4.0 {
                dir
            } else {
                self.map.downhill(&self.flow, e.pos)
            };
            let step;
            let close = r + 0.9 + (e.g.reach - 1.0).max(0.0) * 0.4;
            match e.g.mover {
                Mover::Jitter | Mover::Chase => {
                    step = if e.g.mover == Mover::Jitter {
                        chase.rotated((self.clock * 7.0 + e.phase * 9.0).sin() * 0.5)
                    } else {
                        chase
                    };
                    let ready = e.cooldown <= 0.0;
                    match e.g.attack {
                        Attack::Lunge if sees && dist < 5.5 && ready => {
                            e.windup = e.g.windup;
                            e.aim = dir;
                        }
                        Attack::Charge if sees && dist < 10.0 && ready => {
                            e.windup = e.g.windup;
                            e.aim = dir;
                            charges.push(e.pos);
                        }
                        Attack::Claw if dist < close && ready => {
                            e.windup = e.g.windup;
                            e.aim = dir;
                        }
                        _ => {}
                    }
                }
                Mover::Keep => {
                    let gun = e.g.attack == Attack::Shoot;
                    if gun && (e.held.is_fists() || !e.held.ready()) {
                        // Out of ammo or disarmed: hurl what is left, then claw.
                        if !e.held.is_fists() && sees {
                            let held = std::mem::replace(&mut e.held, Held::FISTS);
                            self.thrown.push(super::actors::Thrown {
                                pos: e.pos,
                                vel: dir * 16.0,
                                held,
                                from_player: false,
                                spin: 0.0,
                                spent: true,
                                dead: false,
                            });
                        }
                        step = chase;
                        if dist < close && e.cooldown <= 0.0 {
                            e.windup = 0.3;
                            e.aim = dir;
                        }
                    } else {
                        let (near, far, range) = match e.g.attack {
                            Attack::Shoot => (4.0, 9.0, 12.0),
                            Attack::Spit => (5.0, 8.0, 11.0),
                            _ => (4.5, 8.5, 11.0),
                        };
                        if sees && dist < range {
                            step = keep_distance(dir, dist, near, far, e.phase, self.clock);
                            if e.cooldown <= 0.0 {
                                e.windup = e.g.windup;
                                e.aim = dir;
                            }
                        } else {
                            step = chase;
                        }
                    }
                }
                Mover::Boss => {
                    step = if sees { dir } else { chase };
                    if sees && e.cooldown <= 0.0 {
                        e.windup = if e.hp * 2 < e.max_hp { 0.5 } else { e.g.windup };
                        e.aim = dir;
                    }
                }
            }
            let frenzy = if e.g.has(Quirk::Berserk) && e.hp * 2 < e.max_hp {
                1.5
            } else {
                1.0
            };
            let (pos, _) = self.map.move_slide(e.pos, step * e.speed * frenzy * dt, r);
            e.pos = pos;
        }
        self.separate();
        for at in charges {
            self.cue_at(Sfx::Charge, at);
        }
        for at in screams {
            self.cue_at(Sfx::Scream, at);
        }
        for (i, dir) in slams {
            let pos = self.enemies[i].pos;
            self.fx.sparks(pos, -dir, 6);
            self.fx.floater(pos, "SLAM", crate::color::BONE);
            self.fx.kick(0.8);
            self.cue_at(Sfx::Clang, pos);
            self.hurt_enemy(i, 2, dir, 0.0, 0.7, How::Melee);
        }
        for i in bleeds {
            if !self.enemies[i].dead {
                self.hurt_enemy(i, 1, Vec2::ZERO, 0.0, 0.0, How::Shot);
            }
        }
        for (i, deed) in deeds {
            self.perform(i, deed);
        }
    }

    /// Keeps enemies from stacking on one another and on the player.
    fn separate(&mut self) {
        let n = self.enemies.len();
        for a in 0..n {
            for b in a + 1..n {
                let d = self.enemies[b].pos - self.enemies[a].pos;
                let min = self.enemies[a].radius() + self.enemies[b].radius();
                let len = d.length();
                if len < min && len > 1e-4 {
                    let shove = d.normalized() * ((min - len) * 0.5);
                    let pa = self.enemies[a].pos - shove;
                    let pb = self.enemies[b].pos + shove;
                    let ra = self.enemies[a].radius();
                    let rb = self.enemies[b].radius();
                    if !self.map.blocked(pa, ra) {
                        self.enemies[a].pos = pa;
                    }
                    if !self.map.blocked(pb, rb) {
                        self.enemies[b].pos = pb;
                    }
                }
            }
        }
    }

    /// Carries out an enemy's finished attack.
    fn perform(&mut self, i: usize, deed: Deed) {
        let Some(e) = self.enemies.get_mut(i) else {
            return;
        };
        if e.dead {
            return;
        }
        let (pos, aim) = (e.pos, e.aim);
        let cause = e.g.cause.clone();
        let radius = e.radius();
        match deed {
            Deed::Melee { damage, reach } => {
                e.cooldown = 0.9;
                let (damage, reach) = if e.held.is_fists() || !e.held.weapon.is_melee() {
                    (damage, reach)
                } else {
                    let w = e.held.spec();
                    (
                        damage.max(w.damage.min(damage + 2)),
                        reach + (w.reach - 1.35).max(0.0) * 0.5,
                    )
                };
                self.fx.swing(pos, aim, reach * 0.8);
                if self.player.pos.distance(pos) < reach + radius {
                    let before = self.player.hp;
                    self.hurt_player(damage, aim, cause);
                    let e = &mut self.enemies[i];
                    if self.player.hp < before && e.g.has(Quirk::Hungry) {
                        e.hp = (e.hp + 1).min(e.max_hp);
                    }
                } else {
                    self.cue_at(Sfx::Swing, pos);
                }
            }
            Deed::Shoot { held } => {
                let spec = held.spec();
                e.held.ammo = e.held.ammo.saturating_sub(1);
                e.cooldown = 1.1 + spec.cooldown * 3.0;
                let pellets = spec.pellets.clamp(1, 5);
                let damage = if spec.damage >= 4 { 2 } else { 1 };
                for _ in 0..pellets {
                    let dir = aim.rotated(self.rng.signed() * (spec.spread + 0.04));
                    let mut b =
                        enemy_bullet(pos + aim * 0.5, dir * spec.speed * 0.42, BulletKind::Slug);
                    b.damage = damage;
                    self.bullets.push(b);
                }
                self.fx
                    .light(pos, 3.5, crate::color::rgb(255, 80, 40), 0.15);
                self.cue_at(Sfx::EnemyShot, pos);
            }
            Deed::Spit => {
                e.cooldown = 1.8;
                self.bullets
                    .push(enemy_bullet(pos + aim * 0.4, aim * 9.0, BulletKind::Bile));
                self.cue_at(Sfx::Spit, pos);
            }
            Deed::Ring { count } => {
                e.cooldown = 1.6;
                let base = self.rng.f32();
                for k in 0..count {
                    let a = (k as f32 / count as f32 + base) * std::f32::consts::TAU;
                    self.bullets.push(enemy_bullet(
                        pos,
                        Vec2::from_angle(a) * 7.0,
                        BulletKind::Bone,
                    ));
                }
                self.fx.kick(1.0);
                self.cue_at(Sfx::Roar, pos);
            }
            Deed::Summon => {
                e.cooldown = 2.5;
                for k in 0..3 {
                    let id = self.id();
                    let at = pos + Vec2::from_angle(k as f32 * 2.1) * 1.2;
                    if !self.map.blocked(at, 0.3) {
                        let mut c = Enemy::new(
                            id,
                            Kind::Crawler,
                            at,
                            self.depth,
                            Held::FISTS,
                            k as f32 * 0.3,
                        );
                        c.mind = Mind::Hunting;
                        self.enemies.push(c);
                    }
                }
                self.cue_at(Sfx::Scream, pos);
            }
        }
    }
}

/// A bullet fired by an enemy.
fn enemy_bullet(pos: Vec2, vel: Vec2, kind: BulletKind) -> Bullet {
    Bullet {
        pos,
        vel,
        damage: 1,
        kind,
        from_player: false,
        pierce: 0,
        bounces: 0,
        life: 4.0,
        hits: Vec::new(),
        rider: Rider::default(),
        dead: false,
    }
}

/// The attack a finished wind-up turns into.
fn strike(e: &mut Enemy) -> Option<Deed> {
    match e.g.attack {
        Attack::Claw => Some(Deed::Melee {
            damage: e.g.damage,
            reach: e.g.reach,
        }),
        Attack::Shoot if e.held.is_fists() || !e.held.ready() => Some(Deed::Melee {
            damage: 1,
            reach: 1.1,
        }),
        Attack::Shoot => Some(Deed::Shoot { held: e.held }),
        Attack::Spit => Some(Deed::Spit),
        Attack::Burst => Some(Deed::Ring {
            count: 6 + e.g.rarity.tier() as usize * 2,
        }),
        Attack::Lunge | Attack::Charge => {
            e.charge = if e.g.attack == Attack::Charge {
                0.9
            } else {
                0.3
            };
            e.cooldown = 2.0;
            None
        }
        Attack::Boss => {
            e.pattern = (e.pattern + 1) % 3;
            Some(match e.pattern {
                0 => Deed::Summon,
                1 => Deed::Ring { count: 18 },
                _ => Deed::Ring { count: 10 },
            })
        }
    }
}

/// Backs off when too close, closes in when too far, strafes between.
fn keep_distance(dir: Vec2, dist: f32, near: f32, far: f32, phase: f32, clock: f32) -> Vec2 {
    if dist < near {
        -dir
    } else if dist > far {
        dir
    } else {
        let side = if (clock * 0.4 + phase * 5.0).sin() > 0.0 {
            1.0
        } else {
            -1.0
        };
        Vec2::new(-dir.y, dir.x) * (side * 0.6)
    }
}

/// Idle drifting for enemies that have not noticed the player.
fn wander(e: &mut Enemy, map: &super::map::Map, dt: f32, rng: &mut crate::rng::Rng) {
    e.wander_time -= dt;
    if e.wander_time <= 0.0 || e.pos.distance(e.wander) < 0.3 {
        e.wander_time = rng.range_f32(1.5, 4.0);
        let target = e.pos + Vec2::new(rng.signed() * 4.0, rng.signed() * 3.0);
        e.wander = if map.blocked(target, e.radius()) {
            e.pos
        } else {
            target
        };
    }
    let step = (e.wander - e.pos).normalized() * e.speed * 0.35 * dt;
    e.pos = map.move_slide(e.pos, step, e.radius()).0;
}
