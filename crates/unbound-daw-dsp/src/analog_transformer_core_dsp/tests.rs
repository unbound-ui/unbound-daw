use super::{AnalogTransformerCore, CoreMaterial, CoreMode, TransformerConfig, TransformerError};

fn build_core(cfg: TransformerConfig) -> AnalogTransformerCore {
    match AnalogTransformerCore::new(cfg) {
        Ok(core) => core,
        Err(_) => loop {},
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = TransformerConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(TransformerError::InvalidSampleRate));
    assert!(
        TransformerError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = TransformerConfig::default();
    cfg.drive_db = 48.0;
    assert_eq!(cfg.validate(), Err(TransformerError::InvalidDriveDb));

    cfg = TransformerConfig::default();
    cfg.sample_rate_hz = 8_000.0;
    cfg.high_rolloff_hz = 5_000.0;
    assert_eq!(cfg.validate(), Err(TransformerError::CutoffAboveNyquist));

    cfg = TransformerConfig::default();
    cfg.wet_mix = 1.5;
    assert_eq!(cfg.validate(), Err(TransformerError::InvalidWetMix));

    cfg = TransformerConfig::default();
    cfg.dc_bias = -1.2;
    assert_eq!(cfg.validate(), Err(TransformerError::InvalidBiasAmount));
}

#[test]
fn material_and_mode_labels_are_non_empty() {
    let materials = [
        CoreMaterial::IronSilicon,
        CoreMaterial::Permalloy,
        CoreMaterial::Amorphous,
        CoreMaterial::NickelIron,
    ];
    for mat in materials {
        assert!(!mat.label_zh().is_empty());
    }
    let modes = [
        CoreMode::LinearClean,
        CoreMode::MagneticWarm,
        CoreMode::HeavySaturate,
    ];
    for mode in modes {
        assert!(!mode.label_zh().is_empty());
    }
}

#[test]
fn core_saturation_compresses_peaks_and_tracks_telemetry() {
    let cfg = TransformerConfig {
        mode: CoreMode::HeavySaturate,
        drive_db: 12.0,
        smoothing_ms: 0.0,
        ..TransformerConfig::default()
    };
    let mut dsp = build_core(cfg);
    for i in 0..256 {
        let phase = (i as f32) * 0.11;
        let sample = (phase.sin() * 1.4).clamp(-1.4, 1.4);
        let out = dsp.process_sample_mono(sample);
        assert!(out.is_finite());
        assert!(out.abs() < 2.0);
    }
    let telemetry = dsp.telemetry();
    assert_eq!(telemetry.processed_frames, 256);
    assert!(telemetry.peak_flux > 0.5);
    assert!(telemetry.peak_output > 0.1);
    assert!(telemetry.harmonic_activity > 0.0);
}

#[test]
fn lf_phase_shift_increases_near_low_frequency() {
    let cfg = TransformerConfig {
        low_freq_hz: 60.0,
        low_phase_amount: 0.85,
        ..TransformerConfig::default()
    };
    let dsp = build_core(cfg);
    let shift_low = dsp.estimate_lf_phase_shift_deg(30.0);
    let shift_mid = dsp.estimate_lf_phase_shift_deg(2_000.0);
    assert!(shift_low.is_ok());
    assert!(shift_mid.is_ok());
    if let (Ok(low), Ok(mid)) = (shift_low, shift_mid) {
        assert!(low > mid);
    }
    assert_eq!(
        dsp.estimate_lf_phase_shift_deg(0.0),
        Err(TransformerError::InvalidQueryFrequency)
    );
}

#[test]
fn sanitizes_non_finite_and_handles_bypass_and_buffer_errors() {
    let cfg = TransformerConfig {
        bypass: true,
        smoothing_ms: 0.0,
        ..TransformerConfig::default()
    };
    let mut dsp = build_core(cfg);
    let (l, r) = dsp.process_frame_stereo(f32::NAN, 0.25);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.25);
    assert_eq!(dsp.telemetry().sanitized_samples, 1);

    let mut left = [0.1_f32, 0.2_f32];
    let mut right = [0.1_f32];
    assert_eq!(
        dsp.process_stereo_block(&mut left, &mut right),
        Err(TransformerError::InvalidBufferLength)
    );
}

#[test]
fn reset_clears_state_and_telemetry() {
    let cfg = TransformerConfig::default();
    let mut dsp = build_core(cfg);
    let _ = dsp.process_sample_mono(0.8);
    assert!(dsp.telemetry().processed_frames > 0);
    dsp.reset();
    let t = dsp.telemetry();
    assert_eq!(t.processed_frames, 0);
    assert_eq!(t.peak_flux, 0.0);
    assert_eq!(t.peak_output, 0.0);
    assert_eq!(t.sanitized_samples, 0);
}
