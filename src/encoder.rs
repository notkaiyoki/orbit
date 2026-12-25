use crate::config::Config;
use std::sync::{Arc, Mutex};
use windows_capture::encoder::{
    AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder,
    VideoSettingsSubType,
};
use windows_capture::frame::Frame;
pub type EncoderHandle = Arc<Mutex<VideoEncoder>>;
pub fn create_encoder(config: &Config, width: u32, height: u32, path: &str) -> anyhow::Result<EncoderHandle> {
    let fps = config.record.target_fps.value();
    let video = VideoSettingsBuilder::new(width, height)
        .sub_type(VideoSettingsSubType::H264)
        .frame_rate(fps)
        .bitrate(bitrate_for(width, height));
    let audio_enabled = config.sound.record_system_audio || config.sound.record_mic;
    let audio = AudioSettingsBuilder::new()
        .sample_rate(config.sound.sample_rate)
        .bitrate(config.sound.bitrate)
        .disabled(!audio_enabled);
    let container = ContainerSettingsBuilder::new();
    let encoder = VideoEncoder::new(video, audio, container, path)?;
    Ok(Arc::new(Mutex::new(encoder)))
}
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
pub fn send_frame(handle: &EncoderHandle, frame: &mut Frame<'_>) -> anyhow::Result<()> {
    let mut encoder = handle.lock().unwrap();
    encoder.send_frame(frame)?;
    Ok(())
}
pub fn send_audio(handle: &EncoderHandle, pcm: &[u8]) -> anyhow::Result<()> {
    let mut encoder = handle.lock().unwrap();
    encoder.send_audio_buffer(pcm, 0)?;
    Ok(())
}
pub fn finish(handle: EncoderHandle) -> anyhow::Result<()> {
    let encoder = Arc::try_unwrap(handle)
        .map_err(|_| anyhow::anyhow!("encoder still has outstanding references"))?
        .into_inner()
        .unwrap();
    encoder.finish()?;
    Ok(())
}
