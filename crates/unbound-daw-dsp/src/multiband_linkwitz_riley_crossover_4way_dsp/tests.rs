use super::*;

fn default_dsp() -> MultibandLr4Crossover {
    let cfg = CrossoverConfig {
        sample_rate_hz: 48_000.0,
        crossovers_hz: [120.0, 800.0, 4_500.0],
    };
    MultibandLr4Crossover {
        config: cfg,
        coeffs: CrossoverCoeffs::from_config(cfg),
        channels: [ChannelState::default(), ChannelState::default()],
        flush_count: 0,
    }
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    assert!(matches!(
        CrossoverConfig::new(4_000.0, 120.0, 800.0, 4_500.0),
        Err(CrossoverError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        CrossoverConfig::new(f64::NAN, 120.0, 800.0, 4_500.0),
        Err(CrossoverError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        CrossoverConfig::new(48_000.0, f64::INFINITY, 800.0, 4_500.0),
        Err(CrossoverError::NonFiniteFrequency { band_index: 0 })
    ));
    assert!(matches!(
        CrossoverConfig::new(48_000.0, 5.0, 800.0, 4_500.0),
        Err(CrossoverError::FrequencyOutOfRange { band_index: 0, .. })
    ));
    assert!(matches!(
        CrossoverConfig::new(48_000.0, 120.0, 800.0, 23_000.0),
        Err(CrossoverError::FrequencyOutOfRange { band_index: 2, .. })
    ));
    assert!(matches!(
        CrossoverConfig::new(48_000.0, 800.0, 800.0, 4_500.0),
        Err(CrossoverError::UnorderedFrequencies { .. })
    ));
    assert!(matches!(
        CrossoverConfig::new(48_000.0, 900.0, 800.0, 4_500.0),
        Err(CrossoverError::UnorderedFrequencies { .. })
    ));
    assert!(matches!(
        CrossoverConfig::new(48_000.0, 100.0, 102.0, 4_500.0),
        Err(CrossoverError::MinimumSpacingViolation { .. })
    ));
}

#[test]
fn error_messages_are_chinese() {
    let err = CrossoverError::UnorderedFrequencies {
        crossovers_hz: [500.0, 200.0, 4_000.0],
    };
    let text = err.message_zh();
    assert!(text.contains("分频点"));
    assert_eq!(CrossoverBand::Low.label_zh(), "低频段");
    assert_eq!(CrossoverBand::LowMid.label_zh(), "中低频段");
    assert_eq!(CrossoverBand::HighMid.label_zh(), "中高频段");
    assert_eq!(CrossoverBand::High.label_zh(), "高频段");
}

#[test]
fn analytical_sum_magnitude_is_flat_zero_db() {
    let dsp = default_dsp();
    let freqs = [
        20.0, 40.0, 80.0, 120.0, 200.0, 400.0, 800.0, 1_500.0, 3_000.0, 4_500.0, 8_000.0, 12_000.0,
        18_000.0, 21_000.0,
    ];
    for freq in freqs {
        let sum_db = dsp.sum_magnitude_db(freq);
        assert!(
            abs_f64(sum_db) < 1.0e-6,
            "频点 {} Hz 求和幅度偏离 0 dB: {}",
            freq,
            sum_db
        );
        let phase_err = dsp.phase_alignment_error_rad(freq);
        assert!(
            phase_err < 1.0e-6,
            "频点 {} Hz 相位对齐误差过大: {}",
            freq,
            phase_err
        );
    }
}

#[test]
fn crossover_points_are_minus_six_db_per_adjacent_band() {
    let dsp = default_dsp();
    let low_at_f0 = dsp.band_magnitude_db(CrossoverBand::Low, 120.0);
    let low_mid_at_f0 = dsp.band_magnitude_db(CrossoverBand::LowMid, 120.0);
    assert!(abs_f64(low_at_f0 - (-6.0206)) < 0.05);
    assert!(abs_f64(low_mid_at_f0 - (-6.0206)) < 0.05);

    let high_mid_at_f2 = dsp.band_magnitude_db(CrossoverBand::HighMid, 4_500.0);
    let high_at_f2 = dsp.band_magnitude_db(CrossoverBand::High, 4_500.0);
    assert!(abs_f64(high_mid_at_f2 - (-6.0206)) < 0.05);
    assert!(abs_f64(high_at_f2 - (-6.0206)) < 0.05);

    let low_deep = dsp.band_magnitude_db(CrossoverBand::Low, 30.0);
    assert!(abs_f64(low_deep) < 0.1);
    let high_deep = dsp.band_magnitude_db(CrossoverBand::High, 16_000.0);
    assert!(abs_f64(high_deep) < 0.1);
}

#[test]
fn stereo_impulse_sum_has_flat_energy_and_independent_channels() {
    let mut dsp = default_dsp();
    let n = 4_096_usize;
    let mut left_energy = 0.0;
    let mut right_energy = 0.0;
    let mut idx = 0_usize;
    while idx < n {
        let l_in = if idx == 0 { 1.0 } else { 0.0 };
        let r_in = if idx == 0 { 0.5 } else { 0.0 };
        let out = dsp.process_sample_stereo(l_in, r_in);
        let l_sum = out.left.sum();
        let r_sum = out.right.sum();
        left_energy += l_sum * l_sum;
        right_energy += r_sum * r_sum;
        idx += 1;
    }
    assert!(
        abs_f64(left_energy - 1.0) < 1.0e-3,
        "左声道脉冲能量未守恒: {}",
        left_energy
    );
    assert!(
        abs_f64(right_energy - 0.25) < 1.0e-3,
        "右声道脉冲能量未守恒: {}",
        right_energy
    );
}

#[test]
fn block_processing_matches_sample_processing() {
    let mut dsp_sample = default_dsp();
    let mut dsp_block = default_dsp();
    let mut left_in = [0.0_f64; 128];
    let mut right_in = [0.0_f64; 128];
    let mut left_out_block = [0.0_f64; 128];
    let mut right_out_block = [0.0_f64; 128];
    let mut idx = 0_usize;
    while idx < 128 {
        let (s, c) = sin_cos_f64(TAU * 440.0 * (idx as f64) / 48_000.0);
        left_in[idx] = 0.7 * s;
        right_in[idx] = 0.4 * c;
        idx += 1;
    }
    let processed = dsp_block.process_block_stereo_sum(
        &left_in,
        &right_in,
        &mut left_out_block,
        &mut right_out_block,
    );
    assert_eq!(processed, 128);
    idx = 0;
    while idx < 128 {
        let out = dsp_sample.process_sample_stereo(left_in[idx], right_in[idx]);
        assert!(abs_f64(out.left.sum() - left_out_block[idx]) < 1.0e-12);
        assert!(abs_f64(out.right.sum() - right_out_block[idx]) < 1.0e-12);
        idx += 1;
    }
}

#[test]
fn band_block_and_f32_block_outputs_match_sum() {
    let mut dsp = default_dsp();
    let left_in = [0.25_f64; 64];
    let right_in = [-0.25_f64; 64];
    let mut l0 = [0.0_f64; 64];
    let mut l1 = [0.0_f64; 64];
    let mut l2 = [0.0_f64; 64];
    let mut l3 = [0.0_f64; 64];
    let mut r0 = [0.0_f64; 64];
    let mut r1 = [0.0_f64; 64];
    let mut r2 = [0.0_f64; 64];
    let mut r3 = [0.0_f64; 64];
    let processed = {
        let mut out_l = [&mut l0[..], &mut l1[..], &mut l2[..], &mut l3[..]];
        let mut out_r = [&mut r0[..], &mut r1[..], &mut r2[..], &mut r3[..]];
        dsp.process_block_stereo_bands(&left_in, &right_in, &mut out_l, &mut out_r)
    };
    assert_eq!(processed, 64);
    assert!(
        abs_f64((l0[63] + l1[63] + l2[63] + l3[63]) + (r0[63] + r1[63] + r2[63] + r3[63]))
            < 1.0e-12
    );

    dsp.reset();
    let left_f32 = [0.5_f32; 16];
    let right_f32 = [-0.5_f32; 16];
    let mut out_l32 = [[0.0_f32; 4]; 16];
    let mut out_r32 = [[0.0_f32; 4]; 16];
    let p32 = dsp.process_block_f32_stereo_bands(&left_f32, &right_f32, &mut out_l32, &mut out_r32);
    assert_eq!(p32, 16);
    assert!(out_l32[15][0].is_finite());
    assert!(out_r32[15][3].is_finite());
}

#[test]
fn denormal_and_non_finite_inputs_are_flushed_cleanly() {
    let mut dsp = default_dsp();
    let _ = dsp.process_sample_stereo(1.0e-310, f64::NAN);
    let _ = dsp.process_sample_stereo(f64::INFINITY, -1.0e-30);
    assert!(dsp.denormal_flush_count() > 0);
    assert!(dsp.is_state_clean());

    let after = dsp.process_sample_stereo(0.0, 0.0);
    assert!(after.left.sum().is_finite());
    assert!(after.right.sum().is_finite());

    dsp.reset();
    assert_eq!(dsp.denormal_flush_count(), 0);
    assert!(dsp.is_state_clean());
}

#[test]
fn live_crossover_update_preserves_stability_and_validates() {
    let mut dsp = default_dsp();
    let _ = dsp.process_sample_stereo(0.8, -0.8);
    assert!(dsp.set_crossovers(90.0, 650.0, 3_600.0).is_ok());
    assert_eq!(dsp.config().crossovers_hz(), [90.0, 650.0, 3_600.0]);
    assert!(dsp.set_crossovers(1_000.0, 500.0, 3_600.0).is_err());
    assert_eq!(dsp.config().crossovers_hz(), [90.0, 650.0, 3_600.0]);
    assert!(abs_f64(dsp.sum_magnitude_db(650.0)) < 1.0e-6);
}
