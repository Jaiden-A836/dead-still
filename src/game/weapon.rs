//! Weapons: a frame (what it is), a material, up to two traits and a rarity.
//! Frames are hand-made; everything else is rolled, so the pool of distinct
//! weapons runs to thousands.

use crate::color::{BONE, EMBER, FROST, RUST, Rgb, STEEL, rgb};
use crate::rng::Rng;
use crate::sound::Sfx;

use super::rarity::Rarity;

/// Every weapon frame in the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weapon {
    Fists,
    Cleaver,
    Knife,
    Bat,
    Axe,
    Hammer,
    Spear,
    Pistol,
    Revolver,
    Smg,
    Shotgun,
    Rifle,
    Lance,
}

/// Numbers for one weapon, after its material, traits and rarity apply.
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
    /// How narrow a melee arc is: the least dot product a target may have
    /// with the aim. Higher is narrower.
    pub arc: f32,
    /// Forward step the wielder takes when swinging.
    pub lunge: f32,
    /// Seconds a melee hit stuns.
    pub stun: f32,
}

const fn melee(
    name: &'static str,
    glyph: char,
    color: Rgb,
    (cooldown, damage, reach): (f32, i32, f32),
    (knockback, arc, lunge, stun): (f32, f32, f32, f32),
) -> Spec {
    Spec {
        name,
        glyph,
        color,
        ammo: 0,
        cooldown,
        damage,
        pellets: 0,
        spread: 0.0,
        speed: 0.0,
        reach,
        knockback,
        noise: 3.0,
        sfx: Sfx::Swing,
        arc,
        lunge,
        stun,
    }
}

#[allow(clippy::too_many_arguments)]
const fn gun(
    name: &'static str,
    glyph: char,
    color: Rgb,
    (ammo, cooldown, damage): (u16, f32, i32),
    (pellets, spread, speed): (u8, f32, f32),
    (knockback, noise, sfx): (f32, f32, Sfx),
) -> Spec {
    Spec {
        name,
        glyph,
        color,
        ammo,
        cooldown,
        damage,
        pellets,
        spread,
        speed,
        reach: 0.0,
        knockback,
        noise,
        sfx,
        arc: 0.0,
        lunge: 0.0,
        stun: 0.15,
    }
}

impl Weapon {
    /// Frames that can turn up on the floor or in an enemy's hands.
    pub const DROPS: [Self; 12] = [
        Self::Cleaver,
        Self::Knife,
        Self::Bat,
        Self::Axe,
        Self::Hammer,
        Self::Spear,
        Self::Pistol,
        Self::Revolver,
        Self::Smg,
        Self::Shotgun,
        Self::Rifle,
        Self::Lance,
    ];

    /// The frame's base numbers.
    pub const fn base(self) -> Spec {
        match self {
            Self::Fists => melee("fists", '•', BONE, (0.28, 1, 1.35), (8.0, 0.3, 6.0, 0.5)),
            Self::Cleaver => melee("cleaver", '/', STEEL, (0.36, 3, 1.7), (7.0, 0.3, 7.0, 0.35)),
            Self::Knife => melee("knife", '-', STEEL, (0.17, 2, 1.25), (3.0, 0.55, 5.0, 0.15)),
            Self::Bat => melee(
                "bat",
                '!',
                rgb(190, 150, 100),
                (0.42, 3, 1.65),
                (12.0, 0.3, 7.0, 0.7),
            ),
            Self::Axe => melee("axe", 'Γ', STEEL, (0.55, 4, 1.8), (8.0, 0.05, 8.0, 0.45)),
            Self::Hammer => melee("hammer", 'T', RUST, (0.85, 7, 1.6), (14.0, 0.1, 9.0, 1.1)),
            Self::Spear => melee("spear", '↑', STEEL, (0.5, 3, 2.6), (8.0, 0.8, 10.0, 0.3)),
            Self::Pistol => gun(
                "pistol",
                '¬',
                EMBER,
                (9, 0.24, 2),
                (1, 0.03, 34.0),
                (3.0, 15.0, Sfx::Pistol),
            ),
            Self::Revolver => gun(
                "revolver",
                'r',
                EMBER,
                (6, 0.4, 4),
                (1, 0.02, 38.0),
                (5.0, 18.0, Sfx::Pistol),
            ),
            Self::Smg => gun(
                "smg",
                '≈',
                EMBER,
                (30, 0.075, 1),
                (1, 0.12, 33.0),
                (1.5, 16.0, Sfx::Rifle),
            ),
            Self::Shotgun => gun(
                "shotgun",
                '=',
                RUST,
                (5, 0.65, 1),
                (7, 0.3, 27.0),
                (4.0, 19.0, Sfx::Shotgun),
            ),
            Self::Rifle => gun(
                "rifle",
                '≡',
                EMBER,
                (22, 0.1, 1),
                (1, 0.07, 38.0),
                (2.0, 17.0, Sfx::Rifle),
            ),
            Self::Lance => gun(
                "lance",
                '¦',
                FROST,
                (4, 0.85, 6),
                (0, 0.0, 0.0),
                (7.0, 22.0, Sfx::Lance),
            ),
        }
    }

    /// Whether it swings instead of shooting.
    pub const fn is_melee(self) -> bool {
        matches!(
            self,
            Self::Fists
                | Self::Cleaver
                | Self::Knife
                | Self::Bat
                | Self::Axe
                | Self::Hammer
                | Self::Spear
        )
    }
}

/// What a weapon is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Material {
    Rusted,
    Worn,
    Plain,
    Tempered,
    Bone,
    Silvered,
    Obsidian,
    Gilded,
}

impl Material {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Rusted => "Rusted",
            Self::Worn => "Worn",
            Self::Plain => "",
            Self::Tempered => "Tempered",
            Self::Bone => "Bone",
            Self::Silvered => "Silvered",
            Self::Obsidian => "Obsidian",
            Self::Gilded => "Gilded",
        }
    }

    const fn damage(self) -> f32 {
        match self {
            Self::Rusted => 0.8,
            Self::Worn => 0.92,
            Self::Plain | Self::Bone => 1.0,
            Self::Tempered => 1.15,
            Self::Silvered => 1.1,
            Self::Obsidian => 1.3,
            Self::Gilded => 1.2,
        }
    }

    const fn cooldown(self) -> f32 {
        match self {
            Self::Rusted => 1.1,
            Self::Worn | Self::Plain | Self::Gilded => 1.0,
            Self::Tempered => 0.97,
            Self::Bone => 0.85,
            Self::Silvered => 0.9,
            Self::Obsidian => 1.12,
        }
    }

    /// The tint it gives its weapon, if any.
    const fn tint(self) -> Option<Rgb> {
        match self {
            Self::Rusted => Some(RUST),
            Self::Worn => Some(rgb(140, 134, 126)),
            Self::Plain => None,
            Self::Tempered => Some(STEEL),
            Self::Bone => Some(BONE),
            Self::Silvered => Some(rgb(210, 220, 235)),
            Self::Obsidian => Some(rgb(120, 90, 170)),
            Self::Gilded => Some(rgb(235, 195, 80)),
        }
    }

    fn roll(rng: &mut Rng, rarity: Rarity) -> Self {
        let pool: &[Self] = match rarity {
            Rarity::Common => &[
                Self::Rusted,
                Self::Worn,
                Self::Plain,
                Self::Plain,
                Self::Bone,
            ],
            Rarity::Uncommon => &[Self::Worn, Self::Plain, Self::Bone, Self::Tempered],
            Rarity::Rare => &[Self::Plain, Self::Tempered, Self::Bone, Self::Silvered],
            Rarity::Epic => &[Self::Tempered, Self::Silvered, Self::Gilded, Self::Obsidian],
            Rarity::Legendary => &[Self::Silvered, Self::Gilded, Self::Obsidian],
            Rarity::Cursed => &[Self::Rusted, Self::Obsidian, Self::Bone],
        };
        *rng.pick(pool).unwrap_or(&Self::Plain)
    }
}

/// An extra a weapon can carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trait {
    None,
    Keen,
    Swift,
    Heavy,
    Jarring,
    Long,
    Hoarding,
    Piercing,
    Bouncing,
    Vicious,
    Leeching,
    Bleeding,
    Volatile,
}

impl Trait {
    const MELEE: [Self; 8] = [
        Self::Keen,
        Self::Swift,
        Self::Heavy,
        Self::Jarring,
        Self::Long,
        Self::Vicious,
        Self::Leeching,
        Self::Bleeding,
    ];
    const GUN: [Self; 11] = [
        Self::Keen,
        Self::Swift,
        Self::Heavy,
        Self::Jarring,
        Self::Long,
        Self::Hoarding,
        Self::Piercing,
        Self::Bouncing,
        Self::Vicious,
        Self::Leeching,
        Self::Bleeding,
    ];

    const fn adjective(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Keen => "Keen",
            Self::Swift => "Swift",
            Self::Heavy => "Heavy",
            Self::Jarring => "Jarring",
            Self::Long => "Long",
            Self::Hoarding => "Hoarding",
            Self::Piercing => "Piercing",
            Self::Bouncing => "Bouncing",
            Self::Vicious => "Vicious",
            Self::Leeching => "Leeching",
            Self::Bleeding => "Bleeding",
            Self::Volatile => "Volatile",
        }
    }
}

/// What a hit with a weapon does beyond its damage.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rider {
    /// Chance of double damage.
    pub crit: f32,
    /// Seconds of bleeding it inflicts.
    pub bleed: f32,
    /// Whether the hit bursts.
    pub boom: bool,
    /// Chance a hit heals the wielder.
    pub leech: f32,
    /// Extra stun, in seconds.
    pub stun: f32,
}

/// A weapon in hand, on the floor or in the air, with what is left in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub weapon: Weapon,
    pub ammo: u16,
    pub material: Material,
    pub traits: [Trait; 2],
    pub rarity: Rarity,
}

/// All of a weapon's modifiers folded into multipliers.
struct Mods {
    damage: f32,
    cooldown: f32,
    reach: f32,
    knock: f32,
    stun: f32,
    noise: f32,
    ammo: f32,
    spread: f32,
    rider: Rider,
    pierce: u8,
    bounce: u8,
}

impl Held {
    pub const FISTS: Self = Self {
        weapon: Weapon::Fists,
        ammo: 0,
        material: Material::Plain,
        traits: [Trait::None; 2],
        rarity: Rarity::Common,
    };

    /// A plain weapon with a full load.
    pub const fn full(weapon: Weapon) -> Self {
        Self {
            weapon,
            ammo: weapon.base().ammo,
            material: Material::Plain,
            traits: [Trait::None; 2],
            rarity: Rarity::Common,
        }
    }

    /// Rolls a weapon from scratch: frame, rarity, material and traits.
    pub fn roll(rng: &mut Rng, depth: u32, luck: f32) -> Self {
        let weapon = *rng.pick(&Weapon::DROPS).unwrap_or(&Weapon::Cleaver);
        let rarity = Rarity::roll(rng, depth, luck);
        Self::roll_frame(rng, weapon, rarity)
    }

    /// Rolls the material and traits of a given frame and rarity.
    pub fn roll_frame(rng: &mut Rng, weapon: Weapon, rarity: Rarity) -> Self {
        let count = match rarity {
            Rarity::Common => i32::from(rng.chance(0.2)),
            Rarity::Uncommon => 1,
            Rarity::Rare => 1 + i32::from(rng.chance(0.3)),
            Rarity::Epic | Rarity::Legendary => 2,
            Rarity::Cursed => 1,
        };
        let pool: &[Trait] = if weapon.is_melee() {
            &Trait::MELEE
        } else {
            &Trait::GUN
        };
        let mut traits = [Trait::None; 2];
        for slot in 0..count as usize {
            for _ in 0..6 {
                let t = if rarity >= Rarity::Epic && slot == 1 && rng.chance(0.25) {
                    Trait::Volatile
                } else {
                    *rng.pick(pool).unwrap_or(&Trait::Keen)
                };
                if !traits.contains(&t) {
                    traits[slot] = t;
                    break;
                }
            }
        }
        let mut held = Self {
            weapon,
            ammo: 0,
            material: Material::roll(rng, rarity),
            traits,
            rarity,
        };
        held.ammo = held.spec().ammo;
        held
    }

    /// Whether this is empty hands.
    pub const fn is_fists(self) -> bool {
        matches!(self.weapon, Weapon::Fists)
    }

    /// Whether an attack can be made with it right now.
    pub const fn ready(self) -> bool {
        self.weapon.is_melee() || self.ammo > 0
    }

    fn mods(self) -> Mods {
        let mut m = Mods {
            damage: self.material.damage() * (1.0 + (self.rarity.power() - 1.0) * 0.6),
            cooldown: self.material.cooldown(),
            reach: 0.0,
            knock: 1.0,
            stun: 0.0,
            noise: 1.0,
            ammo: 1.0,
            spread: 1.0,
            rider: Rider::default(),
            pierce: 0,
            bounce: 0,
        };
        if self.rarity == Rarity::Cursed {
            m.damage *= 1.15;
            m.noise *= 1.6;
            m.cooldown *= 1.15;
        }
        for t in self.traits {
            match t {
                Trait::None => {}
                Trait::Keen => m.damage *= 1.25,
                Trait::Swift => m.cooldown *= 0.78,
                Trait::Heavy => {
                    m.damage *= 1.35;
                    m.cooldown *= 1.25;
                    m.knock *= 1.4;
                    m.stun += 0.15;
                }
                Trait::Jarring => {
                    m.stun += 0.5;
                    m.knock *= 1.3;
                }
                Trait::Long => {
                    m.reach += 0.5;
                    m.spread *= 0.5;
                }
                Trait::Hoarding => m.ammo *= 1.6,
                Trait::Piercing => m.pierce += 1,
                Trait::Bouncing => m.bounce += 2,
                Trait::Vicious => m.rider.crit += 0.2,
                Trait::Leeching => m.rider.leech += 0.12,
                Trait::Bleeding => m.rider.bleed += 3.0,
                Trait::Volatile => m.rider.boom = true,
            }
        }
        m.rider.stun = m.stun;
        m
    }

    /// The weapon's real numbers.
    pub fn spec(self) -> Spec {
        let m = self.mods();
        let mut s = self.weapon.base();
        s.damage = (s.damage as f32 * m.damage).round().max(1.0) as i32;
        s.cooldown *= m.cooldown;
        s.reach = if s.reach > 0.0 {
            s.reach + m.reach
        } else {
            0.0
        };
        s.knockback *= m.knock;
        s.stun += m.stun;
        s.noise *= m.noise;
        s.spread *= m.spread;
        if s.ammo > 0 {
            s.ammo = ((f32::from(s.ammo) * m.ammo).round() as u16).max(1);
        }
        if let Some(tint) = self.material.tint() {
            s.color = tint;
        }
        s
    }

    /// Damage as a fraction, so small weapons still scale with their modifiers.
    pub fn damage_f(self) -> f32 {
        self.weapon.base().damage as f32 * self.mods().damage
    }

    /// Damage for one hit: the fractional part is rolled for.
    pub fn roll_damage(self, rng: &mut Rng, bonus: i32) -> i32 {
        let f = self.damage_f();
        let whole = f.floor();
        (whole as i32 + i32::from(rng.chance(f - whole)) + bonus).max(1)
    }

    /// What its hits do besides damage.
    pub fn rider(self) -> Rider {
        self.mods().rider
    }

    /// Extra bodies a bullet from it passes through.
    pub fn pierce(self) -> u8 {
        self.mods().pierce
    }

    /// Extra wall bounces for a bullet from it.
    pub fn bounce(self) -> u8 {
        self.mods().bounce
    }

    /// The full name: traits, material, frame.
    pub fn name(self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        for t in self.traits.iter().rev() {
            if *t != Trait::None {
                parts.push(t.adjective());
            }
        }
        if !self.material.prefix().is_empty() {
            parts.push(self.material.prefix());
        }
        parts.push(self.weapon.base().name);
        let mut name = parts.join(" ");
        if self.rarity == Rarity::Cursed {
            name = format!("Cursed {name}");
        }
        name
    }

    /// Color of the name on screen.
    pub fn name_color(self) -> Rgb {
        self.rarity.color()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guns_have_ammo_and_melee_has_reach() {
        for weapon in Weapon::DROPS {
            let spec = weapon.base();
            if weapon.is_melee() {
                assert!(spec.reach > 1.0, "{}", spec.name);
            } else {
                assert!(spec.ammo > 0);
            }
        }
        assert!(Held::FISTS.ready());
        assert!(
            !Held {
                ammo: 0,
                ..Held::full(Weapon::Pistol)
            }
            .ready()
        );
    }

    #[test]
    fn rolled_weapons_are_valid_and_varied() {
        let mut rng = Rng::new(7);
        let mut names = std::collections::HashSet::new();
        for _ in 0..3000 {
            let h = Held::roll(&mut rng, 8, 0.0);
            let s = h.spec();
            assert!(s.damage >= 1 && s.cooldown > 0.03);
            assert!(h.weapon.is_melee() == (s.ammo == 0));
            assert_eq!(h.ammo, s.ammo);
            assert!(h.traits[0] != h.traits[1] || h.traits[0] == Trait::None);
            names.insert(h.name());
        }
        assert!(names.len() > 300, "{}", names.len());
    }

    #[test]
    fn rarity_makes_weapons_stronger() {
        let mut rng = Rng::new(2);
        let mut mean = |rarity| {
            let mut sum = 0.0;
            for _ in 0..400 {
                sum += Held::roll_frame(&mut rng, Weapon::Axe, rarity).damage_f();
            }
            sum / 400.0
        };
        assert!(mean(Rarity::Legendary) > mean(Rarity::Common));
    }
}
