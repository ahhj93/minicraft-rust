#![cfg_attr(windows, windows_subsystem = "windows")]

use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use minicraft::game::{Game, HEIGHT, NAME, WIDTH};
use minicraft::input::Action;
use minifb::{Key, KeyRepeat, ScaleMode, Window, WindowOptions};

const SCALE: usize = 3;
const TICK: Duration = Duration::from_nanos(1_000_000_000 / 60);
/// Ticks to catch up at most after a pause, such as the computer sleeping.
const MAX_LAG: u32 = 10;

const KEYS: [(Key, Action); 23] = [
    (Key::Up, Action::Up),
    (Key::W, Action::Up),
    (Key::NumPad8, Action::Up),
    (Key::Down, Action::Down),
    (Key::S, Action::Down),
    (Key::NumPad2, Action::Down),
    (Key::Left, Action::Left),
    (Key::A, Action::Left),
    (Key::NumPad4, Action::Left),
    (Key::Right, Action::Right),
    (Key::D, Action::Right),
    (Key::NumPad6, Action::Right),
    (Key::C, Action::Attack),
    (Key::Space, Action::Attack),
    (Key::LeftCtrl, Action::Attack),
    (Key::RightCtrl, Action::Attack),
    (Key::NumPad0, Action::Attack),
    (Key::Insert, Action::Attack),
    (Key::X, Action::Menu),
    (Key::Enter, Action::Menu),
    (Key::Tab, Action::Menu),
    (Key::LeftAlt, Action::Menu),
    (Key::RightAlt, Action::Menu),
];

const ACTIONS: [Action; 6] =
    [Action::Up, Action::Down, Action::Left, Action::Right, Action::Attack, Action::Menu];

fn main() -> Result<(), Box<dyn Error>> {
    let options = WindowOptions {
        resize: true,
        scale_mode: ScaleMode::AspectRatioStretch,
        ..WindowOptions::default()
    };
    let (width, height) = (WIDTH * SCALE, HEIGHT * SCALE);
    let mut window = Window::new(NAME, width, height, options)?;
    // The loop below sets the pace.
    window.set_target_fps(0);
    window.set_key_repeat_delay(0.5);
    window.set_key_repeat_rate(0.03);

    let audio = Audio::open();
    let seed = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as i64;
    let mut game = Game::new(seed);
    let mut frame = vec![0; WIDTH * HEIGHT];
    let mut scaled = vec![0; width * height];
    let mut next_tick = Instant::now();

    while window.is_open() {
        let now = Instant::now();
        if now < next_tick {
            sleep(next_tick - now);
            continue;
        }
        if now - next_tick > TICK * MAX_LAG {
            next_tick = now;
        }

        let focused = window.is_active();
        read_input(&window, &mut game);
        while next_tick <= now {
            game.tick(focused);
            next_tick += TICK;
        }
        for sound in game.sounds.drain(..) {
            audio.play(sound);
        }

        game.render(focused, &mut frame);
        for (y, row) in scaled.chunks_exact_mut(width).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                *pixel = frame[x / SCALE + y / SCALE * WIDTH];
            }
        }
        window.update_with_buffer(&scaled, width, height)?;
    }
    Ok(())
}

fn read_input(window: &Window, game: &mut Game) {
    for action in ACTIONS {
        game.input.key(action).down =
            KEYS.iter().any(|&(key, a)| a == action && window.is_key_down(key));
    }
    // Like the original, holding a key repeats its action.
    for pressed in window.get_keys_pressed(KeyRepeat::Yes) {
        if let Some(&(_, action)) = KEYS.iter().find(|(key, _)| *key == pressed) {
            game.input.key(action).press();
        }
    }
}

#[cfg(feature = "audio")]
struct Audio(Option<rodio::MixerDeviceSink>);

#[cfg(feature = "audio")]
impl Audio {
    /// The game stays playable, silently, without an audio device.
    fn open() -> Self {
        let sink = rodio::DeviceSinkBuilder::open_default_sink();
        if let Err(e) = &sink {
            eprintln!("no sound: {e}");
        }
        Audio(sink.ok().map(|mut sink| {
            sink.log_on_drop(false);
            sink
        }))
    }

    fn play(&self, sound: minicraft::sound::Sound) {
        if let Some(sink) = &self.0 {
            match rodio::play(sink.mixer(), std::io::Cursor::new(sound.wav())) {
                Ok(player) => player.detach(),
                Err(e) => eprintln!("cannot play {sound:?}: {e}"),
            }
        }
    }
}

#[cfg(not(feature = "audio"))]
struct Audio;

#[cfg(not(feature = "audio"))]
impl Audio {
    fn open() -> Self {
        Audio
    }

    fn play(&self, _: minicraft::sound::Sound) {}
}

#[cfg(all(test, feature = "audio"))]
mod tests {
    use minicraft::sound::Sound::*;

    #[test]
    fn sounds_can_be_decoded() {
        for sound in [PlayerHurt, PlayerDeath, MonsterHurt, Start, Pickup, BossDeath, Craft] {
            let decoder = rodio::Decoder::new(std::io::Cursor::new(sound.wav()));
            let samples = decoder.unwrap_or_else(|e| panic!("{sound:?}: {e}")).count();
            assert!(samples > 1000, "{sound:?} is almost empty");
        }
    }
}
