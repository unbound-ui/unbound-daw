use super::*;

fn abs_diff(a: f64, b: f64) -> f64 {
    let d = a - b;
    if d < 0.0 { -d } else { d }
}

fn sine_wave(freq_hz: f64, sample_rate: f64, index: usize, amplitude: f64) -> f64 {
    let phase = 2.0 * core::f64::consts::PI * freq_hz * (index as f64) / sample_rate;
    let (s, _) = sin_cos_f64(phase);
    amplitude * s
}

#[test]
fn lr4_two_band_magnitude_and_phase_sum_flat() {
    let sr = 48_000.0;
    let cfg = CrossoverNetworkConfig::two_band(sr, 1_000.0);
    let Ok(net) = CrossoverNetwork::new(cfg) else {
        assert!(false);
        return;
    };
    let test_freqs = [40.0, 120.0, 500.0, 1_000.0, 2_500.0, 8_000.0, 16_000.0];
    for &freq in &test_freqs {
        let summed = net.summed_magnitude_at(freq);
        assert!(abs_diff(summed, 1.0) < 1.0e-12);
    }
    let Ok((lp_re, lp_im)) = net.band_response_at(0, 1_000.0) else {
        assert!(false);
        return;
    };
    let Ok((hp_re, hp_im)) = net.band_response_at(1, 1_000.0) else {
        assert!(false);
        return;
    };
    let lp_mag = sqrt_f64(lp_re * lp_re + lp_im * lp_im);
    let hp_mag = sqrt_f64(hp_re * hp_re + hp_im * hp_im);
    assert!(abs_diff(lp_mag, 0.5) < 1.0e-9);
    assert!(abs_diff(hp_mag, 0.5) < 1.0e-9);
    assert!(abs_diff(lp_re, hp_re) < 1.0e-9);
    assert!(abs_diff(lp_im, hp_im) < 1.0e-9);
}

#[test]
fn lr4_three_and_four_band_allpass_phase_alignment_is_flat() {
    let sr = 48_000.0;
    let cfg3 = CrossoverNetworkConfig::three_band(sr, 250.0, 3_200.0);
    let Ok(net3) = CrossoverNetwork::new(cfg3) else {
        assert!(false);
        return;
    };
    let cfg4 = CrossoverNetworkConfig::four_band(sr, 120.0, 900.0, 5_000.0);
    let Ok(net4) = CrossoverNetwork::new(cfg4) else {
        assert!(false);
        return;
    };
    let test_freqs = [
        30.0, 120.0, 250.0, 600.0, 900.0, 1_800.0, 3_200.0, 5_000.0, 12_000.0, 18_000.0,
    ];
    for &freq in &test_freqs {
        assert!(abs_diff(net3.summed_magnitude_at(freq), 1.0) < 1.0e-11);
        assert!(abs_diff(net4.summed_magnitude_at(freq), 1.0) < 1.0e-11);
    }
    let ap_coeffs = net4.phase_alignment_coeffs();
    for &coeff in &ap_coeffs {
        for &freq in &test_freqs {
            assert!(abs_diff(coeff.magnitude_at(freq, sr), 1.0) < 1.0e-12);
        }
    }
}

#[test]
fn zero_phase_two_band_split_preserves_symmetry_and_unity_sum() {
    let sr = 48_000.0;
    let mut input = [0.0; 256];
    let center = 128;
    input[center] = 1.0;
    let mut low = [0.0; 256];
    let mut high = [0.0; 256];
    let mut scratch = [0.0; 256];
    let res = zero_phase_two_band_split(&input, &mut low, &mut high, &mut scratch, 1_500.0, sr);
    assert!(res.is_ok());
    for offset in 1..40 {
        let left_low = low[center - offset];
        let right_low = low[center + offset];
        assert!(abs_diff(left_low, right_low) < 1.0e-6);
        let left_high = high[center - offset];
        let right_high = high[center + offset];
        assert!(abs_diff(left_high, right_high) < 1.0e-6);
    }
    let mut sum_energy = 0.0;
    for idx in 0..256 {
        let diff = (low[idx] + high[idx]) - input[idx];
        sum_energy += diff * diff;
    }
    assert!(sum_energy < 1.0e-4);
}

#[test]
fn peak_and_rms_envelope_detectors_track_attack_and_release() {
    let sr = 48_000.0;
    let mut peak = EnvelopeDetector::new(DetectionMode::Peak, 2.0, 50.0, 15.0, sr);
    let mut rms = EnvelopeDetector::new(DetectionMode::Rms, 2.0, 50.0, 15.0, sr);
    for idx in 0..2_400 {
        let s = sine_wave(1_000.0, sr, idx, 1.0);
        peak.process(s);
        rms.process(s);
    }
    let peak_after_burst = peak.level_linear();
    let rms_after_burst = rms.level_linear();
    assert!(peak_after_burst > 0.65);
    assert!(rms_after_burst > 0.60 && rms_after_burst < 0.78);
    assert!(peak_after_burst > rms_after_burst);
    for _ in 0..7_200 {
        peak.process(0.0);
        rms.process(0.0);
    }
    assert!(peak.level_linear() < peak_after_burst * 0.25);
    assert!(rms.level_linear() < rms_after_burst * 0.25);
}

#[test]
fn dynamic_band_gain_curve_supports_bidirectional_compress_and_expand() {
    let mut compress_cfg = DynamicBandConfig::neutral();
    compress_cfg.dynamic_mode = DynamicMode::Compress;
    compress_cfg.threshold_db = -20.0;
    compress_cfg.ratio = 4.0;
    compress_cfg.range_db = 9.0;
    compress_cfg.knee_db = 0.0;
    assert!(abs_diff(compress_cfg.compute_dynamic_gain_db(-25.0), 0.0) < 1.0e-12);
    assert!(abs_diff(compress_cfg.compute_dynamic_gain_db(-12.0), -6.0) < 1.0e-12);
    assert!(abs_diff(compress_cfg.compute_dynamic_gain_db(0.0), -9.0) < 1.0e-12);

    let mut expand_cfg = compress_cfg;
    expand_cfg.dynamic_mode = DynamicMode::Expand;
    assert!(abs_diff(expand_cfg.compute_dynamic_gain_db(-25.0), 0.0) < 1.0e-12);
    assert!(abs_diff(expand_cfg.compute_dynamic_gain_db(-12.0), 6.0) < 1.0e-12);
    assert!(abs_diff(expand_cfg.compute_dynamic_gain_db(0.0), 9.0) < 1.0e-12);

    let mut down_expand_cfg = compress_cfg;
    down_expand_cfg.dynamic_mode = DynamicMode::DownwardExpand;
    assert!(abs_diff(down_expand_cfg.compute_dynamic_gain_db(-15.0), 0.0) < 1.0e-12);
    assert!(abs_diff(down_expand_cfg.compute_dynamic_gain_db(-28.0), -6.0) < 1.0e-12);
    assert!(abs_diff(down_expand_cfg.compute_dynamic_gain_db(-50.0), -9.0) < 1.0e-12);

    let mut bi_cfg = compress_cfg;
    bi_cfg.dynamic_mode = DynamicMode::Bidirectional;
    assert!(abs_diff(bi_cfg.compute_dynamic_gain_db(-12.0), -6.0) < 1.0e-12);
    assert!(abs_diff(bi_cfg.compute_dynamic_gain_db(-28.0), 6.0) < 1.0e-12);
    assert!(abs_diff(bi_cfg.compute_dynamic_gain_db(-50.0), 9.0) < 1.0e-12);
}

#[test]
fn soft_knee_transition_is_continuous_and_monotonic() {
    let mut cfg = DynamicBandConfig::neutral();
    cfg.dynamic_mode = DynamicMode::Compress;
    cfg.threshold_db = -18.0;
    cfg.ratio = 4.0;
    cfg.range_db = 18.0;
    cfg.knee_db = 6.0;
    let mut prev = 0.0;
    for step in 0..=40 {
        let level_db = -24.0 + (step as f64) * 0.5;
        let g = cfg.compute_dynamic_gain_db(level_db);
        assert!(g <= prev + 1.0e-12);
        prev = g;
    }
    let at_thresh = cfg.compute_dynamic_gain_db(-18.0);
    assert!(at_thresh < 0.0 && at_thresh > -2.0);
}

#[test]
fn processor_deterministic_reset_and_band_selective_compression() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqConfig::new(CrossoverNetworkConfig::three_band(sr, 250.0, 2_500.0));
    cfg.bands[0].dynamic_mode = DynamicMode::Compress;
    cfg.bands[0].threshold_db = -24.0;
    cfg.bands[0].ratio = 6.0;
    cfg.bands[0].range_db = 12.0;
    cfg.bands[0].attack_ms = 1.0;
    cfg.bands[0].release_ms = 30.0;
    cfg.bands[1].range_db = 0.0;
    cfg.bands[2].range_db = 0.0;

    let Ok(mut proc_a) = DynamicEqCrossoverProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut proc_b) = DynamicEqCrossoverProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut last_a = 0.0;
    let mut last_gain_low = 0.0;
    let mut last_gain_high = 0.0;
    for idx in 0..2_000 {
        let s = sine_wave(100.0, sr, idx, 0.8);
        let Ok(out_a) = proc_a.process_frame(s) else {
            assert!(false);
            return;
        };
        let Ok(out_b) = proc_b.process_frame(s) else {
            assert!(false);
            return;
        };
        assert_eq!(out_a.output.to_bits(), out_b.output.to_bits());
        last_a = out_a.output;
        last_gain_low = out_a.band_gain_db[0];
        last_gain_high = out_a.band_gain_db[2];
    }
    assert!(last_gain_low < -3.0);
    assert!(abs_diff(last_gain_high, 0.0) < 1.0e-6);

    proc_a.reset();
    let mut replay_last = 0.0;
    for idx in 0..2_000 {
        let s = sine_wave(100.0, sr, idx, 0.8);
        let Ok(out) = proc_a.process_frame(s) else {
            assert!(false);
            return;
        };
        replay_last = out.output;
    }
    assert_eq!(last_a.to_bits(), replay_last.to_bits());
}

#[test]
fn bypass_smoother_ramps_without_discontinuity_and_reaches_exact_dry() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqConfig::new(CrossoverNetworkConfig::two_band(sr, 1_000.0));
    cfg.bands[0].static_gain_db = -12.0;
    cfg.bands[1].static_gain_db = -12.0;
    cfg.bands[0].range_db = 0.0;
    cfg.bands[1].range_db = 0.0;
    cfg.bypass_ramp_ms = 5.0;

    let Ok(mut proc) = DynamicEqCrossoverProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    for idx in 0..100 {
        let s = sine_wave(440.0, sr, idx, 0.5);
        assert!(proc.process_frame(s).is_ok());
    }
    proc.set_bypass(true);
    let mut prev_mix = 1.0;
    for idx in 100..500 {
        let s = sine_wave(440.0, sr, idx, 0.5);
        let Ok(frame) = proc.process_frame(s) else {
            assert!(false);
            return;
        };
        assert!(frame.bypass_wet_mix <= prev_mix);
        assert!(prev_mix - frame.bypass_wet_mix <= 0.01);
        prev_mix = frame.bypass_wet_mix;
    }
    assert_eq!(prev_mix, 0.0);
    let dry_sample = 0.375;
    let Ok(bypassed_frame) = proc.process_frame(dry_sample) else {
        assert!(false);
        return;
    };
    assert_eq!(bypassed_frame.output.to_bits(), dry_sample.to_bits());
}

#[test]
fn stereo_linked_processing_preserves_channel_balance() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqConfig::new(CrossoverNetworkConfig::two_band(sr, 800.0));
    cfg.bands[0].threshold_db = -24.0;
    cfg.bands[0].ratio = 4.0;
    cfg.bands[0].range_db = 12.0;
    cfg.bands[0].attack_ms = 1.0;
    cfg.bands[1].range_db = 0.0;

    let Ok(mut proc) = DynamicEqCrossoverProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut left_in = [0.0; 256];
    let mut right_in = [0.0; 256];
    let mut left_out = [0.0; 256];
    let mut right_out = [0.0; 256];
    for idx in 0..256 {
        let s = sine_wave(180.0, sr, idx, 0.7);
        left_in[idx] = s;
        right_in[idx] = s * 0.5;
    }
    let res = proc.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out);
    assert!(res.is_ok());
    for idx in 160..256 {
        if abs_diff(left_out[idx], 0.0) > 1.0e-3 {
            let ratio = right_out[idx] / left_out[idx];
            assert!(abs_diff(ratio, 0.5) < 1.0e-6);
        }
    }
}

#[test]
fn parameter_validation_and_chinese_error_messages() {
    let bad_sr = CrossoverNetworkConfig::two_band(1_000.0, 200.0).validate();
    assert_eq!(bad_sr, Err(DynamicEqError::InvalidSampleRate));

    let bad_bands = CrossoverNetworkConfig {
        sample_rate: 48_000.0,
        band_count: 5,
        split_freqs_hz: [100.0, 1_000.0, 5_000.0],
    }
    .validate();
    assert_eq!(bad_bands, Err(DynamicEqError::InvalidBandCount));

    let bad_order = CrossoverNetworkConfig::three_band(48_000.0, 2_000.0, 1_500.0).validate();
    assert_eq!(bad_order, Err(DynamicEqError::CrossoverOrderViolation));

    let bad_freq = CrossoverNetworkConfig::two_band(48_000.0, 23_000.0).validate();
    assert_eq!(bad_freq, Err(DynamicEqError::InvalidCrossoverFrequency));

    let mut bad_band = DynamicBandConfig::neutral();
    bad_band.ratio = 0.5;
    assert_eq!(bad_band.validate(), Err(DynamicEqError::InvalidRatio));

    let mut cfg = DynamicEqConfig::new(CrossoverNetworkConfig::two_band(48_000.0, 1_000.0));
    cfg.bypass_ramp_ms = -1.0;
    assert_eq!(cfg.validate(), Err(DynamicEqError::InvalidBypassRampMs));

    let Ok(mut proc) = DynamicEqCrossoverProcessor::new(DynamicEqConfig::new(
        CrossoverNetworkConfig::two_band(48_000.0, 1_000.0),
    )) else {
        assert!(false);
        return;
    };
    assert_eq!(
        proc.process_frame(f64::NAN),
        Err(DynamicEqError::NonFiniteSample)
    );
    let mut out = [0.0; 2];
    assert_eq!(
        proc.process_block(&[0.1, 0.2, 0.3], &mut out),
        Err(DynamicEqError::BufferLengthMismatch)
    );
    assert_eq!(
        proc.process_block(&[], &mut []),
        Err(DynamicEqError::EmptyBuffer)
    );
    assert_eq!(
        proc.update_band_config(3, DynamicBandConfig::neutral()),
        Err(DynamicEqError::BandIndexOutOfRange)
    );

    let all_errors = [
        DynamicEqError::InvalidSampleRate,
        DynamicEqError::InvalidBandCount,
        DynamicEqError::InvalidCrossoverFrequency,
        DynamicEqError::CrossoverOrderViolation,
        DynamicEqError::InvalidAttackTime,
        DynamicEqError::InvalidReleaseTime,
        DynamicEqError::InvalidRmsWindow,
        DynamicEqError::InvalidThresholdDb,
        DynamicEqError::InvalidRatio,
        DynamicEqError::InvalidRangeDb,
        DynamicEqError::InvalidKneeDb,
        DynamicEqError::InvalidStaticGainDb,
        DynamicEqError::InvalidBypassRampMs,
        DynamicEqError::BandIndexOutOfRange,
        DynamicEqError::BufferLengthMismatch,
        DynamicEqError::EmptyBuffer,
        DynamicEqError::NonFiniteSample,
    ];
    for err in all_errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().all(|c| !c.is_ascii_alphabetic()));
    }
}

#[test]
fn sidechain_key_triggers_compression_on_quiet_audio() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqConfig::new(CrossoverNetworkConfig::two_band(sr, 1_000.0));
    cfg.bands[0].threshold_db = -24.0;
    cfg.bands[0].ratio = 8.0;
    cfg.bands[0].range_db = 12.0;
    cfg.bands[0].attack_ms = 0.5;
    cfg.bands[1].range_db = 0.0;

    let Ok(mut proc) = DynamicEqCrossoverProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut final_gain_db = 0.0;
    for idx in 0..1_200 {
        let quiet_audio = sine_wave(200.0, sr, idx, 0.01);
        let loud_key = sine_wave(200.0, sr, idx, 0.9);
        let Ok(frame) = proc.process_frame_with_sidechain(quiet_audio, Some(loud_key)) else {
            assert!(false);
            return;
        };
        final_gain_db = frame.band_gain_db[0];
    }
    assert!(final_gain_db < -6.0);
}

#[test]
fn db_linear_roundtrip_and_helper_bounds() {
    assert_eq!(max_supported_bands(), 4);
    assert_eq!(max_supported_splits(), 3);
    for &db in &[-48.0, -18.0, -6.0, 0.0, 6.0, 18.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(abs_diff(db, back) < 1.0e-9);
    }
    assert_eq!(linear_to_db(0.0), FLOOR_DB);
}
