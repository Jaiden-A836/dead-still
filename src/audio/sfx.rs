//! Sound effects, each synthesized from a short recipe.

use super::synth::{Buf, Tone, Wave, midi};
use crate::sound::Sfx;

/// The level each effect plays at, in decibels.
pub fn volume_db(sfx: Sfx) -> f32 {
    match sfx {
        Sfx::Heartbeat => -4.0,
        Sfx::Menu | Sfx::Pickup => -10.0,
        Sfx::Door => -16.0,
        Sfx::Rifle | Sfx::EnemyShot => -8.0,
        Sfx::Scream => -7.0,
        _ => -5.0,
    }
}

/// Renders one effect.
pub fn render(sfx: Sfx) -> Buf {
    let mut b = Buf::new(0.0);
    match sfx {
        Sfx::Pistol => {
            b.noise(0.0, 0.16, 1.0, 0.7, 3);
            b.kick(0.0, 0.7);
            b.tone(Tone::new(0.0, 0.05, 900.0, Wave::Saw, 0.2).slide(200.0));
        }
        Sfx::Shotgun => {
            b.noise(0.0, 0.42, 1.0, 0.45, 7);
            b.kick(0.0, 1.0);
            b.noise(0.05, 0.3, 0.4, 0.15, 8);
        }
        Sfx::Rifle => {
            b.noise(0.0, 0.09, 0.9, 0.8, 13);
            b.tone(Tone::new(0.0, 0.03, 180.0, Wave::Pulse(0.5), 0.4).slide(60.0));
        }
        Sfx::Lance => {
            b.tone(
                Tone::new(0.0, 0.5, 2400.0, Wave::Saw, 0.35)
                    .slide(80.0)
                    .env(0.001, 0.2),
            );
            b.tone(Tone::new(0.0, 0.5, 2410.0, Wave::Sine, 0.3).slide(120.0));
            b.noise(0.0, 0.3, 0.6, 0.9, 17);
            b.echo(0.09, 0.35);
        }
        Sfx::Empty => b.tone(Tone::new(0.0, 0.015, 2200.0, Wave::Pulse(0.3), 0.4).env(0.0, 0.01)),
        Sfx::Swing => b.noise(0.0, 0.14, 0.7, 0.3, 11),
        Sfx::Flesh => {
            b.noise(0.0, 0.12, 0.9, 0.25, 21);
            b.tone(Tone::new(0.0, 0.08, 120.0, Wave::Sine, 0.6).slide(50.0));
        }
        Sfx::Gib => {
            b.noise(0.0, 0.35, 1.0, 0.2, 23);
            b.kick(0.0, 0.8);
            b.noise(0.08, 0.25, 0.5, 0.35, 24);
        }
        Sfx::Scream => {
            b.tone(
                Tone::new(0.0, 0.45, 700.0, Wave::Saw, 0.3)
                    .slide(380.0)
                    .vibrato(1.2)
                    .env(0.03, 0.15),
            );
            b.tone(
                Tone::new(0.0, 0.45, 745.0, Wave::Saw, 0.25)
                    .slide(350.0)
                    .vibrato(0.9),
            );
            b.noise(0.0, 0.5, 0.35, 0.6, 31);
            b.lowpass(0.5);
        }
        Sfx::Hurt => {
            b.kick(0.0, 1.0);
            b.tone(Tone::new(0.0, 0.5, 1800.0, Wave::Sine, 0.25).env(0.001, 0.4));
            b.noise(0.0, 0.2, 0.7, 0.3, 37);
        }
        Sfx::Death => {
            b.tone(
                Tone::new(0.0, 2.0, 110.0, Wave::Saw, 0.5)
                    .slide(30.0)
                    .env(0.001, 0.8),
            );
            b.tone(Tone::new(0.0, 2.0, 116.0, Wave::Saw, 0.4).slide(28.0));
            b.noise(0.0, 1.5, 0.8, 0.12, 41);
            b.kick(0.0, 1.0);
            b.lowpass(0.4);
            b.echo(0.3, 0.4);
        }
        Sfx::Throw => b.noise(0.0, 0.25, 0.6, 0.5, 43),
        Sfx::Clang => {
            for (f, v) in [(523.0, 0.3), (1187.0, 0.2), (1730.0, 0.15)] {
                b.tone(Tone::new(0.0, 0.02, f, Wave::Sine, v).env(0.0, 0.35));
            }
            b.noise(0.0, 0.05, 0.6, 0.9, 47);
        }
        Sfx::Pickup => {
            b.tone(Tone::new(0.0, 0.03, 300.0, Wave::Pulse(0.5), 0.3));
            b.noise(0.0, 0.04, 0.5, 0.9, 53);
            b.tone(Tone::new(0.05, 0.03, 420.0, Wave::Pulse(0.5), 0.3));
        }
        Sfx::Dash => b.noise(0.0, 0.2, 0.7, 0.6, 59),
        Sfx::Spit => {
            b.noise(0.0, 0.2, 0.8, 0.2, 61);
            b.tone(Tone::new(0.0, 0.15, 220.0, Wave::Triangle, 0.4).slide(500.0));
        }
        Sfx::Charge => {
            b.tone(
                Tone::new(0.0, 0.6, 60.0, Wave::Saw, 0.6)
                    .slide(140.0)
                    .vibrato(2.0),
            );
            b.noise(0.0, 0.6, 0.5, 0.1, 67);
            b.lowpass(0.3);
        }
        Sfx::Roar => {
            b.tone(
                Tone::new(0.0, 1.2, 70.0, Wave::Saw, 0.6)
                    .slide(45.0)
                    .vibrato(3.0)
                    .env(0.1, 0.5),
            );
            b.tone(
                Tone::new(0.0, 1.2, 105.0, Wave::Pulse(0.3), 0.4)
                    .slide(60.0)
                    .vibrato(2.0),
            );
            b.noise(0.0, 1.4, 0.6, 0.15, 71);
            b.lowpass(0.35);
            b.echo(0.25, 0.3);
        }
        Sfx::HatchOpen => {
            for (i, n) in [38.0, 45.0, 50.0].into_iter().enumerate() {
                b.tone(Tone::new(i as f32 * 0.02, 0.1, midi(n), Wave::Sine, 0.5).env(0.0, 2.0));
                b.tone(
                    Tone::new(i as f32 * 0.02, 0.1, midi(n) * 2.76, Wave::Sine, 0.15).env(0.0, 1.0),
                );
            }
            b.echo(0.4, 0.3);
        }
        Sfx::Descend => {
            b.noise(0.0, 1.2, 0.6, 0.08, 73);
            b.tone(
                Tone::new(0.0, 1.2, 220.0, Wave::Sine, 0.4)
                    .slide(40.0)
                    .env(0.3, 0.4),
            );
        }
        Sfx::Perk => {
            for (i, n) in [57.0, 60.0, 64.0, 63.0].into_iter().enumerate() {
                b.tone(
                    Tone::new(i as f32 * 0.12, 0.1, midi(n + 12.0), Wave::Sine, 0.3).env(0.0, 0.6),
                );
            }
            b.echo(0.2, 0.35);
        }
        Sfx::Heartbeat => {
            b.tone(
                Tone::new(0.0, 0.08, 60.0, Wave::Sine, 0.9)
                    .slide(40.0)
                    .env(0.005, 0.08),
            );
            b.tone(
                Tone::new(0.22, 0.08, 55.0, Wave::Sine, 0.7)
                    .slide(38.0)
                    .env(0.005, 0.1),
            );
        }
        Sfx::Menu => b.tone(Tone::new(0.0, 0.03, midi(69.0), Wave::Triangle, 0.4).env(0.001, 0.08)),
        Sfx::Parry => {
            b.tone(Tone::new(0.0, 0.02, 2600.0, Wave::Sine, 0.4).env(0.0, 0.4));
            b.tone(Tone::new(0.0, 0.02, 3900.0, Wave::Sine, 0.2).env(0.0, 0.3));
            b.noise(0.0, 0.06, 0.6, 1.0, 79);
        }
        Sfx::EnemyShot => {
            b.noise(0.0, 0.18, 0.8, 0.35, 83);
            b.kick(0.0, 0.5);
        }
        Sfx::Door => {
            // A soft wooden knock and a short, low scrape.
            b.tone(
                Tone::new(0.0, 0.08, 95.0, Wave::Sine, 0.5)
                    .slide(60.0)
                    .env(0.003, 0.12),
            );
            b.noise(0.0, 0.07, 0.25, 0.1, 89);
            b.noise(0.05, 0.14, 0.12, 0.08, 90);
            b.lowpass(0.25);
        }
        Sfx::Spikes => {
            b.noise(0.0, 0.1, 0.9, 0.9, 91);
            b.tone(Tone::new(0.0, 0.05, 1800.0, Wave::Pulse(0.2), 0.3).env(0.0, 0.2));
        }
        Sfx::Snare => {
            b.noise(0.0, 0.08, 0.9, 1.0, 97);
            b.tone(Tone::new(0.0, 0.03, 1200.0, Wave::Sine, 0.5).env(0.0, 0.3));
            b.kick(0.0, 0.6);
        }
    }
    b.master(0.9);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_renders_sound() {
        for sfx in Sfx::ALL {
            let buf = render(sfx);
            assert!(buf.samples.iter().any(|s| s.abs() > 0.01), "{sfx:?}");
        }
    }
}
