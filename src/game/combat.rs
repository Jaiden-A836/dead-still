//! Attacks and damage: shooting, swinging, throwing, bullets in flight, and
//! what happens to whoever gets hit.

use crate::color::{BLOOD, BONE, EMBER, FROST, rgb};
use crate::math::{Vec2, segment_distance};
use crate::sound::Sfx;

use super::actors::{Beam, Bullet, BulletKind, Enemy, Kind, Mind, Pickup, Thrown};
use super::genome::Quirk;
use super::map::Deco;
use super::weapon::{Held, Rider, Weapon};
use super::{Game, Phase};

/// How a kill happened, for scoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Shot,
    Melee,
    Thrown,
}

impl Game {
    /// Attacks with whatever is in hand. Returns whether anything happened.
    pub(super) fn attack(&mut self) -> bool {
        if self.player.cooldown > 0.0 {
            return true;
        }
        let held = self.player.held;
        let spec = held.spec();
        if !held.ready() {
            if self.empty_nag <= 0.0 {
                self.empty_nag = 1.2;
                self.cue(Sfx::Empty);
                self.fx
                    .floater(self.player.pos, "empty · F to throw it", rgb(200, 190, 180));
            }
            return false;
        }
        self.player.cooldown =
            spec.cooldown * self.perks.cooldown_mult() * self.perks.low_hp_mult(self.player.hp);
        self.player.effort = 0.12;
        let aim = self.player.aim;
        let pos = self.player.pos;
        if held.weapon.is_melee() {
            self.swing(held);
            return true;
        }
        self.player.held.ammo -= 1;
        self.alert_noise(pos, spec.noise);
        self.cue(spec.sfx);
        self.fx
            .light(pos + aim * 0.8, 4.5, rgb(255, 200, 120), 0.12);
        self.fx.sparks(pos + aim * 0.7, aim, 3);
        self.fx.kick(match held.weapon {
            Weapon::Shotgun => 1.4,
            Weapon::Lance => 1.8,
            _ => 0.5,
        });
        self.player.push -= aim * spec.knockback * 0.6;
        if held.weapon == Weapon::Lance {
            let dmg = held.roll_damage(&mut self.rng, 0);
            self.fire_lance(pos, aim, dmg, held.rider());
            return true;
        }
        for _ in 0..spec.pellets {
            let dir = aim.rotated(self.rng.signed() * spec.spread);
            let speed = spec.speed * self.rng.range_f32(0.9, 1.05);
            let damage = held.roll_damage(&mut self.rng, 0);
            self.bullets.push(Bullet {
                pos: pos + aim * 0.5,
                vel: dir * speed,
                damage,
                kind: if spec.pellets > 1 {
                    BulletKind::Pellet
                } else {
                    BulletKind::Slug
                },
                from_player: true,
                pierce: self.perks.pierce() + held.pierce(),
                bounces: self.perks.bounces() + held.bounce(),
                life: 1.6,
                hits: Vec::new(),
                rider: held.rider(),
                dead: false,
            });
        }
        true
    }

    /// A melee combo: two quick hits, then a heavy finisher. Each swing steps
    /// the wielder forward, freezes the world for a beat on contact, and
    /// turns enemy bullets around.
    fn swing(&mut self, held: Held) {
        let spec = held.spec();
        let pos = self.player.pos;
        let aim = self.player.aim;
        let step = if self.player.combo_time > 0.0 {
            (self.player.combo_step + 1) % 3
        } else {
            0
        };
        self.player.combo_step = step;
        self.player.combo_time = 0.5 + spec.cooldown;
        let finisher = step == 2;
        let reach = (spec.reach + self.perks.melee_reach()) * if finisher { 1.2 } else { 1.0 };
        let knock = spec.knockback * if finisher { 1.6 } else { 1.0 };
        let stun = spec.stun * if finisher { 1.6 } else { 1.0 };
        let arc = if finisher {
            (spec.arc - 0.35).max(-0.2)
        } else {
            spec.arc
        };
        self.player.push += aim * spec.lunge * if finisher { 1.4 } else { 1.0 };
        self.player.swing = 0.2;
        self.player.swing_dir = aim;
        self.fx.swing(pos, aim, reach);
        if finisher {
            self.fx.swing(pos, aim, reach * 0.7);
        }
        self.cue(Sfx::Swing);
        let rider = held.rider();
        let mut landed = 0;
        let mut total = 0;
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            let to = e.pos - pos;
            if e.dead || to.length() > reach + e.radius() || to.normalized().dot(aim) < arc {
                continue;
            }
            let base = held.roll_damage(&mut self.rng, self.perks.melee_damage());
            let damage = if finisher {
                (base as f32 * 1.7).round() as i32
            } else {
                base
            };
            total += damage;
            self.hit_enemy(i, damage, to.normalized(), knock, stun, How::Melee, rider);
            landed += 1;
        }
        if landed > 0 {
            let scale = if finisher { 2.0 } else { 1.0 };
            self.hitstop = self
                .hitstop
                .max((0.045 + 0.02 * landed.min(3) as f32) * scale)
                .min(0.14);
            self.fx
                .kick(0.8 + total as f32 * 0.12 + if finisher { 1.5 } else { 0.0 });
            self.fx
                .sparks(pos + aim * reach, aim, if finisher { 10 } else { 4 });
            if finisher {
                self.fx.floater(pos, "CRUSH", BONE);
            }
        }
        let mut parried = false;
        for b in &mut self.bullets {
            if b.from_player {
                continue;
            }
            let to = b.pos - pos;
            if to.length() < reach + 0.5 && to.normalized().dot(aim) > 0.2 {
                b.from_player = true;
                b.vel = aim * (b.vel.length() * 2.2).max(20.0);
                b.damage += 1;
                b.life = 1.5;
                parried = true;
            }
        }
        if parried {
            self.cue(Sfx::Parry);
            self.fx.floater(pos, "PARRY", BONE);
            self.fx.flash = 0.3;
            self.hitstop = self.hitstop.max(0.06);
        }
    }

    /// Cuts anything the dash passes through.
    pub(super) fn dash_cut(&mut self) {
        let pos = self.player.pos;
        let held = self.player.held;
        let melee = held.weapon.is_melee() && !held.is_fists();
        let dmg = if melee {
            (held.spec().damage / 2).max(1) + self.perks.melee_damage()
        } else {
            1
        };
        let rider = if melee {
            held.rider()
        } else {
            Rider::default()
        };
        let dir = self.player.dash_dir;
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if e.dead
                || self.player.dash_hit.contains(&e.id)
                || e.pos.distance(pos) > e.radius() + 0.8
            {
                continue;
            }
            let id = e.id;
            self.player.dash_hit.push(id);
            self.hit_enemy(i, dmg, dir, 6.0, 0.8, How::Melee, rider);
            self.hitstop = self.hitstop.max(0.05);
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Hits an enemy with a weapon's extras: crits, bleeding, bursts, leeching.
    pub(super) fn hit_enemy(
        &mut self,
        i: usize,
        damage: i32,
        dir: Vec2,
        knockback: f32,
        stun: f32,
        how: How,
        rider: Rider,
    ) {
        let crit = rider.crit > 0.0 && self.rng.chance(rider.crit);
        let damage = if crit { damage * 2 } else { damage };
        let pos = self.enemies[i].pos;
        self.hurt_enemy(i, damage, dir, knockback, stun + rider.stun, how);
        if crit {
            self.fx.floater(pos, "CRIT", EMBER);
            self.fx.kick(0.6);
        }
        if rider.bleed > 0.0 && !self.enemies[i].dead {
            self.enemies[i].bleed = self.enemies[i].bleed.max(rider.bleed);
        }
        if rider.boom {
            self.explode(pos, 1.6, 2, false);
        }
        if rider.leech > 0.0 && self.player.hp < self.player.max_hp && self.rng.chance(rider.leech)
        {
            self.player.hp += 1;
            self.fx.floater(self.player.pos, "+♥", BLOOD);
        }
    }

    /// A burst that hurts everything near it.
    pub(super) fn explode(&mut self, pos: Vec2, radius: f32, damage: i32, hurts_player: bool) {
        self.fx.sparks(pos, Vec2::new(0.0, -1.0), 14);
        self.fx.light(pos, 6.0, EMBER, 0.25);
        self.fx.kick(2.0);
        self.cue_at(Sfx::Shotgun, pos);
        for j in 0..self.enemies.len() {
            let e = &self.enemies[j];
            if e.dead || e.pos.distance(pos) > radius + e.radius() {
                continue;
            }
            let dir = (e.pos - pos).normalized();
            self.hurt_enemy(j, damage, dir, 9.0, 0.8, How::Shot);
        }
        if hurts_player && self.player.alive && self.player.pos.distance(pos) < radius + 0.3 {
            let dir = (self.player.pos - pos).normalized();
            self.hurt_player(1, dir, "blown apart");
        }
    }

    /// Fires a piercing beam to the first wall.
    fn fire_lance(&mut self, from: Vec2, dir: Vec2, damage: i32, rider: Rider) {
        let mut end = from;
        for _ in 0..160 {
            let next = end + dir * 0.25;
            if self.map.is_wall(next.tile().0, next.tile().1) {
                break;
            }
            end = next;
        }
        self.beams.push(Beam {
            from,
            to: end,
            life: 0.35,
            max: 0.35,
        });
        let steps = (end.distance(from) / 3.0) as i32;
        for s in 0..=steps {
            self.fx
                .light(from + dir * (s as f32 * 3.0), 3.0, FROST, 0.3);
        }
        self.fx.sparks(end, -dir, 8);
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if segment_distance(e.pos, from, end) < e.radius() + 0.35 {
                self.hit_enemy(i, damage, dir, 7.0, 0.5, How::Shot, rider);
            }
        }
    }

    /// Throws the weapon in hand along the aim.
    pub(super) fn throw_weapon(&mut self) -> bool {
        let held = self.player.held;
        if held.is_fists() {
            return false;
        }
        self.player.held = Held::FISTS;
        self.player.effort = 0.15;
        self.thrown.push(Thrown {
            pos: self.player.pos + self.player.aim * 0.4,
            vel: self.player.aim * 26.0,
            held,
            from_player: true,
            spin: 0.0,
            spent: false,
            dead: false,
        });
        self.cue(Sfx::Throw);
        true
    }

    /// Wakes every enemy within `radius` that hears the noise.
    pub(super) fn alert_noise(&mut self, at: Vec2, radius: f32) {
        let radius = radius * self.perks.noise_mult();
        for e in &mut self.enemies {
            if e.mind == Mind::Idle && e.pos.distance(at) < radius {
                e.mind = Mind::Hunting;
                e.alert = 0.6;
            }
        }
    }

    /// Moves every bullet in small steps so none skip through walls.
    pub(super) fn update_bullets(&mut self, dt: f32) {
        for bi in 0..self.bullets.len() {
            let steps = ((self.bullets[bi].vel.length() * dt) / 0.3).ceil().max(1.0) as i32;
            let sub = dt / steps as f32;
            for _ in 0..steps {
                if self.bullets[bi].dead {
                    break;
                }
                self.step_bullet(bi, sub);
            }
            let b = &mut self.bullets[bi];
            b.life -= dt;
            if b.life <= 0.0 {
                b.dead = true;
            }
        }
    }

    /// Moves one bullet one step and resolves what it hits.
    fn step_bullet(&mut self, bi: usize, dt: f32) {
        let b = &mut self.bullets[bi];
        let next = b.pos + b.vel * dt;
        let (tx, ty) = next.tile();
        if self.map.is_wall(tx, ty) {
            if b.from_player && b.bounces > 0 {
                b.bounces -= 1;
                let (ox, oy) = b.pos.tile();
                if ox != tx {
                    b.vel.x = -b.vel.x;
                }
                if oy != ty {
                    b.vel.y = -b.vel.y;
                }
                let (pos, vel) = (b.pos, b.vel);
                self.fx.sparks(pos, vel.normalized(), 3);
            } else {
                b.dead = true;
                let (pos, vel, kind) = (b.pos, b.vel, b.kind);
                if kind == BulletKind::Bile {
                    self.fx.motes(pos, kind.color(false), 6);
                } else {
                    self.fx.sparks(pos, -vel.normalized(), 4);
                }
            }
            return;
        }
        b.pos = next;
        let (pos, vel, damage, from_player, rider) =
            (b.pos, b.vel, b.damage, b.from_player, b.rider);
        if from_player {
            for i in 0..self.enemies.len() {
                let e = &self.enemies[i];
                if e.dead || self.bullets[bi].hits.contains(&e.id) {
                    continue;
                }
                if e.pos.distance(pos) < e.radius() + 0.15 {
                    let id = e.id;
                    self.hit_enemy(i, damage, vel.normalized(), 3.0, 0.15, How::Shot, rider);
                    let b = &mut self.bullets[bi];
                    b.hits.push(id);
                    if b.pierce == 0 {
                        b.dead = true;
                        return;
                    }
                    b.pierce -= 1;
                }
            }
        } else if self.player.alive && self.player.pos.distance(pos) < 0.45 {
            self.bullets[bi].dead = true;
            let cause = match self.bullets[bi].kind {
                BulletKind::Bile => Kind::Wretch.spec().cause,
                BulletKind::Bone => Kind::Warden.spec().cause,
                _ => Kind::Hollow.spec().cause,
            };
            let damage = self.bullets[bi].damage;
            self.hurt_player(damage, vel.normalized(), cause);
        }
    }

    /// Moves thrown weapons and lands them as pickups.
    pub(super) fn update_thrown(&mut self, dt: f32) {
        for ti in 0..self.thrown.len() {
            let t = &mut self.thrown[ti];
            t.spin += dt * 20.0;
            let (pos, hit) = self.map.move_slide(t.pos, t.vel * dt, 0.15);
            t.pos = pos;
            t.vel = t.vel * (-1.5 * dt).exp();
            if hit {
                t.vel = t.vel * -0.4;
                t.spent = true;
                if t.vel.length() > 3.0 {
                    self.cue_at(Sfx::Clang, pos);
                    self.fx.sparks(pos, Vec2::ZERO, 4);
                }
            }
            let t = &self.thrown[ti];
            let (tpos, tvel, spent, from_player) = (t.pos, t.vel, t.spent, t.from_player);
            if !spent && from_player {
                let dir = tvel.normalized();
                let target = self
                    .enemies
                    .iter()
                    .position(|e| !e.dead && e.pos.distance(tpos) < e.radius() + 0.35);
                if let Some(i) = target {
                    let held = self.thrown[ti].held;
                    let dmg = self.perks.throw_damage() + held.spec().damage / 2;
                    let stun = self.perks.throw_stun();
                    self.hit_enemy(i, dmg, dir, 8.0, stun, How::Thrown, held.rider());
                    self.cue_at(Sfx::Clang, tpos);
                    let t = &mut self.thrown[ti];
                    t.spent = true;
                    t.vel = t.vel * -0.25;
                }
            }
            let t = &mut self.thrown[ti];
            if t.vel.length() < 1.5 {
                t.dead = true;
                self.pickups.push(Pickup {
                    pos: t.pos,
                    held: t.held,
                    age: 0.0,
                });
            }
        }
    }

    pub(super) fn update_beams(&mut self, dt: f32) {
        for b in &mut self.beams {
            b.life -= dt.max(0.004);
        }
        self.beams.retain(|b| b.life > 0.0);
    }

    pub(super) fn sweep_dead(&mut self) {
        self.bullets.retain(|b| !b.dead);
        self.thrown.retain(|t| !t.dead);
        self.enemies.retain(|e| !e.dead);
    }

    /// Damages an enemy, killing it at zero health. A hard enough blow also
    /// knocks the weapon out of its hands.
    pub(super) fn hurt_enemy(
        &mut self,
        i: usize,
        damage: i32,
        dir: Vec2,
        knockback: f32,
        stun: f32,
        how: How,
    ) {
        let disarm_roll = self.rng.f32();
        let scatter = self.rng.signed() * 0.8;
        let e = &mut self.enemies[i];
        if e.dead {
            return;
        }
        e.hp -= damage;
        e.flash = 0.12;
        e.push += dir * knockback;
        if !e.g.boss {
            e.stun = e.stun.max(stun);
            e.windup = 0.0;
            e.charge = 0.0;
        }
        e.mind = Mind::Hunting;
        let (pos, boss) = (e.pos, e.g.boss);
        let mut dropped = None;
        if !e.held.is_fists() && !boss {
            let toughness = ((e.radius() - 0.26) / 0.3).clamp(0.0, 0.8) * 0.7;
            let how_mult = match how {
                How::Shot => 0.5,
                How::Melee => 1.0,
                How::Thrown => 1.3,
            };
            let chance = (0.08 + 0.07 * damage as f32 + 0.015 * knockback + 0.12 * stun)
                * how_mult
                * (1.0 - toughness);
            if disarm_roll < chance {
                dropped = Some(std::mem::replace(&mut e.held, Held::FISTS));
            }
        }
        self.fx.blood(pos, dir, 8 + damage as usize * 3);
        self.cue_at(Sfx::Flesh, pos);
        if let Some(held) = dropped {
            self.thrown.push(Thrown {
                pos,
                vel: dir.rotated(scatter) * 7.0,
                held,
                from_player: false,
                spin: 0.0,
                spent: true,
                dead: false,
            });
            self.fx.floater(pos, "DISARMED", BONE);
            self.cue_at(Sfx::Clang, pos);
        }
        if self.enemies[i].hp <= 0 {
            self.kill(i, dir, how);
        } else if boss {
            self.fx.kick(0.3);
        }
    }

    /// Scores, splatters and drops loot for a dead enemy.
    fn kill(&mut self, i: usize, dir: Vec2, how: How) {
        let e = &mut self.enemies[i];
        e.dead = true;
        let (pos, held) = (e.pos, e.held);
        let g = e.g.clone();
        self.kills += 1;
        self.combo += 1;
        self.combo_timer = 3.0;
        let mult = match how {
            How::Shot => 1.0,
            How::Melee => 1.5,
            How::Thrown => 2.0,
        };
        let combo = 1.0 + (self.combo.saturating_sub(1)) as f32 * 0.25;
        let gained = (g.score as f32
            * mult
            * combo
            * (1.0 + self.depth as f32 * 0.1)
            * self.floor_rarity.power()) as u64;
        self.score += gained;
        let label = match how {
            How::Thrown => format!("+{gained} BRUTAL"),
            How::Melee => format!("+{gained} SAVAGE"),
            How::Shot if self.combo >= 3 => format!("+{gained} ×{}", self.combo),
            How::Shot => format!("+{gained}"),
        };
        let color = self.combo_color();
        self.fx.floater(pos, label, color);
        let big = g.radius >= 0.42 || g.boss;
        self.fx.gibs(pos, dir, g.color, if big { 24 } else { 10 });
        self.map.add_blood(pos, 0.6);
        for _ in 0..3 {
            let off = Vec2::from_angle(self.rng.f32() * std::f32::consts::TAU) * 0.9;
            self.map.add_blood(pos + off, 0.35);
        }
        let leave = self.rng.f32();
        if leave < 0.5 {
            self.map.add_deco(pos, Deco::Corpse);
        } else if leave < 0.7 {
            self.map.add_deco(pos, Deco::Bones);
        }
        self.fx.kick(if big { 2.5 } else { 0.7 });
        self.cue_at(Sfx::Gib, pos);
        if g.boss {
            self.fx.flash = 1.0;
            self.cue(Sfx::Roar);
        }
        // Drops: what it held, or something rolled, better from rarer foes.
        let tier = g.rarity.tier() as f32;
        let luck = (g.rarity.power() - 1.0) * 0.4
            + (self.floor_rarity.power() - 1.0) * 0.3
            + self.perks.luck()
            + if g.boss { 0.4 } else { 0.0 };
        let drop = if !held.is_fists() {
            Some(held)
        } else if self
            .rng
            .chance(self.perks.drop_chance() * (1.0 + 0.4 * tier))
            || g.boss
        {
            Some(Held::roll(&mut self.rng, self.depth, luck))
        } else {
            None
        };
        if let Some(held) = drop {
            self.pickups.push(Pickup {
                pos,
                held,
                age: 0.0,
            });
        }
        if self.rng.chance(0.1 + 0.05 * tier) {
            let kind = *self
                .rng
                .pick(&super::actors::Supply::ALL)
                .unwrap_or(&super::actors::Supply::Medkit);
            self.supplies.push(super::actors::SupplyDrop {
                pos: pos + Vec2::new(0.3, 0.0),
                kind,
            });
        }
        if g.has(Quirk::Brood) {
            for k in 0..2 {
                let id = self.id();
                let at = pos + Vec2::from_angle(k as f32 * 3.1) * 0.7;
                if !self.map.blocked(at, 0.3) {
                    let mut c = Enemy::new(id, Kind::Crawler, at, self.depth, Held::FISTS, 0.2);
                    c.mind = Mind::Hunting;
                    self.enemies.push(c);
                }
            }
        }
        if g.has(Quirk::Volatile) {
            self.explode(pos, 1.9, 3, true);
        }
        if self.rng.chance(self.perks.adrenaline()) {
            self.player.dash_cooldown = 0.0;
            self.fx.floater(self.player.pos, "RUSH", EMBER);
        }
        if self.player.hp < self.player.max_hp && self.rng.chance(self.perks.heal_chance()) {
            self.player.hp += 1;
            self.fx.floater(self.player.pos, "+♥", BLOOD);
        }
    }

    /// Damages the player unless they are invulnerable.
    pub(super) fn hurt_player(&mut self, damage: i32, dir: Vec2, cause: impl Into<String>) {
        let p = &self.player;
        if !p.alive || p.invulnerable() || self.phase != Phase::Playing {
            return;
        }
        if self.rng.chance(self.perks.dodge()) {
            self.player.iframes = 0.4;
            let pos = self.player.pos;
            self.fx.floater(pos, "DODGE", BONE);
            return;
        }
        let p = &mut self.player;
        p.hp -= damage;
        p.iframes = 1.0;
        p.push += dir * 10.0;
        let pos = p.pos;
        self.fx.hurt = 1.0;
        self.fx.kick(2.0);
        self.fx.blood(pos, dir, 16);
        self.cue(Sfx::Hurt);
        if self.player.hp <= 0 && self.wind_used < self.perks.second_winds() {
            self.wind_used += 1;
            self.player.hp = 1;
            self.player.iframes = 2.0;
            self.fx.floater(pos, "SECOND WIND", BONE);
        }
        if self.player.hp <= 0 {
            self.player.alive = false;
            self.player.hp = 0;
            self.cause = cause.into();
            self.death_timer = 1.6;
            self.fx.gibs(pos, dir, BONE, 30);
            self.fx.flash = 0.6;
            self.fx.kick(3.0);
            self.cue(Sfx::Death);
            let drop = std::mem::replace(&mut self.player.held, Held::FISTS);
            if !drop.is_fists() {
                self.pickups.push(Pickup {
                    pos,
                    held: drop,
                    age: 0.0,
                });
            }
        } else {
            self.fx.floater(pos, "-♥", EMBER);
        }
    }
}
