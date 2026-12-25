//! Orbit — a lightweight, ultra-low-RAM native Windows recorder.

// Build as a GUI subsystem app: no console window is created on launch.
#![windows_subsystem = "windows"]

mod audio;
mod capture;
mod config;
mod encoder;
mod recorder;
mod ui;
mod updater;

use config::Config;
use std::path::PathBuf;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let config_path = config_path();
    let config = Config::load(&config_path);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([440.0, 600.0])
            .with_min_inner_size([380.0, 460.0])
            .with_title("Orbit")
            .with_icon(load_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "Orbit",
        options,
        Box::new(move |cc| {
            ui::apply_theme(&cc.egui_ctx);
            Ok(Box::new(ui::OrbitApp::new(config, config_path)))
        }),
    )
}

/// Load the embedded Orbit icon for the window title bar / taskbar.
fn load_icon() -> egui::IconData {
    let bytes = include_bytes!("logo.ico");
    if let Some((w, h, rgba)) = decode_icon_rgba(bytes) {
        return egui::IconData { rgba, width: w, height: h };
    }
    egui::IconData::default()
}

/// Decode the largest image from an `.ico` container as `(width, height, rgba)`.
pub fn decode_icon_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    use std::io::Cursor;

    let mut cur = Cursor::new(bytes);
    let mut header = [0u8; 6];
    std::io::Read::read_exact(&mut cur, &mut header).ok()?;

    let count = u16::from_le_bytes([header[4], header[5]]) as usize;
    let mut best: Option<(u32, u32, Vec<u8>)> = None;

    for _ in 0..count {
        let mut entry = [0u8; 16];
        std::io::Read::read_exact(&mut cur, &mut entry).ok()?;
        let w = if entry[0] == 0 { 256 } else { entry[0] as u32 };
        let h = if entry[1] == 0 { 256 } else { entry[1] as u32 };
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;

        if offset + size > bytes.len() {
            continue;
        }
        let data = &bytes[offset..offset + size];

        // Prefer PNG entries (modern icons); fall back to BMP.
        let is_png = data.len() >= 8 && &data[0..8] == b"\x89PNG\r\n\x1a\n";
        let decoded = if is_png {
            decode_png(data)
        } else {
            decode_bmp(data, w, h)
        };

        if let Some((rw, rh, rgba)) = decoded {
            let score = rw * rh;
            if best.as_ref().map(|(bw, bh, _)| score > *bw * *bh).unwrap_or(true) {
                best = Some((rw, rh, rgba));
            }
        }
    }

    best
}

fn decode_png(data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(data).ok()?.to_rgba8();
    let (w, h) = (img.width(), img.height());
    Some((w, h, img.into_raw()))
}

fn decode_bmp(data: &[u8], w: u32, h: u32) -> Option<(u32, u32, Vec<u8>)> {
    // ICO BMP entries are 32-bit BGRA with a BITMAPINFOHEADER (40 bytes) and
    // bottom-up rows. Convert BGRA -> RGBA.
    if data.len() < 40 {
        return None;
    }
    let header_size = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    if header_size < 40 {
        return None;
    }
    let bpp = u16::from_le_bytes([data[14], data[15]]);
    if bpp != 32 {
        return None;
    }
    let pixel_offset = header_size;
    let row_bytes = (w * 4) as usize;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let src_row = pixel_offset + ((h - 1 - y) as usize) * row_bytes;
        let dst_row = (y as usize) * row_bytes;
        for x in 0..w as usize {
            let s = src_row + x * 4;
            let d = dst_row + x * 4;
            // BGRA -> RGBA
            rgba[d] = data[s + 2];
            rgba[d + 1] = data[s + 1];
            rgba[d + 2] = data[s];
            rgba[d + 3] = data[s + 3];
        }
    }
    Some((w, h, rgba))
}

fn config_path() -> PathBuf {
    std::env::var("APPDATA")
        .map(|p| PathBuf::from(p).join("Orbit").join("config.json"))
        .unwrap_or_else(|_| PathBuf::from("orbit_config.json"))
}
