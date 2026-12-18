//! Dead Still: an endless terminal horror shooter where time only moves when
//! you do.

mod audio;
mod color;
mod game;
mod math;
mod render;
mod rng;
mod save;
mod sound;
mod term;

use std::io;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use crossterm::event::{self, Event};

use audio::Audio;
use game::Game;
use rng::Rng;
use save::Record;
use term::input::{Action, Input};
use term::screen::{Screen, detect_truecolor};
use term::session::Session;

const FRAME: Duration = Duration::from_micros(16_667);
/// Longest step the simulation takes, so a stall never teleports anything.
const MAX_DT: f32 = 0.05;

const HELP: &str = "\
dead-still: an endless terminal horror shooter. Time only moves when you do.

usage: dead-still [--mute] [--seed N]

  --mute      start without sound
  --seed N    play a fixed sequence of floors
  -h, --help  show this help
  -V          show the version

keys: wasd move, arrows or ijkl attack, mouse aims and fires,
      space dash, f throw, e grab, p pause, m mute, q quit";

struct Options {
    mute: bool,
    seed: Option<u64>,
}

/// Reads the command line; `None` means exit quietly.
fn parse_args() -> Result<Option<Options>> {
    let mut options = Options {
        mute: false,
        seed: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mute" => options.mute = true,
            "--seed" => {
                let value = args.next().context("--seed needs a number")?;
                options.seed = Some(value.parse().context("--seed needs a number")?);
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("dead-still {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            other => anyhow::bail!("unknown argument `{other}`; try --help"),
        }
    }
    Ok(Some(options))
}

fn main() -> Result<()> {
    let Some(options) = parse_args()? else {
        return Ok(());
    };
    let seed = options.seed.unwrap_or_else(|| Rng::from_clock().next_u64());
    let mut audio = Audio::new(true);
    if options.mute {
        audio.toggle_mute();
    }
    let mut session = Session::enter().context("cannot take over the terminal")?;
    let result = run(&session, &mut audio, seed);
    session.leave();
    result
}

/// The frame loop: input, update, sound, draw.
fn run(session: &Session, audio: &mut Audio, seed: u64) -> Result<()> {
    let mut game = Game::new(seed, Record::load());
    let mut input = Input::new(session.key_releases());
    input.use_os_keys();
    let mut screen = Screen::new(detect_truecolor());
    let mut out = io::stdout();
    let mut last = Instant::now();
    loop {
        let frame_start = Instant::now();
        while event::poll(Duration::ZERO)? {
            let ev = event::read()?;
            if let Event::Resize(..) = ev {
                screen.invalidate();
            }
            input.handle(&ev, Instant::now());
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(MAX_DT);
        last = now;
        let controls = input.frame(now);
        if controls.pressed(Action::ForceQuit) {
            break;
        }
        if controls.pressed(Action::Mute) {
            audio.toggle_mute();
        }
        game.update(&controls, dt);
        if game.quit {
            break;
        }
        for cue in game.sounds.drain(..) {
            audio.play(cue, game.time_scale);
        }
        audio.music(game.music(), game.time_scale, game.mood());

        let (w, h) = crossterm::terminal::size()?;
        screen.resize(w, h);
        render::draw(&mut screen, &mut game, audio.muted());
        screen.present(&mut out)?;

        let spent = frame_start.elapsed();
        if spent < FRAME {
            // Waiting on input instead of sleeping keeps keys responsive.
            let _ = event::poll(FRAME - spent)?;
        }
    }
    Ok(())
}
