use super::{
    BandConfig, DetectionMode, GateState, MultibandGateExpander, MultibandGateExpanderConfig,
    MultibandGateExpanderError,
};

fn make_sine(sample_rate: f32, freq_hz: f32, amp: f32, index: usize) -> f32 {
    let phase = 2.0 * core::f32::consts::PI * freq_hz * (index as f32) / sample_rate;
    phase.sin() * amp
}

fn measure_rms(samples: &[f32]) -> f32 {
    let mut sum = 0.0f64;
    for &s in samples {
        let v = s as f64;
        sum += v * v;
    }
    (sum / (samples.len() as f64)).sqrt() as f32
}

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = MultibandGateExpanderConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = MultibandGateExpander::new(cfg).err();
    assert_eq!(err, Some(MultibandGateExpanderError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率无效"));
    }

    let mut cfg2 = MultibandGateExpanderConfig::default();
    cfg2.low_crossover_hz = 1_500.0;
    cfg2.high_crossover_hz = 1_600.0;
    assert_eq!(
        MultibandGateExpander::new(cfg2).err(),
        Some(MultibandGateExpanderError::InvalidCrossoverOrder)
    );

    let mut cfg3 = MultibandGateExpanderConfig::default();
    cfg3.stereo_link = 1.5;
    assert_eq!(
        MultibandGateExpander::new(cfg3).err(),
        Some(MultibandGateExpanderError::InvalidStereoLink)
    );

    let mut cfg4 = MultibandGateExpanderConfig::default();
    cfg4.bands[0].hysteresis_db = -1.0;
    assert_eq!(
        MultibandGateExpander::new(cfg4).err(),
        Some(MultibandGateExpanderError::InvalidHysteresis)
    );
}

#[test]
fn lr4_crossover_sums_flat_when_gates_disabled() {
    let mut cfg = MultibandGateExpanderConfig::default();
    for band in &mut cfg.bands {
        band.enabled = false;
    }
    let result = MultibandGateExpander::new(cfg);
    assert!(result.is_ok());
    if let Ok(mut proc) = result {
        for freq in [80.0f32, 200.0, 900.0, 3_200.0, 10_000.0] {
            proc.reset();
            let mut input_tail = Vec::new();
            let mut output_tail = Vec::new();
            for i in 0..4_000usize {
                let s = make_sine(cfg.sample_rate_hz, freq, 0.5, i);
                let (out_l, _) = proc.process_frame(s, s);
                if i >= 2_500 {
                    input_tail.push(s);
                    output_tail.push(out_l);
                }
            }
            let in_rms = measure_rms(&input_tail);
            let out_rms = measure_rms(&output_tail);
            let ratio = out_rms / in_rms;
            assert!(ratio > 0.90 && ratio < 1.10);
        }
    }
}

#[test]
fn gate_attenuates_quiet_band_and_opens_on_loud_band() {
    let mut cfg = MultibandGateExpanderConfig::default();
    cfg.detection_mode = DetectionMode::Peak;
    cfg.bands[0] = BandConfig {
        enabled: true,
        solo: false,
        threshold_db: -20.0,
        hysteresis_db: 4.0,
        ratio: 40.0,
        attack_ms: 0.5,
        hold_ms: 5.0,
        release_ms: 15.0,
        range_db: -40.0,
        makeup_gain_db: 0.0,
    };
    cfg.bands[1].enabled = false;
    cfg.bands[2].enabled = false;

    let result = MultibandGateExpander::new(cfg);
    assert!(result.is_ok());
    if let Ok(mut proc) = result {
        for i in 0..6_000usize {
            let quiet = make_sine(cfg.sample_rate_hz, 80.0, 0.002, i);
            let _ = proc.process_frame(quiet, quiet);
        }
        let quiet_gr = proc.telemetry().bands[0].gain_reduction_db_left;
        assert!(quiet_gr < -25.0);
        assert!(quiet_gr >= -40.5);

        for i in 0..4_000usize {
            let loud = make_sine(cfg.sample_rate_hz, 80.0, 0.6, i);
            let _ = proc.process_frame(loud, loud);
        }
        let loud_state = proc.telemetry().bands[0].gate_state_left;
        let loud_gr = proc.telemetry().bands[0].gain_reduction_db_left;
        assert!(matches!(loud_state, GateState::Open | GateState::Opening));
        assert!(loud_gr > -1.0);
    }
}

#[test]
fn hysteresis_and_hold_prevent_chattering() {
    let mut cfg = MultibandGateExpanderConfig::default();
    cfg.detection_mode = DetectionMode::Peak;
    cfg.bands[0].enabled = false;
    cfg.bands[1] = BandConfig {
        enabled: true,
        solo: true,
        threshold_db: -18.0,
        hysteresis_db: 6.0,
        ratio: 50.0,
        attack_ms: 0.5,
        hold_ms: 80.0,
        release_ms: 10.0,
        range_db: -48.0,
        makeup_gain_db: 0.0,
    };
    cfg.bands[2].enabled = false;

    let result = MultibandGateExpander::new(cfg);
    assert!(result.is_ok());
    if let Ok(mut proc) = result {
        for i in 0..3_000usize {
            let loud = make_sine(cfg.sample_rate_hz, 1_000.0, 0.5, i);
            let _ = proc.process_frame(loud, loud);
        }
        assert_eq!(proc.telemetry().bands[1].gate_state_left, GateState::Open);

        for i in 0..1_200usize {
            let mid = make_sine(cfg.sample_rate_hz, 1_000.0, 0.09, i);
            let _ = proc.process_frame(mid, mid);
        }
        assert_eq!(proc.telemetry().bands[1].gate_state_left, GateState::Open);

        for _ in 0..1_500usize {
            let _ = proc.process_frame(0.0, 0.0);
        }
        assert_eq!(
            proc.telemetry().bands[1].gate_state_left,
            GateState::Holding
        );

        for _ in 0..10_000usize {
            let _ = proc.process_frame(0.0, 0.0);
        }
        assert!(matches!(
            proc.telemetry().bands[1].gate_state_left,
            GateState::Closed | GateState::Closing
        ));
    }
}

#[test]
fn stereo_link_matches_left_and_right_gain_reduction() {
    let mut cfg = MultibandGateExpanderConfig::default();
    cfg.stereo_link = 1.0;
    cfg.detection_mode = DetectionMode::Hybrid;
    cfg.bands[2].threshold_db = -24.0;
    cfg.bands[2].range_db = -36.0;

    let linked_res = MultibandGateExpander::new(cfg);
    assert!(linked_res.is_ok());
    if let Ok(mut linked) = linked_res {
        for i in 0..2_000usize {
            let s = make_sine(cfg.sample_rate_hz, 8_000.0, 0.6, i);
            let _ = linked.process_frame(s, 0.0);
        }
        let tel = linked.telemetry().bands[2];
        assert!((tel.gain_reduction_db_left - tel.gain_reduction_db_right).abs() < 0.01);
        assert_eq!(tel.gate_state_left, tel.gate_state_right);
    }

    cfg.stereo_link = 0.0;
    let unlinked_res = MultibandGateExpander::new(cfg);
    assert!(unlinked_res.is_ok());
    if let Ok(mut unlinked) = unlinked_res {
        for i in 0..2_000usize {
            let s = make_sine(cfg.sample_rate_hz, 8_000.0, 0.6, i);
            let _ = unlinked.process_frame(s, 0.0);
        }
        let tel = unlinked.telemetry().bands[2];
        assert!(tel.gain_reduction_db_left > -2.0);
        assert!(tel.gain_reduction_db_right < -20.0);
    }
}

#[test]
fn denormal_and_non_finite_samples_are_sanitized() {
    let cfg = MultibandGateExpanderConfig::default();
    let result = MultibandGateExpander::new(cfg);
    assert!(result.is_ok());
    if let Ok(mut proc) = result {
        let mut left = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1.0e-38f32,
            -1.0e-39f32,
        ];
        let mut right = [0.0f32, 0.0, 0.0, 1.0e-38f32, 0.0];
        let res = proc.process_stereo_slice(&mut left, &mut right);
        assert!(res.is_ok());
        for (&l, &r) in left.iter().zip(right.iter()) {
            assert!(l.is_finite());
            assert!(r.is_finite());
        }
        let tel = proc.telemetry();
        assert!(tel.non_finite_sanitized >= 3);
        assert!(tel.denormals_flushed >= 3);
        assert_eq!(tel.processed_frames, 5);
    }
}

#[test]
fn interleaved_and_slice_buffer_validation() {
    let cfg = MultibandGateExpanderConfig::default();
    let result = MultibandGateExpander::new(cfg);
    assert!(result.is_ok());
    if let Ok(mut proc) = result {
        let mut l = [0.1f32, 0.2];
        let mut r = [0.1f32];
        assert_eq!(
            proc.process_stereo_slice(&mut l, &mut r).err(),
            Some(MultibandGateExpanderError::BufferLengthMismatch)
        );
        let mut odd = [0.1f32, 0.2, 0.3];
        assert_eq!(
            proc.process_interleaved_stereo(&mut odd).err(),
            Some(MultibandGateExpanderError::OddInterleavedLength)
        );
        assert_eq!(
            proc.set_band_config(3, BandConfig::default()).err(),
            Some(MultibandGateExpanderError::InvalidBandIndex)
        );
    }
}
