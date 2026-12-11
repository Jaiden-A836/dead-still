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
use crate::sound::{Cue, MusicCue, Sfx};

/// Level the music sits at under the effects.
const MUSIC_DB: f32 = -9.0;
/// The same effect is not restarted more often than this.
const SFX_GAP: Duration = Duration::from_millis(40);
/// How long music takes to cross over.
const FADE: Duration = Duration::from_millis(1600);

pub struct Backend {
    manager: AudioManager<DefaultBackend>,
    sfx: Vec<Arc<[Frame]>>,
    last_played: Vec<Option<Instant>>,
    requests: Sender<MusicCue>,
    rendered: Receiver<(MusicCue, Arc<[Frame]>)>,
    wanted: Option<MusicCue>,
    ready: Option<(MusicCue, Arc<[Frame]>)>,
    playing: Option<(MusicCue, StaticSoundHandle)>,
    requested: Option<MusicCue>,
    rate: f32,
    jitter: u32,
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
                    if send.send((cue, frames(&music::render(cue)))).is_err() {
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

    pub fn music(&mut self, cue: Option<MusicCue>, time: f32) {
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
        self.sync_music();
        let rate = 0.6 + 0.4 * time.clamp(0.0, 1.0).sqrt();
        if (rate - self.rate).abs() > 0.01 {
            self.rate = rate;
            if let Some((_, handle)) = &mut self.playing {
                handle.set_playback_rate(PlaybackRate(f64::from(rate)), tween(120));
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

    fn sync_music(&mut self) {
        if self.playing.as_ref().map(|(c, _)| *c) == self.wanted {
            return;
        }
        let Some(wanted) = self.wanted else {
            if let Some((_, mut handle)) = self.playing.take() {
                handle.stop(tween(FADE.as_millis() as u64));
            }
            return;
        };
        let Some((cue, frames)) = &self.ready else {
            return;
        };
        if *cue != wanted {
            return;
        }
        if let Some((_, mut handle)) = self.playing.take() {
            handle.stop(tween(FADE.as_millis() as u64));
        }
        let data = StaticSoundData {
            sample_rate: RATE,
            frames: frames.clone(),
            settings: StaticSoundSettings::new()
                .volume(Decibels(MUSIC_DB))
                .playback_rate(PlaybackRate(f64::from(self.rate)))
                .fade_in_tween(Some(tween(FADE.as_millis() as u64))),
            slice: None,
        }
        .loop_region(Region::default());
        if let Ok(handle) = self.manager.play(data) {
            self.playing = Some((wanted, handle));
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
