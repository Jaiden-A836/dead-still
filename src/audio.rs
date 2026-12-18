//! Music and sound effects, all synthesized; the game ships no audio files.
//!
//! Effects render when audio starts; each floor's music renders on a
//! background thread from the floor's seed. When the `audio` feature is off,
//! or no output device opens, every call here quietly does nothing.

#[cfg(feature = "audio")]
mod backend;
#[cfg(feature = "audio")]
mod music;
#[cfg(feature = "audio")]
mod sfx;
#[cfg(feature = "audio")]
mod synth;

use crate::sound::{Cue, Mood, MusicCue};

/// What the player hears.
pub struct Audio {
    #[cfg(feature = "audio")]
    backend: Option<backend::Backend>,
    muted: bool,
}

impl Audio {
    /// Starts audio, or a silent stand-in when `enabled` is false or no device opens.
    pub fn new(enabled: bool) -> Self {
        #[cfg(feature = "audio")]
        {
            let backend = if enabled {
                backend::Backend::new().ok()
            } else {
                None
            };
            Self {
                backend,
                muted: false,
            }
        }
        #[cfg(not(feature = "audio"))]
        {
            let _ = enabled;
            Self { muted: false }
        }
    }

    pub const fn muted(&self) -> bool {
        self.muted
    }

    /// Plays an effect, pitched by how fast time runs (`0.0..=1.0`).
    pub fn play(&mut self, cue: Cue, time: f32) {
        #[cfg(feature = "audio")]
        if let Some(backend) = &mut self.backend {
            backend.play(cue, time);
        }
        #[cfg(not(feature = "audio"))]
        let _ = (cue, time);
    }

    /// Crossfades to the music for `cue`, or to silence, and slows it with time.
    /// `mood` shifts the mix between its layers: calm and airy when quiet,
    /// dense and pulsing when hunted or hurt.
    pub fn music(&mut self, cue: Option<MusicCue>, time: f32, mood: Mood) {
        #[cfg(feature = "audio")]
        if let Some(backend) = &mut self.backend {
            backend.music(cue, time, mood);
        }
        #[cfg(not(feature = "audio"))]
        let _ = (cue, time, mood);
    }

    /// Flips mute and returns the new state.
    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        #[cfg(feature = "audio")]
        if let Some(backend) = &mut self.backend {
            backend.set_muted(self.muted);
        }
        self.muted
    }
}
