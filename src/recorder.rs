//! Recorder orchestration: ties capture, encoding, and audio together.

use crate::audio::AudioSession;
use crate::capture::CaptureSession;
use crate::config::Config;
use crate::encoder::{self, EncoderHandle};
use std::path::PathBuf;
use std::time::Instant;

/// The recording state machine.
pub struct Recorder {
    config: Config,
    capture: Option<CaptureSession>,
    audio: Option<AudioSession>,
    encoder: Option<EncoderHandle>,
    output_path: Option<PathBuf>,
    started_at: Option<Instant>,
    paused: bool,
}

impl Recorder {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            capture: None,
            audio: None,
            encoder: None,
            output_path: None,
            started_at: None,
            paused: false,
        }
    }

    pub fn is_recording(&self) -> bool {
        self.capture.is_some()
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Start recording. Returns the output path.
    pub fn start(&mut self) -> anyhow::Result<PathBuf> {
        if self.is_recording() {
            return Err(anyhow::anyhow!("already recording"));
        }

        let path = self.build_output_path();
        let (width, height) = self.resolve_dimensions();

        let encoder = encoder::create_encoder(&self.config, width, height, path.to_str().unwrap())?;

        // Start audio first (if enabled), then capture.
        let audio = AudioSession::start(&self.config, encoder.clone())?;
        let capture = CaptureSession::start(&self.config, encoder.clone())?;

        self.encoder = Some(encoder);
        self.audio = audio;
        self.capture = Some(capture);
        self.output_path = Some(path.clone());
        self.started_at = Some(Instant::now());
        self.paused = false;

        Ok(path)
    }

    /// Stop recording and finalize the file.
    pub fn stop(&mut self) -> anyhow::Result<PathBuf> {
        let path = self
            .output_path
            .clone()
            .ok_or_else(|| anyhow::anyhow!("not recording"))?;

        // Stop capture (drops the frame source).
        if let Some(mut capture) = self.capture.take() {
            capture.stop();
        }

        // Drop audio streams.
        self.audio = None;

        // Finalize the encoder (flushes the container to disk).
        if let Some(encoder) = self.encoder.take() {
            encoder::finish(encoder)?;
        }

        self.started_at = None;
        self.paused = false;

        Ok(path)
    }

    /// Pause or resume recording.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if let Some(capture) = &self.capture {
            capture.set_paused(paused);
        }
    }

    /// Toggle the microphone mute live.
    pub fn toggle_mic_mute(&mut self) {
        if let Some(audio) = &self.audio {
            let muted = audio.state.mic_muted.load(std::sync::atomic::Ordering::Relaxed);
            audio
                .state
                .mic_muted
                .store(!muted, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Toggle the system audio mute live.
    pub fn toggle_system_mute(&mut self) {
        if let Some(audio) = &self.audio {
            let muted = audio
                .state
                .system_muted
                .load(std::sync::atomic::Ordering::Relaxed);
            audio
                .state
                .system_muted
                .store(!muted, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Elapsed recording time.
    pub fn elapsed(&self) -> std::time::Duration {
        self.started_at
            .map(|t| t.elapsed())
            .unwrap_or_default()
    }

    /// Check if the time limit has been reached.
    pub fn time_limit_reached(&self) -> bool {
        if !self.config.time_limit.enabled {
            return false;
        }
        self.elapsed().as_secs() >= self.config.time_limit.max_duration_secs
    }

    /// Resolve the target capture dimensions from config.
    fn resolve_dimensions(&self) -> (u32, u32) {
        use crate::config::ResizePreset;
        let (w, h) = match self.config.resize.preset {
            ResizePreset::FullScreen => {
                // Use the primary monitor's native resolution.
                if let Ok(monitor) = windows_capture::monitor::Monitor::primary() {
                    (
                        monitor.width().unwrap_or(1920) as u32,
                        monitor.height().unwrap_or(1080) as u32,
                    )
                } else {
                    (1920, 1080)
                }
            }
            ResizePreset::R1280x720 => (1280, 720),
            ResizePreset::R1920x1080 => (1920, 1080),
            ResizePreset::R854x480 => (854, 480),
            ResizePreset::Custom => (self.config.resize.custom_width, self.config.resize.custom_height),
        };

        // Clamp to even dimensions for YUV420p compatibility.
        if self.config.record.even_resolution_clamp {
            (w & !1, h & !1)
        } else {
            (w, h)
        }
    }

    /// Build a timestamped output path.
    fn build_output_path(&self) -> PathBuf {
        let now = chrono_now();
        let filename = self
            .config
            .save
            .filename_template
            .replace("{timestamp}", &now);
        PathBuf::from(&self.config.save.output_folder).join(filename)
    }
}

/// Format the current time as `YYYYMMDD_HHMMSS`.
fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let days = secs / 86400;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (y, mo, d) = civil_from_days(days as i64);
    format!("{y:04}{mo:02}{d:02}_{h:02}{m:02}{s:02}")
}

/// Convert days-since-epoch to (year, month, day) — Howard Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
