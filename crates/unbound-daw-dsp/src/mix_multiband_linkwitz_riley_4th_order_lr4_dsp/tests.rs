use super::*;

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = Lr4Config::default_for_sample_rate(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    let err = LinkwitzRiley4Crossover::new(cfg).err();
    assert_eq!(err, Some(Lr4Error::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.as_str().contains("采样率"));
    }

    cfg = Lr4Config::default_for_sample_rate(48_000.0);
    cfg.low_crossover_hz = 5.0;
    assert_eq!(
        LinkwitzRiley4Crossover::new(cfg).err(),
        Some(Lr4Error::InvalidLowCrossover)
    );

    cfg = Lr4Config::default_for_sample_rate(48_000.0);
    cfg.high_crossover_hz = 23_000.0;
    assert_eq!(
        LinkwitzRiley4Crossover::new(cfg).err(),
        Some(Lr4Error::InvalidHighCrossover)
    );

    cfg = Lr4Config::default_for_sample_rate(48_000.0);
    cfg.low_crossover_hz = 1_000.0;
    cfg.high_crossover_hz = 1_010.0;
    assert_eq!(
        LinkwitzRiley4Crossover::new(cfg).err(),
        Some(Lr4Error::InvalidBandOrder)
    );

    cfg = Lr4Config::default_for_sample_rate(48_000.0);
    cfg.mid_gain_db = 30.0;
    assert_eq!(
        LinkwitzRiley4Crossover::new(cfg).err(),
        Some(Lr4Error::InvalidGainDb)
    );
}

#[test]
fn zero_magnitude_ripple_with_allpass_phase_alignment() {
    let cfg = Lr4Config::default_for_sample_rate(48_000.0);
    let xover = LinkwitzRiley4Crossover::new(cfg).ok();
    assert!(xover.is_some());
    if let Some(xover) = xover {
        let ripple = xover.max_magnitude_ripple_db(20.0, 20_000.0, 256);
        assert!(ripple < 1.0e-9);
    }
}

#[test]
fn unaligned_path_shows_measurable_magnitude_ripple() {
    let cfg = Lr4Config {
        low_crossover_hz: 500.0,
        high_crossover_hz: 1_000.0,
        phase_align_allpass: false,
        ..Lr4Config::default_for_sample_rate(48_000.0)
    };
    let xover = LinkwitzRiley4Crossover::new(cfg).ok();
    assert!(xover.is_some());
    if let Some(xover) = xover {
        let ripple = xover.max_magnitude_ripple_db(20.0, 20_000.0, 256);
        assert!(ripple > 0.1);
    }
}

#[test]
fn crossover_points_have_minus_six_db_and_phase_coherence() {
    let cfg = Lr4Config::default_for_sample_rate(48_000.0);
    let xover = LinkwitzRiley4Crossover::new(cfg).ok();
    assert!(xover.is_some());
    if let Some(xover) = xover {
        let low_resp = xover.evaluate_band_responses(cfg.low_crossover_hz);
        let low_db = linear_to_db_f64(low_resp.low.magnitude());
        assert!(abs_f64(low_db + 6.0206) < 0.05);

        let high_resp = xover.evaluate_band_responses(cfg.high_crossover_hz);
        let high_db = linear_to_db_f64(high_resp.high.magnitude());
        assert!(abs_f64(high_db + 6.0206) < 0.05);

        let mid_at_high_db = linear_to_db_f64(high_resp.mid.magnitude());
        assert!(abs_f64(mid_at_high_db + 6.0206) < 0.05);

        let low_phase_err = xover.evaluate_phase_alignment_error_deg(cfg.low_crossover_hz);
        let high_phase_err = xover.evaluate_high_crossover_phase_error_deg(cfg.high_crossover_hz);
        assert!(low_phase_err < 1.0e-3);
        assert!(high_phase_err < 1.0e-3);
    }
}

#[test]
fn fourth_order_slope_is_24_db_per_octave() {
    let cfg = Lr4Config {
        low_crossover_hz: 1_000.0,
        high_crossover_hz: 8_000.0,
        ..Lr4Config::default_for_sample_rate(96_000.0)
    };
    let xover = LinkwitzRiley4Crossover::new(cfg).ok();
    assert!(xover.is_some());
    if let Some(xover) = xover {
        let lp_4k = linear_to_db_f64(xover.evaluate_band_responses(4_000.0).low.magnitude());
        let lp_8k = linear_to_db_f64(xover.evaluate_band_responses(8_000.0).low.magnitude());
        let drop_per_oct = lp_4k - lp_8k;
        assert!(drop_per_oct > 23.0 && drop_per_oct < 25.5);
    }
}

#[test]
fn time_domain_steady_state_sine_reconstruction_is_unity() {
    let sr = 48_000.0;
    let test_freqs = [60.0, 200.0, 800.0, 2_500.0, 7_500.0];
    let total_samples = 4_096usize;
    let settle_samples = 2_048usize;

    for freq in test_freqs {
        let xover = LinkwitzRiley4Crossover::default_for_sample_rate(sr).ok();
        assert!(xover.is_some());
        if let Some(mut xover) = xover {
            let mut in_energy = 0.0;
            let mut out_energy = 0.0;
            let mut i = 0usize;
            while i < total_samples {
                let phase = 2.0 * PI * freq * (i as f64) / sr;
                let (s, _) = sin_cos_f64(phase);
                let out = xover.process_sample(s);
                if i >= settle_samples {
                    in_energy += s * s;
                    out_energy += out * out;
                }
                i += 1;
            }
            let ratio = sqrt_f64(out_energy / in_energy);
            assert!(abs_f64(ratio - 1.0) < 0.005);
        }
    }
}

#[test]
fn dc_passthrough_settles_to_low_band_only() {
    let xover = LinkwitzRiley4Crossover::default_for_sample_rate(48_000.0).ok();
    assert!(xover.is_some());
    if let Some(mut xover) = xover {
        let mut last = Lr4Bands {
            low: 0.0,
            mid: 0.0,
            high: 0.0,
        };
        let mut i = 0;
        while i < 8_000 {
            last = xover.process_sample_split(1.0);
            i += 1;
        }
        assert!(abs_f64(last.low - 1.0) < 1.0e-6);
        assert!(abs_f64(last.mid) < 1.0e-6);
        assert!(abs_f64(last.high) < 1.0e-6);
        assert!(abs_f64(last.sum() - 1.0) < 1.0e-6);
    }
}

#[test]
fn mute_solo_and_gain_staging_work_as_expected() {
    let xover = LinkwitzRiley4Crossover::default_for_sample_rate(48_000.0).ok();
    assert!(xover.is_some());
    if let Some(mut xover) = xover {
        xover.set_band_mutes(true, false, false);
        let mut last = Lr4Bands {
            low: 0.0,
            mid: 0.0,
            high: 0.0,
        };
        let mut i = 0;
        while i < 4_000 {
            last = xover.process_sample_split(1.0);
            i += 1;
        }
        assert!(abs_f64(last.low) < 1.0e-12);

        xover.set_band_mutes(false, false, false);
        xover.set_band_solos(true, false, false);
        assert!(xover.set_band_gains_db(6.0, 0.0, 0.0).is_ok());
        i = 0;
        while i < 8_000 {
            last = xover.process_sample_split(1.0);
            i += 1;
        }
        let expected_gain = db_to_linear_f64(6.0);
        assert!(abs_f64(last.low - expected_gain) < 1.0e-4);
        assert!(abs_f64(last.mid) < 1.0e-12);
        assert!(abs_f64(last.high) < 1.0e-12);
    }
}

#[test]
fn block_processing_matches_sample_processing() {
    let cfg = Lr4Config::default_for_sample_rate(48_000.0);
    let a = LinkwitzRiley4Crossover::new(cfg).ok();
    let b = LinkwitzRiley4Crossover::new(cfg).ok();
    assert!(a.is_some() && b.is_some());
    if let (Some(mut a), Some(mut b)) = (a, b) {
        let mut input = [0.0f64; 128];
        let mut low = [0.0f64; 128];
        let mut mid = [0.0f64; 128];
        let mut high = [0.0f64; 128];
        let mut i = 0;
        while i < 128 {
            input[i] = if i == 0 { 1.0 } else { 0.0 };
            i += 1;
        }
        a.process_block_split(&input, &mut low, &mut mid, &mut high);
        i = 0;
        while i < 128 {
            let s = b.process_sample_split(input[i]);
            assert!(abs_f64(low[i] - s.low) < 1.0e-15);
            assert!(abs_f64(mid[i] - s.mid) < 1.0e-15);
            assert!(abs_f64(high[i] - s.high) < 1.0e-15);
            i += 1;
        }
    }
}

#[test]
fn stereo_crossover_preserves_symmetry_and_resets_cleanly() {
    let cfg = Lr4Config::default_for_sample_rate(48_000.0);
    let st = StereoLinkwitzRiley4Crossover::new(cfg).ok();
    assert!(st.is_some());
    if let Some(mut st) = st {
        let (l, r) = st.process_frame(0.75, 0.75);
        assert!(abs_f64(l - r) < 1.0e-15);
        st.reset();
        let (l2, r2) = st.process_frame(0.75, 0.75);
        assert!(abs_f64(l - l2) < 1.0e-15);
        assert!(abs_f64(r - r2) < 1.0e-15);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_to_zero() {
    let xover = LinkwitzRiley4Crossover::default_for_sample_rate(48_000.0).ok();
    assert!(xover.is_some());
    if let Some(mut xover) = xover {
        let b1 = xover.process_sample_split(f64::NAN);
        let b2 = xover.process_sample_split(f64::INFINITY);
        let b3 = xover.process_sample_split(f64::NEG_INFINITY);
        assert!(b1.sum().is_finite());
        assert!(b2.sum().is_finite());
        assert!(b3.sum().is_finite());
    }
}

#[test]
fn impulse_response_is_symmetric_in_stereo_block_and_finite() {
    let cfg = Lr4Config::default_for_sample_rate(48_000.0);
    let st = StereoLinkwitzRiley4Crossover::new(cfg).ok();
    assert!(st.is_some());
    if let Some(mut st) = st {
        let mut left_in = [0.0f64; 64];
        let mut right_in = [0.0f64; 64];
        let mut left_out = [0.0f64; 64];
        let mut right_out = [0.0f64; 64];
        left_in[0] = 1.0;
        right_in[0] = -1.0;
        st.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out);
        let mut i = 0;
        while i < 64 {
            assert!(left_out[i].is_finite() && right_out[i].is_finite());
            assert!(abs_f64(left_out[i] + right_out[i]) < 1.0e-12);
            i += 1;
        }
    }
}
