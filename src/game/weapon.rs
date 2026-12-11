//! Weapons: what each one fires, how hard it hits and how it looks.

use crate::color::{BONE, EMBER, FROST, RUST, Rgb, STEEL};
use crate::sound::Sfx;

/// Every weapon in the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weapon {
    Fists,
    Cleaver,
    Pistol,
    Shotgun,
    Rifle,
    Lance,
}

/// Fixed numbers for one weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    pub glyph: char,
    pub color: Rgb,
    /// Rounds in a full weapon; zero for melee.
    pub ammo: u16,
    /// Seconds between attacks.
    pub cooldown: f32,
    pub damage: i32,
    pub pellets: u8,
    /// Random spread in radians either side of the aim.
    pub spread: f32,
    /// Bullet speed in tiles per second.
    pub speed: f32,
    /// Reach of a melee swing in tiles.
    pub reach: f32,
    pub knockback: f32,
    /// How far away enemies hear it, in tiles.
    pub noise: f32,
    pub sfx: Sfx,
}

impl Weapon {
    /// Weapons that can turn up on the floor or in an enemy's hands.
    pub const DROPS: [Self; 5] = [
        Self::Cleaver,
        Self::Pistol,
        Self::Shotgun,
        Self::Rifle,
        Self::Lance,
    ];

    /// The weapon's fixed numbers.
    pub const fn spec(self) -> Spec {
        match self {
            Self::Fists => Spec {
                name: "fists",
                glyph: '•',
                color: BONE,
                ammo: 0,
                cooldown: 0.3,
                damage: 1,
                pellets: 0,
                spread: 0.0,
                speed: 0.0,
                reach: 1.35,
                knockback: 9.0,
                noise: 3.0,
                sfx: Sfx::Swing,
            },
            Self::Cleaver => Spec {
                name: "cleaver",
                glyph: '/',
                color: STEEL,
                ammo: 0,
                cooldown: 0.36,
                damage: 3,
                pellets: 0,
                spread: 0.0,
                speed: 0.0,
                reach: 1.7,
                knockback: 6.0,
                noise: 3.0,
                sfx: Sfx::Swing,
            },
            Self::Pistol => Spec {
                name: "pistol",
                glyph: '¬',
                color: EMBER,
                ammo: 9,
                cooldown: 0.24,
                damage: 2,
                pellets: 1,
                spread: 0.03,
                speed: 34.0,
                reach: 0.0,
                knockback: 3.0,
                noise: 15.0,
                sfx: Sfx::Pistol,
            },
            Self::Shotgun => Spec {
                name: "shotgun",
                glyph: '=',
                color: RUST,
                ammo: 5,
                cooldown: 0.65,
                damage: 1,
                pellets: 7,
                spread: 0.3,
                speed: 27.0,
                reach: 0.0,
                knockback: 4.0,
                noise: 19.0,
                sfx: Sfx::Shotgun,
            },
            Self::Rifle => Spec {
                name: "rifle",
                glyph: '≡',
                color: EMBER,
                ammo: 22,
                cooldown: 0.1,
                damage: 1,
                pellets: 1,
                spread: 0.07,
                speed: 38.0,
                reach: 0.0,
                knockback: 2.0,
                noise: 17.0,
                sfx: Sfx::Rifle,
            },
            Self::Lance => Spec {
                name: "lance",
                glyph: '¦',
                color: FROST,
                ammo: 4,
                cooldown: 0.85,
                damage: 6,
                pellets: 0,
                spread: 0.0,
                speed: 0.0,
                reach: 0.0,
                knockback: 7.0,
                noise: 22.0,
                sfx: Sfx::Lance,
            },
        }
    }

    /// Whether it swings instead of shooting.
    pub const fn is_melee(self) -> bool {
        matches!(self, Self::Fists | Self::Cleaver)
    }
}

/// A weapon in hand, on the floor or in the air, with what is left in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub weapon: Weapon,
    pub ammo: u16,
}

impl Held {
    pub const FISTS: Self = Self {
        weapon: Weapon::Fists,
        ammo: 0,
    };

    /// A weapon with a full load.
    pub const fn full(weapon: Weapon) -> Self {
        Self {
            weapon,
            ammo: weapon.spec().ammo,
        }
    }

    /// Whether this is empty hands.
    pub const fn is_fists(self) -> bool {
        matches!(self.weapon, Weapon::Fists)
    }

    /// Whether an attack can be made with it right now.
    pub const fn ready(self) -> bool {
        self.weapon.is_melee() || self.ammo > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guns_have_ammo_and_melee_has_reach() {
        for weapon in Weapon::DROPS {
            let spec = weapon.spec();
            if weapon.is_melee() {
                assert!(spec.reach > 1.0);
            } else {
                assert!(spec.ammo > 0);
            }
        }
        assert!(Held::FISTS.ready());
        assert!(
            !Held {
                weapon: Weapon::Pistol,
                ammo: 0
            }
            .ready()
        );
    }
}
