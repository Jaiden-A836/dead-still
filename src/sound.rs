//! What the game asks to hear. The game only queues these cues; the audio
//! module turns them into sound, so the simulation never touches a device.

/// Every sound effect in the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sfx {
    Pistol,
    Shotgun,
    Rifle,
    Lance,
    Empty,
    Swing,
    Flesh,
    Gib,
    Scream,
    Hurt,
    Death,
    Throw,
    Clang,
    Pickup,
    Dash,
    Spit,
    Charge,
    Roar,
    HatchOpen,
    Descend,
    Perk,
    Heartbeat,
    Menu,
    Parry,
    EnemyShot,
    Door,
    Spikes,
    Snare,
}

#[cfg(any(test, feature = "audio"))]
impl Sfx {
    pub const ALL: [Self; 28] = [
        Self::Pistol,
        Self::Shotgun,
        Self::Rifle,
        Self::Lance,
        Self::Empty,
        Self::Swing,
        Self::Flesh,
        Self::Gib,
        Self::Scream,
        Self::Hurt,
        Self::Death,
        Self::Throw,
        Self::Clang,
        Self::Pickup,
        Self::Dash,
        Self::Spit,
        Self::Charge,
        Self::Roar,
        Self::HatchOpen,
        Self::Descend,
        Self::Perk,
        Self::Heartbeat,
        Self::Menu,
        Self::Parry,
        Self::EnemyShot,
        Self::Door,
        Self::Spikes,
        Self::Snare,
    ];

    /// Position of the effect in `ALL`.
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// One effect to play, with its loudness and stereo position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    pub sfx: Sfx,
    /// Decibels relative to the effect's own level.
    pub gain_db: f32,
    /// `-1.0` is hard left, `1.0` hard right.
    pub pan: f32,
}

impl Cue {
    pub const fn new(sfx: Sfx) -> Self {
        Self {
            sfx,
            gain_db: 0.0,
            pan: 0.0,
        }
    }
}

/// Which music should be playing: a seed for the generator and the depth
/// that shapes its mood. Depth zero is the title theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MusicCue {
    pub seed: u64,
    pub depth: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_lists_every_effect_in_index_order() {
        for (i, sfx) in Sfx::ALL.iter().enumerate() {
            assert_eq!(sfx.index(), i);
        }
    }
}

/// What is happening to the player, which the music follows. Every value is
/// `0.0..=1.0`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mood {
    /// How many enemies hunt close by.
    pub tension: f32,
    /// How near death the player is.
    pub low_hp: f32,
    /// A fresh hit, fading out.
    pub hit: f32,
    /// Fighting or running right now.
    pub action: f32,
}
