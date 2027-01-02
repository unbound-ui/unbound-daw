use super::{
    DetectorMode, GateError, GateMode, GateState, NoiseGateConfig,
    NoiseGateHysteresisHoldRangeDuckDsp, StereoLinkMode,
};

fn build_dsp(cfg: NoiseGateConfig) -> NoiseGateHysteresisHoldRangeDuckDsp {
    match NoiseGateHysteresisHoldRangeDuckDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message_zh());
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_params_with_zh_messages() {
    let mut cfg = NoiseGateConfig::default();
    cfg.sample_rate = 100.0;
    let err = NoiseGateHysteresisHoldRangeDuckDsp::new(cfg);
    assert_eq!(err.err(), Some(GateError::InvalidSampleRate));
    assert!(GateError::InvalidSampleRate.message_zh().contains("采样率"));

    let mut cfg = NoiseGateConfig::default();
    cfg.open_threshold_db = -120.0;
    assert_eq!(
        NoiseGateHysteresisHoldRangeDuckDsp::new(cfg).err(),
        Some(GateError::InvalidThreshold)
    );

    let mut cfg = NoiseGateConfig::default();
    cfg.hysteresis_db = 40.0;
    assert_eq!(
        NoiseGateHysteresisHoldRangeDuckDsp::new(cfg).err(),
        Some(GateError::InvalidHysteresis)
    );

    let mut cfg = NoiseGateConfig::default();
    cfg.range_db = 3.0;
    assert_eq!(
        NoiseGateHysteresisHoldRangeDuckDsp::new(cfg).err(),
        Some(GateError::InvalidRange)
    );

    let mut cfg = NoiseGateConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(
        NoiseGateHysteresisHoldRangeDuckDsp::new(cfg).err(),
        Some(GateError::InvalidRatio)
    );

    let mut cfg = NoiseGateConfig::default();
    cfg.dry_wet = 1.5;
    assert_eq!(
        NoiseGateHysteresisHoldRangeDuckDsp::new(cfg).err(),
        Some(GateError::InvalidMix)
    );

    let mut cfg = NoiseGateConfig::default();
    cfg.lookahead_samples = 1024;
    assert_eq!(
        NoiseGateHysteresisHoldRangeDuckDsp::new(cfg).err(),
        Some(GateError::InvalidLookahead)
    );

    let mut cfg = NoiseGateConfig::default();
    cfg.hold_ms = -1.0;
    assert_eq!(
        NoiseGateHysteresisHoldRangeDuckDsp::new(cfg).err(),
        Some(GateError::InvalidTiming)
    );
}

#[test]
fn gate_opens_above_threshold_and_closes_respecting_hysteresis() {
    let cfg = NoiseGateConfig {
        sample_rate: 48_000.0,
        mode: GateMode::Gate,
        detector_mode: DetectorMode::Peak,
        open_threshold_db: -20.0,
        hysteresis_db: 6.0,
        range_db: -40.0,
        attack_ms: 0.5,
        hold_ms: 0.0,
        release_ms: 5.0,
        ..NoiseGateConfig::default()
    };
    let mut dsp = build_dsp(cfg);
    assert_eq!(dsp.telemetry().state, GateState::Closed);

    for _ in 0..400 {
        let _ = dsp.process_sample_mono(0.25, None);
    }
    let tel_open = dsp.telemetry();
    assert_eq!(tel_open.state, GateState::Open);
    assert!(tel_open.current_gain_lin > 0.99);
    assert_eq!(tel_open.open_transitions, 1);

    for _ in 0..400 {
        let _ = dsp.process_sample_mono(0.15, None);
    }
    let tel_mid = dsp.telemetry();
    assert_eq!(tel_mid.state, GateState::Open);
    assert!(tel_mid.current_gain_lin > 0.99);

    for _ in 0..4_000 {
        let _ = dsp.process_sample_mono(0.01, None);
    }
    let tel_closed = dsp.telemetry();
    assert_eq!(tel_closed.state, GateState::Closed);
    assert!(tel_closed.current_gain_lin < 0.02);
    assert_eq!(tel_closed.close_transitions, 1);
}

#[test]
fn hold_stage_keeps_gate_open_before_release() {
    let cfg = NoiseGateConfig {
        sample_rate: 48_000.0,
        mode: GateMode::Gate,
        open_threshold_db: -20.0,
        hysteresis_db: 4.0,
        range_db: -60.0,
        attack_ms: 0.2,
        hold_ms: 10.0,
        release_ms: 5.0,
        ..NoiseGateConfig::default()
    };
    let mut dsp = build_dsp(cfg);
    for _ in 0..300 {
        let _ = dsp.process_sample_mono(0.5, None);
    }
    assert_eq!(dsp.telemetry().state, GateState::Open);

    for _ in 0..400 {
        let _ = dsp.process_sample_mono(0.0, None);
    }
    let tel_hold = dsp.telemetry();
    assert_eq!(tel_hold.state, GateState::Hold);
    assert!(tel_hold.hold_remaining_samples > 0);
    assert!(tel_hold.current_gain_lin > 0.99);

    for _ in 0..3_000 {
        let _ = dsp.process_sample_mono(0.0, None);
    }
    assert_eq!(dsp.telemetry().state, GateState::Closed);
}

#[test]
fn duck_mode_attenuates_when_sidechain_triggers_and_recovers() {
    let cfg = NoiseGateConfig {
        sample_rate: 48_000.0,
        mode: GateMode::Duck,
        open_threshold_db: -18.0,
        hysteresis_db: 3.0,
        range_db: -12.0,
        attack_ms: 0.5,
        hold_ms: 2.0,
        release_ms: 5.0,
        ..NoiseGateConfig::default()
    };
    let mut dsp = build_dsp(cfg);
    let init_tel = dsp.telemetry();
    assert!((init_tel.current_gain_lin - 1.0).abs() < 1.0e-3);
    assert!(!init_tel.duck_active);

    let mut ducked_out = 0.0f32;
    for _ in 0..500 {
        ducked_out = dsp.process_sample_mono(1.0, Some(0.5));
    }
    let tel_duck = dsp.telemetry();
    assert!(tel_duck.duck_active);
    assert!(tel_duck.gain_reduction_db < -11.0);
    assert!(ducked_out < 0.30);

    for _ in 0..4_000 {
        let _ = dsp.process_sample_mono(1.0, Some(0.0));
    }
    let tel_rec = dsp.telemetry();
    assert!(!tel_rec.duck_active);
    assert!(tel_rec.current_gain_lin > 0.98);
}

#[test]
fn expander_mode_attenuates_proportionally_below_threshold() {
    let cfg = NoiseGateConfig {
        sample_rate: 48_000.0,
        mode: GateMode::Expander,
        detector_mode: DetectorMode::Rms,
        open_threshold_db: -12.0,
        hysteresis_db: 2.0,
        range_db: -48.0,
        ratio: 3.0,
        attack_ms: 1.0,
        hold_ms: 0.0,
        release_ms: 10.0,
        rms_window_ms: 2.0,
        ..NoiseGateConfig::default()
    };
    let mut dsp = build_dsp(cfg);
    for _ in 0..2_000 {
        let _ = dsp.process_sample_mono(0.1, None);
    }
    let tel = dsp.telemetry();
    assert!(tel.current_gain_lin > 0.05);
    assert!(tel.current_gain_lin < 0.95);
    assert!(tel.gain_reduction_db < -1.0);
}

#[test]
fn stereo_link_modes_and_lookahead_preserve_sanity() {
    let cfg = NoiseGateConfig {
        sample_rate: 48_000.0,
        mode: GateMode::Gate,
        stereo_link: StereoLinkMode::MaxLinked,
        open_threshold_db: -20.0,
        hysteresis_db: 4.0,
        range_db: -40.0,
        lookahead_samples: 16,
        attack_ms: 0.2,
        hold_ms: 1.0,
        release_ms: 5.0,
        ..NoiseGateConfig::default()
    };
    let mut dsp = build_dsp(cfg);
    let (z_l, z_r) = dsp.process_sample_stereo(1.0, 0.5, None, None);
    assert_eq!(z_l, 0.0);
    assert_eq!(z_r, 0.0);

    for _ in 0..400 {
        let (out_l, out_r) = dsp.process_sample_stereo(0.5, 0.0, Some(0.5), Some(0.0));
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
    }
    assert_eq!(dsp.telemetry().state, GateState::Open);

    let mut cfg_dual = cfg;
    cfg_dual.stereo_link = StereoLinkMode::DualMono;
    assert!(dsp.set_config(cfg_dual).is_ok());
    dsp.reset();
    let mut in_l = [0.5f32; 32];
    let in_r = [0.0f32; 32];
    let mut out_l = [0.0f32; 32];
    let mut out_r = [0.0f32; 32];
    let res = dsp.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r, None, None);
    assert!(res.is_ok());
    in_l[0] = f32::NAN;
    let tel = dsp.process_in_place_mono(&mut in_l);
    assert!(tel.current_gain_lin.is_finite());
    assert!(in_l[0].is_finite());
}

#[test]
fn block_mismatch_and_bypass_and_state_labels_work() {
    let mut cfg = NoiseGateConfig::default();
    cfg.bypass = true;
    let mut dsp = build_dsp(cfg);
    let inp = [0.2f32; 8];
    let mut short_out = [0.0f32; 4];
    assert_eq!(
        dsp.process_block_mono(&inp, &mut short_out, None).err(),
        Some(GateError::BufferLengthMismatch)
    );
    let mut out = [0.0f32; 8];
    let short_sc = [0.1f32; 3];
    assert_eq!(
        dsp.process_block_mono(&inp, &mut out, Some(&short_sc))
            .err(),
        Some(GateError::SidechainLengthMismatch)
    );
    assert!(dsp.process_block_mono(&inp, &mut out, None).is_ok());
    assert_eq!(out, inp);
    assert!(dsp.telemetry().bypassed);
    assert_eq!(GateState::Closed.label_zh(), "关闭");
    assert_eq!(GateState::Hold.label_zh(), "保持");
    assert_eq!(GateState::Open.label_zh(), "开启");
}
