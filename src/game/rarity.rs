//! One rarity scale shared by enemies, floors, weapons and upgrades.

use crate::color::{BLOOD, BONE, EMBER, FROST, Rgb, VIOLET, rgb};
use crate::rng::Rng;

/// How special something is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Cursed,
}

impl Rarity {
    /// Rolls a rarity. Deeper floors and luck push it up; one roll in ten
    /// (a little more on deep floors) comes up cursed.
    pub fn roll(rng: &mut Rng, depth: u32, luck: f32) -> Self {
        let boost = (depth as f32 * 0.012).min(0.15) + luck.min(0.2);
        if rng.chance((0.04 + depth as f32 * 0.002).min(0.08)) {
            return Self::Cursed;
        }
        let r = rng.f32() - boost;
        if r < 0.012 {
            Self::Legendary
        } else if r < 0.045 {
            Self::Epic
        } else if r < 0.22 {
            Self::Rare
        } else if r < 0.52 {
            Self::Uncommon
        } else {
            Self::Common
        }
    }

    /// Label on cards and tags.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Common => "COMMON",
            Self::Uncommon => "UNCOMMON",
            Self::Rare => "RARE",
            Self::Epic => "EPIC",
            Self::Legendary => "LEGENDARY",
            Self::Cursed => "CURSED",
        }
    }

    /// Color for names and markers.
    pub const fn color(self) -> Rgb {
        match self {
            Self::Common => BONE,
            Self::Uncommon => rgb(120, 210, 130),
            Self::Rare => FROST,
            Self::Epic => VIOLET,
            Self::Legendary => EMBER,
            Self::Cursed => BLOOD,
        }
    }

    /// How strong things of this rarity are, as a multiplier.
    pub const fn power(self) -> f32 {
        match self {
            Self::Common => 1.0,
            Self::Uncommon => 1.12,
            Self::Rare => 1.3,
            Self::Epic => 1.6,
            Self::Legendary => 2.1,
            Self::Cursed => 1.5,
        }
    }

    /// Steps above common, used to count how many extras something gets.
    pub const fn tier(self) -> u32 {
        match self {
            Self::Common => 0,
            Self::Uncommon => 1,
            Self::Rare => 2,
            Self::Epic => 3,
            Self::Legendary => 4,
            Self::Cursed => 3,
        }
    }

    /// A word for a floor of this rarity; empty for common.
    pub const fn floor_word(self) -> &'static str {
        match self {
            Self::Common => "",
            Self::Uncommon => "restless",
            Self::Rare => "bloodied",
            Self::Epic => "haunted",
            Self::Legendary => "nightmare",
            Self::Cursed => "forsaken",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_is_most_common_and_depth_helps() {
        let count = |depth| {
            let mut rng = Rng::new(3);
            let mut rare = 0;
            for _ in 0..5000 {
                if Rarity::roll(&mut rng, depth, 0.0) >= Rarity::Rare {
                    rare += 1;
                }
            }
            rare
        };
        let mut rng = Rng::new(1);
        let commons = (0..2000)
            .filter(|_| Rarity::roll(&mut rng, 1, 0.0) == Rarity::Common)
            .count();
        assert!(commons > 800);
        assert!(count(14) > count(1));
    }

    #[test]
    fn power_rises_with_tier() {
        assert!(Rarity::Legendary.power() > Rarity::Epic.power());
        assert!(Rarity::Epic.power() > Rarity::Common.power());
    }
}
