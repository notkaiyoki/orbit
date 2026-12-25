use crate::config::{CaptureMode, Config};
use crate::encoder::EncoderHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DrawBorderSettings, MinimumUpdateIntervalSettings,
    SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;
static ENCODER_SLOT: OnceLock<EncoderHandle> = OnceLock::new();
static STATE_SLOT: OnceLock<CaptureState> = OnceLock::new();
#[derive(Clone)]
pub struct CaptureState {
    pub stop_requested: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
}
impl CaptureState {
    pub fn new() -> Self {
        Self {
            stop_requested: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
        }
    }
}
struct CaptureHandler {
    encoder: EncoderHandle,
    state: CaptureState,
}
impl GraphicsCaptureApiHandler for CaptureHandler {
    type Flags = ();
    type Error = anyhow::Error;
    fn new(_ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let encoder = ENCODER_SLOT
            .get()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("encoder not initialized"))?;
        let state = STATE_SLOT
            .get()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("state not initialized"))?;
        Ok(Self { encoder, state })
    }
    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        capture_control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.state.stop_requested.load(Ordering::Relaxed) {
            capture_control.stop();
            return Ok(());
        }
        if self.state.paused.load(Ordering::Relaxed) {
            return Ok(());
        }
        crate::encoder::send_frame(&self.encoder, frame)?;
        Ok(())
    }
    fn on_closed(&mut self) -> Result<(), Self::Error> {
        self.state.stop_requested.store(true, Ordering::Relaxed);
        Ok(())
    }
}
pub struct CaptureSession {
    thread: Option<JoinHandle<()>>,
    state: CaptureState,
}
impl CaptureSession {
    pub fn start(config: &Config, encoder: EncoderHandle) -> anyhow::Result<Self> {
        let state = CaptureState::new();
        let cursor = if config.record.include_cursor {
            CursorCaptureSettings::WithCursor
        } else {
            CursorCaptureSettings::WithoutCursor
        };
        let _ = ENCODER_SLOT.set(encoder);
        let _ = STATE_SLOT.set(state.clone());
        let config = config.clone();
        let thread = std::thread::Builder::new()
            .name("orbit-capture".to_string())
            .spawn(move || {
                let settings = match build_settings(&config, cursor) {
                    Ok(s) => s,
                    Err(e) => {
                        log::error!("failed to build capture settings: {e}");
                        return;
                    }
                };
                if let Err(e) = CaptureHandler::start(settings) {
                    log::error!("capture failed: {e}");
                }
            })?;
        Ok(Self {
            thread: Some(thread),
            state,
        })
    }
    pub fn stop(&mut self) {
        self.state.stop_requested.store(true, Ordering::Relaxed);
    }
    pub fn set_paused(&self, paused: bool) {
        self.state.paused.store(paused, Ordering::Relaxed);
    }
}
impl Drop for CaptureSession {
    fn drop(&mut self) {
        self.state.stop_requested.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
fn build_settings(
    config: &Config,
    cursor: CursorCaptureSettings,
) -> anyhow::Result<Settings<(), windows_capture::settings::GraphicsCaptureItemType>> {
    let item = match config.capture.mode {
        CaptureMode::FullScreen | CaptureMode::Game | CaptureMode::Region => {
            let monitor = if config.capture.monitor_index > 1 {
                Monitor::from_index(config.capture.monitor_index)?
            } else {
                Monitor::primary()?
            };
            monitor.try_into()?
        }
        CaptureMode::Window => {
            if config.capture.window_hwnd != 0 {
                let window = Window::from_raw_hwnd(config.capture.window_hwnd as *mut std::ffi::c_void);
                window.try_into()?
            } else {
                let window = Window::foreground()?;
                window.try_into()?
            }
        }
        CaptureMode::AudioOnly => {
            let monitor = Monitor::primary()?;
            monitor.try_into()?
        }
    };
    Ok(Settings::new(
        item,
        cursor,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        windows_capture::settings::DirtyRegionSettings::Default,
        ColorFormat::Bgra8,
        (),
    ))
}
pub fn enumerate_windows() -> Vec<(isize, String, u32)> {
    let mut result = Vec::new();
    if let Ok(windows) = Window::enumerate() {
        for w in windows {
            let hwnd = w.as_raw_hwnd() as isize;
            let title = w.title().unwrap_or_default();
            let pid = w.process_id().unwrap_or(0);
            if !title.is_empty() {
                result.push((hwnd, title, pid));
            }
        }
    }
    result
}
pub fn enumerate_monitors() -> Vec<String> {
    if let Ok(monitors) = Monitor::enumerate() {
        monitors
            .iter()
            .enumerate()
            .map(|(i, m)| format!("Monitor {} — {}", i + 1, m.name().unwrap_or_default()))
            .collect()
    } else {
        vec!["Primary Monitor".to_string()]
    }
}
