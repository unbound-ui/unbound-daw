use super::*;

fn measure_steady_state_db(
    proc: &mut TiltBaxandallProcessor,
    freq_hz: f64,
    sample_rate_hz: f64,
    measure_right: bool,
) -> f64 {
    proc.reset();
    let omega = TAU * freq_hz / sample_rate_hz;
    let settle_frames = 4_096usize;
    let measure_frames = 4_096usize;
    let mut sum_sq_in = 0.0f64;
    let mut sum_sq_out = 0.0f64;
    let mut n = 0usize;
    while n < settle_frames + measure_frames {
        let (s, _) = sin_cos_f64(omega * (n as f64));
        let (out_l, out_r) = proc.process_frame_f64(s, s);
        if n >= settle_frames {
            sum_sq_in += s * s;
            let chosen = if measure_right { out_r } else { out_l };
            sum_sq_out += chosen * chosen;
        }
        n += 1;
    }
    let ratio = sqrt_f64(sum_sq_out / sum_sq_in.max(1.0e-18));
    linear_to_db(ratio)
}

#[test]
fn pure_core_math_approximations_accuracy() {
    let sqrt_err = abs_f64(sqrt_f64(2.0) - SQRT_2);
    assert!(sqrt_err < 1.0e-12);
    assert!(abs_f64(sqrt_f64(144.0) - 12.0) < 1.0e-12);

    let (s0, c0) = sin_cos_f64(0.0);
    assert!(abs_f64(s0) < 1.0e-12);
    assert!(abs_f64(c0 - 1.0) < 1.0e-12);

    let (sp, cp) = sin_cos_f64(FRAC_PI_4);
    assert!(abs_f64(sp - FRAC_1_SQRT_2) < 1.0e-12);
    assert!(abs_f64(cp - FRAC_1_SQRT_2) < 1.0e-12);
    assert!(abs_f64(tan_f64(FRAC_PI_4) - 1.0) < 1.0e-12);

    assert!(abs_f64(exp_f64(LN_2) - 2.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(10.0) - LN_10) < 1.0e-12);
    assert!(abs_f64(db_to_linear(6.020_599_913_279_624) - 2.0) < 1.0e-10);
    assert!(abs_f64(linear_to_db(0.5) + 6.020_599_913_279_624) < 1.0e-10);
    assert!(abs_f64(atan2_f64(1.0, 1.0) - FRAC_PI_4) < 1.0e-10);
}

#[test]
fn zero_db_bypass_exact_identity_stereo_and_mid_side() {
    let modes = [ChannelMode::Stereo, ChannelMode::MidSide];
    let topologies = [FilterTopology::Tdf2, FilterTopology::Svf];
    let mut m_idx = 0usize;
    while m_idx < modes.len() {
        let mut t_idx = 0usize;
        while t_idx < topologies.len() {
            let mut cfg = TiltBaxandallConfig::default_for_sample_rate(48_000.0);
            cfg.channel_mode = modes[m_idx];
            cfg.topology = topologies[t_idx];
            let mut proc = match TiltBaxandallProcessor::new(cfg) {
                Ok(p) => p,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            assert!(proc.is_effective_bypass());
            let mut k = 0usize;
            while k < 256 {
                let (l, r) = sin_cos_f64((k as f64) * 0.137);
                let in_l = (l * 0.85) as f32;
                let in_r = (r * 0.65) as f32;
                let (out_l, out_r) = proc.process_frame(in_l, in_r);
                assert_eq!(out_l.to_bits(), in_l.to_bits());
                assert_eq!(out_r.to_bits(), in_r.to_bits());
                k += 1;
            }
            t_idx += 1;
        }
        m_idx += 1;
    }
}

#[test]
fn first_order_tilt_pivot_unity_and_asymptotic_symmetry() {
    let fs = 48_000.0;
    let pivot = 1_000.0;
    let topologies = [FilterTopology::Tdf2, FilterTopology::Svf];
    let mut t_idx = 0usize;
    while t_idx < topologies.len() {
        let mut cfg = TiltBaxandallConfig::default_for_sample_rate(fs);
        cfg.topology = topologies[t_idx];
        cfg.smoothing_ms = 0.0;
        cfg.primary.tilt_order = TiltOrder::FirstOrder;
        cfg.primary.pivot_hz = pivot;
        cfg.primary.tilt_db = 6.0;
        let mut proc = match TiltBaxandallProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };

        let pivot_db = measure_steady_state_db(&mut proc, pivot, fs, false);
        let low_db = measure_steady_state_db(&mut proc, 60.0, fs, false);
        let high_db = measure_steady_state_db(&mut proc, 12_000.0, fs, false);

        assert!(abs_f64(pivot_db) < 0.05);
        assert!(low_db < -2.7 && low_db > -3.1);
        assert!(high_db > 2.7 && high_db < 3.1);
        assert!(abs_f64(low_db + high_db) < 0.25);

        let resp = match proc.evaluate_channel_response(false, pivot) {
            Ok(r) => r,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(abs_f64(resp.magnitude_db) < 1.0e-6);
        t_idx += 1;
    }
}

#[test]
fn second_order_tilt_pivot_unity_and_steeper_transition() {
    let fs = 48_000.0;
    let pivot = 1_000.0;
    let topologies = [FilterTopology::Tdf2, FilterTopology::Svf];
    let mut t_idx = 0usize;
    while t_idx < topologies.len() {
        let mut cfg = TiltBaxandallConfig::default_for_sample_rate(fs);
        cfg.topology = topologies[t_idx];
        cfg.smoothing_ms = 0.0;
        cfg.primary.tilt_order = TiltOrder::SecondOrder;
        cfg.primary.pivot_hz = pivot;
        cfg.primary.tilt_db = -8.0;
        cfg.primary.tilt_q = FRAC_1_SQRT_2;
        let mut proc = match TiltBaxandallProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };

        let pivot_db = measure_steady_state_db(&mut proc, pivot, fs, false);
        let low_db = measure_steady_state_db(&mut proc, 80.0, fs, false);
        let high_db = measure_steady_state_db(&mut proc, 10_000.0, fs, false);

        assert!(abs_f64(pivot_db) < 0.05);
        assert!(low_db > 3.7 && low_db < 4.1);
        assert!(high_db < -3.7 && high_db > -4.1);
        t_idx += 1;
    }
}

#[test]
fn baxandall_low_and_high_shelves_match_target_gains_in_both_topologies() {
    let fs = 48_000.0;
    let mut cfg_tdf2 = TiltBaxandallConfig::default_for_sample_rate(fs);
    cfg_tdf2.topology = FilterTopology::Tdf2;
    cfg_tdf2.smoothing_ms = 0.0;
    cfg_tdf2.primary.bass_db = 4.5;
    cfg_tdf2.primary.bass_freq_hz = 120.0;
    cfg_tdf2.primary.treble_db = -3.5;
    cfg_tdf2.primary.treble_freq_hz = 6_000.0;
    cfg_tdf2.primary.baxandall_q = 0.55;

    let mut cfg_svf = cfg_tdf2;
    cfg_svf.topology = FilterTopology::Svf;

    let mut p_tdf2 = match TiltBaxandallProcessor::new(cfg_tdf2) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p_svf = match TiltBaxandallProcessor::new(cfg_svf) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let low_tdf2 = measure_steady_state_db(&mut p_tdf2, 30.0, fs, false);
    let low_svf = measure_steady_state_db(&mut p_svf, 30.0, fs, false);
    let mid_tdf2 = measure_steady_state_db(&mut p_tdf2, 1_000.0, fs, false);
    let mid_svf = measure_steady_state_db(&mut p_svf, 1_000.0, fs, false);
    let high_tdf2 = measure_steady_state_db(&mut p_tdf2, 15_000.0, fs, false);
    let high_svf = measure_steady_state_db(&mut p_svf, 15_000.0, fs, false);

    assert!(abs_f64(low_tdf2 - low_svf) < 0.05);
    assert!(abs_f64(mid_tdf2 - mid_svf) < 0.05);
    assert!(abs_f64(high_tdf2 - high_svf) < 0.05);
    assert!(low_svf > 4.0 && low_svf < 4.6);
    assert!(high_svf < -3.0 && high_svf > -3.6);
}

#[test]
fn eighteen_db_per_octave_sub_hp_and_ultra_lp_protection_slopes() {
    let fs = 96_000.0;
    let mut cfg = TiltBaxandallConfig::default_for_sample_rate(fs);
    cfg.topology = FilterTopology::Svf;
    cfg.smoothing_ms = 0.0;
    cfg.primary.sub_hp_enabled = true;
    cfg.primary.sub_hp_freq_hz = 80.0;
    cfg.primary.ultra_lp_enabled = true;
    cfg.primary.ultra_lp_freq_hz = 16_000.0;

    let mut proc = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let hp_cutoff = match proc.evaluate_channel_response(false, 80.0) {
        Ok(r) => r.magnitude_db,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hp_octave_below = match proc.evaluate_channel_response(false, 40.0) {
        Ok(r) => r.magnitude_db,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hp_two_octaves_below = match proc.evaluate_channel_response(false, 20.0) {
        Ok(r) => r.magnitude_db,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(abs_f64(hp_cutoff + 3.01) < 0.15);
    let hp_slope = hp_octave_below - hp_two_octaves_below;
    assert!(hp_slope > 17.0 && hp_slope < 19.0);

    let lp_cutoff = match proc.evaluate_channel_response(false, 16_000.0) {
        Ok(r) => r.magnitude_db,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let lp_above = match proc.evaluate_channel_response(false, 32_000.0) {
        Ok(r) => r.magnitude_db,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_f64(lp_cutoff + 3.01) < 0.2);
    assert!(lp_above < -20.0);

    let passband_meas = measure_steady_state_db(&mut proc, 1_000.0, fs, false);
    assert!(abs_f64(passband_meas) < 0.05);
}

#[test]
fn mid_side_independent_sculpting_preserves_orthogonal_channels() {
    let fs = 48_000.0;
    let mut cfg = TiltBaxandallConfig::default_for_sample_rate(fs);
    cfg.channel_mode = ChannelMode::MidSide;
    cfg.link_channels = false;
    cfg.smoothing_ms = 0.0;
    cfg.primary.output_trim_db = 0.0;
    cfg.secondary.output_trim_db = 6.020_599_913_279_624;

    let mut proc = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (mono_l, mono_r) = proc.process_frame_f64(0.5, 0.5);
    assert!(abs_f64(mono_l - 0.5) < 1.0e-6);
    assert!(abs_f64(mono_r - 0.5) < 1.0e-6);

    let (side_l, side_r) = proc.process_frame_f64(0.25, -0.25);
    assert!(abs_f64(side_l - 0.5) < 1.0e-6);
    assert!(abs_f64(side_r + 0.5) < 1.0e-6);
}

#[test]
fn per_sample_coefficient_smoothing_avoids_discontinuity_clicks() {
    let fs = 48_000.0;
    let mut cfg = TiltBaxandallConfig::default_for_sample_rate(fs);
    cfg.smoothing_ms = 20.0;
    cfg.topology = FilterTopology::Svf;

    let mut proc = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut prev_out = 0.0f64;
    let mut max_jump = 0.0f64;
    let mut n = 0usize;
    while n < 1_024 {
        if n == 256 {
            let res = proc.set_tilt(10.0, 1_000.0);
            assert!(res.is_ok());
        }
        let (out_l, _) = proc.process_frame_f64(0.5, 0.5);
        assert!(out_l.is_finite());
        if n > 256 {
            let jump = abs_f64(out_l - prev_out);
            if jump > max_jump {
                max_jump = jump;
            }
        }
        prev_out = out_l;
        n += 1;
    }
    assert!(max_jump < 0.02);
}

#[test]
fn reset_clears_filter_memory_and_produces_deterministic_replay() {
    let fs = 48_000.0;
    let cfg = TiltBaxandallConfig::from_preset(fs, BalancePreset::WarmMastering);
    let mut proc = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut first_run = [0.0f32; 64];
    let mut second_run = [0.0f32; 64];

    let mut i = 0usize;
    while i < 64 {
        let sample = if i == 0 { 1.0f32 } else { 0.0f32 };
        let (y, _) = proc.process_frame(sample, sample);
        first_run[i] = y;
        i += 1;
    }
    assert!(proc.meter_snapshot().processed_frames == 64);

    proc.reset();
    let snap = proc.meter_snapshot();
    assert_eq!(snap.processed_frames, 0);
    assert_eq!(snap.input_peak_l, 0.0);
    assert_eq!(snap.output_peak_r, 0.0);

    let mut j = 0usize;
    while j < 64 {
        let sample = if j == 0 { 1.0f32 } else { 0.0f32 };
        let (y, _) = proc.process_frame(sample, sample);
        second_run[j] = y;
        j += 1;
    }

    let mut k = 0usize;
    while k < 64 {
        assert_eq!(first_run[k].to_bits(), second_run[k].to_bits());
        k += 1;
    }
}

#[test]
fn buffer_apis_and_chinese_error_validation() {
    let mut cfg = TiltBaxandallConfig::default_for_sample_rate(48_000.0);
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(
        TiltBaxandallProcessor::new(cfg).err(),
        Some(TiltBaxandallError::InvalidSampleRate)
    );

    let mut valid_cfg = TiltBaxandallConfig::from_preset(48_000.0, BalancePreset::AiryPresence);
    valid_cfg.smoothing_ms = 0.0;
    let mut proc_a = match TiltBaxandallProcessor::new(valid_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut proc_b = proc_a;

    let mut left = [0.25f32, -0.5, 0.75, -0.125];
    let mut right = [-0.25f32, 0.5, -0.75, 0.125];
    let mut interleaved = [0.25f32, -0.25, -0.5, 0.5, 0.75, -0.75, -0.125, 0.125];

    assert!(
        proc_a
            .process_stereo_in_place(&mut left, &mut right)
            .is_ok()
    );
    assert!(
        proc_b
            .process_interleaved_in_place(&mut interleaved)
            .is_ok()
    );

    let mut idx = 0usize;
    while idx < 4 {
        assert_eq!(left[idx].to_bits(), interleaved[idx * 2].to_bits());
        assert_eq!(right[idx].to_bits(), interleaved[idx * 2 + 1].to_bits());
        idx += 1;
    }

    let mut short_r = [0.0f32; 3];
    assert_eq!(
        proc_a.process_stereo_in_place(&mut left, &mut short_r),
        Err(TiltBaxandallError::InvalidBufferLength)
    );
    let mut odd_interleaved = [0.0f32; 3];
    assert_eq!(
        proc_b.process_interleaved_in_place(&mut odd_interleaved),
        Err(TiltBaxandallError::InvalidBufferLength)
    );

    assert_eq!(
        proc_a.set_tilt(25.0, 1_000.0),
        Err(TiltBaxandallError::InvalidTiltGain)
    );
    assert_eq!(
        proc_a.set_baxandall(0.0, -20.0),
        Err(TiltBaxandallError::InvalidTrebleGain)
    );
    assert_eq!(
        proc_a.evaluate_channel_response(false, 25_000.0),
        Err(TiltBaxandallError::InvalidEvaluationFrequency)
    );
}

#[test]
fn presets_and_extreme_sample_rates_remain_finite_and_stable() {
    let presets = [
        BalancePreset::FlatBypass,
        BalancePreset::WarmMastering,
        BalancePreset::AiryPresence,
        BalancePreset::BroadcastClarity,
        BalancePreset::VinylGentleTilt,
        BalancePreset::MidFocusSideAir,
    ];
    let rates = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

    let mut r_idx = 0usize;
    while r_idx < rates.len() {
        let mut p_idx = 0usize;
        while p_idx < presets.len() {
            let mut proc = match TiltBaxandallProcessor::from_preset(rates[r_idx], presets[p_idx]) {
                Ok(p) => p,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            let mut n = 0usize;
            while n < 512 {
                let x = if n == 0 { 0.9f32 } else { 0.0f32 };
                let (yl, yr) = proc.process_frame(x, -x);
                assert!(yl.is_finite() && yr.is_finite());
                assert!(abs_f32(yl) < 20.0 && abs_f32(yr) < 20.0);
                n += 1;
            }
            p_idx += 1;
        }
        r_idx += 1;
    }
}

#[test]
fn non_finite_inputs_are_sanitized_without_corrupting_state() {
    let cfg = TiltBaxandallConfig::from_preset(48_000.0, BalancePreset::MidFocusSideAir);
    let mut proc = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (y1_l, y1_r) = proc.process_frame(f32::NAN, f32::INFINITY);
    assert!(y1_l.is_finite() && y1_r.is_finite());
    let (y2_l, y2_r) = proc.process_frame(0.25, -0.25);
    assert!(y2_l.is_finite() && y2_r.is_finite());
}
