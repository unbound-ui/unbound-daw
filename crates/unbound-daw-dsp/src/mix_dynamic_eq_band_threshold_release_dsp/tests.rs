use super::*;

fn make_sine_buffer(sample_rate_hz: f32, freq_hz: f32, amp: f32, len: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    let step = TWO_PI_F64 * freq_hz as f64 / sample_rate_hz as f64;
    let mut phase = 0.0f64;
    let mut i = 0;
    while i < len {
        let (s, _) = sin_cos_f64(phase);
        out.push((s * amp as f64) as f32);
        phase += step;
        if phase >= TWO_PI_F64 {
            phase -= TWO_PI_F64;
        }
        i += 1;
    }
    out
}

fn rms_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return SILENCE_DB_FLOOR as f32;
    }
    let mut sum_sq = 0.0f64;
    let mut i = 0;
    while i < samples.len() {
        let v = samples[i] as f64;
        sum_sq += v * v;
        i += 1;
    }
    linear_to_db_f64(sqrt_f64(sum_sq / samples.len() as f64)) as f32
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    let mut peak = 0.0f32;
    let n = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i = 0;
    while i < n {
        let d = abs_f32(a[i] - b[i]);
        if d > peak {
            peak = d;
        }
        i += 1;
    }
    peak
}

#[test]
fn math_primitives_match_expected_accuracy() {
    let sqrt_val = sqrt_f64(2.0);
    assert!(abs_f64(sqrt_val - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-15);
    assert!(abs_f64(sqrt_f64(-3.0)) < 1.0e-15);

    let e_val = exp_f64(1.0);
    assert!(abs_f64(e_val - core::f64::consts::E) < 1.0e-9);
    assert!(abs_f64(ln_f64(core::f64::consts::E) - 1.0) < 1.0e-9);
    assert!(abs_f64(ln_f64(exp_f64(3.25)) - 3.25) < 1.0e-8);

    assert!(abs_f64(db_to_linear_f64(0.0) - 1.0) < 1.0e-9);
    assert!(abs_f64(db_to_linear_f64(-20.0) - 0.1) < 1.0e-8);
    assert!(abs_f64(linear_to_db_f64(0.5) - (-6.020_599_9)) < 1.0e-3);
    assert!(abs_f64(linear_to_db_f64(0.0) - SILENCE_DB_FLOOR) < 1.0e-9);

    let (s0, c0) = sin_cos_f64(0.0);
    assert!(abs_f64(s0) < 1.0e-12);
    assert!(abs_f64(c0 - 1.0) < 1.0e-12);
    let (s_pi2, c_pi2) = sin_cos_f64(HALF_PI_F64);
    assert!(abs_f64(s_pi2 - 1.0) < 1.0e-10);
    assert!(abs_f64(c_pi2) < 1.0e-10);
    assert!(abs_f64(tan_f64(PI_F64 * 0.25) - 1.0) < 1.0e-8);
    assert!(abs_f64(tanh_soft_f64(0.0)) < 1.0e-12);
    assert!(tanh_soft_f64(10.0) > 0.999);
    assert!(tanh_soft_f64(-10.0) < -0.999);
}

#[test]
fn error_messages_and_enum_labels_are_simplified_chinese() {
    let errors = [
        DynamicEqError::InvalidSampleRate,
        DynamicEqError::BandIndexOutOfRange,
        DynamicEqError::InvalidFrequency,
        DynamicEqError::InvalidQ,
        DynamicEqError::InvalidThreshold,
        DynamicEqError::InvalidKnee,
        DynamicEqError::InvalidRatio,
        DynamicEqError::InvalidStaticGain,
        DynamicEqError::InvalidDynamicRange,
        DynamicEqError::InvalidAttackMs,
        DynamicEqError::InvalidReleaseMs,
        DynamicEqError::InvalidHoldMs,
        DynamicEqError::InvalidSmoothingMs,
        DynamicEqError::InvalidSidechainQ,
        DynamicEqError::InvalidSidechainOffset,
        DynamicEqError::InvalidRmsMs,
        DynamicEqError::InvalidSlowReleaseFactor,
        DynamicEqError::InvalidSlewRate,
        DynamicEqError::InvalidTrimGain,
        DynamicEqError::InvalidWetMix,
        DynamicEqError::InvalidCouplingWeight,
        DynamicEqError::InvalidCouplingStrength,
        DynamicEqError::InvalidFrameCount,
        DynamicEqError::NonFiniteInput,
    ];
    for err in errors {
        let msg = err.label_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch > '\u{007f}'));
        assert_eq!(format!("{err}"), msg);
    }
    assert!(BandFilterKind::Bell.label_zh().contains("钟形"));
    assert!(BandFilterKind::LowShelf.label_zh().contains("低频"));
    assert!(BandFilterKind::HighShelf.label_zh().contains("高频"));
    assert!(DynamicMode::Bidirectional.label_zh().contains("双向"));
    assert!(DetectorMode::Hybrid.label_zh().contains("混合"));
    assert!(StereoLinkMode::MidSide.label_zh().contains("中侧"));
    assert!(ReleaseCurveMode::AutoDualStage.label_zh().contains("双段"));
    assert!(BandSidechainSource::External.label_zh().contains("外部"));
}

#[test]
fn validation_rejects_out_of_range_and_non_finite_configs() {
    assert_eq!(
        MultibandDynamicEqDsp::default_mastering(1_000.0).err(),
        Some(DynamicEqError::InvalidSampleRate)
    );
    assert_eq!(
        MultibandDynamicEqDsp::default_mastering(f32::NAN).err(),
        Some(DynamicEqError::NonFiniteInput)
    );

    let mut dsp = MultibandDynamicEqDsp::default_mastering(48_000.0)
        .ok()
        .or(None);
    assert!(dsp.is_some());
    if let Some(ref mut engine) = dsp {
        assert_eq!(engine.band_count(), 8);
        assert_eq!(
            engine.get_band_config(8).err(),
            Some(DynamicEqError::BandIndexOutOfRange)
        );
        let mut bad = DynamicEqBandConfig::default_for_index(2);
        bad.freq_hz = 25_000.0;
        assert_eq!(
            engine.set_band_config(2, bad).err(),
            Some(DynamicEqError::InvalidFrequency)
        );
        bad.freq_hz = 500.0;
        bad.q = 0.01;
        assert_eq!(
            engine.set_band_config(2, bad).err(),
            Some(DynamicEqError::InvalidQ)
        );
        bad.q = 1.2;
        bad.ratio = 0.5;
        assert_eq!(
            engine.set_band_config(2, bad).err(),
            Some(DynamicEqError::InvalidRatio)
        );
        bad.ratio = 3.0;
        bad.dynamic_lower_limit_db = 2.0;
        assert_eq!(
            engine.set_band_config(2, bad).err(),
            Some(DynamicEqError::InvalidDynamicRange)
        );
        bad.dynamic_lower_limit_db = -12.0;
        bad.release_ms = f32::INFINITY;
        assert_eq!(
            engine.set_band_config(2, bad).err(),
            Some(DynamicEqError::NonFiniteInput)
        );
    }
}

#[test]
fn svf_bell_low_shelf_high_shelf_response_matches_target_gain() {
    let sr = 48_000.0;
    let bell_boost = compute_svf_magnitude_db(BandFilterKind::Bell, sr, 1_000.0, 1.4, 6.0, 1_000.0);
    assert!(abs_f64(bell_boost - 6.0) < 0.35);

    let bell_cut = compute_svf_magnitude_db(BandFilterKind::Bell, sr, 1_000.0, 1.4, -6.0, 1_000.0);
    assert!(abs_f64(bell_cut - (-6.0)) < 0.35);

    let bell_far = compute_svf_magnitude_db(BandFilterKind::Bell, sr, 1_000.0, 2.0, 6.0, 100.0);
    assert!(abs_f64(bell_far) < 0.5);

    let low_shelf_low =
        compute_svf_magnitude_db(BandFilterKind::LowShelf, sr, 200.0, 0.707, 5.0, 40.0);
    let low_shelf_high =
        compute_svf_magnitude_db(BandFilterKind::LowShelf, sr, 200.0, 0.707, 5.0, 4_000.0);
    assert!(low_shelf_low > 3.8 && low_shelf_low < 5.6);
    assert!(abs_f64(low_shelf_high) < 0.4);

    let high_shelf_high = compute_svf_magnitude_db(
        BandFilterKind::HighShelf,
        sr,
        4_000.0,
        0.707,
        -6.0,
        12_000.0,
    );
    let high_shelf_low =
        compute_svf_magnitude_db(BandFilterKind::HighShelf, sr, 4_000.0, 0.707, -6.0, 200.0);
    assert!(high_shelf_high < -4.2 && high_shelf_high > -6.5);
    assert!(abs_f64(high_shelf_low) < 0.4);
}

#[test]
fn gain_computer_supports_bidirectional_modes_and_range_limits() {
    let mut cfg = DynamicEqBandConfig::default_for_index(3);
    cfg.threshold_db = -20.0;
    cfg.knee_db = 0.0;
    cfg.ratio = 4.0;
    cfg.dynamic_range_db = -6.0;
    cfg.dynamic_lower_limit_db = -6.0;
    cfg.dynamic_upper_limit_db = 6.0;

    cfg.dynamic_mode = DynamicMode::DownwardCompress;
    assert!(abs_f64(compute_band_dynamic_gain_db(&cfg, -30.0)) < 1.0e-6);
    let g_down = compute_band_dynamic_gain_db(&cfg, -12.0);
    assert!(abs_f64(g_down - (-6.0)) < 1.0e-6);
    let g_down_clamped = compute_band_dynamic_gain_db(&cfg, 0.0);
    assert!(abs_f64(g_down_clamped - (-6.0)) < 1.0e-6);

    cfg.dynamic_mode = DynamicMode::UpwardCompress;
    cfg.dynamic_range_db = 5.0;
    let g_up = compute_band_dynamic_gain_db(&cfg, -32.0);
    assert!(abs_f64(g_up - 5.0) < 1.0e-6);
    assert!(abs_f64(compute_band_dynamic_gain_db(&cfg, -10.0)) < 1.0e-6);

    cfg.dynamic_mode = DynamicMode::DownwardExpand;
    cfg.dynamic_range_db = -9.0;
    cfg.dynamic_lower_limit_db = -9.0;
    let g_exp_down = compute_band_dynamic_gain_db(&cfg, -25.0);
    assert!(abs_f64(g_exp_down - (-9.0)) < 1.0e-6);

    cfg.dynamic_mode = DynamicMode::UpwardExpand;
    cfg.dynamic_range_db = 6.0;
    let g_exp_up = compute_band_dynamic_gain_db(&cfg, -15.0);
    assert!(abs_f64(g_exp_up - 6.0) < 1.0e-6);

    cfg.dynamic_mode = DynamicMode::Bidirectional;
    cfg.dynamic_range_db = 4.0;
    cfg.dynamic_lower_limit_db = -4.0;
    cfg.dynamic_upper_limit_db = 4.0;
    assert!(compute_band_dynamic_gain_db(&cfg, -8.0) < -3.9);
    assert!(compute_band_dynamic_gain_db(&cfg, -32.0) > 3.9);
}

#[test]
fn soft_knee_transition_is_continuous_and_monotonic() {
    let mut cfg = DynamicEqBandConfig::default_for_index(4);
    cfg.dynamic_mode = DynamicMode::DownwardCompress;
    cfg.threshold_db = -20.0;
    cfg.knee_db = 12.0;
    cfg.ratio = 4.0;
    cfg.dynamic_range_db = -12.0;
    cfg.dynamic_lower_limit_db = -12.0;
    cfg.dynamic_upper_limit_db = 12.0;

    let mut samples = [TransferCurveSample::default(); 65];
    let ok = sample_band_transfer_curve(&cfg, -40.0, 0.0, &mut samples).is_ok();
    assert!(ok);
    let mut i = 1;
    while i < samples.len() {
        let prev = samples[i - 1].dynamic_gain_db;
        let curr = samples[i].dynamic_gain_db;
        assert!(curr <= prev + 1.0e-5);
        assert!(abs_f32(curr - prev) < 1.2);
        i += 1;
    }
}

#[test]
fn downward_compression_reduces_loud_band_energy() {
    let sr = 48_000.0;
    let Ok(mut dsp) = MultibandDynamicEqDsp::default_mastering(sr) else {
        assert!(false);
        return;
    };
    let mut global = dsp.global_config();
    global.coupling_enabled = false;
    global.soft_clip_guard = false;
    assert!(dsp.set_global_config(global).is_ok());

    let mut i = 0;
    while i < 8 {
        assert!(dsp.set_band_enabled(i, i == 4).is_ok());
        i += 1;
    }
    let mut cfg = DynamicEqBandConfig::default_for_index(4);
    cfg.freq_hz = 1_000.0;
    cfg.q = 1.2;
    cfg.sidechain_q = 1.2;
    cfg.threshold_db = -24.0;
    cfg.ratio = 6.0;
    cfg.dynamic_range_db = -9.0;
    cfg.dynamic_lower_limit_db = -12.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 40.0;
    cfg.knee_db = 2.0;
    assert!(dsp.set_band_config(4, cfg).is_ok());

    let input = make_sine_buffer(sr, 1_000.0, 0.6, 8_192);
    let mut out_l = input.clone();
    let mut out_r = input.clone();
    assert!(dsp.process_block(&mut out_l, &mut out_r).is_ok());

    let in_db = rms_db(&input[4_096..]);
    let out_db = rms_db(&out_l[4_096..]);
    assert!(out_db < in_db - 2.0);
    assert!(dsp.telemetry().bands[4].smoothed_dynamic_gain_db < -2.0);
}

#[test]
fn coeff_smoothing_and_slew_limiter_prevent_abrupt_jumps() {
    let sr = 48_000.0;
    let mut smoother = SlewLimitedGainSmoother::new(0.0, 2.0, 1.0, sr);
    let max_expected_step = 1.0 * 1000.0 / sr as f64 + 1.0e-4;
    let mut prev = 0.0;
    let mut i = 0;
    while i < 200 {
        let next = smoother.next(-18.0);
        assert!(abs_f64(next - prev) <= max_expected_step);
        prev = next;
        i += 1;
    }
    assert!(prev < -2.0);

    let c0 = compute_svf_coeffs(BandFilterKind::Bell, sr as f64, 1_000.0, 1.2, 0.0);
    let c1 = compute_svf_coeffs(BandFilterKind::Bell, sr as f64, 2_500.0, 2.8, -12.0);
    let raw_jump = estimate_max_coeff_step(&c0, &c1);
    let mut coeff_smoother = SmoothedSvfCoeffs::new(c0, 10.0, sr as f64);
    let mut max_step = 0.0;
    let mut last = c0;
    let mut k = 0;
    while k < 300 {
        let curr = *coeff_smoother.step_toward(&c1);
        let step = estimate_max_coeff_step(&last, &curr);
        if step > max_step {
            max_step = step;
        }
        last = curr;
        k += 1;
    }
    assert!(max_step < raw_jump * 0.05);
}

#[test]
fn release_modes_and_hold_behave_predictably() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBandConfig::default_for_index(2);
    cfg.hold_ms = 10.0;
    cfg.attack_ms = 1.0;
    cfg.release_ms = 30.0;
    cfg.auto_release_slow_factor = 6.0;

    let mut det_manual = BandEnvelopeDetector::new(&cfg, sr);
    let mut det_auto = BandEnvelopeDetector::new(&cfg, sr);
    let mut i = 0;
    while i < 2_000 {
        let _ = det_manual.update_from_abs(0.8, DetectorMode::Peak, ReleaseCurveMode::Manual);
        let _ = det_auto.update_from_abs(0.8, DetectorMode::Peak, ReleaseCurveMode::AutoDualStage);
        i += 1;
    }
    let hold_start_peak = det_manual.peak_env;
    let mut h = 0;
    while h < 200 {
        let _ = det_manual.update_from_abs(0.0, DetectorMode::Peak, ReleaseCurveMode::Manual);
        let _ = det_auto.update_from_abs(0.0, DetectorMode::Peak, ReleaseCurveMode::AutoDualStage);
        h += 1;
    }
    assert!(abs_f64(det_manual.peak_env - hold_start_peak) < 1.0e-6);

    let mut r = 0;
    while r < 2_500 {
        let _ = det_manual.update_from_abs(0.0, DetectorMode::Peak, ReleaseCurveMode::Manual);
        let _ = det_auto.update_from_abs(0.0, DetectorMode::Peak, ReleaseCurveMode::AutoDualStage);
        r += 1;
    }
    assert!(det_auto.peak_env > det_manual.peak_env);
}

#[test]
fn cross_band_coupling_offsets_adjacent_band_gain() {
    let sr = 48_000.0;
    let Ok(mut dsp_uncoupled) = MultibandDynamicEqDsp::default_mastering(sr) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_coupled) = MultibandDynamicEqDsp::default_mastering(sr) else {
        assert!(false);
        return;
    };
    let mut g_off = dsp_uncoupled.global_config();
    g_off.coupling_enabled = false;
    assert!(dsp_uncoupled.set_global_config(g_off).is_ok());

    let mut g_on = dsp_coupled.global_config();
    g_on.coupling_enabled = true;
    g_on.coupling_strength = 0.8;
    assert!(dsp_coupled.set_global_config(g_on).is_ok());

    let mut b = 0;
    while b < 8 {
        let enabled = b == 3 || b == 4;
        assert!(dsp_uncoupled.set_band_enabled(b, enabled).is_ok());
        assert!(dsp_coupled.set_band_enabled(b, enabled).is_ok());
        b += 1;
    }
    assert!(dsp_coupled.set_band_coupling_weight(3, 0.9).is_ok());
    assert!(dsp_coupled.set_band_coupling_weight(4, 0.9).is_ok());
    assert!(dsp_uncoupled.set_band_threshold_db(3, -30.0).is_ok());
    assert!(dsp_coupled.set_band_threshold_db(3, -30.0).is_ok());
    assert!(dsp_uncoupled.set_band_threshold_db(4, 6.0).is_ok());
    assert!(dsp_coupled.set_band_threshold_db(4, 6.0).is_ok());

    let sig = make_sine_buffer(sr, 560.0, 0.5, 4_096);
    let mut l1 = sig.clone();
    let mut r1 = sig.clone();
    let mut l2 = sig.clone();
    let mut r2 = sig;
    assert!(dsp_uncoupled.process_block(&mut l1, &mut r1).is_ok());
    assert!(dsp_coupled.process_block(&mut l2, &mut r2).is_ok());

    assert!(abs_f32(dsp_uncoupled.telemetry().bands[4].coupled_offset_db) < 1.0e-5);
    assert!(dsp_coupled.telemetry().bands[4].coupled_offset_db < -0.1);
}

#[test]
fn external_sidechain_and_global_bypass_work_cleanly() {
    let sr = 48_000.0;
    let Ok(mut dsp) = MultibandDynamicEqDsp::default_mastering(sr) else {
        assert!(false);
        return;
    };
    let mut i = 0;
    while i < 8 {
        assert!(dsp.set_band_enabled(i, i == 5).is_ok());
        i += 1;
    }
    let mut cfg = DynamicEqBandConfig::default_for_index(5);
    cfg.sidechain_source = BandSidechainSource::External;
    cfg.freq_hz = 2_800.0;
    cfg.threshold_db = -26.0;
    cfg.ratio = 6.0;
    cfg.dynamic_range_db = -10.0;
    assert!(dsp.set_band_config(5, cfg).is_ok());

    let program = make_sine_buffer(sr, 2_800.0, 0.03, 2_048);
    let sc_hot = make_sine_buffer(sr, 2_800.0, 0.7, 2_048);
    let mut l = program.clone();
    let mut r = program.clone();
    assert!(
        dsp.process_block_with_sidechain(&mut l, &mut r, &sc_hot, &sc_hot)
            .is_ok()
    );
    assert!(dsp.telemetry().bands[5].smoothed_dynamic_gain_db < -1.0);

    let mut global = dsp.global_config();
    global.global_bypass = true;
    assert!(dsp.set_global_config(global).is_ok());
    let mut lb = program.clone();
    let mut rb = program.clone();
    assert!(dsp.process_block(&mut lb, &mut rb).is_ok());
    assert!(max_abs_diff(&program, &lb) < 1.0e-6);
}

#[test]
fn non_finite_inputs_are_sanitized_and_stereo_modes_run_stable() {
    let sr = 48_000.0;
    let Ok(mut dsp) = MultibandDynamicEqDsp::default_mastering(sr) else {
        assert!(false);
        return;
    };
    let (ol, or) = dsp.process_frame(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite() && or.is_finite());
    assert!(dsp.telemetry().non_finite_sanitized_count >= 1);

    for mode in [
        StereoLinkMode::Linked,
        StereoLinkMode::DualMono,
        StereoLinkMode::MidSide,
    ] {
        let mut g = dsp.global_config();
        g.stereo_link_mode = mode;
        assert!(dsp.set_global_config(g).is_ok());
        dsp.reset();
        let l_in = make_sine_buffer(sr, 440.0, 0.4, 512);
        let r_in = make_sine_buffer(sr, 880.0, 0.25, 512);
        let mut l = l_in;
        let mut r = r_in;
        assert!(dsp.process_block(&mut l, &mut r).is_ok());
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(r.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn response_grid_and_mono_processing_are_consistent() {
    let sr = 48_000.0;
    let Ok(mut dsp) = MultibandDynamicEqDsp::default_mastering(sr) else {
        assert!(false);
        return;
    };
    let mut cfg = DynamicEqBandConfig::default_for_index(4);
    cfg.static_gain_db = 3.0;
    assert!(dsp.set_band_config(4, cfg).is_ok());

    let freqs = [60.0, 250.0, 1_250.0, 6_300.0];
    let mut grid = [0.0f32; 4];
    assert!(estimate_frequency_response_grid(&dsp, &freqs, &mut grid, false).is_ok());
    assert!(grid[2] > 2.2 && grid[2] < 3.6);
    assert!(abs_f32(grid[0]) < 0.8);

    let mut mono = make_sine_buffer(sr, 1_250.0, 0.2, 1_024);
    assert!(dsp.process_mono_block(&mut mono).is_ok());
    assert!(mono.iter().all(|v| v.is_finite()));
    assert_eq!(dsp.snapshot_band_gains_db().len(), 8);
    assert_eq!(dsp.snapshot_band_thresholds_db().len(), 8);
    dsp.reset_peaks();
    assert!(abs_f32(dsp.telemetry().input_peak_l) < 1.0e-6);
}
