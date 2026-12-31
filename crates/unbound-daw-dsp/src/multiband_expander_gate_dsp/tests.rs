use super::*;

fn has_han_char(s: &str) -> bool {
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        let code = c as u32;
        if (0x4E00..=0x9FFF).contains(&code) {
            return true;
        }
    }
    false
}

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize, amp: f32) -> f32 {
    let phase = 2.0 * PI_F64 * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = pure_sin_cos_f64(phase);
    (s as f32) * amp
}

fn measure_rms_sine(
    proc: &mut MultibandExpanderGate,
    freq_hz: f64,
    amp: f32,
    warmup: usize,
    measure: usize,
) -> (f32, f32) {
    let sr = proc.config().sample_rate_hz as f64;
    let mut i = 0;
    while i < warmup {
        let s = sine_sample(freq_hz, sr, i, amp);
        let _ = proc.process_frame(s, s, None);
        i += 1;
    }
    let mut sum_in = 0.0_f64;
    let mut sum_out = 0.0_f64;
    let mut j = 0;
    while j < measure {
        let s = sine_sample(freq_hz, sr, warmup + j, amp);
        let (ol, _) = proc.process_frame(s, s, None);
        sum_in += (s as f64) * (s as f64);
        sum_out += (ol as f64) * (ol as f64);
        j += 1;
    }
    let rms_in = pure_sqrt_f64_test(sum_in / (measure as f64)) as f32;
    let rms_out = pure_sqrt_f64_test(sum_out / (measure as f64)) as f32;
    (rms_in, rms_out)
}

fn pure_sqrt_f64_test(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = x;
    if g < 1.0 {
        g = 1.0;
    }
    let mut k = 0;
    while k < 32 {
        let next = 0.5 * (g + x / g);
        if abs_f64(next - g) <= 1.0e-12 * g {
            return next;
        }
        g = next;
        k += 1;
    }
    g
}

#[test]
fn error_messages_are_simplified_chinese() {
    let all = [
        MultibandGateError::InvalidSampleRate,
        MultibandGateError::InvalidCrossoverOrder,
        MultibandGateError::InvalidCrossoverRange,
        MultibandGateError::InvalidThreshold,
        MultibandGateError::InvalidHysteresis,
        MultibandGateError::InvalidAttackMs,
        MultibandGateError::InvalidHoldMs,
        MultibandGateError::InvalidReleaseMs,
        MultibandGateError::InvalidRangeDb,
        MultibandGateError::InvalidRatio,
        MultibandGateError::InvalidStereoLink,
        MultibandGateError::InvalidBypassSmoothMs,
        MultibandGateError::InvalidBandIndex,
        MultibandGateError::InvalidBufferLength,
        MultibandGateError::InvalidSidechainLength,
    ];
    for err in all {
        let msg = err.as_str();
        assert!(!msg.is_empty());
        assert!(has_han_char(msg));
    }
}

#[test]
fn config_validation_rejects_bad_inputs() {
    let mut cfg = MultibandGateConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 100.0;
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidSampleRate)
    );

    cfg = MultibandGateConfig::default();
    cfg.crossover_hz = [1000.0, 500.0, 6000.0];
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidCrossoverOrder)
    );

    cfg = MultibandGateConfig::default();
    cfg.crossover_hz = [10.0, 500.0, 6000.0];
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidCrossoverRange)
    );

    cfg = MultibandGateConfig::default();
    cfg.crossover_hz = [120.0, 1000.0, 24_000.0];
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidCrossoverRange)
    );

    cfg = MultibandGateConfig::default();
    cfg.bands[0].threshold_db = f32::NAN;
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidThreshold)
    );

    cfg = MultibandGateConfig::default();
    cfg.bands[1].hysteresis_db = -1.0;
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidHysteresis)
    );

    cfg = MultibandGateConfig::default();
    cfg.bands[2].ratio = 0.5;
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidRatio)
    );

    cfg = MultibandGateConfig::default();
    cfg.bands[3].range_db = 2.0;
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidRangeDb)
    );

    cfg = MultibandGateConfig::default();
    cfg.bands[0].stereo_link = 1.5;
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidStereoLink)
    );

    cfg = MultibandGateConfig::default();
    cfg.bypass_smooth_ms = -5.0;
    assert_eq!(
        MultibandExpanderGate::new(cfg).err(),
        Some(MultibandGateError::InvalidBypassSmoothMs)
    );

    let mut proc = match MultibandExpanderGate::new(MultibandGateConfig::default()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        proc.set_band_config(4, BandConfig::default()),
        Err(MultibandGateError::InvalidBandIndex)
    );
}

#[test]
fn lr4_crossover_reconstructs_flat_magnitude() {
    let mut cfg = MultibandGateConfig::default();
    let mut b = 0;
    while b < NUM_BANDS {
        cfg.bands[b].enabled = false;
        b += 1;
    }
    let mut proc = match MultibandExpanderGate::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let test_freqs = [60.0, 120.0, 400.0, 1000.0, 2500.0, 6000.0, 12_000.0];
    for freq in test_freqs {
        proc.reset();
        let (rms_in, rms_out) = measure_rms_sine(&mut proc, freq, 0.5, 4096, 4096);
        let ratio = rms_out / rms_in;
        assert!(ratio > 0.985 && ratio < 1.015);
    }
}

#[test]
fn math_helpers_round_trip() {
    let dbs = [-60.0_f32, -24.0, -6.0, 0.0];
    for db in dbs {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 0.01);
    }
    let angles = [0.0_f64, 0.5, 1.2, 2.7, -3.5, 10.0];
    for a in angles {
        let (s, c) = pure_sin_cos_f64(a);
        assert!(abs_f64(s * s + c * c - 1.0) < 1.0e-9);
    }
}

#[test]
fn gate_opens_holds_hysteresis_and_closes() {
    let mut cfg = MultibandGateConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.bypass_smooth_ms = 0.0;
    let mut b = 0;
    while b < NUM_BANDS {
        cfg.bands[b] = BandConfig {
            enabled: true,
            mode: GateMode::Gate,
            threshold_db: -20.0,
            hysteresis_db: 6.0,
            attack_ms: 0.0,
            hold_ms: 15.0,
            release_ms: 0.0,
            range_db: -60.0,
            ratio: 10.0,
            stereo_link: 1.0,
            use_external_sidechain: false,
        };
        b += 1;
    }

    let mut proc = match MultibandExpanderGate::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let open_amp = db_to_linear(-10.0);
    let hyst_amp = db_to_linear(-23.0);
    let close_amp = db_to_linear(-32.0);
    let mut i = 0;
    while i < 1024 {
        let _ = proc.process_frame(open_amp, open_amp, None);
        i += 1;
    }
    let snap_open = proc.snapshot();
    assert_eq!(snap_open.bands[0].stage[0], GateStage::Open);

    let mut j = 0;
    while j < 128 {
        let _ = proc.process_frame(hyst_amp, hyst_amp, None);
        j += 1;
    }
    let snap_hyst = proc.snapshot();
    assert!(matches!(
        snap_hyst.bands[0].stage[0],
        GateStage::Open | GateStage::Holding
    ));

    let mut k = 0;
    while k < 400 {
        let _ = proc.process_frame(close_amp, close_amp, None);
        k += 1;
    }
    let snap_hold = proc.snapshot();
    assert_eq!(snap_hold.bands[0].stage[0], GateStage::Holding);

    let mut m = 0;
    while m < 2048 {
        let _ = proc.process_frame(close_amp, close_amp, None);
        m += 1;
    }
    let snap_closed = proc.snapshot();
    assert_eq!(snap_closed.bands[0].stage[0], GateStage::Closed);
}

#[test]
fn downward_expander_attenuates_proportionally() {
    let mut cfg = MultibandGateConfig::default();
    let mut b = 0;
    while b < NUM_BANDS {
        cfg.bands[b] = BandConfig {
            enabled: true,
            mode: GateMode::Expander,
            threshold_db: -20.0,
            hysteresis_db: 0.0,
            attack_ms: 0.0,
            hold_ms: 0.0,
            release_ms: 0.0,
            range_db: -40.0,
            ratio: 3.0,
            stereo_link: 1.0,
            use_external_sidechain: false,
        };
        b += 1;
    }

    let mut proc = match MultibandExpanderGate::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let test_level = db_to_linear(-30.0);
    let mut i = 0;
    while i < 2000 {
        let _ = proc.process_frame(test_level, test_level, None);
        i += 1;
    }
    let snap = proc.snapshot();
    assert!(snap.bands[0].gain_reduction_db[0] < -15.0);
    assert!(snap.bands[0].gain_reduction_db[0] > -25.0);
}

#[test]
fn per_band_independence_gates_only_selected_band() {
    let mut cfg = MultibandGateConfig::default();
    let mut b = 0;
    while b < NUM_BANDS {
        cfg.bands[b].enabled = false;
        b += 1;
    }
    cfg.bands[0] = BandConfig {
        enabled: true,
        mode: GateMode::Gate,
        threshold_db: -10.0,
        hysteresis_db: 0.0,
        attack_ms: 0.0,
        hold_ms: 0.0,
        release_ms: 0.0,
        range_db: -60.0,
        ratio: 10.0,
        stereo_link: 1.0,
        use_external_sidechain: false,
    };

    let mut proc = match MultibandExpanderGate::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (in_low, out_low) = measure_rms_sine(&mut proc, 30.0, 0.1, 4096, 4096);
    assert!(out_low < in_low * 0.05);

    proc.reset();
    let (in_high, out_high) = measure_rms_sine(&mut proc, 10_000.0, 0.1, 2048, 2048);
    let ratio_high = out_high / in_high;
    assert!(ratio_high > 0.95 && ratio_high < 1.05);
}

#[test]
fn external_sidechain_and_stereo_link() {
    let mut cfg = MultibandGateConfig::default();
    let mut b = 0;
    while b < NUM_BANDS {
        cfg.bands[b] = BandConfig {
            enabled: true,
            mode: GateMode::Gate,
            threshold_db: -20.0,
            hysteresis_db: 0.0,
            attack_ms: 0.0,
            hold_ms: 0.0,
            release_ms: 0.0,
            range_db: -60.0,
            ratio: 10.0,
            stereo_link: 1.0,
            use_external_sidechain: true,
        };
        b += 1;
    }

    let mut proc = match MultibandExpanderGate::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut i = 0;
    while i < 512 {
        let _ = proc.process_frame(0.05, 0.05, Some((0.8, 0.0)));
        i += 1;
    }
    let linked = proc.snapshot();
    assert_eq!(linked.bands[0].stage[0], GateStage::Open);
    assert_eq!(linked.bands[0].stage[1], GateStage::Open);

    let mut dual = cfg;
    let mut k = 0;
    while k < NUM_BANDS {
        dual.bands[k].stereo_link = 0.0;
        k += 1;
    }
    assert!(proc.set_config(dual).is_ok());
    proc.reset();

    let mut j = 0;
    while j < 512 {
        let _ = proc.process_frame(0.05, 0.05, Some((0.8, 0.0)));
        j += 1;
    }
    let unlinked = proc.snapshot();
    assert_eq!(unlinked.bands[0].stage[0], GateStage::Open);
    assert_eq!(unlinked.bands[0].stage[1], GateStage::Closed);
}

#[test]
fn bypass_smoothing_and_buffer_apis() {
    let mut cfg = MultibandGateConfig::default();
    cfg.bypass = false;
    cfg.bypass_smooth_ms = 5.0;
    let mut proc = match MultibandExpanderGate::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    proc.set_bypass(true);
    let _ = proc.process_frame(0.5, 0.5, None);
    let early = proc.snapshot().bypass_mix;
    assert!(early > 0.0 && early < 0.5);

    let mut buf = [0.5_f32; 4096];
    assert!(proc.process_interleaved_in_place(&mut buf, None).is_ok());
    let late = proc.snapshot().bypass_mix;
    assert!(late > 0.99);

    let mut odd = [0.0_f32; 3];
    assert_eq!(
        proc.process_interleaved_in_place(&mut odd, None),
        Err(MultibandGateError::InvalidBufferLength)
    );
    let mut even = [0.0_f32; 4];
    let bad_sc = [0.0_f32; 2];
    assert_eq!(
        proc.process_interleaved_in_place(&mut even, Some(&bad_sc)),
        Err(MultibandGateError::InvalidSidechainLength)
    );

    let in_l = [0.2_f32; 16];
    let in_r = [0.2_f32; 16];
    let mut out_l = [0.0_f32; 16];
    let mut out_r = [0.0_f32; 16];
    assert!(
        proc.process_planar(&in_l, &in_r, &mut out_l, &mut out_r, None)
            .is_ok()
    );
}

#[test]
fn sanitizes_nan_inf_and_denormals() {
    let mut proc = match MultibandExpanderGate::new(MultibandGateConfig::default()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (l1, r1) = proc.process_frame(f32::NAN, f32::INFINITY, Some((f32::NEG_INFINITY, 1.0e-30)));
    assert!(l1.is_finite() && r1.is_finite());
    let counters = proc.counters();
    assert!(counters.nan_replaced >= 1);
    assert!(counters.inf_replaced >= 2);
    assert!(counters.denormal_flushed >= 1);

    proc.reset_counters();
    let cleared = proc.counters();
    assert_eq!(cleared.nan_replaced, 0);
    assert_eq!(cleared.inf_replaced, 0);
    assert_eq!(cleared.denormal_flushed, 0);
}
