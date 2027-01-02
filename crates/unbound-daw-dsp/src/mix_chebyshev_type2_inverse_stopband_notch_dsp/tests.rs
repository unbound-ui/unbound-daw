use super::*;

fn sine_rms_after_filter(filter: &mut ChebyshevType2Filter, freq_hz: f64, frames: usize) -> f64 {
    filter.reset();
    let sr = filter.config().sample_rate_hz;
    let settle = frames / 2;
    let mut sum_sq = 0.0_f64;
    let mut count = 0usize;
    let mut n = 0;
    while n < frames {
        let x = sin_f64(2.0 * PI * freq_hz * (n as f64) / sr);
        let y = match filter.process_sample(0, x) {
            Ok(v) => v,
            Err(_) => 0.0,
        };
        if n >= settle {
            sum_sq += y * y;
            count += 1;
        }
        n += 1;
    }
    if count == 0 {
        0.0
    } else {
        sqrt_f64(sum_sq / (count as f64))
    }
}

#[test]
fn lowpass_even_order_monotonic_passband_and_equiripple_stopband() {
    let cfg = ChebyshevType2Config::lowpass(48_000.0, 6, 8_000.0, 60.0);
    let filter = ChebyshevType2Filter::new(cfg);
    assert!(filter.is_ok());
    let filter = match filter {
        Ok(f) => f,
        Err(_) => return,
    };
    assert_eq!(filter.section_count(), 3);
    assert!(filter.max_pole_radius() < 1.0);

    let dc_db = filter.magnitude_response_db(0.0);
    assert!(abs_f64(dc_db) < 1.0e-6);

    let mut prev_db = dc_db;
    let freqs = [100.0, 500.0, 1_000.0, 2_000.0, 3_500.0, 4_500.0, 6_000.0];
    for f in freqs {
        let db = filter.magnitude_response_db(f);
        assert!(db <= prev_db + 1.0e-4);
        prev_db = db;
    }

    let edge_db = filter.magnitude_response_db(8_000.0);
    assert!(abs_f64(edge_db + 60.0) < 0.25);

    let audit = filter.evaluate_spec_audit(256);
    assert!(audit.is_stable);
    assert!(audit.is_stopband_compliant);
    assert!(audit.max_stopband_gain_db <= -59.75);
    assert!(audit.min_notch_gain_db < -80.0);
}

#[test]
fn lowpass_odd_order_includes_first_order_section() {
    let cfg = ChebyshevType2Config::lowpass(44_100.0, 5, 6_000.0, 50.0);
    let filter = match ChebyshevType2Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => return,
    };
    assert_eq!(filter.section_count(), 3);
    assert_eq!(filter.sections()[2].b2, 0.0);
    assert_eq!(filter.sections()[2].a2, 0.0);

    let edge_db = filter.magnitude_response_db(6_000.0);
    assert!(abs_f64(edge_db + 50.0) < 0.25);

    let audit = filter.evaluate_spec_audit(256);
    assert!(audit.is_stable);
    assert!(audit.is_stopband_compliant);
}

#[test]
fn lowpass_time_domain_attenuation_matches_frequency_response() {
    let cfg = ChebyshevType2Config::lowpass(48_000.0, 4, 5_000.0, 40.0);
    let mut filter = match ChebyshevType2Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => return,
    };
    let rms_pass = sine_rms_after_filter(&mut filter, 400.0, 4_096);
    let rms_stop = sine_rms_after_filter(&mut filter, 12_000.0, 4_096);
    assert!(rms_pass > 0.68 && rms_pass < 0.72);
    assert!(rms_stop < 0.015);
}

#[test]
fn notch_cheby2_bandstop_attenuates_target_band() {
    let cfg = ChebyshevType2Config::notch(48_000.0, 4, 1_000.0, 200.0, 50.0);
    let filter = match ChebyshevType2Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => return,
    };
    assert_eq!(filter.section_count(), 4);
    assert!(filter.max_pole_radius() < 1.0);

    let center_db = filter.magnitude_response_db(1_000.0);
    let low_pass_db = filter.magnitude_response_db(100.0);
    let high_pass_db = filter.magnitude_response_db(12_000.0);
    assert!(center_db < -45.0);
    assert!(abs_f64(low_pass_db) < 0.5);
    assert!(abs_f64(high_pass_db) < 0.5);

    let audit = filter.evaluate_spec_audit(256);
    assert!(audit.is_stable);
    assert!(audit.is_stopband_compliant);
}

#[test]
fn exact_biquad_notch_surgical_zero() {
    let cfg = ChebyshevType2Config::exact_biquad_notch(48_000.0, 1_000.0, 20.0);
    let mut filter = match ChebyshevType2Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => return,
    };
    assert_eq!(filter.section_count(), 1);
    assert!(filter.magnitude_response_db(1_000.0) < -100.0);
    assert!(abs_f64(filter.magnitude_response_db(200.0)) < 0.05);
    assert!(abs_f64(filter.magnitude_response_db(8_000.0)) < 0.05);

    let rms_notch = sine_rms_after_filter(&mut filter, 1_000.0, 4_096);
    let rms_pass = sine_rms_after_filter(&mut filter, 3_000.0, 4_096);
    assert!(rms_notch < 0.02);
    assert!(rms_pass > 0.69);
}

#[test]
fn stereo_and_multichannel_processing_are_independent() {
    let cfg = ChebyshevType2Config::lowpass(48_000.0, 4, 4_000.0, 48.0);
    let mut filter = match ChebyshevType2Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => return,
    };
    let mut left = [0.0_f64; 64];
    let mut right = [0.0_f64; 64];
    left[0] = 1.0;
    right[0] = -1.0;
    filter.process_stereo_block(&mut left, &mut right);

    let mut i = 0;
    while i < 64 {
        assert!(abs_f64(left[i] + right[i]) < 1.0e-12);
        i += 1;
    }

    assert!(filter.process_sample(8, 0.5) == Err(FilterError::InvalidChannelIndex));
    assert!(filter.reset_channel(8) == Err(FilterError::InvalidChannelIndex));
}

#[test]
fn sanitizes_nan_inf_and_subnormals() {
    let cfg = ChebyshevType2Config::lowpass(48_000.0, 6, 6_000.0, 60.0);
    let mut filter = match ChebyshevType2Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => return,
    };
    let inputs = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-310,
        0.0,
        0.5,
    ];
    for x in inputs {
        let out = match filter.process_sample(0, x) {
            Ok(v) => v,
            Err(_) => 1.0,
        };
        assert!(is_finite_f64(out));
    }
    assert_eq!(sanitize_sample(f64::NAN), 0.0);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-35), 0.0);
}

#[test]
fn validation_order_estimation_and_checksum_determinism() {
    assert!(
        ChebyshevType2Config::lowpass(500.0, 4, 200.0, 40.0).validate()
            == Err(FilterError::InvalidSampleRate)
    );
    assert!(
        ChebyshevType2Config::lowpass(48_000.0, 0, 4_000.0, 40.0).validate()
            == Err(FilterError::InvalidOrder)
    );
    assert!(
        ChebyshevType2Config::lowpass(48_000.0, 4, 24_500.0, 40.0).validate()
            == Err(FilterError::InvalidFrequency)
    );
    assert!(
        ChebyshevType2Config::lowpass(48_000.0, 4, 4_000.0, 5.0).validate()
            == Err(FilterError::InvalidStopbandAttenuation)
    );
    assert!(
        ChebyshevType2Config::notch(48_000.0, 4, 1_000.0, 3_000.0, 40.0).validate()
            == Err(FilterError::InvalidBandwidth)
    );
    assert!(
        ChebyshevType2Config::exact_biquad_notch(48_000.0, 1_000.0, 0.01).validate()
            == Err(FilterError::InvalidQualityFactor)
    );

    let est = estimate_minimum_order(48_000.0, 3_000.0, 6_000.0, 1.0, 60.0);
    assert!(est.is_ok());
    let n = match est {
        Ok(v) => v,
        Err(_) => 0,
    };
    assert!(n >= 4 && n <= 12);

    let cfg = ChebyshevType2Config::lowpass(48_000.0, 6, 8_000.0, 60.0);
    let f1 = match ChebyshevType2Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => return,
    };
    let f2 = match ChebyshevType2Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => return,
    };
    assert_eq!(f1.checksum(), f2.checksum());
    assert_ne!(f1.checksum(), 0);
    assert!(FilterTopology::Lowpass.label_zh().contains("切比雪夫"));
    assert!(
        FilterError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );
}
