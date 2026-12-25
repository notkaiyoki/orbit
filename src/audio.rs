//! Audio capture via WASAPI (through `cpal`).
//!
//! Independent system-audio and microphone streams with live mute toggles.
//! When both sources are disabled, no audio threads are spawned at all.

use crate::config::Config;
use crate::encoder::EncoderHandle;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Live audio state shared with the UI thread.
#[derive(Clone)]
pub struct AudioState {
    /// Mute the microphone (inject silence, keep A/V sync).
    pub mic_muted: Arc<AtomicBool>,
    /// Mute system audio.
    pub system_muted: Arc<AtomicBool>,
}

impl AudioState {
    pub fn new() -> Self {
        Self {
            mic_muted: Arc::new(AtomicBool::new(false)),
            system_muted: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// A running audio capture session.
pub struct AudioSession {
    _system_stream: Option<cpal::Stream>,
    _mic_stream: Option<cpal::Stream>,
    pub state: AudioState,
}

impl AudioSession {
    /// Start audio capture according to config. Returns `None` if both sources
    /// are disabled (no threads spawned).
    pub fn start(config: &Config, encoder: EncoderHandle) -> anyhow::Result<Option<Self>> {
        let want_system = config.sound.record_system_audio;
        let want_mic = config.sound.record_mic;

        if !want_system && !want_mic {
            return Ok(None);
        }

        let state = AudioState::new();
        let host = cpal::default_host();

        let system_stream = if want_system {
            let device = host
                .default_output_device()
                .ok_or_else(|| anyhow::anyhow!("no output device"))?;
            let config = device.default_output_config()?;
            let sample_format = config.sample_format();
            let stream_config: cpal::StreamConfig = config.into();
            let enc = encoder.clone();
            let muted = state.system_muted.clone();
            let stream = match sample_format {
                cpal::SampleFormat::F32 => build_stream::<f32>(&device, &stream_config, enc, muted)?,
                cpal::SampleFormat::I16 => build_stream::<i16>(&device, &stream_config, enc, muted)?,
                cpal::SampleFormat::U16 => build_stream::<u16>(&device, &stream_config, enc, muted)?,
                _ => return Err(anyhow::anyhow!("unsupported sample format")),
            };
            stream.play()?;
            Some(stream)
        } else {
            None
        };

        let mic_stream = if want_mic {
            let device = host
                .default_input_device()
                .ok_or_else(|| anyhow::anyhow!("no input device"))?;
            let config = device.default_input_config()?;
            let sample_format = config.sample_format();
            let stream_config: cpal::StreamConfig = config.into();
            let enc = encoder.clone();
            let muted = state.mic_muted.clone();
            let stream = match sample_format {
                cpal::SampleFormat::F32 => build_stream::<f32>(&device, &stream_config, enc, muted)?,
                cpal::SampleFormat::I16 => build_stream::<i16>(&device, &stream_config, enc, muted)?,
                cpal::SampleFormat::U16 => build_stream::<u16>(&device, &stream_config, enc, muted)?,
                _ => return Err(anyhow::anyhow!("unsupported sample format")),
            };
            stream.play()?;
            Some(stream)
        } else {
            None
        };

        Ok(Some(Self {
            _system_stream: system_stream,
            _mic_stream: mic_stream,
            state,
        }))
    }
}

/// Build a cpal input stream that forwards interleaved PCM to the encoder,
/// injecting silence when muted.
fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    encoder: EncoderHandle,
    muted: Arc<AtomicBool>,
) -> anyhow::Result<cpal::Stream>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    let err_fn = |e| log::error!("audio stream error: {e}");

    let stream = device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            if muted.load(Ordering::Relaxed) {
                // Inject silence to preserve A/V sync.
                let silence = vec![0u8; data.len() * std::mem::size_of::<T>()];
                let _ = crate::encoder::send_audio(&encoder, &silence);
                return;
            }
            let pcm = samples_to_pcm(data);
            let _ = crate::encoder::send_audio(&encoder, &pcm);
        },
        err_fn,
        None,
    )?;

    Ok(stream)
}

/// Convert interleaved samples to little-endian 16-bit PCM bytes.
fn samples_to_pcm<T: cpal::SizedSample>(data: &[T]) -> Vec<u8>
where
    f32: cpal::FromSample<T>,
{
    let mut pcm = Vec::with_capacity(data.len() * 2);
    for &sample in data {
        let f: f32 = sample.to_sample();
        let v = (f.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        pcm.extend_from_slice(&v.to_le_bytes());
    }
    pcm
}

/// List available input (microphone) devices.
pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.input_devices()
        .map(|devices| devices.map(|d| d.name().unwrap_or_default()).collect())
        .unwrap_or_default()
}

/// List available output (system) devices.
pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices()
        .map(|devices| devices.map(|d| d.name().unwrap_or_default()).collect())
        .unwrap_or_default()
}
