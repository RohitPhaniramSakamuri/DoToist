//! App-local background music playback.

use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread::{self, JoinHandle};

use anyhow::{Context, Result, bail};

const TUNE_MP3: &[u8] = include_bytes!("../assets/audio/tune.mp3");
const SAMPLE_RATE: &str = "44100";
const CHANNELS: &str = "2";
const CHANNEL_LAYOUT: &str = "stereo";

pub struct MusicPlayer {
    decoder: Option<Child>,
    player: Option<Child>,
    volume: Arc<AtomicU8>,
    stopping: Arc<AtomicBool>,
    pump: Option<JoinHandle<()>>,
    current_volume: u8,
}

impl MusicPlayer {
    pub fn start(volume: u8) -> Result<Self> {
        let tune_path = ensure_tune_file()?;
        let mut decoder = spawn_decoder(&tune_path)?;
        let mut player = match spawn_player() {
            Ok(player) => player,
            Err(err) => {
                stop_child(&mut decoder);
                return Err(err);
            }
        };

        let Some(decoder_stdout) = decoder.stdout.take() else {
            stop_child(&mut decoder);
            stop_child(&mut player);
            bail!("opening ffmpeg PCM output");
        };
        let Some(player_stdin) = player.stdin.take() else {
            stop_child(&mut decoder);
            stop_child(&mut player);
            bail!("opening ffplay PCM input");
        };

        let initial_volume = volume.min(100);
        let volume = Arc::new(AtomicU8::new(initial_volume));
        let stopping = Arc::new(AtomicBool::new(false));
        let pump = Some(spawn_pump(
            decoder_stdout,
            player_stdin,
            Arc::clone(&volume),
            Arc::clone(&stopping),
        ));

        Ok(Self {
            decoder: Some(decoder),
            player: Some(player),
            volume,
            stopping,
            pump,
            current_volume: initial_volume,
        })
    }

    pub fn set_volume(&mut self, volume: u8) {
        let volume = volume.min(100);
        if self.current_volume == volume {
            return;
        }

        self.volume.store(volume, Ordering::Relaxed);
        self.current_volume = volume;
    }

    fn stop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        if let Some(child) = &mut self.decoder {
            let _ = child.kill();
        }
        if let Some(child) = &mut self.player {
            let _ = child.kill();
        }
        if let Some(mut child) = self.decoder.take() {
            let _ = child.wait();
        }
        if let Some(mut child) = self.player.take() {
            let _ = child.wait();
        }
        if let Some(pump) = self.pump.take() {
            let _ = pump.join();
        }
    }
}

fn stop_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

impl Drop for MusicPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_decoder(tune_path: &PathBuf) -> Result<Child> {
    Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-stream_loop",
            "-1",
            "-i",
        ])
        .arg(tune_path)
        .args([
            "-vn",
            "-f",
            "s16le",
            "-acodec",
            "pcm_s16le",
            "-ar",
            SAMPLE_RATE,
            "-ac",
            CHANNELS,
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("starting ffmpeg music decoder")
}

fn spawn_player() -> Result<Child> {
    Command::new("ffplay")
        .args([
            "-nodisp",
            "-loglevel",
            "quiet",
            "-f",
            "s16le",
            "-ar",
            SAMPLE_RATE,
            "-ch_layout",
            CHANNEL_LAYOUT,
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("starting ffplay music output")
}

fn spawn_pump<R, W>(
    mut decoder_stdout: R,
    mut player_stdin: W,
    volume: Arc<AtomicU8>,
    stopping: Arc<AtomicBool>,
) -> JoinHandle<()>
where
    R: Read + Send + 'static,
    W: Write + Send + 'static,
{
    thread::spawn(move || {
        let mut buf = [0u8; 16 * 1024];
        let mut carry = None;

        loop {
            if stopping.load(Ordering::Relaxed) {
                break;
            }

            let Ok(read) = decoder_stdout.read(&mut buf) else {
                break;
            };
            if read == 0 {
                break;
            }

            let mut pcm = merge_carry(&mut carry, &buf[..read]);
            scale_s16le(&mut pcm, volume.load(Ordering::Relaxed));
            if player_stdin.write_all(&pcm).is_err() {
                break;
            }
        }
    })
}

fn merge_carry(carry: &mut Option<u8>, input: &[u8]) -> Vec<u8> {
    let mut pcm = Vec::with_capacity(input.len() + usize::from(carry.is_some()));
    if let Some(byte) = carry.take() {
        pcm.push(byte);
    }
    pcm.extend_from_slice(input);
    if pcm.len() % 2 == 1 {
        *carry = pcm.pop();
    }
    pcm
}

fn scale_s16le(pcm: &mut [u8], volume: u8) {
    for sample in pcm.chunks_exact_mut(2) {
        let value = i16::from_le_bytes([sample[0], sample[1]]);
        let scaled = (value as i32 * volume as i32 / 100).clamp(i16::MIN as i32, i16::MAX as i32);
        sample.copy_from_slice(&(scaled as i16).to_le_bytes());
    }
}

fn ensure_tune_file() -> Result<PathBuf> {
    let mut dir = dirs::cache_dir().context("could not resolve a cache directory")?;
    dir.push("dotoist");
    fs::create_dir_all(&dir).with_context(|| format!("creating music cache dir {dir:?}"))?;

    let path = dir.join("tune.mp3");
    let should_write = fs::read(&path)
        .map(|existing| existing != TUNE_MP3)
        .unwrap_or(true);
    if should_write {
        fs::write(&path, TUNE_MP3).with_context(|| format!("writing music asset {path:?}"))?;
    }
    Ok(path)
}
