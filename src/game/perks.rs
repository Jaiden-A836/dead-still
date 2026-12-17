//! Upgrades offered between floors. Each perk stacks up to a limit, and the
//! accessors here turn the stacks into the numbers the game uses.

use crate::color::{BLOOD, BONE, EMBER, FROST, RUST, Rgb, STEEL, VIOLET};
use crate::rng::Rng;

pub use super::rarity::Rarity;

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
    ThickSkin,
    Marathon,
    SecondWind,
    Adrenaline,
    LastStand,
    SpikeWalker,
    Muffled,
    DarkLuck,
    Berserker,
    Sharpshooter,
}

impl Perk {
    pub const ALL: [Self; 22] = [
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
        Self::ThickSkin,
        Self::Marathon,
        Self::SecondWind,
        Self::Adrenaline,
        Self::LastStand,
        Self::SpikeWalker,
        Self::Muffled,
        Self::DarkLuck,
        Self::Berserker,
        Self::Sharpshooter,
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
            Self::ThickSkin => "Thick Skin",
            Self::Marathon => "Marathon",
            Self::SecondWind => "Second Wind",
            Self::Adrenaline => "Adrenaline",
            Self::LastStand => "Last Stand",
            Self::SpikeWalker => "Spike Walker",
            Self::Muffled => "Muffled Steps",
            Self::DarkLuck => "Dark Luck",
            Self::Berserker => "Berserker",
            Self::Sharpshooter => "Sharpshooter",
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
            Self::ThickSkin => "6% chance to shrug off any hit",
            Self::Marathon => "move 5% faster",
            Self::SecondWind => "survive one killing blow each floor",
            Self::Adrenaline => "kills may refresh your dash",
            Self::LastStand => "at one heart, fire and swing faster",
            Self::SpikeWalker => "traps and snares ignore you",
            Self::Muffled => "gunfire and doors wake fewer of them",
            Self::DarkLuck => "better odds on rare finds",
            Self::Berserker => "melee hits harder, you run faster",
            Self::Sharpshooter => "fire faster, see a little farther",
        }
    }

    /// How many times it can be taken.
    pub const fn max_level(self) -> u8 {
        match self {
            Self::IronLungs | Self::LanternOil | Self::Bloodthirst => 3,
            Self::Ricochet | Self::Piercing | Self::SecondWind => 2,
            Self::SpikeWalker => 1,
            Self::Marathon
            | Self::Adrenaline
            | Self::LastStand
            | Self::Muffled
            | Self::DarkLuck
            | Self::Berserker
            | Self::Sharpshooter => 3,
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
            Self::DeadCalm | Self::DarkLuck => VIOLET,
            Self::ThickSkin | Self::SecondWind | Self::LastStand => BLOOD,
            Self::Marathon | Self::Adrenaline | Self::Berserker => RUST,
            Self::SpikeWalker | Self::Sharpshooter => STEEL,
            Self::Muffled => FROST,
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
            Self::ThickSkin => '▒',
            Self::Marathon => '≫',
            Self::SecondWind => '∞',
            Self::Adrenaline => '↑',
            Self::LastStand => '‼',
            Self::SpikeWalker => '▲',
            Self::Muffled => '~',
            Self::DarkLuck => '♦',
            Self::Berserker => '╪',
            Self::Sharpshooter => '+',
        }
    }

    const fn index(self) -> usize {
        self as usize
    }

    /// Stat changes each level of a bundle perk adds.
    const fn effects(self) -> &'static [(Stat, f32)] {
        match self {
            Self::ThickSkin => &[(Stat::Dodge, 0.06)],
            Self::Marathon => &[(Stat::Speed, 0.05)],
            Self::Berserker => &[(Stat::MeleeDmg, 1.0), (Stat::Speed, 0.03)],
            Self::Sharpshooter => &[(Stat::FireRate, 0.05), (Stat::Light, 0.5)],
            _ => &[],
        }
    }
}

/// Something an upgrade can change. A positive value always helps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Health,
    FireRate,
    Ammo,
    ThrowPower,
    Light,
    Vamp,
    Bounce,
    Pierce,
    Calm,
    Speed,
    MeleeDmg,
    MeleeReach,
    DashRate,
    Scavenge,
    Dodge,
}

impl Stat {
    const COUNT: usize = 15;
    const ALL: [Self; Self::COUNT] = [
        Self::Health,
        Self::FireRate,
        Self::Ammo,
        Self::ThrowPower,
        Self::Light,
        Self::Vamp,
        Self::Bounce,
        Self::Pierce,
        Self::Calm,
        Self::Speed,
        Self::MeleeDmg,
        Self::MeleeReach,
        Self::DashRate,
        Self::Scavenge,
        Self::Dodge,
    ];

    /// How much one tier of this stat is worth.
    const fn step(self) -> f32 {
        match self {
            Self::Health | Self::ThrowPower | Self::Bounce | Self::Pierce | Self::MeleeDmg => 1.0,
            Self::FireRate => 0.06,
            Self::Ammo => 0.15,
            Self::Light => 0.7,
            Self::Vamp | Self::Speed | Self::Scavenge | Self::Dodge => 0.04,
            Self::Calm => 0.08,
            Self::MeleeReach => 0.2,
            Self::DashRate => 0.07,
        }
    }

    /// The highest tier a single upgrade can give.
    const fn max_tier(self) -> u8 {
        match self {
            Self::Bounce | Self::Pierce => 1,
            Self::Health | Self::MeleeDmg | Self::ThrowPower => 2,
            _ => 3,
        }
    }

    /// Whether an upgrade can take it away as a price.
    const fn can_cost(self) -> bool {
        matches!(
            self,
            Self::FireRate
                | Self::Ammo
                | Self::Light
                | Self::Speed
                | Self::DashRate
                | Self::Scavenge
                | Self::Calm
        )
    }

    const fn adjectives(self) -> [&'static str; 3] {
        match self {
            Self::Health => ["Hearty", "Ironbound", "Thickened"],
            Self::FireRate => ["Quickened", "Frenzied", "Twitching"],
            Self::Ammo => ["Bulging", "Stuffed", "Laden"],
            Self::ThrowPower => ["Hurled", "Heavy", "Cast"],
            Self::Light => ["Burning", "Glowing", "Wakeful"],
            Self::Vamp => ["Thirsting", "Leeching", "Hungry"],
            Self::Bounce => ["Rebounding", "Skipping", "Glancing"],
            Self::Pierce => ["Piercing", "Boring", "Hollow"],
            Self::Calm => ["Hushed", "Still", "Frozen"],
            Self::Speed => ["Fleet", "Restless", "Fleeing"],
            Self::MeleeDmg => ["Savage", "Rending", "Cruel"],
            Self::MeleeReach => ["Long", "Lunging", "Reaching"],
            Self::DashRate => ["Slipping", "Darting", "Nimble"],
            Self::Scavenge => ["Greedy", "Grasping", "Scrounged"],
            Self::Dodge => ["Slippery", "Ghostly", "Evasive"],
        }
    }

    const fn icon(self) -> char {
        match self {
            Self::Health => '♥',
            Self::FireRate => '¤',
            Self::Ammo => '▮',
            Self::ThrowPower => '↯',
            Self::Light => '☼',
            Self::Vamp => '♠',
            Self::Bounce => '↺',
            Self::Pierce => '→',
            Self::Calm => '◊',
            Self::Speed => '»',
            Self::MeleeDmg => '/',
            Self::MeleeReach => '|',
            Self::DashRate => '≫',
            Self::Scavenge => '¬',
            Self::Dodge => '▒',
        }
    }

    /// A short description of a change of `v` to this stat.
    fn describe(self, v: f32) -> String {
        let pct = |what: &str| format!("{:+.0}% {what}", v * 100.0);
        match self {
            Self::Health => format!("{:+.0} max health", v),
            Self::FireRate => pct("attack speed"),
            Self::Ammo => pct("ammo in new guns"),
            Self::ThrowPower => format!("{:+.0} throw damage", v),
            Self::Light => format!("{v:+.1} light radius"),
            Self::Vamp => pct("kill heal chance"),
            Self::Bounce => format!("{:+.0} bullet bounce", v),
            Self::Pierce => format!("{:+.0} bullet pierce", v),
            Self::Calm => pct("stillness"),
            Self::Speed => pct("move speed"),
            Self::MeleeDmg => format!("{:+.0} melee damage", v),
            Self::MeleeReach => format!("{v:+.1} melee reach"),
            Self::DashRate => pct("dash recovery"),
            Self::Scavenge => pct("weapon drops"),
            Self::Dodge => pct("dodge chance"),
        }
    }
}

const fn nouns(rarity: Rarity) -> [&'static str; 6] {
    match rarity {
        Rarity::Common | Rarity::Uncommon => {
            ["Charm", "Tooth", "Rag", "Coin", "Splinter", "Thimble"]
        }
        Rarity::Rare => ["Sigil", "Relic", "Idol", "Locket", "Talisman", "Totem"],
        Rarity::Epic | Rarity::Legendary => ["Crown", "Heart", "Eye", "Oath", "Hymn", "Halo"],
        Rarity::Cursed => ["Bargain", "Debt", "Hex", "Pact", "Brand", "Toll"],
    }
}

/// An upgrade invented on the spot: a name and a few stat changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub name: String,
    pub rarity: Rarity,
    pub icon: char,
    pub effects: Vec<(Stat, f32)>,
}

impl Generated {
    /// Builds one at random. Deeper floors and luck make strong ones likelier.
    pub fn roll(rng: &mut Rng, depth: u32, luck: f32) -> Self {
        let rarity = Rarity::roll(rng, depth, luck);
        let (gains, low, high) = match rarity {
            Rarity::Common => (1, 1, 1),
            Rarity::Uncommon => (2, 1, 2),
            Rarity::Rare => (2, 2, 3),
            Rarity::Epic => (3, 2, 3),
            Rarity::Legendary => (4, 3, 3),
            Rarity::Cursed => (2, 2, 3),
        };
        let mut pool = Stat::ALL.to_vec();
        let mut effects = Vec::new();
        for _ in 0..gains {
            let stat = pool.swap_remove(rng.index(pool.len()));
            let tier = rng.range(low, high + 1) as u8;
            let tier = tier.min(stat.max_tier());
            effects.push((stat, stat.step() * f32::from(tier)));
        }
        if rarity == Rarity::Cursed {
            let costs: Vec<Stat> = pool.iter().copied().filter(|s| s.can_cost()).collect();
            if let Some(&stat) = rng.pick(&costs) {
                let tier = rng.range(1, 3) as u8;
                effects.push((stat, -stat.step() * f32::from(tier.min(stat.max_tier()))));
            }
        }
        let lead = effects[0].0;
        let adj = lead.adjectives()[rng.index(3)];
        let noun = nouns(rarity)[rng.index(6)];
        Self {
            name: format!("{adj} {noun}"),
            rarity,
            icon: lead.icon(),
            effects,
        }
    }

    /// The effects as one line.
    pub fn blurb(&self) -> String {
        let parts: Vec<String> = self
            .effects
            .iter()
            .map(|&(stat, v)| stat.describe(v))
            .collect();
        parts.join(", ")
    }
}

/// One card on the choice screen: a hand-made perk or a generated upgrade.
#[derive(Debug, Clone, PartialEq)]
pub enum Upgrade {
    Base(Perk),
    Gen(Generated),
}

impl Upgrade {
    /// Display name.
    pub fn name(&self) -> String {
        match self {
            Self::Base(p) => p.name().to_string(),
            Self::Gen(g) => g.name.clone(),
        }
    }

    /// What it does.
    pub fn blurb(&self) -> String {
        match self {
            Self::Base(p) => p.blurb().to_string(),
            Self::Gen(g) => g.blurb(),
        }
    }

    /// Card color.
    pub const fn color(&self) -> Rgb {
        match self {
            Self::Base(p) => p.color(),
            Self::Gen(g) => g.rarity.color(),
        }
    }

    /// Card glyph.
    pub const fn icon(&self) -> char {
        match self {
            Self::Base(p) => p.icon(),
            Self::Gen(g) => g.icon,
        }
    }

    /// The line under the name: level pips for a perk, rarity for the rest.
    pub fn tag(&self, perks: &Perks) -> String {
        match self {
            Self::Base(p) => (0..p.max_level())
                .map(|l| if l < perks.level(*p) { '■' } else { '□' })
                .collect(),
            Self::Gen(g) => format!("◆ {}", g.rarity.label()),
        }
    }
}

/// How many times each perk was taken, and what the generated upgrades added.
#[derive(Debug, Clone)]
pub struct Perks {
    levels: [u8; Perk::ALL.len()],
    bonus: [f32; Stat::COUNT],
    /// How many generated upgrades were taken.
    pub generated: u32,
}

impl Default for Perks {
    fn default() -> Self {
        Self {
            levels: [0; Perk::ALL.len()],
            bonus: [0.0; Stat::COUNT],
            generated: 0,
        }
    }
}

impl Perks {
    /// How many times `perk` was taken.
    pub fn level(&self, perk: Perk) -> u8 {
        self.levels[perk.index()]
    }

    /// Takes a perk once more, up to its limit.
    pub fn add(&mut self, perk: Perk) {
        let level = &mut self.levels[perk.index()];
        if *level < perk.max_level() {
            *level += 1;
            for &(stat, v) in perk.effects() {
                self.bonus[stat as usize] += v;
            }
        }
    }

    /// Takes whatever a card offered.
    pub fn take(&mut self, upgrade: &Upgrade) {
        match upgrade {
            Upgrade::Base(p) => self.add(*p),
            Upgrade::Gen(g) => {
                for &(stat, v) in &g.effects {
                    self.bonus[stat as usize] += v;
                }
                self.generated += 1;
            }
        }
    }

    /// `count` different cards: about one in ten is a hand-made perk that can
    /// still be taken, the rest are generated on the spot.
    pub fn offer(&self, rng: &mut Rng, count: usize, depth: u32) -> Vec<Upgrade> {
        let mut pool: Vec<Perk> = Perk::ALL
            .into_iter()
            .filter(|&p| self.level(p) < p.max_level())
            .collect();
        let luck = self.luck();
        let mut picked: Vec<Upgrade> = Vec::new();
        while picked.len() < count {
            if !pool.is_empty() && rng.chance(0.10) {
                picked.push(Upgrade::Base(pool.swap_remove(rng.index(pool.len()))));
                continue;
            }
            let mut card = Generated::roll(rng, depth, luck);
            for _ in 0..6 {
                if !picked
                    .iter()
                    .any(|u| matches!(u, Upgrade::Gen(g) if g.name == card.name))
                {
                    break;
                }
                card = Generated::roll(rng, depth, luck);
            }
            picked.push(Upgrade::Gen(card));
        }
        picked
    }

    fn f(&self, perk: Perk) -> f32 {
        f32::from(self.level(perk))
    }

    fn b(&self, stat: Stat) -> f32 {
        self.bonus[stat as usize]
    }

    /// Extra maximum health.
    pub fn max_hp_bonus(&self) -> i32 {
        i32::from(self.level(Perk::IronLungs)) + self.b(Stat::Health).round() as i32
    }

    /// Multiplier on attack cooldowns.
    pub fn cooldown_mult(&self) -> f32 {
        let base = 0.85_f32.powf(self.f(Perk::SteadyHands));
        base * (1.0 - self.b(Stat::FireRate)).clamp(0.35, 1.8)
    }

    /// Extra cooldown multiplier while on the last heart.
    pub fn low_hp_mult(&self, hp: i32) -> f32 {
        if hp <= 1 {
            0.8_f32.powf(self.f(Perk::LastStand))
        } else {
            1.0
        }
    }

    /// Multiplier on ammo in fresh guns.
    pub fn ammo_mult(&self) -> f32 {
        (1.0 + 0.4 * self.f(Perk::DeepPockets) + self.b(Stat::Ammo)).max(0.3)
    }

    /// Damage of a thrown weapon.
    pub fn throw_damage(&self) -> i32 {
        (3 + 2 * i32::from(self.level(Perk::HeavyArm)) + self.b(Stat::ThrowPower).round() as i32)
            .max(1)
    }

    /// Stun from a thrown weapon, in seconds.
    pub fn throw_stun(&self) -> f32 {
        1.4 + 0.5 * self.f(Perk::HeavyArm) + 0.1 * self.b(Stat::ThrowPower).max(0.0)
    }

    /// Lantern radius in tiles.
    pub fn light_radius(&self) -> f32 {
        (7.5 + 1.8 * self.f(Perk::LanternOil) + self.b(Stat::Light)).clamp(4.0, 20.0)
    }

    /// Chance a kill heals one heart.
    pub fn heal_chance(&self) -> f32 {
        (0.1 * self.f(Perk::Bloodthirst) + self.b(Stat::Vamp)).clamp(0.0, 0.6)
    }

    /// Wall bounces for player bullets.
    pub fn bounces(&self) -> u8 {
        (i32::from(self.level(Perk::Ricochet)) + self.b(Stat::Bounce).round() as i32).clamp(0, 6)
            as u8
    }

    /// Extra bodies a player bullet passes through.
    pub fn pierce(&self) -> u8 {
        (i32::from(self.level(Perk::Piercing)) + self.b(Stat::Pierce).round() as i32).clamp(0, 6)
            as u8
    }

    /// How fast the world runs while you stand still.
    pub fn idle_time(&self) -> f32 {
        0.05 * 0.75_f32.powf(self.f(Perk::DeadCalm)) * (1.0 - self.b(Stat::Calm)).clamp(0.3, 1.5)
    }

    /// Multiplier on walking speed.
    pub fn speed_mult(&self) -> f32 {
        (1.0 + 0.07 * self.f(Perk::DeadCalm) + self.b(Stat::Speed)).clamp(0.6, 1.8)
    }

    /// Extra melee damage.
    pub fn melee_damage(&self) -> i32 {
        i32::from(self.level(Perk::Butcher)) + self.b(Stat::MeleeDmg).round() as i32
    }

    /// Extra melee reach in tiles.
    pub fn melee_reach(&self) -> f32 {
        0.25 * self.f(Perk::Butcher) + self.b(Stat::MeleeReach)
    }

    /// Seconds between dashes.
    pub fn dash_cooldown(&self) -> f32 {
        1.1 * 0.78_f32.powf(self.f(Perk::Fleet)) * (1.0 - self.b(Stat::DashRate)).clamp(0.3, 1.6)
    }

    /// Chance an unarmed enemy drops a weapon.
    pub fn drop_chance(&self) -> f32 {
        (0.12 + 0.1 * self.f(Perk::Scavenger) + self.b(Stat::Scavenge)).clamp(0.0, 0.9)
    }

    /// Chance to shrug off a hit.
    pub fn dodge(&self) -> f32 {
        self.b(Stat::Dodge).clamp(0.0, 0.5)
    }

    /// Killing blows survived per floor.
    pub fn second_winds(&self) -> u8 {
        self.level(Perk::SecondWind)
    }

    /// Chance a kill refreshes the dash.
    pub fn adrenaline(&self) -> f32 {
        0.25 * self.f(Perk::Adrenaline)
    }

    /// Whether traps leave the player alone.
    pub fn spike_walker(&self) -> bool {
        self.level(Perk::SpikeWalker) > 0
    }

    /// Multiplier on how far noise carries.
    pub fn noise_mult(&self) -> f32 {
        0.8_f32.powf(self.f(Perk::Muffled))
    }

    /// Extra odds of rare generated upgrades.
    pub fn luck(&self) -> f32 {
        0.08 * self.f(Perk::DarkLuck)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_are_distinct_and_mostly_generated() {
        let perks = Perks::default();
        let mut rng = Rng::new(5);
        let (mut base, mut total) = (0, 0);
        for _ in 0..2000 {
            let offer = perks.offer(&mut rng, 3, 4);
            assert_eq!(offer.len(), 3);
            assert!(offer[0] != offer[1] && offer[1] != offer[2] && offer[0] != offer[2]);
            total += 3;
            base += offer
                .iter()
                .filter(|u| matches!(u, Upgrade::Base(_)))
                .count();
        }
        let share = base as f32 / total as f32;
        assert!((0.07..0.13).contains(&share), "base share {share}");
    }

    #[test]
    fn maxed_perks_are_never_offered_but_cards_remain() {
        let mut perks = Perks::default();
        for perk in Perk::ALL {
            for _ in 0..perk.max_level() + 1 {
                perks.add(perk);
            }
            assert_eq!(perks.level(perk), perk.max_level());
        }
        let offer = perks.offer(&mut Rng::new(1), 3, 1);
        assert_eq!(offer.len(), 3);
        assert!(offer.iter().all(|u| matches!(u, Upgrade::Gen(_))));
    }

    #[test]
    fn there_are_at_least_twenty_base_perks() {
        assert!(Perk::ALL.len() >= 20);
    }

    #[test]
    fn generated_upgrades_change_stats() {
        let mut rng = Rng::new(9);
        let mut perks = Perks::default();
        for _ in 0..300 {
            let g = Generated::roll(&mut rng, 8, 0.0);
            assert!(!g.effects.is_empty() && !g.name.is_empty() && !g.blurb().is_empty());
            assert!(g.name.chars().count() <= 20, "{}", g.name);
            perks.take(&Upgrade::Gen(g));
        }
        assert_eq!(perks.generated, 300);
        assert!(perks.light_radius() <= 20.0 && perks.cooldown_mult() >= 0.1);
        assert!(perks.dodge() <= 0.5 && perks.speed_mult() <= 1.8);
    }

    #[test]
    fn a_generated_gain_applies() {
        let mut perks = Perks::default();
        let before = perks.light_radius();
        perks.take(&Upgrade::Gen(Generated {
            name: "Test".into(),
            rarity: Rarity::Common,
            icon: '*',
            effects: vec![(Stat::Light, 1.4)],
        }));
        assert!(perks.light_radius() > before);
    }
}
