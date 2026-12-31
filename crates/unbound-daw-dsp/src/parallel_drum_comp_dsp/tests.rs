use super::{
    DetectorMode, DrumCompCharacter, DrumCompError, ParallelDrumCompConfig, ParallelDrumCompDsp,
    ParallelDrumCompPreset, compute_gain_reduction_db, db_to_linear, linear_to_db,
};

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    let d = a - b;
    (if d < 0.0 { -d } else { d }) <= eps
}

fn sine_sample(freq_hz: f32, sr: f32, frame: usize) -> f32 {
    let phase = 2.0 * core::f32::consts::PI * freq_hz * (frame as f32) / sr;
    phase.sin()
}

#[test]
fn config_validation_rejects_out_of_range_and_non_finite() {
    let mut cfg = ParallelDrumCompConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(
        ParallelDrumCompDsp::new(cfg).err(),
        Some(DrumCompError::InvalidSampleRate)
    );

    let mut cfg = ParallelDrumCompConfig::default();
    cfg.threshold_db = f32::NAN;
    assert_eq!(
        ParallelDrumCompDsp::new(cfg).err(),
        Some(DrumCompError::InvalidThresholdDb)
    );

    let mut cfg = ParallelDrumCompConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(
        ParallelDrumCompDsp::new(cfg).err(),
        Some(DrumCompError::InvalidRatio)
    );

    let mut cfg = ParallelDrumCompConfig::default();
    cfg.mix = 1.2;
    assert_eq!(
        ParallelDrumCompDsp::new(cfg).err(),
        Some(DrumCompError::InvalidMix)
    );

    let mut cfg = ParallelDrumCompConfig::default();
    cfg.sidechain_hpf_hz = 900.0;
    assert_eq!(
        ParallelDrumCompDsp::new(cfg).err(),
        Some(DrumCompError::InvalidSidechainHpfHz)
    );

    let mut cfg = ParallelDrumCompConfig::default();
    cfg.low_shelf_db = 20.0;
    assert_eq!(
        ParallelDrumCompDsp::new(cfg).err(),
        Some(DrumCompError::InvalidLowShelfDb)
    );

    let mut cfg = ParallelDrumCompConfig::default();
    cfg.high_shelf_db = -15.0;
    assert_eq!(
        ParallelDrumCompDsp::new(cfg).err(),
        Some(DrumCompError::InvalidHighShelfDb)
    );
}

#[test]
fn error_messages_and_labels_are_simplified_chinese() {
    let err = DrumCompError::InvalidThresholdDb;
    let text = format!("{err}");
    assert!(text.contains("阈值"));
    assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    assert_eq!(DrumCompCharacter::NewYorkPunch.label_zh(), "纽约冲击");
    assert_eq!(DetectorMode::Hybrid.label_zh(), "混合检波");
    assert_eq!(
        ParallelDrumCompPreset::NewYorkHeavy.label_zh(),
        "重度纽约压限"
    );
}

#[test]
fn presets_are_all_valid_and_constructible() {
    let presets = [
        ParallelDrumCompPreset::NewYorkHeavy,
        ParallelDrumCompPreset::TightGlue,
        ParallelDrumCompPreset::RoomSmash,
        ParallelDrumCompPreset::TransientSafe,
        ParallelDrumCompPreset::DrumBusWarm,
    ];
    for preset in presets {
        let dsp = ParallelDrumCompDsp::with_preset(preset, 48_000.0);
        assert!(dsp.is_ok());
    }
}

#[test]
fn db_linear_roundtrip_and_knee_curve_behave_monotonically() {
    for db in [-48.0, -24.0, -12.0, -6.0, 0.0, 6.0, 12.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(approx_eq(db, back, 0.05));
    }

    assert_eq!(compute_gain_reduction_db(-30.0, -20.0, 8.0, 0.0), 0.0);
    let hard = compute_gain_reduction_db(-10.0, -20.0, 4.0, 0.0);
    assert!(approx_eq(hard, 7.5, 0.01));

    let knee_below = compute_gain_reduction_db(-22.0, -20.0, 4.0, 8.0);
    let knee_at = compute_gain_reduction_db(-20.0, -20.0, 4.0, 8.0);
    let knee_above = compute_gain_reduction_db(-18.0, -20.0, 4.0, 8.0);
    assert!(knee_below > 0.0);
    assert!(knee_at > knee_below);
    assert!(knee_above > knee_at);
}

#[test]
fn silence_produces_zero_output_and_no_gain_reduction() {
    let mut dsp =
        match ParallelDrumCompDsp::with_preset(ParallelDrumCompPreset::NewYorkHeavy, 48_000.0) {
            Ok(d) => d,
            Err(_) => return,
        };
    for _ in 0..2048 {
        let (l, r) = dsp.process_frame(0.0, 0.0);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
    }
    let tel = dsp.telemetry();
    assert_eq!(tel.gain_reduction_db, 0.0);
    assert_eq!(tel.max_gain_reduction_db, 0.0);
    assert!(!tel.saturation_active);
}

#[test]
fn dry_mix_zero_passes_signal_through_transparently() {
    let mut cfg = ParallelDrumCompConfig::default();
    cfg.mix = 0.0;
    cfg.output_trim_db = 0.0;
    let mut dsp = match ParallelDrumCompDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    for i in 0..512 {
        let x = 0.7 * sine_sample(220.0, 48_000.0, i);
        let (l, r) = dsp.process_frame(x, -x * 0.5);
        assert!(approx_eq(l, x, 1.0e-5));
        assert!(approx_eq(r, -x * 0.5, 1.0e-5));
    }
}

#[test]
fn sidechain_hpf_reduces_sub_bass_pumping_compared_to_midrange() {
    let mut cfg = ParallelDrumCompConfig::default();
    cfg.sidechain_hpf_hz = 250.0;
    cfg.threshold_db = -24.0;
    cfg.ratio = 10.0;
    cfg.knee_db = 0.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 60.0;
    cfg.detector_mode = DetectorMode::Rms;

    let mut dsp_sub = match ParallelDrumCompDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut dsp_mid = match ParallelDrumCompDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    for i in 0..4800 {
        let sub = 0.5 * sine_sample(40.0, 48_000.0, i);
        let mid = 0.5 * sine_sample(1000.0, 48_000.0, i);
        let _ = dsp_sub.process_frame(sub, sub);
        let _ = dsp_mid.process_frame(mid, mid);
    }

    assert!(dsp_mid.telemetry().gain_reduction_db > dsp_sub.telemetry().gain_reduction_db + 3.0);
}

#[test]
fn stereo_link_matches_loudest_channel_gain_reduction() {
    let mut cfg = ParallelDrumCompConfig::default();
    cfg.stereo_link = 1.0;
    cfg.threshold_db = -24.0;
    cfg.ratio = 8.0;
    cfg.makeup_db = 0.0;
    cfg.mix = 1.0;
    cfg.drive = 0.0;
    cfg.low_shelf_db = 0.0;
    cfg.high_shelf_db = 0.0;
    cfg.attack_ms = 1.0;
    cfg.release_ms = 50.0;

    let mut dsp = match ParallelDrumCompDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut last_l = 0.0;
    let mut last_r = 0.0;
    for i in 0..2400 {
        let s = sine_sample(800.0, 48_000.0, i);
        let (l, r) = dsp.process_frame(0.8 * s, 0.08 * s);
        last_l = l;
        last_r = r;
    }
    let ratio = if last_r.abs() > 1.0e-5 {
        (last_l / last_r).abs()
    } else {
        0.0
    };
    assert!(approx_eq(ratio, 10.0, 0.5));
}

#[test]
fn block_processing_validates_lengths_and_non_finite_samples() {
    let mut dsp = match ParallelDrumCompDsp::new(ParallelDrumCompConfig::default()) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut left = [0.2_f32; 4];
    let mut right_bad = [0.2_f32; 3];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left, &mut right_bad),
        Err(DrumCompError::InvalidBlockLength)
    );

    let mut odd_interleaved = [0.0_f32; 5];
    assert_eq!(
        dsp.process_interleaved_in_place(&mut odd_interleaved),
        Err(DrumCompError::InvalidBlockLength)
    );

    let mut nan_mono = [0.1_f32, f32::INFINITY, 0.2_f32];
    assert_eq!(
        dsp.process_mono_in_place(&mut nan_mono),
        Err(DrumCompError::NonFiniteInput)
    );

    let mut interleaved = [0.4_f32, -0.4, 0.5, -0.5, 0.2, -0.2];
    assert!(dsp.process_interleaved_in_place(&mut interleaved).is_ok());
    assert!(interleaved.iter().all(|v| v.is_finite()));
}

#[test]
fn bypass_and_reset_clear_state_deterministically() {
    let mut cfg = ParallelDrumCompConfig::default();
    cfg.bypassed = true;
    let mut dsp = match ParallelDrumCompDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    for i in 0..256 {
        let x = 0.6 * sine_sample(440.0, 48_000.0, i);
        let (l, r) = dsp.process_frame(x, x);
        assert!(approx_eq(l, x, 1.0e-5));
        assert!(approx_eq(r, x, 1.0e-5));
    }

    dsp.set_bypassed(false);
    assert!(dsp.set_mix(0.6).is_ok());
    assert!(dsp.set_threshold_db(-30.0).is_ok());
    assert!(dsp.set_ratio(12.0).is_ok());
    for i in 0..2000 {
        let x = 0.8 * sine_sample(300.0, 48_000.0, i);
        let _ = dsp.process_frame(x, x);
    }
    assert!(dsp.telemetry().max_gain_reduction_db > 1.0);

    dsp.reset();
    assert_eq!(dsp.telemetry().max_gain_reduction_db, 0.0);
    assert_eq!(dsp.telemetry().gain_reduction_db, 0.0);
}
