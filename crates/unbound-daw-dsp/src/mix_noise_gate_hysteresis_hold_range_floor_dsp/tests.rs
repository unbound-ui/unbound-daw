use super::{
    DetectionMode, GateDspError, GateState, NoiseGateConfig, NoiseGateProcessor,
    SidechainFilterConfig, SidechainSource, StereoLinkMode, db_to_linear, linear_to_db,
    sin_cos_f64,
};
use core::fmt::{Result as FmtResult, Write};

struct FixedBuf<const N: usize> {
    data: [u8; N],
    len: usize,
}

impl<const N: usize> FixedBuf<N> {
    fn new() -> Self {
        Self {
            data: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.data[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl<const N: usize> Write for FixedBuf<N> {
    fn write_str(&mut self, s: &str) -> FmtResult {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let copy_len = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        self.data[self.len..self.len + copy_len].copy_from_slice(&bytes[..copy_len]);
        self.len += copy_len;
        Ok(())
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize, amplitude: f64) -> f64 {
    let phase = core::f64::consts::TAU * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(phase);
    amplitude * s
}

#[test]
fn config_validation_and_chinese_errors() {
    let sr = 48000.0;
    let valid = NoiseGateConfig::new_default(sr);
    assert!(valid.validate().is_ok());
    assert!((valid.hysteresis_width_db() - 6.0).abs() < 1.0e-9);

    let mut bad_sr = valid;
    bad_sr.sample_rate_hz = 1000.0;
    let err_sr = bad_sr.validate();
    assert!(matches!(
        err_sr,
        Err(GateDspError::InvalidSampleRate { .. })
    ));

    let mut bad_hyst = valid;
    bad_hyst.open_threshold_db = -30.0;
    bad_hyst.close_threshold_db = -20.0;
    let err_hyst = bad_hyst.validate();
    assert!(matches!(
        err_hyst,
        Err(GateDspError::HysteresisOrderViolation { .. })
    ));

    if let Err(err) = err_hyst {
        let mut buf = FixedBuf::<256>::new();
        let _ = write!(&mut buf, "{err}");
        assert!(contains_cjk(buf.as_str()));
        assert!(buf.as_str().contains("迟滞阈值顺序无效"));
    }

    let mut bad_floor = valid;
    bad_floor.range_floor_db = 3.0;
    assert!(matches!(
        bad_floor.validate(),
        Err(GateDspError::InvalidRangeFloor { .. })
    ));

    let mut bad_sc = valid;
    bad_sc.sidechain_filter = SidechainFilterConfig::bandpass(4000.0, 2000.0);
    assert!(matches!(
        bad_sc.validate(),
        Err(GateDspError::InvalidSidechainOrder { .. })
    ));
}

#[test]
fn hysteresis_deadband_prevents_chatter() {
    let sr = 48000.0;
    let mut cfg = NoiseGateConfig::new_default(sr);
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -30.0;
    cfg.range_floor_db = -40.0;
    cfg.attack_ms = 0.2;
    cfg.hold_ms = 10.0;
    cfg.release_ms = 20.0;
    cfg.detection_mode = DetectionMode::Peak;
    cfg.rms_window_ms = 2.0;

    let mut proc = match NoiseGateProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let below_open_above_close = db_to_linear(-25.0);
    let above_open = db_to_linear(-12.0);
    let below_close = db_to_linear(-45.0);

    for _ in 0..400 {
        let _ = proc.process_sample(below_open_above_close, None);
    }
    assert_eq!(proc.telemetry().state, GateState::Closed);

    for _ in 0..400 {
        let _ = proc.process_sample(above_open, None);
    }
    assert_eq!(proc.telemetry().state, GateState::Open);
    assert!((proc.telemetry().gain_linear - 1.0).abs() < 1.0e-6);

    for _ in 0..1000 {
        let _ = proc.process_sample(below_open_above_close, None);
    }
    assert_eq!(proc.telemetry().state, GateState::Open);
    assert!((proc.telemetry().gain_linear - 1.0).abs() < 1.0e-6);

    for _ in 0..15000 {
        let _ = proc.process_sample(below_close, None);
    }
    assert_eq!(proc.telemetry().state, GateState::Closed);
}

#[test]
fn hold_time_keeps_gate_open_before_closing() {
    let sr = 48000.0;
    let mut cfg = NoiseGateConfig::new_default(sr);
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -24.0;
    cfg.range_floor_db = -36.0;
    cfg.attack_ms = 0.05;
    cfg.hold_ms = 10.0;
    cfg.release_ms = 10.0;
    cfg.rms_window_ms = 1.0;

    let mut proc = match NoiseGateProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let loud = db_to_linear(-6.0);
    for _ in 0..500 {
        let _ = proc.process_sample(loud, None);
    }
    assert_eq!(proc.telemetry().state, GateState::Open);

    let mut held_samples: u64 = 0;
    for _ in 0..2000 {
        let _ = proc.process_sample(0.0, None);
        if proc.telemetry().state == GateState::Holding {
            held_samples += 1;
        }
        if matches!(
            proc.telemetry().state,
            GateState::Closing | GateState::Closed
        ) {
            break;
        }
    }
    assert!(held_samples >= 450 && held_samples <= 500);
    assert!(matches!(
        proc.telemetry().state,
        GateState::Closing | GateState::Closed
    ));
}

#[test]
fn range_floor_clamps_minimum_attenuation() {
    let sr = 48000.0;
    let mut cfg = NoiseGateConfig::new_default(sr);
    cfg.open_threshold_db = -18.0;
    cfg.close_threshold_db = -24.0;
    cfg.range_floor_db = -24.0;
    cfg.attack_ms = 0.1;
    cfg.hold_ms = 0.0;
    cfg.release_ms = 5.0;

    let mut proc = match NoiseGateProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let expected_floor = db_to_linear(-24.0);
    let signal = 0.01;
    let out_closed = proc.process_sample(signal, None);
    assert!((out_closed - signal * expected_floor).abs() < 1.0e-7);
    assert!((proc.telemetry().gain_reduction_db - (-24.0)).abs() < 1.0e-3);

    for _ in 0..600 {
        let _ = proc.process_sample(0.5, None);
    }
    assert_eq!(proc.telemetry().state, GateState::Open);

    for _ in 0..6000 {
        let _ = proc.process_sample(0.0, None);
    }
    assert_eq!(proc.telemetry().state, GateState::Closed);
    assert!((proc.telemetry().gain_linear - expected_floor).abs() < 1.0e-5);
}

#[test]
fn sidechain_bandpass_rejects_low_rumble_and_high_hiss() {
    let sr = 48000.0;
    let mut cfg = NoiseGateConfig::new_default(sr);
    cfg.open_threshold_db = -18.0;
    cfg.close_threshold_db = -24.0;
    cfg.range_floor_db = -40.0;
    cfg.attack_ms = 0.2;
    cfg.hold_ms = 5.0;
    cfg.release_ms = 10.0;
    cfg.sidechain_filter = SidechainFilterConfig::bandpass(400.0, 2000.0);

    let mut proc = match NoiseGateProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mag_low = proc.sidechain_magnitude_linear(50.0);
    let mag_mid = proc.sidechain_magnitude_linear(1000.0);
    let mag_high = proc.sidechain_magnitude_linear(12000.0);
    assert!(mag_low < 0.05);
    assert!(mag_mid > 0.9);
    assert!(mag_high < 0.05);

    let amp = db_to_linear(-10.0);
    for i in 0..4000 {
        let _ = proc.process_sample(sine_sample(50.0, sr, i, amp), None);
    }
    assert_eq!(proc.telemetry().state, GateState::Closed);

    for i in 0..8000 {
        let _ = proc.process_sample(sine_sample(12000.0, sr, i, amp), None);
    }
    assert_eq!(proc.telemetry().state, GateState::Closed);

    for i in 0..1000 {
        let _ = proc.process_sample(sine_sample(1000.0, sr, i, amp), None);
    }
    assert_eq!(proc.telemetry().state, GateState::Open);
}

#[test]
fn external_sidechain_and_listen_mode() {
    let sr = 48000.0;
    let mut cfg = NoiseGateConfig::new_default(sr);
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -26.0;
    cfg.range_floor_db = -30.0;
    cfg.attack_ms = 0.05;
    cfg.hold_ms = 0.0;
    cfg.release_ms = 20.0;
    cfg.sidechain_source = SidechainSource::External;
    cfg.sidechain_listen = false;

    let mut proc = match NoiseGateProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut buf = [0.5; 256];
    let key = [0.5; 256];
    proc.process_mono_block(&mut buf, Some(&key));
    assert_eq!(proc.telemetry().state, GateState::Open);
    assert!((buf[255] - 0.5).abs() < 1.0e-3);

    cfg.sidechain_listen = true;
    assert!(proc.update_config(cfg).is_ok());
    let listened = proc.process_sample(0.1, Some(-0.42));
    assert!((listened - (-0.42)).abs() < 1.0e-6);
}

#[test]
fn stereo_link_and_dry_wet_mix_behavior() {
    let sr = 48000.0;
    let mut cfg = NoiseGateConfig::new_default(sr);
    cfg.open_threshold_db = -18.0;
    cfg.close_threshold_db = -24.0;
    cfg.range_floor_db = -36.0;
    cfg.attack_ms = 0.1;
    cfg.hold_ms = 10.0;
    cfg.release_ms = 20.0;
    cfg.stereo_link_mode = StereoLinkMode::Max;
    cfg.stereo_link_amount = 1.0;
    cfg.dry_wet_mix = 1.0;

    let mut proc = match NoiseGateProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut left = [0.5; 400];
    let mut right = [0.001; 400];
    proc.process_stereo_block(&mut left, &mut right, None, None);
    assert_eq!(proc.telemetry().state, GateState::Open);
    assert_eq!(proc.telemetry_right().state, GateState::Open);
    assert!((proc.telemetry_right().gain_linear - 1.0).abs() < 1.0e-5);

    proc.reset();
    assert_eq!(proc.telemetry().state, GateState::Closed);
    assert_eq!(proc.telemetry().open_transitions, 0);

    cfg.dry_wet_mix = 0.0;
    assert!(proc.update_config(cfg).is_ok());
    let (dry_l, dry_r) = proc.process_stereo_frame(0.25, -0.25, None, None);
    assert!((dry_l - 0.25).abs() < 1.0e-9);
    assert!((dry_r - (-0.25)).abs() < 1.0e-9);
}

#[test]
fn rms_hybrid_modes_and_nonfinite_resilience() {
    let sr = 48000.0;
    let mut cfg = NoiseGateConfig::new_default(sr);
    cfg.detection_mode = DetectionMode::Hybrid;
    cfg.rms_window_ms = 5.0;
    cfg.range_floor_db = -36.0;
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -26.0;

    let mut proc = match NoiseGateProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let out_nan = proc.process_sample(f64::NAN, None);
    let out_inf = proc.process_sample(f64::INFINITY, None);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert_eq!(out_nan, 0.0);
    assert_eq!(out_inf, 0.0);

    let db_roundtrip = linear_to_db(db_to_linear(-18.5));
    assert!((db_roundtrip - (-18.5)).abs() < 1.0e-5);

    cfg.detection_mode = DetectionMode::Rms;
    assert!(proc.update_config(cfg).is_ok());
    let amp = db_to_linear(-10.0);
    for i in 0..2000 {
        let _ = proc.process_sample(sine_sample(440.0, sr, i, amp), None);
    }
    assert_eq!(proc.telemetry().state, GateState::Open);
    assert_eq!(GateState::Open.label_zh(), "开启");
    assert_eq!(DetectionMode::Rms.label_zh(), "有效值检波");
    assert!(GateState::Holding.is_open_or_holding());
}
