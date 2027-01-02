use super::*;

#[test]
fn crossover_sum_is_allpass_unity_for_all_slopes() {
    let slopes = [
        EllipticSlope::DbPerOct6,
        EllipticSlope::DbPerOct12,
        EllipticSlope::DbPerOct24,
        EllipticSlope::DbPerOct48,
    ];
    let freqs = [20.0f32, 60.0, 120.0, 300.0, 1_000.0, 6_000.0, 18_000.0];
    for slope in slopes {
        let Ok(cfg) = EllipticMonoMakerConfig::new(48_000.0, 120.0) else {
            assert!(false);
            return;
        };
        let Ok(dsp) = MidSideEllipticMonoMaker::new(cfg.with_slope(slope)) else {
            assert!(false);
            return;
        };
        for &f in &freqs {
            let Ok(sum_mag) = dsp.crossover_sum_magnitude(f) else {
                assert!(false);
                return;
            };
            assert!((sum_mag - 1.0).abs() < 1.0e-4);
        }
    }
}

#[test]
fn lr_cutoff_magnitude_matches_theoretical_points() {
    let Ok(base) = EllipticMonoMakerConfig::new(48_000.0, 150.0) else {
        assert!(false);
        return;
    };
    let Ok(dsp6) = MidSideEllipticMonoMaker::new(base.with_slope(EllipticSlope::DbPerOct6)) else {
        assert!(false);
        return;
    };
    let (lp6, hp6) = dsp6.band_magnitude_at_cutoff();
    assert!((lp6 - 0.707_106_77).abs() < 1.0e-3);
    assert!((hp6 - 0.707_106_77).abs() < 1.0e-3);

    for slope in [
        EllipticSlope::DbPerOct12,
        EllipticSlope::DbPerOct24,
        EllipticSlope::DbPerOct48,
    ] {
        let Ok(dsp) = MidSideEllipticMonoMaker::new(base.with_slope(slope)) else {
            assert!(false);
            return;
        };
        let (lp, hp) = dsp.band_magnitude_at_cutoff();
        assert!((lp - 0.5).abs() < 1.0e-3);
        assert!((hp - 0.5).abs() < 1.0e-3);
    }
}

#[test]
fn low_frequency_side_energy_is_collapsed_to_mono() {
    let Ok(cfg) = EllipticMonoMakerConfig::new(48_000.0, 180.0) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp) = MidSideEllipticMonoMaker::new(cfg.with_slope(EllipticSlope::DbPerOct24))
    else {
        assert!(false);
        return;
    };

    let n = 4096usize;
    let mut left_in = [0.0f32; 4096];
    let mut right_in = [0.0f32; 4096];
    let mut left_out = [0.0f32; 4096];
    let mut right_out = [0.0f32; 4096];
    let omega = TWO_PI_F64 * 45.0 / 48_000.0;
    for i in 0..n {
        let s = (0.5 * sin_f64(omega * (i as f64))) as f32;
        left_in[i] = s;
        right_in[i] = -s;
    }

    let Ok(tel) = dsp.process_block(&left_in, &right_in, &mut left_out, &mut right_out) else {
        assert!(false);
        return;
    };
    assert_eq!(tel.processed_frames, n);
    assert!(tel.input_correlation < -0.99);

    let mut diff_sq = 0.0f64;
    for i in 2048..n {
        let d = (left_out[i] - right_out[i]) as f64;
        diff_sq += d * d;
    }
    let residual_rms = sqrt_f64(diff_sq / 2048.0);
    assert!(residual_rms < 0.01);

    let Ok(side_att_db) = dsp.side_magnitude_response_db(45.0) else {
        assert!(false);
        return;
    };
    assert!(side_att_db < -40.0);
}

#[test]
fn high_frequency_stereo_signal_is_preserved() {
    let Ok(cfg) = EllipticMonoMakerConfig::new(48_000.0, 120.0) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp) = MidSideEllipticMonoMaker::new(cfg.with_slope(EllipticSlope::DbPerOct24))
    else {
        assert!(false);
        return;
    };

    let Ok(side_hf_db) = dsp.side_magnitude_response_db(4_000.0) else {
        assert!(false);
        return;
    };
    assert!(side_hf_db.abs() < 0.05);

    let n = 2048usize;
    let mut left_in = [0.0f32; 2048];
    let mut right_in = [0.0f32; 2048];
    let mut left_out = [0.0f32; 2048];
    let mut right_out = [0.0f32; 2048];
    let omega = TWO_PI_F64 * 4_000.0 / 48_000.0;
    for i in 0..n {
        let s = (0.4 * sin_f64(omega * (i as f64))) as f32;
        left_in[i] = s;
        right_in[i] = -s;
    }

    let Ok(tel) = dsp.process_block(&left_in, &right_in, &mut left_out, &mut right_out) else {
        assert!(false);
        return;
    };
    assert!(tel.output_correlation < -0.99);
    let mut side_rms_sq = 0.0f64;
    for i in 512..n {
        let s = 0.5 * ((left_out[i] - right_out[i]) as f64);
        side_rms_sq += s * s;
    }
    let out_rms = sqrt_f64(side_rms_sq / ((n - 512) as f64));
    let expected_rms = 0.4 * SQRT_HALF_F64;
    assert!((out_rms - expected_rms).abs() < 0.01);
}

#[test]
fn phase_aligned_mode_keeps_mid_side_coherent() {
    let Ok(cfg) = EllipticMonoMakerConfig::new(48_000.0, 200.0) else {
        assert!(false);
        return;
    };
    let Ok(aligned) = MidSideEllipticMonoMaker::new(
        cfg.with_slope(EllipticSlope::DbPerOct24)
            .with_phase_mode(MidPhaseMode::PhaseAligned),
    ) else {
        assert!(false);
        return;
    };
    let Ok(diff_rad) = aligned.phase_difference_at_freq_rad(1_000.0) else {
        assert!(false);
        return;
    };
    assert!(diff_rad.abs() < 0.02);

    let Ok(mid_mag) = aligned.mid_magnitude_response(1_000.0) else {
        assert!(false);
        return;
    };
    assert!((mid_mag - 1.0).abs() < 1.0e-4);
}

#[test]
fn mono_amount_width_trim_bypass_and_listen_modes() {
    let Ok(cfg) = EllipticMonoMakerConfig::new(48_000.0, 150.0) else {
        assert!(false);
        return;
    };
    let Ok(cfg) = cfg.with_mono_amount(0.0) else {
        assert!(false);
        return;
    };
    let Ok(dsp_off) = MidSideEllipticMonoMaker::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(flat_side_db) = dsp_off.side_magnitude_response_db(40.0) else {
        assert!(false);
        return;
    };
    assert!(flat_side_db.abs() < 0.05);

    let Ok(cfg_trim) = EllipticMonoMakerConfig::new(48_000.0, 150.0) else {
        assert!(false);
        return;
    };
    let Ok(cfg_trim) = cfg_trim.with_low_mid_trim_db(3.0) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp) = MidSideEllipticMonoMaker::new(cfg_trim) else {
        assert!(false);
        return;
    };
    assert!(dsp.set_high_side_width(1.5).is_ok());

    dsp.set_bypassed(true);
    let Ok((bl, br)) = dsp.process_sample(0.25, -0.75) else {
        assert!(false);
        return;
    };
    assert_eq!(bl, 0.25);
    assert_eq!(br, -0.75);

    dsp.set_bypassed(false);
    dsp.set_listen_mode(ListenMode::MidOnly);
    let Ok((ml, mr)) = dsp.process_sample(0.6, 0.2) else {
        assert!(false);
        return;
    };
    assert_eq!(ml, mr);

    dsp.set_listen_mode(ListenMode::SideOnly);
    let Ok((sl, sr)) = dsp.process_sample(0.6, 0.2) else {
        assert!(false);
        return;
    };
    assert_eq!(sl, -sr);

    dsp.reset();
    let Ok(after) = dsp.process_sample_split(0.0, 0.0) else {
        assert!(false);
        return;
    };
    assert_eq!(after.out_left, 0.0);
    assert_eq!(after.out_right, 0.0);
}

#[test]
fn validation_and_error_messages_are_simplified_chinese() {
    assert_eq!(
        EllipticMonoMakerConfig::new(4_000.0, 120.0),
        Err(EllipticError::InvalidSampleRate)
    );
    assert_eq!(
        EllipticMonoMakerConfig::new(48_000.0, 10.0),
        Err(EllipticError::InvalidCutoffFrequency)
    );
    assert_eq!(
        EllipticMonoMakerConfig::new(48_000.0, 3_000.0),
        Err(EllipticError::InvalidCutoffFrequency)
    );

    let Ok(cfg) = EllipticMonoMakerConfig::new(48_000.0, 120.0) else {
        assert!(false);
        return;
    };
    assert_eq!(
        cfg.with_mono_amount(1.5),
        Err(EllipticError::InvalidMonoAmount)
    );
    assert_eq!(
        cfg.with_low_mid_trim_db(-20.0),
        Err(EllipticError::InvalidLowMidTrimDb)
    );
    assert_eq!(
        cfg.with_high_side_width(2.5),
        Err(EllipticError::InvalidHighSideWidth)
    );

    let Ok(mut dsp) = MidSideEllipticMonoMaker::new(cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(
        dsp.process_sample(f32::NAN, 0.0),
        Err(EllipticError::NonFiniteSample)
    );
    assert_eq!(
        dsp.side_magnitude_response(30_000.0),
        Err(EllipticError::InvalidFrequencyProbe)
    );
    let mut out_l = [0.0f32; 2];
    let mut out_r = [0.0f32; 3];
    assert_eq!(
        dsp.process_block(&[0.0; 2], &[0.0; 2], &mut out_l, &mut out_r),
        Err(EllipticError::BufferLengthMismatch)
    );

    let errs = [
        EllipticError::InvalidSampleRate,
        EllipticError::InvalidCutoffFrequency,
        EllipticError::InvalidMonoAmount,
        EllipticError::InvalidLowMidTrimDb,
        EllipticError::InvalidHighSideWidth,
        EllipticError::InvalidFrequencyProbe,
        EllipticError::BufferLengthMismatch,
        EllipticError::NonFiniteSample,
    ];
    for err in errs {
        let msg = err.as_str();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
