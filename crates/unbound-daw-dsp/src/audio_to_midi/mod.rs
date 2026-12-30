pub mod config;
pub mod drums;
pub mod harmony;
pub mod melody;
pub mod quantize;

#[cfg(test)]
mod tests;

pub use config::{
    AudioToMidiConfig, AudioToMidiError, AudioToMidiMode, AudioToMidiPreview, AudioToMidiResult,
    DEFAULT_MAX_POLYPHONY, DEFAULT_MIN_NOTE_DURATION_TICKS, DEFAULT_QUANTIZE_STRENGTH,
    DEFAULT_SENSITIVITY, DEFAULT_TARGET_BPM_MILLI, DetectedTransient, DrumHitKind,
    GM_DRUM_CLOSED_HIHAT, GM_DRUM_KICK, GM_DRUM_MID_TOM, GM_DRUM_OPEN_HIHAT, GM_DRUM_SNARE,
    MAX_MAX_POLYPHONY, MAX_SAMPLE_RATE_HZ, MIN_MAX_POLYPHONY, MIN_SAMPLE_RATE_HZ,
    PreviewNoteSummary, QuantizeGrid, frames_to_ticks, seconds_to_ticks, ticks_to_seconds,
    validate_sample_rate,
};
pub use quantize::quantize_tick;

use config::sanitize_mono;
use drums::extract_drums;
use harmony::extract_harmony;
use melody::extract_melody;
use quantize::{build_midi_clip_and_preview, postprocess_notes};

pub fn extract_audio_to_midi(
    samples: &[f32],
    sample_rate_hz: u32,
    config: &AudioToMidiConfig,
) -> Result<AudioToMidiResult, AudioToMidiError> {
    if samples.is_empty() {
        return Err(AudioToMidiError::EmptyAudio);
    }
    validate_sample_rate(sample_rate_hz)?;
    config.validate()?;

    let mono = sanitize_mono(samples);
    let duration_seconds = (mono.len() as f64) / f64::from(sample_rate_hz);
    let audio_total_ticks = frames_to_ticks(mono.len(), sample_rate_hz, config.target_bpm_milli);

    let (raw_notes, transients) = match config.mode {
        AudioToMidiMode::Drums => extract_drums(&mono, sample_rate_hz, config),
        AudioToMidiMode::Melody => extract_melody(&mono, sample_rate_hz, config),
        AudioToMidiMode::Harmony => extract_harmony(&mono, sample_rate_hz, config),
    };

    let processed = postprocess_notes(raw_notes, config);
    let (clip, preview) = build_midi_clip_and_preview(
        &processed,
        audio_total_ticks,
        duration_seconds,
        transients.len(),
        config,
    )?;

    Ok(AudioToMidiResult {
        clip,
        transients,
        preview,
    })
}

pub fn extract_stereo_to_midi(
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
    config: &AudioToMidiConfig,
) -> Result<AudioToMidiResult, AudioToMidiError> {
    if left.len() != right.len() {
        return Err(AudioToMidiError::StereoLengthMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    let mono: Vec<f32> = left
        .iter()
        .zip(right.iter())
        .map(|(&l, &r)| 0.5 * (l + r))
        .collect();
    extract_audio_to_midi(&mono, sample_rate_hz, config)
}
