use super::*;

fn sine_wave_sample(phase_rad: f64) -> f64 {
    let mut x = phase_rad % (2.0 * PI);
    if x > PI {
        x -= 2.0 * PI;
    } else if x < -PI {
        x += 2.0 * PI;
    }
    let y = if x > PI * 0.5 {
        PI - x
    } else if x < -PI * 0.5 {
        -PI - x
    } else {
        x
    };
    sin_taylor_reduced(y)
}

fn measure_rms_sine(
    filter: &mut Sem12dbMorphFilter,
    freq_hz: f64,
    total: usize,
    settle: usize,
) -> f64 {
    let sr = filter.sample_rate_hz();
    let omega = 2.0 * PI * freq_hz / sr;
    let mut sum_sq = 0.0;
    let mut count = 0_usize;
    let mut idx = 0_usize;
    while idx < total {
        let input = 0.5 * sine_wave_sample(omega * (idx as f64));
        let out = match filter.process_sample(input) {
            Ok(v) => v,
            Err(_) => 0.0,
        };
        if idx >= settle {
            sum_sq += out * out;
            count += 1;
        }
        idx += 1;
    }
    sqrt_newton(sum_sq / (count as f64))
}

#[test]
fn config_validation_rejects_invalid_inputs_with_zh_messages() {
    let mut cfg = SemFilterConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = Sem12dbMorphFilter::new(cfg);
    assert!(matches!(err, Err(SemFilterError::InvalidSampleRate)));
    if let Err(e) = err {
        assert!(!e.message_zh().is_empty());
        assert!(e.message_zh().contains("采样率"));
    }

    let mut cfg = SemFilterConfig::default();
    cfg.params.cutoff_hz = 25_000.0;
    let err = Sem12dbMorphFilter::new(cfg);
    assert!(matches!(err, Err(SemFilterError::InvalidCutoffHz)));
    if let Err(e) = err {
        assert!(e.message_zh().contains("截止频率"));
    }

    let mut cfg = SemFilterConfig::default();
    cfg.params.resonance = 1.5;
    assert!(matches!(
        Sem12dbMorphFilter::new(cfg),
        Err(SemFilterError::InvalidResonance)
    ));

    let mut cfg = SemFilterConfig::default();
    cfg.params.morph = -0.1;
    assert!(matches!(
        Sem12dbMorphFilter::new(cfg),
        Err(SemFilterError::InvalidMorph)
    ));

    let mut cfg = SemFilterConfig::default();
    cfg.params.drive = 10.0;
    assert!(matches!(
        Sem12dbMorphFilter::new(cfg),
        Err(SemFilterError::InvalidDrive)
    ));

    let mut cfg = SemFilterConfig::default();
    cfg.params.mix = 1.2;
    assert!(matches!(
        Sem12dbMorphFilter::new(cfg),
        Err(SemFilterError::InvalidMix)
    ));

    let mut cfg = SemFilterConfig::default();
    cfg.params.smoothing_ms = 500.0;
    assert!(matches!(
        Sem12dbMorphFilter::new(cfg),
        Err(SemFilterError::InvalidSmoothingMs)
    ));
}

#[test]
fn morph_weights_blend_lp_notch_hp_seamlessly() {
    let (lp0, hp0) = morph_weights(0.0);
    assert!(abs_f64(lp0 - 1.0) < 1.0e-9);
    assert!(abs_f64(hp0 - 0.0) < 1.0e-9);

    let (lp_mid, hp_mid) = morph_weights(0.5);
    assert!(abs_f64(lp_mid - 1.0) < 1.0e-9);
    assert!(abs_f64(hp_mid - 1.0) < 1.0e-9);

    let (lp1, hp1) = morph_weights(1.0);
    assert!(abs_f64(lp1 - 0.0) < 1.0e-9);
    assert!(abs_f64(hp1 - 1.0) < 1.0e-9);

    let (lp_q1, hp_q1) = morph_weights(0.25);
    assert!(abs_f64(lp_q1 - 1.0) < 1.0e-9);
    assert!(abs_f64(hp_q1 - 0.5) < 1.0e-9);

    let (lp_q3, hp_q3) = morph_weights(0.75);
    assert!(abs_f64(lp_q3 - 0.5) < 1.0e-9);
    assert!(abs_f64(hp_q3 - 1.0) < 1.0e-9);
}

#[test]
fn lowpass_attenuates_high_frequencies_and_passes_low() {
    let cfg = SemFilterConfig {
        sample_rate_hz: 48_000.0,
        params: SemFilterParams {
            cutoff_hz: 1_000.0,
            resonance: 0.25,
            morph: 0.0,
            smoothing_ms: 0.0,
            ..SemFilterParams::default()
        },
        oversampling: SemOversampling::X1,
    };
    let mut filter_low = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut filter_high = filter_low;
    let rms_low = measure_rms_sine(&mut filter_low, 120.0, 4_000, 1_000);
    let rms_high = measure_rms_sine(&mut filter_high, 8_000.0, 4_000, 1_000);
    assert!(rms_low > 0.30);
    assert!(rms_high < 0.02);
    assert!(rms_low / rms_high.max(1.0e-9) > 15.0);
}

#[test]
fn notch_rejects_cutoff_and_passes_extremes() {
    let cfg = SemFilterConfig {
        sample_rate_hz: 48_000.0,
        params: SemFilterParams {
            cutoff_hz: 1_500.0,
            resonance: 0.35,
            morph: 0.5,
            smoothing_ms: 0.0,
            ..SemFilterParams::default()
        },
        oversampling: SemOversampling::X1,
    };
    let mut f_low = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut f_mid = f_low;
    let mut f_high = f_low;
    let rms_low = measure_rms_sine(&mut f_low, 150.0, 4_000, 1_000);
    let rms_mid = measure_rms_sine(&mut f_mid, 1_500.0, 4_000, 1_000);
    let rms_high = measure_rms_sine(&mut f_high, 10_000.0, 4_000, 1_000);
    assert!(rms_low > 0.30);
    assert!(rms_high > 0.30);
    assert!(rms_mid < 0.05);
}

#[test]
fn highpass_attenuates_low_frequencies_and_passes_high() {
    let cfg = SemFilterConfig {
        sample_rate_hz: 48_000.0,
        params: SemFilterParams {
            cutoff_hz: 2_000.0,
            resonance: 0.25,
            morph: 1.0,
            smoothing_ms: 0.0,
            ..SemFilterParams::default()
        },
        oversampling: SemOversampling::X1,
    };
    let mut f_low = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut f_high = f_low;
    let rms_low = measure_rms_sine(&mut f_low, 120.0, 4_000, 1_000);
    let rms_high = measure_rms_sine(&mut f_high, 10_000.0, 4_000, 1_000);
    assert!(rms_high > 0.30);
    assert!(rms_low < 0.02);
}

#[test]
fn self_oscillation_is_soft_limited_and_finite() {
    let cfg = SemFilterConfig {
        sample_rate_hz: 48_000.0,
        params: SemFilterParams {
            cutoff_hz: 1_000.0,
            resonance: 1.25,
            morph: 0.0,
            drive: 2.0,
            smoothing_ms: 0.0,
            ..SemFilterParams::default()
        },
        oversampling: SemOversampling::X2,
    };
    let mut filter = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut idx = 0_usize;
    while idx < 6_000 {
        let input = if idx == 0 { 1.0 } else { 0.0 };
        let out = match filter.process_sample(input) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(out.is_finite());
        assert!(abs_f64(out) <= 1.5);
        idx += 1;
    }

    let stats = filter.stats();
    assert!(stats.processed_samples == 6_000);
    assert!(stats.peak_output > 0.05);
    assert!(stats.peak_output <= 1.5);
    assert!(stats.peak_internal_state <= 3.0);
}

#[test]
fn oversampling_x4_and_block_processing_match_consistency() {
    let cfg = SemFilterConfig {
        sample_rate_hz: 48_000.0,
        params: SemFilterParams {
            cutoff_hz: 2_500.0,
            resonance: 0.6,
            morph: 0.35,
            drive: 1.8,
            mix: 0.8,
            smoothing_ms: 2.0,
            mode: SemFilterMode::MorphLpNotchHp,
        },
        oversampling: SemOversampling::X4,
    };
    let mut filter_a = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut filter_b = filter_a;

    let mut input = [0.0_f64; 128];
    let mut out_a = [0.0_f64; 128];
    let mut idx = 0_usize;
    while idx < input.len() {
        input[idx] = 0.4 * sine_wave_sample(0.11 * (idx as f64));
        idx += 1;
    }
    assert!(filter_a.process_block(&input, &mut out_a).is_ok());

    let mut in_place = input;
    assert!(filter_b.process_block_in_place(&mut in_place).is_ok());

    idx = 0;
    while idx < input.len() {
        assert!(abs_f64(out_a[idx] - in_place[idx]) < 1.0e-12);
        idx += 1;
    }

    let short_out = &mut [0.0_f64; 16];
    assert!(matches!(
        filter_a.process_block(&input, short_out),
        Err(SemFilterError::BufferLengthMismatch)
    ));
    assert!(matches!(
        filter_a.process_sample(f64::NAN),
        Err(SemFilterError::NonFiniteInput)
    ));
}

#[test]
fn stereo_filter_applies_cutoff_spread_and_processes_blocks() {
    let cfg = SemFilterConfig {
        sample_rate_hz: 48_000.0,
        params: SemFilterParams {
            cutoff_hz: 1_500.0,
            resonance: 0.4,
            morph: 0.0,
            smoothing_ms: 0.0,
            ..SemFilterParams::default()
        },
        oversampling: SemOversampling::X1,
    };
    let mut stereo = match Sem12dbMorphFilterStereo::new(cfg, 600.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let in_l = [0.3_f64; 64];
    let in_r = [0.3_f64; 64];
    let mut out_l = [0.0_f64; 64];
    let mut out_r = [0.0_f64; 64];
    assert!(
        stereo
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    assert!(stereo.left_stats().processed_samples == 64);
    assert!(stereo.right_stats().processed_samples == 64);
    assert!(abs_f64(out_l[10] - out_r[10]) > 1.0e-4);
}

#[test]
fn magnitude_response_db_tracks_lp_notch_and_hp() {
    let mut cfg = SemFilterConfig {
        sample_rate_hz: 48_000.0,
        params: SemFilterParams {
            cutoff_hz: 1_000.0,
            resonance: 0.293,
            morph: 0.0,
            smoothing_ms: 0.0,
            ..SemFilterParams::default()
        },
        oversampling: SemOversampling::X1,
    };
    let lp_filter = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let lp_low = match lp_filter.magnitude_response_db(100.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let lp_high = match lp_filter.magnitude_response_db(10_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(lp_low > -1.0 && lp_low < 1.0);
    assert!(lp_high < -35.0);

    cfg.params.morph = 0.5;
    let notch_filter = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let notch_mid = match notch_filter.magnitude_response_db(1_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(notch_mid < -60.0);

    cfg.params.morph = 1.0;
    let hp_filter = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hp_low = match hp_filter.magnitude_response_db(100.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(hp_low < -35.0);
}

#[test]
fn smoothing_transitions_cutoff_without_step_discontinuity() {
    let cfg = SemFilterConfig {
        sample_rate_hz: 48_000.0,
        params: SemFilterParams {
            cutoff_hz: 400.0,
            resonance: 0.3,
            morph: 0.0,
            smoothing_ms: 20.0,
            ..SemFilterParams::default()
        },
        oversampling: SemOversampling::X1,
    };
    let mut filter = match Sem12dbMorphFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(filter.set_cutoff_hz(4_000.0).is_ok());
    let _ = filter.process_sample(0.5);
    let active_after_one = filter.stats().active_cutoff_hz;
    assert!(active_after_one > 400.0 && active_after_one < 450.0);
    let mut idx = 0_usize;
    while idx < 5_000 {
        let _ = filter.process_sample(0.0);
        idx += 1;
    }
    assert!(abs_f64(filter.stats().active_cutoff_hz - 4_000.0) < 20.0);
}
