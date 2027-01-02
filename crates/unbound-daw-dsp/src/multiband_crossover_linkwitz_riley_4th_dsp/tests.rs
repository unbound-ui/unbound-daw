use super::{
    BandControl, BandMode, CrossoverConfig, CrossoverError, MultibandCrossoverLr4, abs_f64,
    linear_to_db_f64, sin_cos_f64, sqrt_f64,
};
use core::f64::consts::TAU;

fn measure_steady_sine_rms(
    dsp: &mut MultibandCrossoverLr4,
    freq_hz: f64,
    sample_rate_hz: f64,
    warmup_frames: usize,
    measure_frames: usize,
) -> (f64, f64) {
    dsp.reset();
    let omega = TAU * freq_hz / sample_rate_hz;
    let mut sum_in_sq = 0.0;
    let mut sum_out_sq = 0.0;
    let total = warmup_frames + measure_frames;
    let mut n = 0;
    while n < total {
        let (s, _) = sin_cos_f64(omega * (n as f64));
        let sample = s as f32;
        let (out_l, _) = dsp.process_sample_stereo(sample, sample);
        if n >= warmup_frames {
            let x = sample as f64;
            let y = out_l as f64;
            sum_in_sq += x * x;
            sum_out_sq += y * y;
        }
        n += 1;
    }
    (
        sqrt_f64(sum_in_sq / (measure_frames as f64)),
        sqrt_f64(sum_out_sq / (measure_frames as f64)),
    )
}

#[test]
fn test_three_band_flat_summation_analytic_and_time_domain() {
    let sr = 48_000.0;
    let cfg = CrossoverConfig::three_band(sr, 250.0, 2_500.0);
    let mut dsp = match MultibandCrossoverLr4::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(dsp.mode(), BandMode::ThreeBand);
    assert_eq!(dsp.band_count(), 3);

    let probe_freqs = [
        30.0, 80.0, 150.0, 250.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0, 16_000.0,
    ];
    for &freq in &probe_freqs {
        let resp = match dsp.frequency_response(freq) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(abs_f64(resp.sum_db) < 0.01);
        assert!(abs_f64(resp.sum_magnitude - 1.0) < 1e-4);
    }

    let time_freqs = [100.0, 250.0, 1_000.0, 2_500.0, 8_000.0];
    for &freq in &time_freqs {
        let (rms_in, rms_out) = measure_steady_sine_rms(&mut dsp, freq, sr, 4_800, 4_800);
        let ratio_db = linear_to_db_f64(rms_out / rms_in);
        assert!(abs_f64(ratio_db) < 0.05);
    }
}

#[test]
fn test_four_band_flat_summation_analytic_and_time_domain() {
    let sr = 48_000.0;
    let cfg = CrossoverConfig::four_band(sr, 160.0, 900.0, 4_200.0);
    let mut dsp = match MultibandCrossoverLr4::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(dsp.mode(), BandMode::FourBand);
    assert_eq!(dsp.band_count(), 4);

    let probe_freqs = [
        25.0, 80.0, 160.0, 400.0, 900.0, 2_000.0, 4_200.0, 8_000.0, 15_000.0,
    ];
    for &freq in &probe_freqs {
        let resp = match dsp.frequency_response(freq) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(abs_f64(resp.sum_db) < 0.01);
        assert!(abs_f64(resp.sum_magnitude - 1.0) < 1e-4);
    }

    let time_freqs = [160.0, 900.0, 4_200.0, 10_000.0];
    for &freq in &time_freqs {
        let (rms_in, rms_out) = measure_steady_sine_rms(&mut dsp, freq, sr, 6_000, 4_800);
        let ratio_db = linear_to_db_f64(rms_out / rms_in);
        assert!(abs_f64(ratio_db) < 0.05);
    }
}

#[test]
fn test_crossover_points_minus_6db_and_in_phase_summation() {
    let sr = 48_000.0;
    let cfg3 = CrossoverConfig::three_band(sr, 200.0, 3_000.0);
    let dsp3 = match MultibandCrossoverLr4::new(cfg3) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let r_low_mid = match dsp3.frequency_response(200.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_f64(r_low_mid.band_db[0] - (-6.0206)) < 0.05);
    assert!(abs_f64(r_low_mid.band_db[1] - (-6.0206)) < 0.05);
    assert!(abs_f64(r_low_mid.sum_db) < 0.01);

    let r_mid_high = match dsp3.frequency_response(3_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_f64(r_mid_high.band_db[1] - (-6.0206)) < 0.05);
    assert!(abs_f64(r_mid_high.band_db[2] - (-6.0206)) < 0.05);
    assert!(abs_f64(r_mid_high.sum_db) < 0.01);

    let cfg4 = CrossoverConfig::four_band(sr, 120.0, 1_000.0, 6_000.0);
    let dsp4 = match MultibandCrossoverLr4::new(cfg4) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let r4_mid = match dsp4.frequency_response(1_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_f64(r4_mid.band_db[1] - (-6.0206)) < 0.1);
    assert!(abs_f64(r4_mid.band_db[2] - (-6.0206)) < 0.1);
    assert!(abs_f64(r4_mid.sum_db) < 0.01);
}

#[test]
fn test_error_validation_order_bounds_and_chinese_messages() {
    let bad_sr = CrossoverConfig::three_band(0.0, 200.0, 2_000.0);
    assert_eq!(
        MultibandCrossoverLr4::new(bad_sr).err(),
        Some(CrossoverError::InvalidSampleRate)
    );

    let reversed = CrossoverConfig::three_band(48_000.0, 2_000.0, 200.0);
    assert_eq!(
        MultibandCrossoverLr4::new(reversed).err(),
        Some(CrossoverError::CrossoverOrderViolation)
    );

    let too_close = CrossoverConfig::four_band(48_000.0, 200.0, 210.0, 2_000.0);
    assert_eq!(
        MultibandCrossoverLr4::new(too_close).err(),
        Some(CrossoverError::CrossoverOrderViolation)
    );

    let above_nyquist = CrossoverConfig::three_band(48_000.0, 200.0, 23_000.0);
    assert_eq!(
        MultibandCrossoverLr4::new(above_nyquist).err(),
        Some(CrossoverError::InvalidCrossoverFrequency)
    );

    let mut dsp =
        match MultibandCrossoverLr4::new(CrossoverConfig::three_band(48_000.0, 200.0, 2_000.0)) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    assert_eq!(
        dsp.set_band_gain_db(3, 0.0).err(),
        Some(CrossoverError::InvalidBandIndex)
    );
    assert_eq!(
        dsp.set_band_gain_db(0, 30.0).err(),
        Some(CrossoverError::InvalidGainDb)
    );
    assert_eq!(
        dsp.set_smoothing_ms(-1.0).err(),
        Some(CrossoverError::InvalidSmoothingTime)
    );
    assert_eq!(
        dsp.frequency_response(25_000.0).err(),
        Some(CrossoverError::InvalidAnalysisFrequency)
    );

    let all_errors = [
        CrossoverError::InvalidSampleRate,
        CrossoverError::InvalidCrossoverFrequency,
        CrossoverError::CrossoverOrderViolation,
        CrossoverError::InvalidBandIndex,
        CrossoverError::InvalidGainDb,
        CrossoverError::InvalidSmoothingTime,
        CrossoverError::InvalidAnalysisFrequency,
        CrossoverError::BufferLengthMismatch,
        CrossoverError::BandSliceCountMismatch,
    ];
    for err in all_errors {
        let text = err.message();
        assert!(!text.is_empty());
        assert!(!text.is_ascii());
    }
}

#[test]
fn test_reset_clears_all_internal_filter_states() {
    let cfg = CrossoverConfig::four_band(48_000.0, 150.0, 900.0, 4_000.0);
    let mut dsp = match MultibandCrossoverLr4::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut n = 0;
    while n < 256 {
        let _ = dsp.process_sample_stereo(0.8, -0.6);
        n += 1;
    }
    dsp.reset();
    let mut k = 0;
    while k < 32 {
        let (l, r) = dsp.process_sample_stereo(0.0, 0.0);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
        k += 1;
    }
}

#[test]
fn test_band_gain_mute_and_solo_matrix() {
    let sr = 48_000.0;
    let mut cfg = CrossoverConfig::three_band(sr, 250.0, 2_500.0);
    cfg.smoothing_ms = 0.0;
    let mut dsp = match MultibandCrossoverLr4::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(dsp.set_band_gain_db(0, 6.0).is_ok());
    let resp_boost = match dsp.frequency_response(50.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_f64(resp_boost.sum_db - 6.0) < 0.05);

    assert!(dsp.set_band_mute(0, true).is_ok());
    let resp_muted = match dsp.frequency_response(50.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(resp_muted.sum_db < -40.0);

    assert!(
        dsp.set_band_control(
            0,
            BandControl {
                gain_db: 0.0,
                muted: false,
                solo: false,
            },
        )
        .is_ok()
    );
    assert!(dsp.set_band_solo(2, true).is_ok());
    let resp_solo_low = match dsp.frequency_response(60.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let resp_solo_high = match dsp.frequency_response(10_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(resp_solo_low.sum_db < -50.0);
    assert!(abs_f64(resp_solo_high.sum_db) < 0.05);
}

#[test]
fn test_smooth_frequency_sweep_prevents_zipper_artifacts() {
    let sr = 48_000.0;
    let mut cfg = CrossoverConfig::three_band(sr, 300.0, 2_400.0);
    cfg.smoothing_ms = 20.0;
    let mut dsp = match MultibandCrossoverLr4::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let omega = TAU * 1_000.0 / sr;
    let mut prev = 0.0f32;
    let mut max_step = 0.0f32;
    let mut n = 0;
    while n < 8_000 {
        if n == 500 {
            assert!(dsp.set_crossover_frequencies(&[700.0, 5_500.0]).is_ok());
            assert!(dsp.set_band_gain_db(1, -6.0).is_ok());
        }
        let (s, _) = sin_cos_f64(omega * (n as f64));
        let x = (0.5 * s) as f32;
        let (y, yr) = dsp.process_sample_stereo(x, x);
        assert!(y.is_finite());
        assert!(yr.is_finite());
        if n > 500 {
            let step = if y > prev { y - prev } else { prev - y };
            if step > max_step {
                max_step = step;
            }
        }
        prev = y;
        n += 1;
    }
    assert!(max_step < 0.25);
    assert!(abs_f64(dsp.current_frequencies_hz()[0] - 700.0) < 1.0);
    assert!(abs_f64(dsp.current_frequencies_hz()[1] - 5_500.0) < 5.0);
}

#[test]
fn test_stereo_block_and_split_processing_consistency() {
    let sr = 48_000.0;
    let cfg = CrossoverConfig::four_band(sr, 180.0, 1_100.0, 4_800.0);
    let mut dsp_sum = match MultibandCrossoverLr4::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dsp_split = match MultibandCrossoverLr4::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut in_l = [0.0f32; 64];
    let mut in_r = [0.0f32; 64];
    let mut i = 0;
    while i < 64 {
        let (s1, c1) = sin_cos_f64(TAU * 440.0 * (i as f64) / sr);
        in_l[i] = (0.4 * s1) as f32;
        in_r[i] = (0.4 * c1) as f32;
        i += 1;
    }

    let mut blk_l = in_l;
    let mut blk_r = in_r;
    assert!(dsp_sum.process_block_stereo(&mut blk_l, &mut blk_r).is_ok());

    let mut b0_l = [0.0f32; 64];
    let mut b1_l = [0.0f32; 64];
    let mut b2_l = [0.0f32; 64];
    let mut b3_l = [0.0f32; 64];
    let mut b0_r = [0.0f32; 64];
    let mut b1_r = [0.0f32; 64];
    let mut b2_r = [0.0f32; 64];
    let mut b3_r = [0.0f32; 64];
    {
        let mut bl: [&mut [f32]; 4] = [&mut b0_l, &mut b1_l, &mut b2_l, &mut b3_l];
        let mut br: [&mut [f32]; 4] = [&mut b0_r, &mut b1_r, &mut b2_r, &mut b3_r];
        assert!(
            dsp_split
                .process_block_split_stereo(&in_l, &in_r, &mut bl, &mut br)
                .is_ok()
        );
    }

    let mut idx = 0;
    while idx < 64 {
        let sum_l = b0_l[idx] + b1_l[idx] + b2_l[idx] + b3_l[idx];
        let sum_r = b0_r[idx] + b1_r[idx] + b2_r[idx] + b3_r[idx];
        assert!(abs_f64((sum_l - blk_l[idx]) as f64) < 1e-5);
        assert!(abs_f64((sum_r - blk_r[idx]) as f64) < 1e-5);
        idx += 1;
    }

    let mut short = [0.0f32; 16];
    assert_eq!(
        dsp_sum.process_block_stereo(&mut blk_l, &mut short).err(),
        Some(CrossoverError::BufferLengthMismatch)
    );
    let mut bl_short: [&mut [f32]; 2] = [&mut b0_l, &mut b1_l];
    let mut br_short: [&mut [f32]; 2] = [&mut b0_r, &mut b1_r];
    assert_eq!(
        dsp_split
            .process_block_split_stereo(&in_l, &in_r, &mut bl_short, &mut br_short)
            .err(),
        Some(CrossoverError::BandSliceCountMismatch)
    );
}
