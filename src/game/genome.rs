//! What an enemy is made of. A few hand-made presets exist (the old cast and
//! the Warden); most enemies are generated from a body, a way of moving, an
//! attack, traits and a rarity, so no two floors share a cast.

use crate::color::{BILE, RUST, Rgb, SICK, VIOLET, rgb};
use crate::rng::Rng;

use super::actors::Kind;
use super::rarity::Rarity;
use super::weapon::{Held, Weapon};

/// How an enemy closes the distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mover {
    /// Straight down the flow field at the player.
    Chase,
    /// Chases in a jittering zigzag.
    Jitter,
    /// Holds a range and strafes.
    Keep,
    /// The Warden's slow advance.
    Boss,
}

/// What an enemy does when it is ready to hurt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attack {
    Claw,
    Shoot,
    Spit,
    Lunge,
    Charge,
    /// A ring of bone bolts.
    Burst,
    Boss,
}

/// An enemy quirk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quirk {
    Thick,
    Swift,
    Berserk,
    Regrowing,
    Volatile,
    Brood,
    Cloaked,
    Hungry,
}

impl Quirk {
    const ALL: [Self; 8] = [
        Self::Thick,
        Self::Swift,
        Self::Berserk,
        Self::Regrowing,
        Self::Volatile,
        Self::Brood,
        Self::Cloaked,
        Self::Hungry,
    ];

    const fn adjective(self) -> &'static str {
        match self {
            Self::Thick => "Bloated",
            Self::Swift => "Rabid",
            Self::Berserk => "Frenzied",
            Self::Regrowing => "Mending",
            Self::Volatile => "Swollen",
            Self::Brood => "Brooding",
            Self::Cloaked => "Veiled",
            Self::Hungry => "Ravenous",
        }
    }

    const fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// Everything about an enemy that does not change while it lives.
#[derive(Debug, Clone)]
pub struct Genome {
    pub name: String,
    pub glyph: char,
    pub color: Rgb,
    pub hp: i32,
    pub speed: f32,
    pub radius: f32,
    pub sight: f32,
    pub score: u64,
    /// Spawn budget cost.
    pub cost: f32,
    pub mover: Mover,
    pub attack: Attack,
    quirks: u16,
    pub rarity: Rarity,
    /// Damage of its melee strikes.
    pub damage: i32,
    pub reach: f32,
    /// Seconds a strike winds up.
    pub windup: f32,
    pub boss: bool,
    /// How many spawn together.
    pub pack: u8,
    /// What it carries.
    pub held: Held,
    /// Finishes "killed by ..." on the death screen.
    pub cause: String,
    /// Whether it was hand-made rather than generated.
    pub preset: bool,
    base: String,
}

const GLYPHS: [[char; 4]; 4] = [
    ['c', 'm', 'r', 'v'],
    ['h', 'k', 'n', 'a'],
    ['Z', 'g', 'o', 'd'],
    ['B', 'O', 'G', 'U'],
];

const SIZE_ADJ: [&str; 8] = [
    "Gaunt", "Pale", "Wet", "Hollow", "Bent", "Grey", "Scarred", "Starved",
];

const fn nouns(attack: Attack) -> [&'static str; 6] {
    match attack {
        Attack::Claw => ["Ghoul", "Rotter", "Gnasher", "Biter", "Lurker", "Husk"],
        Attack::Shoot => [
            "Gunner", "Sentry", "Marksman", "Shooter", "Deadeye", "Hunter",
        ],
        Attack::Spit => [
            "Spewer", "Retcher", "Drooler", "Sprayer", "Boiler", "Weeper",
        ],
        Attack::Lunge => [
            "Leaper", "Creeper", "Pouncer", "Slinker", "Shade", "Skulker",
        ],
        Attack::Charge => ["Bull", "Rammer", "Hulk", "Trampler", "Mauler", "Ogre"],
        Attack::Burst | Attack::Boss => [
            "Howler", "Screamer", "Chanter", "Keener", "Wailer", "Cantor",
        ],
    }
}

const fn verb(attack: Attack) -> &'static str {
    match attack {
        Attack::Claw => "torn apart by",
        Attack::Shoot => "shot down by",
        Attack::Spit => "dissolved by",
        Attack::Lunge => "taken by",
        Attack::Charge => "flattened by",
        Attack::Burst => "cut down by",
        Attack::Boss => "judged by",
    }
}

impl Genome {
    /// Whether it has a quirk.
    pub const fn has(&self, q: Quirk) -> bool {
        self.quirks & q.bit() != 0
    }

    /// How many quirks it has.
    #[cfg(test)]
    pub const fn quirk_count(&self) -> u32 {
        self.quirks.count_ones()
    }

    /// The hand-made enemies.
    pub fn preset(kind: Kind) -> Self {
        let s = kind.spec();
        let (mover, attack, damage, reach, windup, quirks) = match kind {
            Kind::Crawler => (Mover::Jitter, Attack::Claw, 1, 1.0, 0.22, 0),
            Kind::Hollow => (Mover::Keep, Attack::Shoot, 1, 1.1, 0.55, 0),
            Kind::Shambler => (Mover::Chase, Attack::Claw, 1, 1.4, 0.5, 0),
            Kind::Wretch => (Mover::Keep, Attack::Spit, 1, 1.0, 0.6, 0),
            Kind::Stalker => (
                Mover::Chase,
                Attack::Lunge,
                1,
                1.5,
                0.35,
                Quirk::Cloaked.bit(),
            ),
            Kind::Brute => (Mover::Chase, Attack::Charge, 2, 1.5, 0.8, 0),
            Kind::Warden => (Mover::Boss, Attack::Boss, 1, 1.5, 0.8, 0),
        };
        let name = kind.name().to_string();
        Self {
            base: name.clone(),
            name,
            glyph: s.glyph,
            color: s.color,
            hp: s.hp,
            speed: s.speed,
            radius: s.radius,
            sight: s.sight,
            score: s.score,
            cost: s.cost,
            mover,
            attack,
            quirks,
            rarity: Rarity::Common,
            damage,
            reach,
            windup,
            boss: kind == Kind::Warden,
            pack: if kind == Kind::Crawler { 3 } else { 1 },
            held: Held::FISTS,
            cause: s.cause.to_string(),
            preset: true,
        }
    }

    /// A random enemy: about a quarter are presets, the rest are generated,
    /// and either may come out rare.
    pub fn random(rng: &mut Rng, depth: u32, luck: f32) -> Self {
        let presets: Vec<Kind> = Kind::SPAWNABLE
            .into_iter()
            .filter(|k| k.spec().min_depth <= depth)
            .collect();
        let rarity = Rarity::roll(rng, depth, luck);
        let mut g = match rng.pick(&presets) {
            Some(&kind) if rng.chance(0.25) => Self::preset(kind),
            _ => Self::generate(rng, depth),
        };
        if g.attack == Attack::Shoot {
            let frames = [
                Weapon::Pistol,
                Weapon::Pistol,
                Weapon::Revolver,
                Weapon::Smg,
                Weapon::Shotgun,
                Weapon::Rifle,
            ];
            let frame = *rng.pick(&frames).unwrap_or(&Weapon::Pistol);
            g.held = Held::roll_frame(rng, frame, rarity.min(Rarity::Epic));
        } else if g.attack == Attack::Claw && g.radius > 0.3 && rng.chance(0.3) {
            let frames = [
                Weapon::Cleaver,
                Weapon::Knife,
                Weapon::Bat,
                Weapon::Axe,
                Weapon::Spear,
            ];
            let frame = *rng.pick(&frames).unwrap_or(&Weapon::Cleaver);
            g.held = Held::roll_frame(rng, frame, rarity.min(Rarity::Epic));
        }
        g.elevate(rng, rarity);
        g
    }

    /// Builds a body, a way of moving and an attack from nothing.
    pub fn generate(rng: &mut Rng, depth: u32) -> Self {
        let max_size = (0.3 + depth as f32 * 0.07).min(1.0);
        let size = rng.f32().powf(1.3) * max_size;
        let mut options: Vec<(Attack, u32)> = vec![(Attack::Claw, 5)];
        if depth >= 1 && size < 0.7 {
            options.push((Attack::Shoot, 2));
        }
        if depth >= 3 {
            options.push((Attack::Spit, 2));
        }
        if depth >= 3 && size < 0.6 {
            options.push((Attack::Lunge, 2));
        }
        if depth >= 5 && size > 0.5 {
            options.push((Attack::Charge, 3));
        }
        if depth >= 4 {
            options.push((Attack::Burst, 1));
        }
        let total: u32 = options.iter().map(|o| o.1).sum();
        let mut roll = rng.range(0, total as i32) as u32;
        let mut attack = Attack::Claw;
        for (a, w) in &options {
            if roll < *w {
                attack = *a;
                break;
            }
            roll -= w;
        }
        let mover = match attack {
            Attack::Claw if size < 0.25 && rng.chance(0.6) => Mover::Jitter,
            Attack::Shoot | Attack::Spit | Attack::Burst => Mover::Keep,
            _ => Mover::Chase,
        };
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let hp = (lerp(1.0, 12.0, size) + rng.range_f32(-0.4, 0.8))
            .round()
            .max(1.0) as i32;
        let mut speed = lerp(5.2, 2.0, size);
        speed *= match attack {
            Attack::Charge => 0.85,
            Attack::Shoot | Attack::Spit | Attack::Burst => 0.75,
            _ => 1.0,
        };
        let radius = lerp(0.26, 0.46, size);
        let class = match size {
            s if s < 0.2 => 0,
            s if s < 0.45 => 1,
            s if s < 0.7 => 2,
            _ => 3,
        };
        let palette: [Rgb; 10] = [
            rgb(200, 40, 36),
            rgb(220, 120, 110),
            SICK,
            BILE,
            VIOLET,
            RUST,
            rgb(60, 160, 170),
            rgb(190, 90, 160),
            rgb(210, 190, 70),
            rgb(120, 150, 220),
        ];
        let color = *rng.pick(&palette).unwrap_or(&SICK);
        let (damage, reach, windup, attack_cost) = match attack {
            Attack::Claw => (
                1 + i32::from(size > 0.6),
                1.0 + size * 0.5,
                0.22 + size * 0.35,
                0.3,
            ),
            Attack::Shoot => (1, 1.1, 0.55, 0.9),
            Attack::Spit => (1, 1.0, 0.6, 0.9),
            Attack::Lunge => (1, 1.5, 0.35, 1.0),
            Attack::Charge => (2, 1.5, 0.8, 1.2),
            Attack::Burst | Attack::Boss => (1, 1.0, 0.7, 1.2),
        };
        let base = nouns(attack)[rng.index(6)].to_string();
        let size_adj = SIZE_ADJ[rng.index(SIZE_ADJ.len())];
        let pack = if attack == Attack::Claw && size < 0.18 {
            3
        } else {
            1
        };
        let mut g = Self {
            name: format!("{size_adj} {base}"),
            base,
            glyph: GLYPHS[class][rng.index(4)],
            color,
            hp,
            speed,
            radius,
            sight: match attack {
                Attack::Shoot | Attack::Lunge => 14.0,
                Attack::Spit => 13.0,
                _ => 11.0,
            },
            score: 0,
            cost: 0.0,
            mover,
            attack,
            quirks: 0,
            rarity: Rarity::Common,
            damage,
            reach,
            windup,
            boss: false,
            pack,
            held: Held::FISTS,
            cause: String::new(),
            preset: false,
        };
        g.score = (10.0 + hp as f32 * 4.0 + speed * 3.0) as u64;
        g.cost = 0.25 + hp as f32 * 0.18 + speed * 0.1 + attack_cost;
        g.finish_cause();
        g
    }

    /// Makes it rarer: more health and speed, quirks, a better name and color.
    pub fn elevate(&mut self, rng: &mut Rng, rarity: Rarity) {
        self.rarity = rarity;
        if self.boss {
            return;
        }
        let power = rarity.power();
        self.hp = ((self.hp as f32) * power).round().max(1.0) as i32;
        self.speed *= 1.0 + (power - 1.0) * 0.15;
        self.score = (self.score as f32 * power) as u64;
        self.cost *= power.powf(0.7);
        let wanted = match rarity {
            Rarity::Common => i32::from(rng.chance(0.15)),
            Rarity::Uncommon => 1,
            Rarity::Rare => 1 + i32::from(rng.chance(0.4)),
            Rarity::Epic | Rarity::Cursed => 2,
            Rarity::Legendary => 3,
        };
        for _ in 0..wanted {
            for _ in 0..8 {
                let q = Quirk::ALL[rng.index(Quirk::ALL.len())];
                if self.has(q) || !self.allows(q) {
                    continue;
                }
                self.quirks |= q.bit();
                self.cost += 0.35;
                match q {
                    Quirk::Thick => {
                        self.hp = (self.hp as f32 * 1.5).round() as i32;
                        self.radius += 0.03;
                    }
                    Quirk::Swift => self.speed *= 1.3,
                    _ => {}
                }
                self.score += 12;
                break;
            }
        }
        if rarity != Rarity::Common {
            self.color = self
                .color
                .lerp(rarity.color(), 0.12 * rarity.tier().min(3) as f32);
        }
        self.rename(rng);
        self.finish_cause();
    }

    fn allows(&self, q: Quirk) -> bool {
        match q {
            Quirk::Cloaked => {
                matches!(self.attack, Attack::Claw | Attack::Lunge) && self.radius < 0.36
            }
            Quirk::Brood | Quirk::Regrowing => self.radius > 0.28,
            Quirk::Hungry => matches!(self.attack, Attack::Claw | Attack::Charge | Attack::Lunge),
            _ => true,
        }
    }

    fn rename(&mut self, rng: &mut Rng) {
        let lead = Quirk::ALL.iter().find(|q| self.has(**q));
        let adjective = match lead {
            Some(q) => q.adjective(),
            None if self.rarity >= Rarity::Uncommon => match self.rarity {
                Rarity::Uncommon => "Hardened",
                Rarity::Rare => "Savage",
                Rarity::Epic => "Dread",
                Rarity::Legendary => "Nightmare",
                _ => "Cursed",
            },
            None if self.preset => "",
            None => SIZE_ADJ[rng.index(SIZE_ADJ.len())],
        };
        self.name = if adjective.is_empty() {
            self.base.clone()
        } else {
            format!("{adjective} {}", self.base)
        };
    }

    /// Writes the death-screen line, unless a preset already has one.
    fn finish_cause(&mut self) {
        if self.preset {
            return;
        }
        let name = self.name.to_lowercase();
        let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an"
        } else {
            "a"
        };
        self.cause = format!("{} {article} {name}", verb(self.attack));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_enemies_are_generated_and_all_are_sane() {
        let mut rng = Rng::new(11);
        let (mut presets, mut names) = (0, std::collections::HashSet::new());
        for i in 0..4000 {
            let g = Genome::random(&mut rng, 1 + i % 15, 0.0);
            assert!(g.hp >= 1 && g.speed > 0.5 && g.radius > 0.2 && g.cost > 0.0);
            assert!(!g.name.is_empty() && !g.cause.is_empty());
            if g.preset {
                presets += 1;
            }
            names.insert(g.name);
        }
        let share = presets as f32 / 4000.0;
        assert!((0.15..0.3).contains(&share), "preset share {share}");
        assert!(names.len() > 100);
    }

    #[test]
    fn rarer_enemies_are_tougher() {
        let mut rng = Rng::new(4);
        let mut a = Genome::preset(Kind::Shambler);
        let mut b = Genome::preset(Kind::Shambler);
        a.elevate(&mut rng, Rarity::Common);
        b.elevate(&mut rng, Rarity::Legendary);
        assert!(b.hp > a.hp && b.quirk_count() >= 1);
    }
}
