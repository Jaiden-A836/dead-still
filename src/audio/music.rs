//! Procedural music. Each floor's seed picks a key, tempo and motif; depth
//! makes it darker and busier. The result is one seamless loop.

use super::synth::{Buf, Noise, Tone, Wave, midi};
use crate::sound::MusicCue;

/// Semitone steps of the phrygian mode, the bleakest of the church modes.
const SCALE: [f32; 7] = [0.0, 1.0, 3.0, 5.0, 7.0, 8.0, 10.0];

pub fn render(cue: MusicCue) -> Buf {
    let mut rng = Noise::new((cue.seed as u32) ^ (cue.seed >> 32) as u32 ^ 0x9e37);
    let mut roll = move || (rng.next() + 1.0) * 0.5;
    let depth = cue.depth as f32;
    let root = 33.0 + (roll() * 7.0).floor();
    let bpm = 52.0 + (depth * 2.0).min(30.0) + roll() * 8.0;
    let beat = 60.0 / bpm;
    let bars = 8.0;
    let len = beat * 4.0 * bars;
    let mut b = Buf::looping(len);

    // Drone: root and a rotting fifth, long and slow.
    for (note, vol) in [(root, 0.22), (root + 7.0, 0.12), (root - 12.0, 0.25)] {
        b.tone(
            Tone::new(0.0, len, midi(note), Wave::Saw, vol)
                .env(len * 0.25, len * 0.25)
                .vibrato(0.08),
        );
        b.tone(
            Tone::new(len * 0.5, len, midi(note) * 1.003, Wave::Saw, vol)
                .env(len * 0.25, len * 0.25),
        );
    }
    if cue.depth >= 4 {
        // A clashing minor second creeps in deeper down.
        b.tone(
            Tone::new(0.0, len, midi(root + 13.0), Wave::Triangle, 0.08).env(len * 0.4, len * 0.3),
        );
    }
    b.lowpass(0.05);

    // Heartbeat pulse; it doubles once the floor is deep.
    let mut pulse = Buf::looping(len);
    let beats = (bars * 4.0) as usize;
    for i in 0..beats {
        let at = i as f32 * beat;
        if i % 2 == 0 || cue.depth >= 6 {
            pulse.tone(
                Tone::new(at, 0.07, 58.0, Wave::Sine, 0.6)
                    .slide(38.0)
                    .env(0.004, 0.09),
            );
            pulse.tone(
                Tone::new(at + beat * 0.28, 0.06, 52.0, Wave::Sine, 0.4)
                    .slide(36.0)
                    .env(0.004, 0.1),
            );
        }
    }
    if cue.depth == 0 {
        pulse.samples.iter_mut().for_each(|s| *s *= 0.4);
    }

    // A sparse music-box motif, repeated with drift.
    let mut bells = Buf::looping(len);
    let motif: Vec<(f32, f32)> = (0..5)
        .map(|_| {
            let step = SCALE[(roll() * 7.0) as usize % 7];
            let octave = if roll() < 0.3 { 24.0 } else { 12.0 };
            ((roll() * 8.0).floor(), root + 24.0 + step + octave)
        })
        .collect();
    for bar in 0..bars as usize {
        if bar % 2 == 1 && roll() < 0.5 {
            continue;
        }
        for &(slot, note) in &motif {
            let at = bar as f32 * beat * 4.0 + slot * beat * 0.5;
            let detune = if bar >= 4 { 0.35 } else { 0.0 };
            bells.tone(Tone::new(at, 0.05, midi(note - detune), Wave::Sine, 0.18).env(0.002, 1.6));
            bells.tone(Tone::new(at, 0.05, midi(note) * 2.76, Wave::Sine, 0.05).env(0.001, 0.5));
        }
    }
    bells.echo(beat * 0.75, 0.45);

    // Wind and distant scraping.
    let mut wind = Buf::looping(len);
    let gusts = 3 + cue.depth.min(6) as usize;
    for g in 0..gusts {
        let at = roll() * len;
        wind.noise(
            at,
            2.0 + roll() * 3.0,
            0.18,
            0.02 + roll() * 0.03,
            100 + g as u32,
        );
    }

    for (i, s) in b.samples.iter_mut().enumerate() {
        *s += pulse.samples[i] + bells.samples[i] + wind.samples[i] * 0.8;
    }
    b.master(0.75);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_is_audible_and_differs_by_seed() {
        let a = render(MusicCue { seed: 1, depth: 1 });
        let c = render(MusicCue { seed: 2, depth: 7 });
        assert!(a.samples.iter().any(|s| s.abs() > 0.05));
        assert_ne!(a.samples.len(), 0);
        assert!(a.samples.len() != c.samples.len() || a.samples[1000] != c.samples[1000]);
    }
}
