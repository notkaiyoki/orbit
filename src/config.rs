//! Orbit configuration schema, serialized to JSON via `serde`.
//!
//! Heavy extras (cursor effects, watermark, webcam, FPS overlay) default to
//! `false` so they cost zero CPU/RAM when disabled.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The complete Orbit configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub capture: CaptureConfig,
    pub record: RecordConfig,
    pub game: GameConfig,
    pub resize: ResizeConfig,
    pub sound: SoundConfig,
    pub gif: GifConfig,
    pub screenshot: ScreenshotConfig,
    pub effects: EffectsConfig,
    pub hotkeys: HotkeysConfig,
    pub watermark: WatermarkConfig,
    pub webcam: WebcamConfig,
    pub time_limit: TimeLimitConfig,
    pub save: SaveConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            capture: CaptureConfig::default(),
            record: RecordConfig::default(),
            game: GameConfig::default(),
            resize: ResizeConfig::default(),
            sound: SoundConfig::default(),
            gif: GifConfig::default(),
            screenshot: ScreenshotConfig::default(),
            effects: EffectsConfig::default(),
            hotkeys: HotkeysConfig::default(),
            watermark: WatermarkConfig::default(),
            webcam: WebcamConfig::default(),
            time_limit: TimeLimitConfig::default(),
            save: SaveConfig::default(),
        }
    }
}

impl Config {
    /// Load config from disk, falling back to defaults on any error.
    pub fn load(path: &PathBuf) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Persist config to disk.
    pub fn save(&self, path: &PathBuf) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}

/// Capture target selection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureConfig {
    /// Capture mode.
    pub mode: CaptureMode,
    /// Selected monitor index (1-based) for `Monitor` mode.
    pub monitor_index: usize,
    /// Selected window HWND (0 = none) for `Window` mode.
    pub window_hwnd: isize,
    /// Selected window title (informational).
    pub window_title: String,
    /// Selected window PID (informational).
    pub window_pid: u32,
    /// Record only the selected app's audio (process loopback).
    pub record_app_audio_only: bool,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            mode: CaptureMode::FullScreen,
            monitor_index: 1,
            window_hwnd: 0,
            window_title: String::new(),
            window_pid: 0,
            record_app_audio_only: false,
        }
    }
}

/// Capture mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureMode {
    FullScreen,
    Region,
    Window,
    Game,
    AudioOnly,
}

impl Default for CaptureMode {
    fn default() -> Self {
        Self::FullScreen
    }
}

/// Record → General settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordConfig {
    /// Include the cursor in the capture. When `false`, `IsCursorCaptureEnabled`
    /// is set to `false` natively so the cursor is never rendered.
    pub include_cursor: bool,
    /// Keyframe interval in seconds.
    pub keyframe_interval: u32,
    /// Clamp capture dimensions to even values (YUV420p compatibility).
    pub even_resolution_clamp: bool,
    /// Multi-core thread limit (`None` = auto; `2` recommended on low-end CPUs).
    pub thread_limit: Option<usize>,
    /// Target FPS.
    pub target_fps: TargetFps,
    /// Hide the control window while recording.
    pub hide_control_window: bool,
}

impl Default for RecordConfig {
    fn default() -> Self {
        Self {
            include_cursor: true,
            keyframe_interval: 5,
            even_resolution_clamp: true,
            thread_limit: Some(2),
            target_fps: TargetFps::Fps30,
            hide_control_window: false,
        }
    }
}

/// Target FPS presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetFps {
    Fps15,
    Fps24,
    Fps30,
    Fps60,
}

impl Default for TargetFps {
    fn default() -> Self {
        Self::Fps30
    }
}

impl TargetFps {
    pub fn value(self) -> u32 {
        match self {
            Self::Fps15 => 15,
            Self::Fps24 => 24,
            Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }
}

/// Record → Game settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GameConfig {
    /// Show an FPS overlay (zero-cost when off).
    pub show_fps_overlay: bool,
    /// Overlay corner.
    pub overlay_corner: Corner,
    /// FPS limit/throttle (`None` = unlimited).
    pub fps_limit: Option<u32>,
    /// Prefer hardware encoding.
    pub hardware_encoding: bool,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            show_fps_overlay: false,
            overlay_corner: Corner::TopRight,
            fps_limit: None,
            hardware_encoding: true,
        }
    }
}

/// Record → Resize settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ResizeConfig {
    /// Preset resolution.
    pub preset: ResizePreset,
    /// Custom width (used when `preset == Custom`).
    pub custom_width: u32,
    /// Custom height (used when `preset == Custom`).
    pub custom_height: u32,
    /// Lock aspect ratio.
    pub lock_aspect_ratio: bool,
    /// Smart window snapping.
    pub smart_snap: bool,
    /// Allow moving the frame live mid-recording.
    pub allow_move_live: bool,
}

impl Default for ResizeConfig {
    fn default() -> Self {
        Self {
            preset: ResizePreset::FullScreen,
            custom_width: 1280,
            custom_height: 720,
            lock_aspect_ratio: true,
            smart_snap: true,
            allow_move_live: false,
        }
    }
}

/// Resize presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResizePreset {
    FullScreen,
    R1280x720,
    R1920x1080,
    R854x480,
    Custom,
}

impl Default for ResizePreset {
    fn default() -> Self {
        Self::FullScreen
    }
}

/// Sound settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundConfig {
    /// Record system (desktop) audio.
    pub record_system_audio: bool,
    /// Record microphone input.
    pub record_mic: bool,
    /// Per-app audio loopback (Windows 10 2004+).
    pub per_app_audio_loopback: bool,
    /// Selected system audio device (empty = default).
    pub system_device: String,
    /// Selected microphone device (empty = default).
    pub mic_device: String,
    /// Mix system + mic simultaneously.
    pub mix_simultaneously: bool,
    /// System audio volume (0.0–1.0).
    pub system_volume: f32,
    /// Mic volume (0.0–1.0).
    pub mic_volume: f32,
    /// Sample rate (44100 or 48000).
    pub sample_rate: u32,
    /// Audio bitrate in bps.
    pub bitrate: u32,
}

impl Default for SoundConfig {
    fn default() -> Self {
        Self {
            record_system_audio: false,
            record_mic: false,
            per_app_audio_loopback: false,
            system_device: String::new(),
            mic_device: String::new(),
            mix_simultaneously: true,
            system_volume: 1.0,
            mic_volume: 1.0,
            sample_rate: 48_000,
            bitrate: 192_000,
        }
    }
}

/// GIF settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GifConfig {
    /// Low FPS target (5–15).
    pub fps: u32,
    /// Color quantization/dithering.
    pub dithering: bool,
    /// Loop count (0 = infinite).
    pub loop_count: u32,
}

impl Default for GifConfig {
    fn default() -> Self {
        Self {
            fps: 10,
            dithering: true,
            loop_count: 0,
        }
    }
}

/// Screenshot settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenshotConfig {
    /// Include cursor in screenshots.
    pub include_cursor: bool,
    /// Output format.
    pub format: ImageFormat,
    /// JPEG quality (1–100).
    pub jpeg_quality: u8,
}

impl Default for ScreenshotConfig {
    fn default() -> Self {
        Self {
            include_cursor: false,
            format: ImageFormat::Png,
            jpeg_quality: 90,
        }
    }
}

/// Screenshot image format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Bmp,
}

impl Default for ImageFormat {
    fn default() -> Self {
        Self::Png
    }
}

/// Cursor effects settings (all disabled by default → no mouse hooks).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectsConfig {
    /// Master enable toggle. When `false`, no mouse hooks are installed.
    pub enabled: bool,
    /// Cursor scale percentage.
    pub cursor_scale: u32,
    /// Left-click ripple.
    pub left_click_ripple: RippleConfig,
    /// Right-click ripple.
    pub right_click_ripple: RippleConfig,
    /// Cursor highlight circle.
    pub highlight: HighlightConfig,
}

impl Default for EffectsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            cursor_scale: 100,
            left_click_ripple: RippleConfig::default(),
            right_click_ripple: RippleConfig::default(),
            highlight: HighlightConfig::default(),
        }
    }
}

/// Ripple effect configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RippleConfig {
    pub enabled: bool,
    pub color: [u8; 3],
    pub radius: u32,
    pub duration_ms: u32,
}

impl Default for RippleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            color: [0, 0, 248],
            radius: 40,
            duration_ms: 400,
        }
    }
}

/// Cursor highlight circle configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HighlightConfig {
    pub enabled: bool,
    pub color: [u8; 3],
    pub radius: u32,
    pub opacity: f32,
}

impl Default for HighlightConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            color: [0, 0, 248],
            radius: 30,
            opacity: 0.5,
        }
    }
}

/// Hotkey configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeysConfig {
    pub start_stop: HotkeyBinding,
    pub pause_resume: HotkeyBinding,
    pub toggle_mic: HotkeyBinding,
    pub toggle_system_sound: HotkeyBinding,
    pub screenshot: HotkeyBinding,
    pub toggle_fps_overlay: HotkeyBinding,
    pub reset_target: HotkeyBinding,
}

impl Default for HotkeysConfig {
    fn default() -> Self {
        Self {
            start_stop: HotkeyBinding::new(true, "F2"),
            pause_resume: HotkeyBinding::new(true, "Shift+F2"),
            toggle_mic: HotkeyBinding::new(true, "F4"),
            toggle_system_sound: HotkeyBinding::new(true, "F5"),
            screenshot: HotkeyBinding::new(true, "F3"),
            toggle_fps_overlay: HotkeyBinding::new(false, ""),
            reset_target: HotkeyBinding::new(false, ""),
        }
    }
}

/// A single hotkey binding.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyBinding {
    pub enabled: bool,
    /// Human-readable keybind string (e.g. "F2", "Shift+F2").
    pub key: String,
}

impl HotkeyBinding {
    pub fn new(enabled: bool, key: &str) -> Self {
        Self {
            enabled,
            key: key.to_string(),
        }
    }
}

/// Watermark settings (disabled by default).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WatermarkConfig {
    pub enabled: bool,
    /// Path to a PNG image.
    pub image_path: String,
    /// Opacity (0.0–1.0).
    pub opacity: f32,
    /// Corner anchor.
    pub corner: Corner,
    /// X pixel offset.
    pub offset_x: i32,
    /// Y pixel offset.
    pub offset_y: i32,
}

impl Default for WatermarkConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            image_path: String::new(),
            opacity: 1.0,
            corner: Corner::BottomRight,
            offset_x: 16,
            offset_y: 16,
        }
    }
}

/// Webcam picture-in-picture settings (disabled by default).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WebcamConfig {
    pub enabled: bool,
    pub device_index: usize,
    pub size: u32,
    pub corner: Corner,
    pub padding: u32,
}

impl Default for WebcamConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            device_index: 0,
            size: 240,
            corner: Corner::BottomRight,
            padding: 16,
        }
    }
}

/// Time limit settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TimeLimitConfig {
    /// Enable auto-stop timer.
    pub enabled: bool,
    /// Max duration in seconds.
    pub max_duration_secs: u64,
    /// Action on finish.
    pub on_finish: FinishAction,
}

impl Default for TimeLimitConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_duration_secs: 3600,
            on_finish: FinishAction::StopOnly,
        }
    }
}

/// Action to take when the time limit is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FinishAction {
    StopOnly,
    CloseApp,
}

impl Default for FinishAction {
    fn default() -> Self {
        Self::StopOnly
    }
}

/// Save settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveConfig {
    /// Output folder path.
    pub output_folder: String,
    /// Timestamped filename template (supports `{timestamp}`).
    pub filename_template: String,
    /// Auto-save/finalize on exit or SIGINT.
    pub auto_finalize: bool,
}

impl Default for SaveConfig {
    fn default() -> Self {
        Self {
            output_folder: default_output_folder(),
            filename_template: "orbit_{timestamp}.mp4".to_string(),
            auto_finalize: true,
        }
    }
}

/// A screen corner anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Default for Corner {
    fn default() -> Self {
        Self::TopRight
    }
}

fn default_output_folder() -> String {
    std::env::var("USERPROFILE")
        .map(|p| format!("{p}\\Videos\\Orbit"))
        .unwrap_or_else(|_| ".".to_string())
}
