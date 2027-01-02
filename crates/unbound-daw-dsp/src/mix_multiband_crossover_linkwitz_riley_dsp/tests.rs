use super::*;

#[test]
fn config_validation_and_chinese_errors() {
    assert_eq!(
        CrossoverConfig::new(4000.0, 200.0, 2000.0),
        Err(CrossoverError::InvalidSampleRate)
    );
    assert_eq!(
        CrossoverConfig::new(48000.0, 5.0, 2000.0),
        Err(CrossoverError::InvalidLowCrossover)
    );
    assert_eq!(
        CrossoverConfig::new(48000.0, 200.0, 30000.0),
        Err(CrossoverError::InvalidHighCrossover)
    );
    assert_eq!(
        CrossoverConfig::new(48000.0, 2000.0, 2000.0),
        Err(CrossoverError::InvalidCrossoverOrder)
    );
    assert_eq!(
        CrossoverError::InvalidSampleRate.to_string(),
        "采样率无效，须为有限数且不低于 8000 Hz"
    );
    assert_eq!(
        CrossoverError::InvalidCrossoverOrder.to_string(),
        "分频点顺序无效，中高分频点须高于低中分频点"
    );
    assert_eq!(
        CrossoverError::InvalidBufferLength.to_string(),
        "输入与输出缓冲区长度不一致"
    );
}

#[test]
fn phase_aligned_lr4_has_zero_ripple_sum() {
    let cfg_result = CrossoverConfig::new(48000.0, 250.0, 3200.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let xover_result = Lr4Crossover3Band::new(cfg);
        assert!(xover_result.is_ok());
        if let Ok(xover) = xover_result {
            let ripple = xover.max_sum_ripple_db(512);
            assert!(ripple < 1.0e-6);
        }
    }
}

#[test]
fn unaligned_low_phase_introduces_ripple() {
    let cfg_result = CrossoverConfig::new(48000.0, 600.0, 1200.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let aligned = Lr4Crossover3Band::new(cfg);
        let unaligned = Lr4Crossover3Band::new(cfg.with_phase_alignment(false));
        assert!(aligned.is_ok());
        assert!(unaligned.is_ok());
        if let (Ok(a), Ok(u)) = (aligned, unaligned) {
            let ripple_aligned = a.max_sum_ripple_db(512);
            let ripple_unaligned = u.max_sum_ripple_db(512);
            assert!(ripple_aligned < 1.0e-6);
            assert!(ripple_unaligned > 0.1);
        }
    }
}

#[test]
fn band_isolation_dc_mid_and_high() {
    let cfg_result = CrossoverConfig::new(48000.0, 200.0, 4000.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let xover_result = Lr4Crossover3Band::new(cfg);
        assert!(xover_result.is_ok());
        if let Ok(xover) = xover_result {
            let dc = xover.band_magnitude_responses(1.0);
            assert!(dc.low > 0.999);
            assert!(dc.mid < 1.0e-3);
            assert!(dc.high < 1.0e-6);

            let mid = xover.band_magnitude_responses(1000.0);
            assert!(mid.mid > 0.9);
            assert!(mid.low < 0.1);
            assert!(mid.high < 0.1);

            let high = xover.band_magnitude_responses(20000.0);
            assert!(high.high > 0.99);
            assert!(high.mid < 0.05);
            assert!(high.low < 1.0e-4);
        }
    }
}

#[test]
fn crossover_point_is_minus_6db() {
    let cfg_result = CrossoverConfig::new(48000.0, 250.0, 8000.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let xover_result = Lr4Crossover3Band::new(cfg);
        assert!(xover_result.is_ok());
        if let Ok(xover) = xover_result {
            let at_low = xover.band_magnitude_responses(250.0);
            assert!(abs_core(at_low.low - 0.5) < 1.0e-3);
            assert!(abs_core(at_low.mid - 0.5) < 1.0e-3);
            let sum_low = xover.sum_magnitude_response(250.0);
            assert!(abs_core(sum_low - 1.0) < 1.0e-9);
        }
    }
}

#[test]
fn time_domain_sine_sum_matches_unity_gain() {
    let sr = 48000.0;
    let freq = 1000.0;
    let cfg_result = CrossoverConfig::new(sr, 250.0, 3200.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let xover_result = Lr4Crossover3Band::new(cfg);
        assert!(xover_result.is_ok());
        if let Ok(mut xover) = xover_result {
            let mut input_energy = 0.0;
            let mut output_energy = 0.0;
            let mut n = 0;
            while n < 4096 {
                let (s, _) = sin_cos_core(2.0 * PI * freq * (n as f64) / sr);
                let out = xover.process_sample(s).sum();
                if n >= 2048 {
                    input_energy += s * s;
                    output_energy += out * out;
                }
                n += 1;
            }
            let ratio = sqrt_core(output_energy / input_energy);
            assert!(abs_core(ratio - 1.0) < 1.0e-3);
        }
    }
}

#[test]
fn block_processing_and_buffer_errors() {
    let cfg_result = CrossoverConfig::new(48000.0, 300.0, 3000.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let x1 = Lr4Crossover3Band::new(cfg);
        let x2 = Lr4Crossover3Band::new(cfg);
        assert!(x1.is_ok());
        assert!(x2.is_ok());
        if let (Ok(mut a), Ok(mut b)) = (x1, x2) {
            let input = [1.0, 0.5, -0.25, 0.75, -0.5, 0.1, 0.0, -0.2];
            let mut low = [0.0; 8];
            let mut mid = [0.0; 8];
            let mut high = [0.0; 8];
            let mut short = [0.0; 4];
            assert_eq!(
                a.process_block(&input, &mut short, &mut mid, &mut high),
                Err(CrossoverError::InvalidBufferLength)
            );
            assert_eq!(
                a.process_sum_block(&input, &mut short),
                Err(CrossoverError::InvalidBufferLength)
            );
            assert!(
                a.process_block(&input, &mut low, &mut mid, &mut high)
                    .is_ok()
            );
            let mut sum_out = [0.0; 8];
            assert!(b.process_sum_block(&input, &mut sum_out).is_ok());
            let mut i = 0;
            while i < input.len() {
                assert!(abs_core(low[i] + mid[i] + high[i] - sum_out[i]) < 1.0e-12);
                i += 1;
            }
        }
    }
}

#[test]
fn reset_and_set_frequencies_work() {
    let cfg_result = CrossoverConfig::new(48000.0, 200.0, 2000.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let xover_result = Lr4Crossover3Band::new(cfg);
        assert!(xover_result.is_ok());
        if let Ok(mut xover) = xover_result {
            let first = xover.process_sample(1.0);
            let _ = xover.process_sample(0.25);
            xover.reset();
            let second = xover.process_sample(1.0);
            assert!(abs_core(first.low - second.low) < 1.0e-15);
            assert!(abs_core(first.mid - second.mid) < 1.0e-15);
            assert!(abs_core(first.high - second.high) < 1.0e-15);

            assert_eq!(
                xover.set_frequencies(3000.0, 1000.0),
                Err(CrossoverError::InvalidCrossoverOrder)
            );
            assert!(xover.set_frequencies(150.0, 4500.0).is_ok());
            assert!(xover.max_sum_ripple_db(256) < 1.0e-6);
        }
    }
}

#[test]
fn stereo_wrapper_processes_independently() {
    let cfg_result = CrossoverConfig::new(48000.0, 250.0, 3200.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let stereo_result = Lr4Crossover3BandStereo::new(cfg);
        assert!(stereo_result.is_ok());
        if let Ok(mut stereo) = stereo_result {
            let (left, right) = stereo.process_frame(1.0, 0.0);
            assert!(abs_core(right.low) == 0.0);
            assert!(abs_core(right.mid) == 0.0);
            assert!(abs_core(right.high) == 0.0);
            assert!(abs_core(left.sum()) > 0.0);
            stereo.set_phase_alignment(false);
            stereo.reset();
        }
    }
}

#[test]
fn non_finite_input_is_sanitized() {
    let cfg_result = CrossoverConfig::new(48000.0, 250.0, 3200.0);
    assert!(cfg_result.is_ok());
    if let Ok(cfg) = cfg_result {
        let xover_result = Lr4Crossover3Band::new(cfg);
        assert!(xover_result.is_ok());
        if let Ok(mut xover) = xover_result {
            let frame = xover.process_sample(f64::NAN);
            assert!(frame.low.is_finite());
            assert!(frame.mid.is_finite());
            assert!(frame.high.is_finite());
            let frame2 = xover.process_sample(f64::INFINITY);
            assert!(frame2.low.is_finite());
            assert!(frame2.mid.is_finite());
            assert!(frame2.high.is_finite());
        }
    }
}
