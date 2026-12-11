//! A tiny chiptune synthesizer: oscillators, noise, envelopes and a mixing
//! buffer. Every sound in the game is built from these at startup, so the
//! game ships with no audio files.

use std::f32::consts::TAU;

/// Samples per second for every sound.
pub const RATE: u32 = 32_000;

/// An oscillator shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wave {
    /// A pulse wave with the given duty cycle (0.5 is square).
    Pulse(f32),
    Triangle,
    Saw,
    Sine,
}

impl Wave {
    /// The wave's value at `phase` in cycles (only the fraction matters).
    pub fn at(self, phase: f32) -> f32 {
        let p = phase.fract();
        match self {
            Self::Pulse(duty) => {
                if p < duty {
                    1.0
                } else {
                    -1.0
                }
            }
            Self::Triangle => 4.0 * (p - 0.5).abs() - 1.0,
            Self::Saw => 2.0 * p - 1.0,
            Self::Sine => (p * TAU).sin(),
        }
    }
}

/// A fast deterministic white-noise source.
#[derive(Debug, Clone)]
pub struct Noise(u32);

impl Noise {
    /// Noise seeded with `seed` (zero is replaced).
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    /// The next sample in -1..1.
    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// The frequency of MIDI note `note`.
pub fn midi(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

/// A note to add into a buffer.
#[derive(Debug, Clone, Copy)]
pub struct Tone {
    /// Start time in seconds.
    pub at: f32,
    /// Length in seconds, not counting the release.
    pub len: f32,
    /// Starting frequency in hertz.
    pub freq: f32,
    /// Ending frequency in hertz (equal to `freq` for a steady pitch).
    pub to: f32,
    pub wave: Wave,
    /// Peak level, 0..1.
    pub vol: f32,
    /// Attack time in seconds.
    pub attack: f32,
    /// Release time in seconds after `len`.
    pub release: f32,
    /// Vibrato depth in semitones.
    pub vibrato: f32,
}

impl Tone {
    /// A steady note with short attack and release.
    pub fn new(at: f32, len: f32, freq: f32, wave: Wave, vol: f32) -> Self {
        Self {
            at,
            len,
            freq,
            to: freq,
            wave,
            vol,
            attack: 0.004,
            release: 0.03,
            vibrato: 0.0,
        }
    }

    /// The same note sliding to `to` hertz.
    pub fn slide(mut self, to: f32) -> Self {
        self.to = to;
        self
    }

    /// The same note with these attack and release times.
    pub fn env(mut self, attack: f32, release: f32) -> Self {
        self.attack = attack;
        self.release = release;
        self
    }

    /// The same note with vibrato.
    pub fn vibrato(mut self, depth: f32) -> Self {
        self.vibrato = depth;
        self
    }
}

/// A mono buffer sounds are mixed into.
#[derive(Debug, Clone, Default)]
pub struct Buf {
    pub samples: Vec<f32>,
    /// When set, anything written past the end wraps to the start, so a loop
    /// joins without a click.
    pub wrap: bool,
}

impl Buf {
    /// A silent buffer `secs` long.
    pub fn new(secs: f32) -> Self {
        Self {
            samples: vec![0.0; (secs * RATE as f32).ceil() as usize],
            wrap: false,
        }
    }

    /// A silent looping buffer `secs` long.
    pub fn looping(secs: f32) -> Self {
        Self {
            wrap: true,
            ..Self::new(secs)
        }
    }

    /// Mixes one sample into the buffer.
    fn add(&mut self, index: usize, value: f32) {
        let len = self.samples.len();
        if len == 0 {
            return;
        }
        if index < len {
            self.samples[index] += value;
        } else if self.wrap {
            self.samples[index % len] += value;
        }
    }

    fn grow_to(&mut self, end: usize) {
        if !self.wrap && end > self.samples.len() {
            self.samples.resize(end, 0.0);
        }
    }

    /// Adds `tone` into the buffer.
    pub fn tone(&mut self, tone: Tone) {
        let start = (tone.at * RATE as f32) as usize;
        let total = tone.len + tone.release;
        let count = (total * RATE as f32) as usize;
        self.grow_to(start + count);
        let mut phase = 0.0f32;
        for i in 0..count {
            let t = i as f32 / RATE as f32;
            let progress = (t / tone.len.max(1e-4)).min(1.0);
            let mut freq = tone.freq * (tone.to / tone.freq).powf(progress);
            if tone.vibrato > 0.0 && t > 0.08 {
                freq *= 2f32.powf(tone.vibrato * (t * 5.5 * TAU).sin() / 12.0);
            }
            phase += freq / RATE as f32;
            let level = envelope(t, tone.len, tone.attack, tone.release);
            self.add(start + i, tone.wave.at(phase) * tone.vol * level);
        }
    }

    /// Adds a burst of noise, low-passed by `tone` (0 = dull, 1 = bright),
    /// decaying over `len` seconds.
    pub fn noise(&mut self, at: f32, len: f32, vol: f32, tone: f32, seed: u32) {
        let start = (at * RATE as f32) as usize;
        let count = (len * RATE as f32) as usize;
        self.grow_to(start + count);
        let mut noise = Noise::new(seed);
        let mut low = 0.0f32;
        let k = tone.clamp(0.01, 1.0);
        for i in 0..count {
            let t = i as f32 / count.max(1) as f32;
            low += (noise.next() - low) * k;
            let decay = (1.0 - t).powf(2.2);
            let attack = (i as f32 / 40.0).min(1.0);
            self.add(start + i, low * vol * decay * attack);
        }
    }

    /// Adds a kick drum: a fast falling sine.
    pub fn kick(&mut self, at: f32, vol: f32) {
        self.tone(
            Tone::new(at, 0.12, 150.0, Wave::Sine, vol)
                .slide(42.0)
                .env(0.001, 0.06),
        );
    }

    /// Runs the whole buffer through a one-pole low-pass filter
    /// (`k` from 0 = dull to 1 = open).
    pub fn lowpass(&mut self, k: f32) {
        let k = k.clamp(0.01, 1.0);
        let mut low = 0.0;
        for s in &mut self.samples {
            low += (*s - low) * k;
            *s = low;
        }
    }

    /// Adds a feedback echo `delay` seconds long, extending the tail.
    pub fn echo(&mut self, delay: f32, feedback: f32) {
        let d = (delay * RATE as f32) as usize;
        if d == 0 {
            return;
        }
        let tail = self.samples.len() + d * 3;
        self.grow_to(tail);
        for i in d..self.samples.len() {
            let back = self.samples[i - d] * feedback;
            self.samples[i] += back;
        }
    }

    /// Scales the buffer so its peak sits at `peak`, then soft-clips it.
    pub fn master(&mut self, peak: f32) {
        let max = self.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        if max > 0.0 {
            let gain = peak / max;
            for s in &mut self.samples {
                *s = (*s * gain * 1.2).tanh() / 1.2f32.tanh();
            }
        }
    }

    /// Length in seconds.
    #[cfg(test)]
    pub fn secs(&self) -> f32 {
        self.samples.len() as f32 / RATE as f32
    }
}

/// Level of a note `t` seconds in, held for `len`, with the given attack and release.
fn envelope(t: f32, len: f32, attack: f32, release: f32) -> f32 {
    let rise = if attack > 0.0 {
        (t / attack).min(1.0)
    } else {
        1.0
    };
    let fall = if t <= len {
        1.0 - 0.25 * (t / len.max(1e-4))
    } else {
        0.75 * (1.0 - (t - len) / release.max(1e-4)).max(0.0)
    };
    rise * fall
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a4_is_440() {
        assert!((midi(69.0) - 440.0).abs() < 1e-3);
        assert!((midi(81.0) - 880.0).abs() < 1e-2);
    }

    #[test]
    fn a_tone_grows_the_buffer_and_stays_in_range() {
        let mut buf = Buf::new(0.0);
        buf.tone(Tone::new(0.1, 0.2, 440.0, Wave::Pulse(0.5), 0.5));
        assert!(buf.secs() >= 0.32);
        buf.master(0.9);
        assert!(buf.samples.iter().all(|s| s.abs() <= 1.0));
        assert!(buf.samples.iter().any(|s| s.abs() > 0.5));
    }

    #[test]
    fn a_looping_buffer_wraps_its_tail_to_the_start() {
        let mut buf = Buf::looping(1.0);
        let len = buf.samples.len();
        buf.tone(Tone::new(0.95, 0.2, 440.0, Wave::Saw, 0.5));
        assert_eq!(buf.samples.len(), len);
        assert!(buf.samples[..1000].iter().any(|s| s.abs() > 0.0));
    }

    #[test]
    fn noise_is_bounded() {
        let mut noise = Noise::new(7);
        assert!(
            (0..10_000)
                .map(|_| noise.next())
                .all(|n| (-1.0..=1.0).contains(&n))
        );
    }
}
