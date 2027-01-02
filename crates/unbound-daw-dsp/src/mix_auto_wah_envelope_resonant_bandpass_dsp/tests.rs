use super::{
    AutoWahConfig, AutoWahError, ChannelLinkMode, DriveSaturationMode, EnvelopeDetectorMode,
    FilterTopology, MixAutoWahDsp, SweepDirection, db_to_linear, exp_f64, ln_f64, sqrt_f64,
    tan_pos_clamped,
};

fn build_dsp(config: AutoWahConfig) -> Result<MixAutoWahDsp, AutoWahError> {
    MixAutoWahDsp::new(config)
}

fn approx_sin_test(phase: f64) -> f64 {
    let two_pi = 2.0 * core::f64::consts::PI;
    let mut x = phase;
    while x > core::f64::consts::PI {
        x -= two_pi;
    }
    while x < -core::f64::consts::PI {
        x += two_pi;
    }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 + (x2 * x2) / 120.0 - (x2 * x2 * x2) / 5_040.0
        + (x2 * x2 * x2 * x2) / 362_880.0
        - (x2 * x2 * x2 * x2 * x2) / 39_916_800.0)
}

#[test]
fn pure_core_math_accuracy() {
    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-12);
    assert!((exp_f64(-1.0) - (1.0 / core::f64::consts::E)).abs() < 1.0e-12);
    assert!((ln_f64(1.0)).abs() < 1.0e-12);
    assert!((ln_f64(core::f64::consts::E) - 1.0).abs() < 1.0e-9);
    assert!((sqrt_f64(9.0) - 3.0).abs() < 1.0e-12);
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-11);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-12);
    assert!((db_to_linear(6.020_599_9) - 2.0).abs() < 1.0e-4);
    assert!((tan_pos_clamped(core::f64::consts::FRAC_PI_4) - 1.0).abs() < 1.0e-6);
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut cfg = AutoWahConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidSampleRate));

    cfg = AutoWahConfig {
        min_freq_hz: 10.0,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidMinFrequency));

    let base_min = AutoWahConfig::default().min_freq_hz;
    cfg = AutoWahConfig {
        max_freq_hz: base_min,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidMaxFrequency));

    cfg = AutoWahConfig {
        max_freq_hz: 25_000.0,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidMaxFrequency));

    cfg = AutoWahConfig {
        resonance_q: 0.2,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidResonance));

    cfg = AutoWahConfig {
        attack_ms: 0.1,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidAttackMs));

    cfg = AutoWahConfig {
        release_ms: 5_000.0,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidReleaseMs));

    cfg = AutoWahConfig {
        sensitivity: 0.0,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidSensitivity));

    cfg = AutoWahConfig {
        threshold_db: -80.0,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidThresholdDb));

    cfg = AutoWahConfig {
        drive_db: 30.0,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidDriveDb));

    cfg = AutoWahConfig {
        mix: 1.5,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidMix));

    cfg = AutoWahConfig {
        output_trim_db: 20.0,
        ..Default::default()
    };
    assert_eq!(cfg.validate(), Err(AutoWahError::InvalidOutputTrimDb));
}

#[test]
fn presets_and_zh_labels_are_valid() {
    let presets = [
        AutoWahConfig::default(),
        AutoWahConfig::funk_guitar(48_000.0),
        AutoWahConfig::synth_bass_quack(44_100.0),
        AutoWahConfig::reverse_swell(96_000.0),
        AutoWahConfig::vocal_formant(48_000.0),
    ];
    for preset in presets {
        assert!(preset.validate().is_ok());
        assert!(!preset.topology.label_zh().is_empty());
        assert!(!preset.direction.label_zh().is_empty());
        assert!(!preset.detector_mode.label_zh().is_empty());
        assert!(!preset.link_mode.label_zh().is_empty());
        assert!(!preset.saturation_mode.label_zh().is_empty());
    }
    assert!(!AutoWahError::InvalidSampleRate.message_zh().is_empty());
    assert!(!AutoWahError::InvalidChannelLayout.message_zh().is_empty());
    assert!(!AutoWahError::NonFiniteInput.message_zh().is_empty());
}

#[test]
fn upward_and_downward_envelope_sweep() -> Result<(), AutoWahError> {
    let mut cfg_up = AutoWahConfig::funk_guitar(48_000.0);
    cfg_up.direction = SweepDirection::Up;
    let mut dsp_up = build_dsp(cfg_up)?;

    let mut cfg_down = cfg_up;
    cfg_down.direction = SweepDirection::Down;
    let mut dsp_down = build_dsp(cfg_down)?;

    let low_up = dsp_up.estimated_cutoff_hz(0.0);
    let high_up = dsp_up.estimated_cutoff_hz(1.0);
    assert!(high_up > low_up);

    let low_down = dsp_down.estimated_cutoff_hz(0.0);
    let high_down = dsp_down.estimated_cutoff_hz(1.0);
    assert!(low_down > high_down);

    for i in 0..2_048 {
        let phase = 2.0 * core::f64::consts::PI * 220.0 * (i as f64) / 48_000.0;
        let sample = (0.8 * approx_sin_test(phase)) as f32;
        let _ = dsp_up.process_sample_mono(sample);
        let _ = dsp_down.process_sample_mono(sample);
    }

    let tel_up = dsp_up.telemetry();
    let tel_down = dsp_down.telemetry();
    assert!(tel_up.gate_open);
    assert!(tel_up.cutoff_left_hz > cfg_up.min_freq_hz * 1.5);
    assert!(tel_down.cutoff_left_hz < cfg_down.max_freq_hz * 0.75);
    assert_eq!(tel_up.processed_frames, 2_048);
    Ok(())
}

#[test]
fn silence_keeps_gate_closed_and_returns_zero() -> Result<(), AutoWahError> {
    let mut dsp = build_dsp(AutoWahConfig::default())?;
    for _ in 0..1_024 {
        let (l, r) = dsp.process_sample_stereo(0.0, 0.0);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
    }
    let tel = dsp.telemetry();
    assert!(!tel.gate_open);
    assert_eq!(tel.envelope_left, 0.0);
    assert_eq!(tel.envelope_right, 0.0);
    assert_eq!(tel.processed_frames, 1_024);
    Ok(())
}

#[test]
fn bypass_passes_input_through_unmodified() -> Result<(), AutoWahError> {
    let cfg = AutoWahConfig {
        bypass: true,
        ..Default::default()
    };
    let mut dsp = build_dsp(cfg)?;
    let (l, r) = dsp.process_sample_stereo(0.35, -0.42);
    assert!((l - 0.35).abs() < 1.0e-6);
    assert!((r + 0.42).abs() < 1.0e-6);
    assert!(!dsp.telemetry().gate_open);
    Ok(())
}

#[test]
fn dual_mono_tracks_channels_independently() -> Result<(), AutoWahError> {
    let cfg = AutoWahConfig {
        link_mode: ChannelLinkMode::DualMono,
        ..Default::default()
    };
    let mut dsp = build_dsp(cfg)?;
    for i in 0..1_024 {
        let phase = 2.0 * core::f64::consts::PI * 330.0 * (i as f64) / 48_000.0;
        let left = (0.75 * approx_sin_test(phase)) as f32;
        let _ = dsp.process_sample_stereo(left, 0.0);
    }
    let tel = dsp.telemetry();
    assert!(tel.envelope_left > 0.2);
    assert_eq!(tel.envelope_right, 0.0);
    assert!(tel.cutoff_left_hz > tel.cutoff_right_hz);
    Ok(())
}

#[test]
fn stereo_linked_keeps_both_envelopes_equal() -> Result<(), AutoWahError> {
    let cfg = AutoWahConfig {
        link_mode: ChannelLinkMode::StereoLinked,
        ..Default::default()
    };
    let mut dsp = build_dsp(cfg)?;
    for i in 0..1_024 {
        let phase = 2.0 * core::f64::consts::PI * 330.0 * (i as f64) / 48_000.0;
        let left = (0.75 * approx_sin_test(phase)) as f32;
        let _ = dsp.process_sample_stereo(left, 0.0);
    }
    let tel = dsp.telemetry();
    assert!((tel.envelope_left - tel.envelope_right).abs() < 1.0e-6);
    assert!((tel.cutoff_left_hz - tel.cutoff_right_hz).abs() < 1.0e-3);
    Ok(())
}

#[test]
fn non_finite_sanitization_and_checked_error() -> Result<(), AutoWahError> {
    let mut dsp = build_dsp(AutoWahConfig::default())?;
    let (l, r) = dsp.process_sample_stereo(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert_eq!(dsp.telemetry().non_finite_sanitized_count, 2);

    let mut left_buf = [0.1_f32, f32::NAN];
    let mut right_buf = [0.1_f32, 0.2_f32];
    assert_eq!(
        dsp.process_stereo_checked(&mut left_buf, &mut right_buf),
        Err(AutoWahError::NonFiniteInput)
    );

    let mut short_buf = [0.1_f32];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left_buf, &mut short_buf),
        Err(AutoWahError::InvalidChannelLayout)
    );
    Ok(())
}

#[test]
fn all_topologies_and_saturation_modes_stay_finite() -> Result<(), AutoWahError> {
    let topologies = [
        FilterTopology::StateVariableBandpass,
        FilterTopology::ResonantLowpass,
        FilterTopology::FormantHighpass,
        FilterTopology::NotchWah,
    ];
    let sat_modes = [
        DriveSaturationMode::Clean,
        DriveSaturationMode::SoftTape,
        DriveSaturationMode::WarmTube,
    ];
    let det_modes = [
        EnvelopeDetectorMode::Peak,
        EnvelopeDetectorMode::Rms,
        EnvelopeDetectorMode::Hybrid,
    ];

    for topology in topologies {
        for saturation_mode in sat_modes {
            for detector_mode in det_modes {
                let cfg = AutoWahConfig {
                    topology,
                    saturation_mode,
                    detector_mode,
                    resonance_q: 12.0,
                    drive_db: 9.0,
                    ..Default::default()
                };
                let mut dsp = build_dsp(cfg)?;
                let mut buf = [0.0_f32; 512];
                for (i, slot) in buf.iter_mut().enumerate() {
                    let phase = 2.0 * core::f64::consts::PI * 440.0 * (i as f64) / 48_000.0;
                    *slot = (0.9 * approx_sin_test(phase)) as f32;
                }
                dsp.process_mono_in_place(&mut buf);
                for sample in buf {
                    assert!(sample.is_finite());
                }
            }
        }
    }
    Ok(())
}

#[test]
fn determinism_and_reset_restore_hash() -> Result<(), AutoWahError> {
    let cfg = AutoWahConfig::funk_guitar(48_000.0);
    let mut dsp_a = build_dsp(cfg)?;
    let mut dsp_b = build_dsp(cfg)?;

    let mut left_a = [0.0_f32; 256];
    let mut right_a = [0.0_f32; 256];
    for i in 0..256 {
        let p = 2.0 * core::f64::consts::PI * 260.0 * (i as f64) / 48_000.0;
        left_a[i] = (0.65 * approx_sin_test(p)) as f32;
        right_a[i] = (0.55 * approx_sin_test(p + 0.4)) as f32;
    }
    let mut left_b = left_a;
    let mut right_b = right_a;

    let tel_a = dsp_a.process_stereo_checked(&mut left_a, &mut right_a)?;
    let tel_b = dsp_b.process_stereo_checked(&mut left_b, &mut right_b)?;
    assert_eq!(tel_a.telemetry_hash, tel_b.telemetry_hash);
    assert_eq!(left_a, left_b);
    assert_eq!(right_a, right_b);

    dsp_a.reset();
    let tel_reset = dsp_a.telemetry();
    assert_eq!(tel_reset.processed_frames, 0);
    assert_eq!(tel_reset.envelope_left, 0.0);
    let tel_a2 = dsp_a.process_stereo_checked(&mut left_b, &mut right_b)?;
    assert_eq!(tel_a2.processed_frames, 256);
    Ok(())
}
