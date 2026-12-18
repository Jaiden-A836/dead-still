//! Plays synthesized buffers through kira.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use kira::sound::Region;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle, StaticSoundSettings};
use kira::{
    AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Frame, Panning, PlaybackRate,
    Tween,
};

use super::music;
use super::synth::{Buf, RATE};
use crate::sound::{Cue, Mood, MusicCue, Sfx};

/// The same effect is not restarted more often than this.
const SFX_GAP: Duration = Duration::from_millis(40);
/// How long music takes to cross over.
const FADE: Duration = Duration::from_millis(1600);

pub struct Backend {
    manager: AudioManager<DefaultBackend>,
    sfx: Vec<Arc<[Frame]>>,
    last_played: Vec<Option<Instant>>,
    requests: Sender<MusicCue>,
    rendered: Receiver<(MusicCue, Vec<Arc<[Frame]>>)>,
    wanted: Option<MusicCue>,
    ready: Option<(MusicCue, Vec<Arc<[Frame]>>)>,
    playing: Option<(MusicCue, Vec<StaticSoundHandle>)>,
    requested: Option<MusicCue>,
    rate: f32,
    jitter: u32,
    mix: Mood,
    mood_at: Instant,
    breath: f32,
    layer_db: [f32; music::LAYERS],
}

impl Backend {
    pub fn new() -> Result<Self> {
        let manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())
            .map_err(|e| anyhow!("{e}"))
            .context("cannot open the audio device")?;
        let sfx = Sfx::ALL
            .iter()
            .map(|s| frames(&super::sfx::render(*s)))
            .collect();
        let (requests, wanted_rx) = channel::<MusicCue>();
        let (send, rendered) = channel();
        std::thread::Builder::new()
            .name("music-render".into())
            .spawn(move || {
                while let Ok(mut cue) = wanted_rx.recv() {
                    // Only the newest request matters.
                    while let Ok(newer) = wanted_rx.try_recv() {
                        cue = newer;
                    }
                    let layers = music::render_layers(cue).iter().map(frames).collect();
                    if send.send((cue, layers)).is_err() {
                        return;
                    }
                }
            })
            .context("cannot start the music renderer")?;
        Ok(Self {
            manager,
            sfx,
            last_played: vec![None; Sfx::ALL.len()],
            requests,
            rendered,
            wanted: None,
            ready: None,
            playing: None,
            requested: None,
            rate: 1.0,
            jitter: 1,
            mix: Mood::default(),
            mood_at: Instant::now(),
            breath: 0.0,
            layer_db: [-17.0, -27.0, -19.0, -22.0, -42.0],
        })
    }

    pub fn play(&mut self, cue: Cue, time: f32) {
        let i = cue.sfx.index();
        let now = Instant::now();
        if self.last_played[i].is_some_and(|t| now - t < SFX_GAP) {
            return;
        }
        self.last_played[i] = Some(now);
        self.jitter = self
            .jitter
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let wobble = (self.jitter >> 16) as f64 / 65536.0 * 0.12 - 0.06;
        // Frozen time drags every sound down in pitch.
        let rate = 0.55 + 0.45 * f64::from(time.clamp(0.0, 1.0)).sqrt() + wobble;
        let data = StaticSoundData {
            sample_rate: RATE,
            frames: self.sfx[i].clone(),
            settings: StaticSoundSettings::new()
                .volume(Decibels(super::sfx::volume_db(cue.sfx) + cue.gain_db))
                .panning(Panning(cue.pan.clamp(-1.0, 1.0)))
                .playback_rate(PlaybackRate(rate)),
            slice: None,
        };
        // A full voice table only drops this one effect.
        let _ = self.manager.play(data);
    }

    pub fn music(&mut self, cue: Option<MusicCue>, time: f32, mood: Mood) {
        if self.wanted != cue {
            self.wanted = cue;
            if let Some(cue) = cue
                && self.requested != Some(cue)
            {
                self.requested = Some(cue);
                // The renderer only stops when the backend is dropped.
                let _ = self.requests.send(cue);
            }
        }
        while let Ok(done) = self.rendered.try_recv() {
            self.ready = Some(done);
        }
        self.steer_music(mood);
        self.sync_music();
        let rate = 0.6 + 0.4 * time.clamp(0.0, 1.0).sqrt();
        if (rate - self.rate).abs() > 0.01 {
            self.rate = rate;
            if let Some((_, handles)) = &mut self.playing {
                for handle in handles {
                    handle.set_playback_rate(PlaybackRate(f64::from(rate)), tween(120));
                }
            }
        }
    }

    pub fn set_muted(&mut self, muted: bool) {
        let level = if muted {
            Decibels::SILENCE
        } else {
            Decibels::IDENTITY
        };
        self.manager.main_track().set_volume(level, tween(80));
    }

    /// Moves each music layer to suit the player's situation. The inputs are
    /// smoothed (quick to rise, slow to fall) so the mix drifts instead of
    /// jumping, and no layer ever cuts out.
    fn steer_music(&mut self, mood: Mood) {
        let now = Instant::now();
        let dt = (now - self.mood_at).as_secs_f32().clamp(0.0, 0.2);
        self.mood_at = now;
        let follow = |cur: &mut f32, target: f32, rise: f32, fall: f32| {
            let rate = if target > *cur { rise } else { fall };
            *cur += (target - *cur) * (1.0 - (-dt * rate).exp());
        };
        follow(&mut self.mix.tension, mood.tension, 0.8, 0.25);
        follow(&mut self.mix.low_hp, mood.low_hp, 1.2, 0.3);
        follow(&mut self.mix.hit, mood.hit, 6.0, 1.5);
        follow(&mut self.mix.action, mood.action, 1.5, 0.35);
        self.breath += dt;
        let m = self.mix;
        // A slow swell and ebb so even a calm floor keeps moving.
        let swell = (self.breath * std::f32::consts::TAU / 53.0).sin() * 1.6
            + (self.breath * std::f32::consts::TAU / 89.0).sin() * 1.0;
        let energy = (m.tension + m.action * 0.4).min(1.0);
        let levels: [f32; music::LAYERS] = [
            // drone: always there, a little fuller under threat
            -17.0 + swell + 3.0 * m.tension + 2.0 * m.low_hp,
            // heartbeat: grows with danger and dominates at the last heart
            (-27.0 + 10.0 * m.tension + 13.0 * m.low_hp + 5.0 * m.hit).min(-8.0),
            // bells: the calm layer, ducked by combat and fear
            -19.0 + swell - 15.0 * energy - 9.0 * m.low_hp,
            // wind: air in quiet moments
            -22.0 + swell - 10.0 * energy,
            // tension bed: nearly gone until something hunts the player
            (-42.0 + 31.0 * m.tension + 5.0 * m.hit + 4.0 * m.action + 6.0 * m.low_hp).min(-9.0),
        ];
        for (i, db) in levels.into_iter().enumerate() {
            if (db - self.layer_db[i]).abs() > 0.25 {
                self.layer_db[i] = db;
                if let Some((_, handles)) = &mut self.playing {
                    handles[i].set_volume(Decibels(db), tween(180));
                }
            }
        }
    }

    fn sync_music(&mut self) {
        if self.playing.as_ref().map(|(c, _)| *c) == self.wanted {
            return;
        }
        let Some(wanted) = self.wanted else {
            self.stop_music();
            return;
        };
        let Some((cue, frames)) = &self.ready else {
            return;
        };
        if *cue != wanted {
            return;
        }
        let layers = frames.clone();
        self.stop_music();
        let mut handles = Vec::new();
        for (i, layer) in layers.iter().enumerate() {
            let data = StaticSoundData {
                sample_rate: RATE,
                frames: layer.clone(),
                settings: StaticSoundSettings::new()
                    .volume(Decibels(self.layer_db[i]))
                    .playback_rate(PlaybackRate(f64::from(self.rate)))
                    .fade_in_tween(Some(tween(FADE.as_millis() as u64))),
                slice: None,
            }
            .loop_region(Region::default());
            match self.manager.play(data) {
                Ok(handle) => handles.push(handle),
                Err(_) => return,
            }
        }
        self.playing = Some((wanted, handles));
    }

    fn stop_music(&mut self) {
        if let Some((_, handles)) = self.playing.take() {
            for mut handle in handles {
                handle.stop(tween(FADE.as_millis() as u64));
            }
        }
    }
}

fn tween(ms: u64) -> Tween {
    Tween {
        duration: Duration::from_millis(ms),
        ..Tween::default()
    }
}

fn frames(buf: &Buf) -> Arc<[Frame]> {
    buf.samples
        .iter()
        .map(|&s| Frame { left: s, right: s })
        .collect()
}
