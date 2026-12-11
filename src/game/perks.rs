//! Upgrades offered between floors. Each perk stacks up to a limit, and the
//! accessors here turn the stacks into the numbers the game uses.

use crate::color::{BLOOD, BONE, EMBER, FROST, RUST, Rgb, STEEL, VIOLET};
use crate::rng::Rng;

/// An upgrade taken between floors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Perk {
    IronLungs,
    SteadyHands,
    DeepPockets,
    HeavyArm,
    LanternOil,
    Bloodthirst,
    Ricochet,
    Piercing,
    DeadCalm,
    Butcher,
    Fleet,
    Scavenger,
}

impl Perk {
    pub const ALL: [Self; 12] = [
        Self::IronLungs,
        Self::SteadyHands,
        Self::DeepPockets,
        Self::HeavyArm,
        Self::LanternOil,
        Self::Bloodthirst,
        Self::Ricochet,
        Self::Piercing,
        Self::DeadCalm,
        Self::Butcher,
        Self::Fleet,
        Self::Scavenger,
    ];

    /// Display name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::IronLungs => "Iron Lungs",
            Self::SteadyHands => "Steady Hands",
            Self::DeepPockets => "Deep Pockets",
            Self::HeavyArm => "Heavy Arm",
            Self::LanternOil => "Lantern Oil",
            Self::Bloodthirst => "Bloodthirst",
            Self::Ricochet => "Ricochet",
            Self::Piercing => "Bone Piercer",
            Self::DeadCalm => "Dead Calm",
            Self::Butcher => "Butcher",
            Self::Fleet => "Fleet Foot",
            Self::Scavenger => "Scavenger",
        }
    }

    /// One line on what it does.
    pub const fn blurb(self) -> &'static str {
        match self {
            Self::IronLungs => "+1 max health, healed in full",
            Self::SteadyHands => "fire and swing 15% faster",
            Self::DeepPockets => "+40% ammo in every gun you grab",
            Self::HeavyArm => "thrown weapons hit harder, stun longer",
            Self::LanternOil => "your lantern burns wider",
            Self::Bloodthirst => "kills may heal you",
            Self::Ricochet => "your bullets bounce off walls",
            Self::Piercing => "your bullets pass through one more body",
            Self::DeadCalm => "time sleeps deeper; you move faster",
            Self::Butcher => "melee hits harder and reaches further",
            Self::Fleet => "dash recovers faster",
            Self::Scavenger => "the dead drop weapons more often",
        }
    }

    /// How many times it can be taken.
    pub const fn max_level(self) -> u8 {
        match self {
            Self::IronLungs | Self::LanternOil | Self::Bloodthirst => 3,
            Self::Ricochet | Self::Piercing => 2,
            _ => 4,
        }
    }

    /// Color on the perk card.
    pub const fn color(self) -> Rgb {
        match self {
            Self::IronLungs | Self::Bloodthirst => BLOOD,
            Self::SteadyHands | Self::Butcher => STEEL,
            Self::DeepPockets | Self::Scavenger => RUST,
            Self::HeavyArm | Self::Fleet => BONE,
            Self::LanternOil | Self::Ricochet => EMBER,
            Self::Piercing => FROST,
            Self::DeadCalm => VIOLET,
        }
    }

    /// Glyph on the perk card.
    pub const fn icon(self) -> char {
        match self {
            Self::IronLungs => '♥',
            Self::SteadyHands => '¤',
            Self::DeepPockets => '▮',
            Self::HeavyArm => '↯',
            Self::LanternOil => '☼',
            Self::Bloodthirst => '♠',
            Self::Ricochet => '↺',
            Self::Piercing => '→',
            Self::DeadCalm => '◊',
            Self::Butcher => '/',
            Self::Fleet => '»',
            Self::Scavenger => '¬',
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// How many times each perk was taken.
#[derive(Debug, Clone, Default)]
pub struct Perks {
    levels: [u8; Perk::ALL.len()],
}

impl Perks {
    /// How many times `perk` was taken.
    pub fn level(&self, perk: Perk) -> u8 {
        self.levels[perk.index()]
    }

    /// Takes a perk once more, up to its limit.
    pub fn add(&mut self, perk: Perk) {
        let level = &mut self.levels[perk.index()];
        *level = (*level + 1).min(perk.max_level());
    }

    /// Up to `count` different perks that can still be taken.
    pub fn offer(&self, rng: &mut Rng, count: usize) -> Vec<Perk> {
        let mut pool: Vec<Perk> = Perk::ALL
            .into_iter()
            .filter(|&p| self.level(p) < p.max_level())
            .collect();
        let mut picked = Vec::new();
        while picked.len() < count && !pool.is_empty() {
            picked.push(pool.swap_remove(rng.index(pool.len())));
        }
        picked
    }

    fn f(&self, perk: Perk) -> f32 {
        f32::from(self.level(perk))
    }

    /// Extra maximum health.
    pub fn max_hp_bonus(&self) -> i32 {
        i32::from(self.level(Perk::IronLungs))
    }

    /// Multiplier on attack cooldowns.
    pub fn cooldown_mult(&self) -> f32 {
        0.85_f32.powf(self.f(Perk::SteadyHands))
    }

    /// Multiplier on ammo in fresh guns.
    pub fn ammo_mult(&self) -> f32 {
        1.0 + 0.4 * self.f(Perk::DeepPockets)
    }

    /// Damage of a thrown weapon.
    pub fn throw_damage(&self) -> i32 {
        3 + 2 * i32::from(self.level(Perk::HeavyArm))
    }

    /// Stun from a thrown weapon, in seconds.
    pub fn throw_stun(&self) -> f32 {
        1.4 + 0.5 * self.f(Perk::HeavyArm)
    }

    /// Lantern radius in tiles.
    pub fn light_radius(&self) -> f32 {
        7.5 + 1.8 * self.f(Perk::LanternOil)
    }

    /// Chance a kill heals one heart.
    pub fn heal_chance(&self) -> f32 {
        0.1 * self.f(Perk::Bloodthirst)
    }

    /// Wall bounces for player bullets.
    pub fn bounces(&self) -> u8 {
        self.level(Perk::Ricochet)
    }

    /// Extra bodies a player bullet passes through.
    pub fn pierce(&self) -> u8 {
        self.level(Perk::Piercing)
    }

    /// How fast the world runs while you stand still.
    pub fn idle_time(&self) -> f32 {
        0.05 * 0.75_f32.powf(self.f(Perk::DeadCalm))
    }

    pub fn speed_mult(&self) -> f32 {
        1.0 + 0.07 * self.f(Perk::DeadCalm)
    }

    /// Extra melee damage.
    pub fn melee_damage(&self) -> i32 {
        i32::from(self.level(Perk::Butcher))
    }

    /// Extra melee reach in tiles.
    pub fn melee_reach(&self) -> f32 {
        0.25 * self.f(Perk::Butcher)
    }

    /// Seconds between dashes.
    pub fn dash_cooldown(&self) -> f32 {
        1.1 * 0.78_f32.powf(self.f(Perk::Fleet))
    }

    /// Chance an unarmed enemy drops a weapon.
    pub fn drop_chance(&self) -> f32 {
        0.12 + 0.1 * self.f(Perk::Scavenger)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_are_distinct_and_skip_maxed() {
        let mut perks = Perks::default();
        for _ in 0..5 {
            perks.add(Perk::Ricochet);
        }
        assert_eq!(perks.level(Perk::Ricochet), Perk::Ricochet.max_level());
        let mut rng = Rng::new(5);
        for _ in 0..200 {
            let offer = perks.offer(&mut rng, 3);
            assert_eq!(offer.len(), 3);
            assert!(!offer.contains(&Perk::Ricochet));
            assert!(offer[0] != offer[1] && offer[1] != offer[2] && offer[0] != offer[2]);
        }
    }

    #[test]
    fn every_perk_maxed_offers_nothing() {
        let mut perks = Perks::default();
        for perk in Perk::ALL {
            for _ in 0..perk.max_level() {
                perks.add(perk);
            }
        }
        assert!(perks.offer(&mut Rng::new(1), 3).is_empty());
    }
}
