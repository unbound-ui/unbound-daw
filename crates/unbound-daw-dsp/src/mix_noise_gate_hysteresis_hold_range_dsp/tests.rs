use super::{
    DetectorMode, GateState, NoiseGateConfig, NoiseGateError, NoiseGateProcessor, SidechainBiquad,
    SidechainConfig, SidechainFilterMode, StereoLinkMode, abs_f32, cos_f32, db_to_linear, exp_f32,
    linear_to_db, log10_f32, pow2_f32, sin_f32, sqrt_f32,
};

const TWO_PI: f32 = core::f32::consts::TAU;

fn make_sine(freq_hz: f32, sample_rate_hz: f32, amp: f32, idx: usize) -> f32 {
    let phase = TWO_PI * freq_hz * (idx as f32) / sample_rate_hz;
    amp * sin_f32(phase)
}

#[test]
fn math_primitives_accuracy() {
    assert!(abs_f32(sqrt_f32(4.0) - 2.0) < 1.0e-5);
    assert!(abs_f32(sqrt_f32(2.0) - core::f32::consts::SQRT_2) < 1.0e-5);
    assert_eq!(sqrt_f32(0.0), 0.0);
    assert_eq!(sqrt_f32(-3.0), 0.0);

    assert!(abs_f32(pow2_f32(3.0) - 8.0) < 1.0e-4);
    assert!(abs_f32(pow2_f32(-2.0) - 0.25) < 1.0e-4);
    assert!(abs_f32(exp_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(exp_f32(-1.0) - 0.367_879_45) < 1.0e-4);
    assert!(abs_f32(log10_f32(100.0) - 2.0) < 1.0e-3);

    assert!(abs_f32(db_to_linear(0.0) - 1.0) < 1.0e-4);
    assert!(abs_f32(db_to_linear(-6.0) - 0.501_187) < 2.0e-3);
    assert!(abs_f32(linear_to_db(0.5) - (-6.0206)) < 2.0e-2);

    assert!(abs_f32(sin_f32(0.0)) < 1.0e-5);
    assert!(abs_f32(cos_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(sin_f32(core::f32::consts::FRAC_PI_2) - 1.0) < 1.0e-4);
    assert!(abs_f32(cos_f32(core::f32::consts::PI) + 1.0) < 1.0e-4);
}

#[test]
fn config_validation_rejects_invalid_params_in_chinese() {
    let mut cfg = NoiseGateConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(NoiseGateError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message().contains("采样率"));
    }

    cfg = NoiseGateConfig::default();
    cfg.open_threshold_db = -40.0;
    cfg.close_threshold_db = -30.0;
    assert_eq!(
        cfg.validate().err(),
        Some(NoiseGateError::InvalidThresholdRange)
    );

    cfg = NoiseGateConfig::default();
    cfg.range_db = 3.0;
    assert_eq!(
        cfg.validate().err(),
        Some(NoiseGateError::InvalidRangeFloor)
    );

    cfg = NoiseGateConfig::default();
    cfg.attack_ms = 0.01;
    assert_eq!(
        cfg.validate().err(),
        Some(NoiseGateError::InvalidAttackTime)
    );

    cfg = NoiseGateConfig::default();
    cfg.hold_ms = 9_000.0;
    assert_eq!(cfg.validate().err(), Some(NoiseGateError::InvalidHoldTime));

    cfg = NoiseGateConfig::default();
    cfg.release_ms = 1.0;
    assert_eq!(
        cfg.validate().err(),
        Some(NoiseGateError::InvalidReleaseTime)
    );

    cfg = NoiseGateConfig::default();
    cfg.sidechain = SidechainConfig {
        enabled: true,
        mode: SidechainFilterMode::BandPass,
        hpf_hz: 5_000.0,
        lpf_hz: 2_000.0,
        q: 0.707,
        listen_monitor: false,
    };
    assert_eq!(
        cfg.validate().err(),
        Some(NoiseGateError::InvalidSidechainCutoff)
    );

    cfg = NoiseGateConfig::default();
    cfg.sidechain = SidechainConfig {
        enabled: true,
        mode: SidechainFilterMode::HighPass,
        hpf_hz: 120.0,
        lpf_hz: 8_000.0,
        q: 20.0,
        listen_monitor: false,
    };
    assert_eq!(
        cfg.validate().err(),
        Some(NoiseGateError::InvalidSidechainQ)
    );

    cfg = NoiseGateConfig::default();
    cfg.lookahead_ms = 20.0;
    assert_eq!(cfg.validate().err(), Some(NoiseGateError::InvalidLookahead));
}

#[test]
fn dual_threshold_hysteresis_prevents_chattering() {
    let cfg = NoiseGateConfig {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -20.0,
        close_threshold_db: -30.0,
        range_db: -60.0,
        attack_ms: 0.2,
        hold_ms: 0.0,
        release_ms: 10.0,
        ..NoiseGateConfig::default()
    };
    let mut gate = match NoiseGateProcessor::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };
    assert_eq!(gate.state(), GateState::Closed);
    assert!((cfg.hysteresis_db() - 10.0).abs() < 1.0e-5);

    let mid_amp = db_to_linear(-25.0);
    for _ in 0..200 {
        let _ = gate.process_sample_mono(mid_amp, None);
    }
    assert_eq!(gate.state(), GateState::Closed);

    let loud_amp = db_to_linear(-12.0);
    for _ in 0..400 {
        let _ = gate.process_sample_mono(loud_amp, None);
    }
    assert!(gate.is_open());

    for _ in 0..400 {
        let _ = gate.process_sample_mono(mid_amp, None);
    }
    assert_eq!(gate.state(), GateState::Open);

    let quiet_amp = db_to_linear(-45.0);
    for _ in 0..4_000 {
        let _ = gate.process_sample_mono(quiet_amp, None);
    }
    assert_eq!(gate.state(), GateState::Closed);
}

#[test]
fn hold_time_keeps_gate_open_before_release() {
    let sr = 48_000.0;
    let hold_ms = 10.0;
    let hold_target = (hold_ms * 0.001 * sr) as u32;
    let cfg = NoiseGateConfig {
        sample_rate_hz: sr,
        open_threshold_db: -20.0,
        close_threshold_db: -26.0,
        range_db: -48.0,
        attack_ms: 0.2,
        hold_ms,
        release_ms: 20.0,
        ..NoiseGateConfig::default()
    };
    let mut gate = match NoiseGateProcessor::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };

    let loud = db_to_linear(-10.0);
    for _ in 0..300 {
        let _ = gate.process_sample_mono(loud, None);
    }
    assert_eq!(gate.state(), GateState::Open);

    for _ in 0..(hold_target / 2) {
        let _ = gate.process_sample_mono(0.0, None);
    }
    assert_eq!(gate.state(), GateState::Holding);
    assert!(gate.hold_remaining_samples() > 0);
    assert!(gate.current_gain_linear() > 0.99);

    for _ in 0..hold_target {
        let _ = gate.process_sample_mono(0.0, None);
    }
    assert!(matches!(
        gate.state(),
        GateState::Closing | GateState::Closed
    ));
    assert!(gate.current_gain_linear() < 0.95);
}

#[test]
fn range_floor_caps_maximum_attenuation() {
    let range_db = -12.0;
    let range_lin = db_to_linear(range_db);
    let cfg = NoiseGateConfig {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -18.0,
        close_threshold_db: -24.0,
        range_db,
        attack_ms: 0.5,
        hold_ms: 0.0,
        release_ms: 10.0,
        ..NoiseGateConfig::default()
    };
    let mut gate = match NoiseGateProcessor::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };

    let input = 0.5_f32;
    let sc_silent = 0.0_f32;
    let mut out = 0.0_f32;
    for _ in 0..100 {
        if let Ok(v) = gate.process_sample_mono(input, Some(sc_silent)) {
            out = v;
        }
    }
    assert_eq!(gate.state(), GateState::Closed);
    let target_val = input * range_lin;
    assert!(abs_f32(out - target_val) < 5.0e-3);
    assert!(abs_f32(gate.current_gain_reduction_db() - range_db) < 0.25);
}

#[test]
fn sidechain_hpf_rejects_low_frequency_rumble() {
    let sr = 48_000.0;
    let cfg = NoiseGateConfig {
        sample_rate_hz: sr,
        open_threshold_db: -18.0,
        close_threshold_db: -24.0,
        range_db: -60.0,
        attack_ms: 0.5,
        hold_ms: 10.0,
        release_ms: 20.0,
        sidechain: SidechainConfig {
            enabled: true,
            mode: SidechainFilterMode::HighPass,
            hpf_hz: 1_500.0,
            lpf_hz: 12_000.0,
            q: 0.707,
            listen_monitor: false,
        },
        ..NoiseGateConfig::default()
    };
    let mut gate = match NoiseGateProcessor::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };

    for i in 0..2_000 {
        let low = make_sine(60.0, sr, 0.5, i);
        let _ = gate.process_sample_mono(low, None);
    }
    assert_eq!(gate.state(), GateState::Closed);

    for i in 0..2_000 {
        let high = make_sine(3_000.0, sr, 0.5, i);
        let _ = gate.process_sample_mono(high, None);
    }
    assert!(gate.is_open());
}

#[test]
fn sidechain_biquad_lpf_attenuates_high_frequencies() {
    let sr = 48_000.0;
    let mut lpf = SidechainBiquad::bypass();
    lpf.configure_lpf(400.0, 0.707, sr);

    let mut peak_low = 0.0_f32;
    let mut peak_high = 0.0_f32;
    for i in 0..2_000 {
        let y = abs_f32(lpf.process_sample(make_sine(100.0, sr, 1.0, i)));
        if i > 1_000 && y > peak_low {
            peak_low = y;
        }
    }
    lpf.reset();
    for i in 0..2_000 {
        let y = abs_f32(lpf.process_sample(make_sine(12_000.0, sr, 1.0, i)));
        if i > 1_000 && y > peak_high {
            peak_high = y;
        }
    }
    assert!(peak_low > 0.8);
    assert!(peak_high < 0.05);
}

#[test]
fn stereo_block_and_rms_detector_and_non_finite_guard() {
    let cfg = NoiseGateConfig {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -24.0,
        close_threshold_db: -30.0,
        range_db: -40.0,
        detector_mode: DetectorMode::Rms,
        rms_window_ms: 4.0,
        stereo_link: StereoLinkMode::LinkedAverage,
        lookahead_ms: 2.0,
        ..NoiseGateConfig::default()
    };
    let mut gate = match NoiseGateProcessor::new(cfg) {
        Ok(g) => g,
        Err(_) => return,
    };

    let in_l = [0.4_f32; 64];
    let in_r = [0.4_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    assert!(
        gate.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r, None, None)
            .is_ok()
    );

    let mut short_out = [0.0_f32; 16];
    assert_eq!(
        gate.process_block_stereo(&in_l, &in_r, &mut short_out, &mut out_r, None, None)
            .err(),
        Some(NoiseGateError::InvalidInputBuffer)
    );

    assert_eq!(
        gate.process_sample_mono(f32::NAN, None).err(),
        Some(NoiseGateError::NonFiniteSample)
    );

    let telemetry = gate.telemetry();
    assert!(telemetry.gain_linear >= 0.0 && telemetry.gain_linear <= 1.0);
    assert!(telemetry.open_count >= 1);

    gate.reset();
    assert_eq!(gate.state(), GateState::Closed);
    assert_eq!(gate.telemetry().open_count, 0);
}
