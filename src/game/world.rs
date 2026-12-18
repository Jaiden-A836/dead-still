//! The floor itself acting: doors swinging open, spikes and snares biting.

use crate::color::{BONE, RUST};
use crate::math::Vec2;
use crate::sound::Sfx;

use super::Game;
use super::actors::Supply;
use super::combat::How;
use super::map::{Spike, Tile};

impl Game {
    /// Uses any supply the player walks over, unless it would be wasted.
    pub(super) fn collect_supplies(&mut self) {
        if !self.player.alive {
            return;
        }
        let pos = self.player.pos;
        let mut i = 0;
        while i < self.supplies.len() {
            let s = &self.supplies[i];
            if s.pos.distance(pos) > 0.7 {
                i += 1;
                continue;
            }
            let kind = s.kind;
            let spec = self.player.held.spec();
            let used = match kind {
                Supply::Medkit if self.player.hp < self.player.max_hp => {
                    self.player.hp += 1;
                    true
                }
                Supply::AmmoBox
                    if !self.player.held.weapon.is_melee() && self.player.held.ammo < spec.ammo =>
                {
                    let add = (spec.ammo / 2).max(2);
                    self.player.held.ammo = (self.player.held.ammo + add).min(spec.ammo);
                    true
                }
                Supply::Stim => {
                    self.player.dash_cooldown = 0.0;
                    self.player.dash_ghost = self.player.dash_ghost.max(2.0);
                    true
                }
                _ => false,
            };
            if used {
                self.supplies.swap_remove(i);
                self.fx.floater(pos, kind.name(), kind.color());
                self.cue(Sfx::Pickup);
            } else {
                i += 1;
            }
        }
    }

    /// Opens any shut door that the player or an enemy has come up to.
    pub(super) fn update_doors(&mut self) {
        if self.map.doors.is_empty() {
            return;
        }
        let player = self.player.alive.then_some(self.player.pos);
        let mut opened = Vec::new();
        for &(x, y) in &self.map.doors {
            let c = Vec2::center_of((x, y));
            let near = player.is_some_and(|p| p.distance(c) < 1.5)
                || self.enemies.iter().any(|e| e.pos.distance(c) < 1.3);
            if near {
                opened.push((x, y, c));
            }
        }
        for (x, y, c) in opened {
            if self.map.open_door(x, y) {
                self.cue_at(Sfx::Door, c);
                self.fx.smoke(c, Vec2::new(0.0, 1.0), 2);
                self.alert_noise(c, 4.0);
            }
        }
        let map = &self.map;
        let shut: Vec<_> = map
            .doors
            .iter()
            .copied()
            .filter(|&(x, y)| map.tile(x, y) == Tile::Door)
            .collect();
        self.map.doors = shut;
    }

    /// Runs the traps for one world step.
    pub(super) fn update_traps(&mut self, wdt: f32) {
        self.map.trap_time += wdt;
        if self.player.alive && !self.perks.spike_walker() {
            let (tx, ty) = self.player.pos.tile();
            match self.map.tile(tx, ty) {
                Tile::Spikes if self.map.spike_state(tx, ty) == Spike::Up => {
                    if !self.player.invulnerable() {
                        self.cue(Sfx::Spikes);
                    }
                    self.hurt_player(1, Vec2::ZERO, "impaled on the floor");
                }
                Tile::Snare if !self.player.invulnerable() => {
                    self.map.set(tx, ty, Tile::Floor);
                    let pos = self.player.pos;
                    self.cue(Sfx::Snare);
                    self.fx.sparks(pos, Vec2::new(0.0, -1.0), 8);
                    self.fx.floater(pos, "SNARE", RUST);
                    self.alert_noise(pos, 16.0);
                    self.hurt_player(1, Vec2::ZERO, "a rusted snare");
                }
                _ => {}
            }
        }
        for i in 0..self.enemies.len() {
            let (pos, cycle_seen) = (self.enemies[i].pos, self.enemies[i].trap);
            if self.enemies[i].dead {
                continue;
            }
            let (tx, ty) = pos.tile();
            match self.map.tile(tx, ty) {
                Tile::Spikes if self.map.spike_state(tx, ty) == Spike::Up => {
                    let cycle = self.map.spike_cycle(tx, ty);
                    if cycle != cycle_seen {
                        self.enemies[i].trap = cycle;
                        self.cue_at(Sfx::Spikes, pos);
                        self.hurt_enemy(i, 3, Vec2::new(0.0, -1.0), 0.0, 0.5, How::Thrown);
                    }
                }
                Tile::Snare => {
                    self.map.set(tx, ty, Tile::Floor);
                    self.cue_at(Sfx::Snare, pos);
                    self.fx.floater(pos, "SNARED", BONE);
                    self.hurt_enemy(i, 2, Vec2::new(0.0, -1.0), 0.0, 2.5, How::Thrown);
                }
                _ => {}
            }
        }
    }
}
