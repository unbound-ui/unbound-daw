pub mod classifier;
pub mod envelope;
pub mod key;
pub mod loudness;
pub mod spectral;
pub mod tempo;
pub mod transients;
pub mod types;

#[cfg(test)]
mod tests;

pub use loudness::{estimate_true_peak_dbfs, measure_loudness};
pub use types::{
    DEFAULT_MAX_BPM, DEFAULT_MAX_TRANSIENTS, DEFAULT_MIN_BPM, DEFAULT_MIN_TRANSIENT_GAP_MS,
    DEFAULT_TRANSIENT_SENSITIVITY, FeatureAnalysisConfig, FeatureAnalyzerError, KeyEstimate,
    LoopClassification, LoudnessMeasurement, MAX_ALLOWED_BPM, MAX_CHANNELS, MAX_SAMPLE_RATE_HZ,
    MIN_ALLOWED_BPM, MIN_CHANNELS, MIN_SAMPLE_RATE_HZ, SILENCE_FLOOR_DB, SampleAudioFeatures,
    SpectralProfile, TempoEstimate, TransientMarker, pitch_class_slug,
};

use std::collections::BTreeSet;

pub fn analyze_interleaved_pcm(
    pcm: &[f32],
    config: &FeatureAnalysisConfig,
) -> Result<SampleAudioFeatures, FeatureAnalyzerError> {
    config.validate()?;
    if pcm.is_empty() {
        return Err(FeatureAnalyzerError::EmptyInput);
    }

    let ch_count = usize::from(config.channels);
    if !pcm.len().is_multiple_of(ch_count) {
        return Err(FeatureAnalyzerError::MisalignedInterleavedBuffer {
            samples: pcm.len(),
            channels: config.channels,
        });
    }

    for (index, &sample) in pcm.iter().enumerate() {
        if !sample.is_finite() {
            return Err(FeatureAnalyzerError::NonFiniteInput { index });
        }
    }

    let frames = pcm.len() / ch_count;
    let duration_ms = ((frames as f64 / f64::from(config.sample_rate_hz)) * 1000.0)
        .round()
        .clamp(0.0, f64::from(u32::MAX)) as u32;

    let env = envelope::extract_envelope(pcm, config.sample_rate_hz, config.channels);
    let loud = loudness::measure_loudness(&env.channels, config.sample_rate_hz);
    let tempo_est = tempo::detect_tempo(&env.osf, env.osf_rate_hz, config.min_bpm, config.max_bpm);
    let key_est = key::detect_key(&env.dc_removed_mono, config.sample_rate_hz);
    let spec = spectral::analyze_spectral(
        &env.dc_removed_mono,
        config.sample_rate_hz,
        env.crest_factor,
    );
    let transient_list = transients::extract_transients(
        &env.hf_flux,
        env.hop_samples,
        config.sample_rate_hz,
        config.transient_sensitivity,
        config.min_transient_gap_ms,
        config.max_transients,
    );
    let loop_cls = classifier::classify_loop(
        duration_ms,
        env.peak_rms,
        env.tail_rms,
        &tempo_est,
        transient_list.len(),
    );

    let mut features = SampleAudioFeatures {
        duration_ms,
        bpm: tempo_est.bpm,
        bpm_confidence: tempo_est.confidence,
        key_pitch_class: key_est.pitch_class,
        key_is_minor: key_est.is_minor,
        key_confidence: key_est.confidence,
        integrated_lufs: loud.integrated_lufs,
        peak_dbfs: loud.sample_peak_dbfs,
        is_loop: loop_cls.is_loop,
        loop_confidence: loop_cls.confidence,
        brightness_norm: spec.brightness_norm,
        punch_norm: spec.punch_norm,
        spectral_flatness: spec.spectral_flatness,
        transients: transient_list,
        auto_tags: BTreeSet::new(),
    };
    features.auto_tags = classifier::build_auto_tags(&features, &spec);

    Ok(features)
}
