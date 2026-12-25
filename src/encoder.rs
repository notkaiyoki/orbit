//! Hardware-first H.264 encoding via Windows Media Foundation.
//!
//! Uses `windows-capture`'s `VideoEncoder`, which drives Media Foundation's
//! hardware encoder (Intel QuickSync / NVENC / AMF) when available. Frames are
//! passed as Direct3D surfaces (zero-copy) or raw BGRA buffers.

use crate::config::Config;
use std::sync::{Arc, Mutex};
use windows_capture::encoder::{
    AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder,
    VideoSettingsSubType,
};
use windows_capture::frame::Frame;

/// A shared, thread-safe handle to the encoder.
pub type EncoderHandle = Arc<Mutex<VideoEncoder>>;

/// Create a new encoder writing to `path`, configured from `config`.
pub fn create_encoder(config: &Config, width: u32, height: u32, path: &str) -> anyhow::Result<EncoderHandle> {
    let fps = config.record.target_fps.value();

    let video = VideoSettingsBuilder::new(width, height)
        .sub_type(VideoSettingsSubType::H264)
        .frame_rate(fps)
        .bitrate(bitrate_for(width, height));

    // Audio is enabled only if either source is on.
    let audio_enabled = config.sound.record_system_audio || config.sound.record_mic;
    let audio = AudioSettingsBuilder::new()
        .sample_rate(config.sound.sample_rate)
        .bitrate(config.sound.bitrate)
        .disabled(!audio_enabled);

    let container = ContainerSettingsBuilder::new();

    let encoder = VideoEncoder::new(video, audio, container, path)?;
    Ok(Arc::new(Mutex::new(encoder)))
}

/// Choose a sensible bitrate for the resolution.
fn bitrate_for(width: u32, height: u32) -> u32 {
    let pixels = width * height;
    if pixels >= 1920 * 1080 {
        8_000_000
    } else if pixels >= 1280 * 720 {
        5_000_000
    } else {
        2_500_000
    }
}

/// Send a captured frame to the encoder (zero-copy DirectX path).
pub fn send_frame(handle: &EncoderHandle, frame: &mut Frame<'_>) -> anyhow::Result<()> {
    let mut encoder = handle.lock().unwrap();
    encoder.send_frame(frame)?;
    Ok(())
}

/// Send interleaved PCM audio to the encoder.
pub fn send_audio(handle: &EncoderHandle, pcm: &[u8]) -> anyhow::Result<()> {
    let mut encoder = handle.lock().unwrap();
    encoder.send_audio_buffer(pcm, 0)?;
    Ok(())
}

/// Finalize the container and flush to disk.
pub fn finish(handle: EncoderHandle) -> anyhow::Result<()> {
    let encoder = Arc::try_unwrap(handle)
        .map_err(|_| anyhow::anyhow!("encoder still has outstanding references"))?
        .into_inner()
        .unwrap();
    encoder.finish()?;
    Ok(())
}
