use super::*;

fn sine_phase(frame: usize, freq_hz: f64, sample_rate: f64) -> f64 {
    let cycles = (frame as f64) * freq_hz / sample_rate;
    let frac = cycles - (cycles as i64 as f64);
    let angle = frac * TWO_PI - core::f64::consts::PI;
    let x = angle;
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1_i32;
    while n <= 10 {
        term *= -x2 / (((2 * n) * (2 * n + 1)) as f64);
        sum += term;
        n += 1;
    }
    -sum
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut cfg = UpwardDensityConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 4_000.0;
    assert_eq!(cfg.validate(), Err(UpwardDensityError::InvalidSampleRate));

    cfg = UpwardDensityConfig::default();
    cfg.floor_db = -24.0;
    cfg.threshold_db = -30.0;
    assert_eq!(cfg.validate(), Err(UpwardDensityError::FloorAboveThreshold));

    cfg = UpwardDensityConfig::default();
    cfg.ratio = 25.0;
    assert_eq!(cfg.validate(), Err(UpwardDensityError::InvalidRatio));

    cfg = UpwardDensityConfig::default();
    cfg.parallel_mix = 1.2;
    assert_eq!(cfg.validate(), Err(UpwardDensityError::InvalidMix));

    cfg = UpwardDensityConfig::default();
    cfg.safety_ceiling_db = 0.5;
    assert_eq!(cfg.validate(), Err(UpwardDensityError::InvalidCeilingDb));

    cfg = UpwardDensityConfig::default();
    cfg.sidechain_hpf_hz = f64::NAN;
    assert_eq!(
        cfg.validate(),
        Err(UpwardDensityError::InvalidSidechainHpfHz)
    );
}

#[test]
fn error_messages_are_chinese() {
    let errs = [
        UpwardDensityError::InvalidSampleRate,
        UpwardDensityError::InvalidThresholdDb,
        UpwardDensityError::InvalidFloorDb,
        UpwardDensityError::FloorAboveThreshold,
        UpwardDensityError::InvalidRatio,
        UpwardDensityError::InvalidKneeDb,
        UpwardDensityError::InvalidMaxBoostDb,
        UpwardDensityError::InvalidTimeMs,
        UpwardDensityError::InvalidRmsWindowMs,
        UpwardDensityError::InvalidMix,
        UpwardDensityError::InvalidGainDb,
        UpwardDensityError::InvalidStereoLink,
        UpwardDensityError::InvalidSidechainHpfHz,
        UpwardDensityError::InvalidCeilingDb,
        UpwardDensityError::InvalidBlockLength,
    ];
    for err in errs {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn all_presets_are_valid() {
    let presets = [
        DensityPreset::VocalMicroDetail,
        DensityPreset::DrumRoomDensity,
        DensityPreset::AcousticSparkle,
        DensityPreset::MasterLowLevelGlue,
        DensityPreset::GentleBroadcastLift,
    ];
    for preset in presets {
        let cfg = UpwardDensityConfig::from_preset(preset, 48_000.0);
        assert!(cfg.is_ok());
    }
}

#[test]
fn upward_curve_boosts_low_level_and_gates_floor() {
    let cfg = UpwardDensityConfig {
        threshold_db: -24.0,
        floor_db: -66.0,
        ratio: 2.5,
        knee_db: 6.0,
        max_boost_db: 12.0,
        ..UpwardDensityConfig::default()
    };

    let boost_above = compute_upward_boost_db(-10.0, &cfg);
    assert!(boost_above.abs() < 1.0e-9);

    let boost_below = compute_upward_boost_db(-40.0, &cfg);
    assert!(boost_below > 5.0 && boost_below <= cfg.max_boost_db);

    let boost_at_floor = compute_upward_boost_db(-66.0, &cfg);
    assert!(boost_at_floor.abs() < 1.0e-9);

    let boost_under_floor = compute_upward_boost_db(-90.0, &cfg);
    assert!(boost_under_floor.abs() < 1.0e-9);

    let boost_zero = compute_upward_boost_db(f64::NAN, &cfg);
    assert!(boost_zero.abs() < 1.0e-9);
}

#[test]
fn low_level_signal_increases_rms_and_density() {
    let cfg = UpwardDensityConfig {
        sample_rate: 48_000.0,
        threshold_db: -18.0,
        floor_db: -72.0,
        ratio: 3.0,
        knee_db: 4.0,
        max_boost_db: 14.0,
        attack_ms: 4.0,
        release_ms: 60.0,
        rms_window_ms: 10.0,
        parallel_mix: 1.0,
        saturation_mode: DensitySaturationMode::Bypass,
        density_drive_db: 0.0,
        sidechain_hpf_hz: 0.0,
        ..UpwardDensityConfig::default()
    };
    let mut dsp = match UpwardCompressorParallelDensityDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let amp = db_to_lin_f64(-36.0);
    let frames = 4_800_usize;
    let mut i = 0_usize;
    while i < frames {
        let s = amp * sine_phase(i, 440.0, 48_000.0);
        let (out_l, out_r) = dsp.process_frame(s, s);
        assert!(out_l.is_finite() && out_r.is_finite());
        i += 1;
    }

    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, frames as u64);
    assert!(tel.peak_boost_db > 6.0);
    assert!(tel.output_rms_db > tel.input_rms_db + 4.0);
}

#[test]
fn bypass_passes_signal_transparently() {
    let cfg = UpwardDensityConfig {
        bypass: true,
        ..UpwardDensityConfig::default()
    };
    let mut dsp = match UpwardCompressorParallelDensityDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let (out_l, out_r) = dsp.process_frame(0.25, -0.35);
    assert!((out_l - 0.25).abs() < 1.0e-12);
    assert!((out_r - (-0.35)).abs() < 1.0e-12);
}

#[test]
fn mid_side_and_dual_mono_remain_finite_and_bounded() {
    for topo in [
        StereoTopology::StereoLinked,
        StereoTopology::DualMono,
        StereoTopology::MidSide,
    ] {
        let cfg = UpwardDensityConfig {
            stereo_topology: topo,
            parallel_mix: 0.6,
            saturation_mode: DensitySaturationMode::CubicSoft,
            density_drive_db: 4.0,
            safety_ceiling_db: -0.5,
            ..UpwardDensityConfig::default()
        };
        let mut dsp = match UpwardCompressorParallelDensityDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => return assert!(false),
        };
        let ceiling = db_to_lin_f64(-0.5) + 1.0e-6;
        let mut i = 0_usize;
        while i < 2_000 {
            let l = 0.8 * sine_phase(i, 330.0, 48_000.0);
            let r = 0.2 * sine_phase(i, 660.0, 48_000.0);
            let (out_l, out_r) = dsp.process_frame(l, r);
            assert!(out_l.is_finite() && out_r.is_finite());
            assert!(out_l.abs() <= ceiling && out_r.abs() <= ceiling);
            i += 1;
        }
    }
}

#[test]
fn block_processing_validates_length_and_supports_f32() {
    let cfg = UpwardDensityConfig::default();
    let mut dsp = match UpwardCompressorParallelDensityDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut left = [0.05_f32; 64];
    let mut right = [0.05_f32; 32];
    assert_eq!(
        dsp.process_block_f32(&mut left, &mut right),
        Err(UpwardDensityError::InvalidBlockLength)
    );

    let mut l64 = [0.05_f64; 64];
    let mut r64 = [0.05_f64; 64];
    assert!(dsp.process_block(&mut l64, &mut r64).is_ok());

    let mut l32 = [0.05_f32; 64];
    let mut r32 = [0.05_f32; 64];
    assert!(dsp.process_block_f32(&mut l32, &mut r32).is_ok());
    assert_eq!(dsp.telemetry().processed_frames, 128);
}

#[test]
fn nan_and_inf_inputs_are_sanitized() {
    let mut dsp = match UpwardCompressorParallelDensityDsp::new(UpwardDensityConfig::default()) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let (l1, r1) = dsp.process_frame(f64::NAN, f64::INFINITY);
    assert!(l1.is_finite() && r1.is_finite());
    let (l2, r2) = dsp.process_frame(f64::NEG_INFINITY, 1.0e-30);
    assert!(l2.is_finite() && r2.is_finite());
}

#[test]
fn transfer_curve_sampling_and_reset() {
    let mut dsp = match UpwardCompressorParallelDensityDsp::new(UpwardDensityConfig::default()) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut pts = [UpwardCurvePoint {
        input_db: 0.0,
        output_db: 0.0,
        boost_db: 0.0,
    }; 9];
    let count = dsp.sample_transfer_curve(&mut pts, -80.0, 0.0);
    assert_eq!(count, 9);
    assert!((pts[0].input_db - (-80.0)).abs() < 1.0e-9);
    assert!((pts[8].input_db - 0.0).abs() < 1.0e-9);
    assert!(pts[0].boost_db.abs() < 1.0e-9);
    assert!(pts[4].boost_db > 0.0);

    let _ = dsp.process_frame(0.1, 0.1);
    assert_eq!(dsp.telemetry().processed_frames, 1);
    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
}
