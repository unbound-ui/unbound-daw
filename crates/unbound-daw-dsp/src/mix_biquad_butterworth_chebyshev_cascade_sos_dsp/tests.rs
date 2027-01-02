use super::{
    ButterworthChebyshevSosCascade, CascadeFilterConfig, FilterFamily, FilterTopology,
    SosFilterError, SosSection, abs_f64, pow10_f64, sin_cos_f64, sqrt_f64,
};
use core::f64::consts::PI;

fn must_ok<T>(res: Result<T, SosFilterError>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.as_zh());
            loop {}
        }
    }
}

#[test]
fn validates_config_bounds_and_chinese_messages() {
    let bad_sr = CascadeFilterConfig::butterworth(4_000.0, 1_000.0, 4, FilterTopology::LowPass);
    assert_eq!(
        ButterworthChebyshevSosCascade::new(bad_sr).err(),
        Some(SosFilterError::InvalidSampleRate)
    );
    assert!(SosFilterError::InvalidSampleRate.as_zh().contains("采样率"));

    let bad_fc_zero = CascadeFilterConfig::butterworth(48_000.0, 0.0, 4, FilterTopology::LowPass);
    assert_eq!(
        ButterworthChebyshevSosCascade::new(bad_fc_zero).err(),
        Some(SosFilterError::InvalidCutoffFrequency)
    );

    let bad_fc_nyq =
        CascadeFilterConfig::butterworth(48_000.0, 24_000.0, 4, FilterTopology::LowPass);
    assert_eq!(
        ButterworthChebyshevSosCascade::new(bad_fc_nyq).err(),
        Some(SosFilterError::InvalidCutoffFrequency)
    );

    let bad_order_low =
        CascadeFilterConfig::butterworth(48_000.0, 2_000.0, 0, FilterTopology::LowPass);
    assert_eq!(
        ButterworthChebyshevSosCascade::new(bad_order_low).err(),
        Some(SosFilterError::InvalidOrder)
    );

    let bad_order_high =
        CascadeFilterConfig::butterworth(48_000.0, 2_000.0, 13, FilterTopology::LowPass);
    assert_eq!(
        ButterworthChebyshevSosCascade::new(bad_order_high).err(),
        Some(SosFilterError::InvalidOrder)
    );

    let bad_ripple =
        CascadeFilterConfig::chebyshev_type1(48_000.0, 2_000.0, 6, FilterTopology::LowPass, 0.01);
    assert_eq!(
        ButterworthChebyshevSosCascade::new(bad_ripple).err(),
        Some(SosFilterError::InvalidRippleDb)
    );
    assert!(SosFilterError::InvalidRippleDb.as_zh().contains("纹波"));
}

#[test]
fn butterworth_all_orders_lp_hp_cutoff_minus_3db_and_stable() {
    let sr = 48_000.0;
    let fc = 2_400.0;
    let mut order = 1_usize;
    while order <= 12 {
        let lp_cfg = CascadeFilterConfig::butterworth(sr, fc, order, FilterTopology::LowPass);
        let lp = must_ok(ButterworthChebyshevSosCascade::new(lp_cfg));
        assert!(lp.is_stable());
        assert_eq!(lp.section_count(), (order + 1) / 2);
        let lp_dc_db = lp.magnitude_db(0.0);
        let lp_fc_db = lp.magnitude_db(fc);
        let lp_nyq_db = lp.magnitude_db(sr * 0.5);
        assert!(abs_f64(lp_dc_db) < 1.0e-4, "lp dc db={}", lp_dc_db);
        assert!(abs_f64(lp_fc_db + 3.0103) < 0.02, "lp fc db={}", lp_fc_db);
        assert!(lp_nyq_db < -100.0, "lp nyq db={}", lp_nyq_db);

        let hp_cfg = CascadeFilterConfig::butterworth(sr, fc, order, FilterTopology::HighPass);
        let hp = must_ok(ButterworthChebyshevSosCascade::new(hp_cfg));
        assert!(hp.is_stable());
        let hp_dc_db = hp.magnitude_db(0.0);
        let hp_fc_db = hp.magnitude_db(fc);
        let hp_nyq_db = hp.magnitude_db(sr * 0.5);
        assert!(hp_dc_db < -100.0, "hp dc db={}", hp_dc_db);
        assert!(abs_f64(hp_fc_db + 3.0103) < 0.02, "hp fc db={}", hp_fc_db);
        assert!(abs_f64(hp_nyq_db) < 1.0e-4, "hp nyq db={}", hp_nyq_db);

        order += 1;
    }
}

#[test]
fn butterworth_steeper_rolloff_with_higher_order() {
    let sr = 48_000.0;
    let fc = 2_000.0;
    let probe = 4_000.0;
    let ord2 = must_ok(ButterworthChebyshevSosCascade::new(
        CascadeFilterConfig::butterworth(sr, fc, 2, FilterTopology::LowPass),
    ));
    let ord4 = must_ok(ButterworthChebyshevSosCascade::new(
        CascadeFilterConfig::butterworth(sr, fc, 4, FilterTopology::LowPass),
    ));
    let ord8 = must_ok(ButterworthChebyshevSosCascade::new(
        CascadeFilterConfig::butterworth(sr, fc, 8, FilterTopology::LowPass),
    ));
    let m2 = ord2.magnitude_db(probe);
    let m4 = ord4.magnitude_db(probe);
    let m8 = ord8.magnitude_db(probe);
    assert!(m4 < m2 - 10.0, "m2={} m4={}", m2, m4);
    assert!(m8 < m4 - 20.0, "m4={} m8={}", m4, m8);
}

#[test]
fn chebyshev_type1_ripple_and_cutoff_accuracy() {
    let sr = 48_000.0;
    let fc = 3_000.0;
    let ripple_db = 1.5;

    let even_cfg =
        CascadeFilterConfig::chebyshev_type1(sr, fc, 6, FilterTopology::LowPass, ripple_db);
    let even = must_ok(ButterworthChebyshevSosCascade::new(even_cfg));
    assert!(even.is_stable());
    assert!(abs_f64(even.magnitude_db(0.0) + ripple_db) < 0.01);
    assert!(abs_f64(even.magnitude_db(fc) + ripple_db) < 0.02);

    let mut max_db = -200.0_f64;
    let mut min_db = 200.0_f64;
    let mut i = 0_usize;
    while i <= 200 {
        let f = (fc * 0.99) * (i as f64) / 200.0;
        let db = even.magnitude_db(f);
        if db > max_db {
            max_db = db;
        }
        if db < min_db {
            min_db = db;
        }
        i += 1;
    }
    assert!(max_db < 0.02, "max_db={}", max_db);
    assert!(min_db > -(ripple_db + 0.05), "min_db={}", min_db);

    let odd_cfg =
        CascadeFilterConfig::chebyshev_type1(sr, fc, 5, FilterTopology::HighPass, ripple_db);
    let odd = must_ok(ButterworthChebyshevSosCascade::new(odd_cfg));
    assert!(odd.is_stable());
    assert!(abs_f64(odd.magnitude_db(sr * 0.5)) < 0.01);
    assert!(abs_f64(odd.magnitude_db(fc) + ripple_db) < 0.02);
    assert!(odd.magnitude_db(0.0) < -100.0);
}

#[test]
fn chebyshev_sharper_transition_than_butterworth_same_order() {
    let sr = 48_000.0;
    let fc = 3_000.0;
    let stop_probe = 4_500.0;
    let bw = must_ok(ButterworthChebyshevSosCascade::new(
        CascadeFilterConfig::butterworth(sr, fc, 6, FilterTopology::LowPass),
    ));
    let ch = must_ok(ButterworthChebyshevSosCascade::new(
        CascadeFilterConfig::chebyshev_type1(sr, fc, 6, FilterTopology::LowPass, 2.0),
    ));
    assert!(ch.magnitude_db(stop_probe) < bw.magnitude_db(stop_probe) - 8.0);
}

#[test]
fn time_domain_sine_attenuation_matches_frequency_response() {
    let sr = 48_000.0;
    let fc = 2_000.0;
    let cfg = CascadeFilterConfig::butterworth(sr, fc, 6, FilterTopology::LowPass);
    let mut filter = must_ok(ButterworthChebyshevSosCascade::new(cfg));

    let f_pass = 400.0;
    let f_stop = 8_000.0;
    let total = 2_048_usize;
    let settle = 1_024_usize;

    let mut pass_in2 = 0.0_f64;
    let mut pass_out2 = 0.0_f64;
    let mut i = 0_usize;
    while i < total {
        let x = sin_cos_f64(2.0 * PI * f_pass * (i as f64) / sr).0;
        let y = must_ok(filter.process_sample_f64(x));
        if i >= settle {
            pass_in2 += x * x;
            pass_out2 += y * y;
        }
        i += 1;
    }
    let measured_pass = sqrt_f64(pass_out2 / pass_in2);
    let expected_pass = filter.magnitude_response(f_pass);
    assert!(abs_f64(measured_pass - expected_pass) < 0.01);

    filter.reset();
    let mut stop_in2 = 0.0_f64;
    let mut stop_out2 = 0.0_f64;
    let mut j = 0_usize;
    while j < total {
        let x = sin_cos_f64(2.0 * PI * f_stop * (j as f64) / sr).1;
        let y = must_ok(filter.process_sample_f64(x));
        if j >= settle {
            stop_in2 += x * x;
            stop_out2 += y * y;
        }
        j += 1;
    }
    let measured_stop = sqrt_f64(stop_out2 / stop_in2);
    let expected_stop = filter.magnitude_response(f_stop);
    assert!(measured_stop < 0.005);
    assert!(abs_f64(measured_stop - expected_stop) < 0.005);
}

#[test]
fn non_finite_input_rejected_and_block_processing_consistent() {
    let cfg = CascadeFilterConfig::butterworth(48_000.0, 2_500.0, 4, FilterTopology::LowPass);
    let mut f = must_ok(ButterworthChebyshevSosCascade::new(cfg));
    assert_eq!(
        f.process_sample(f32::NAN).err(),
        Some(SosFilterError::NonFiniteSample)
    );
    assert_eq!(
        f.process_sample_f64(f64::INFINITY).err(),
        Some(SosFilterError::NonFiniteSample)
    );

    let input = [0.5_f32, -0.25, 0.75, 0.0, -0.5, 0.125];
    let mut out_block = [0.0_f32; 6];
    let written = must_ok(f.process_block(&input, &mut out_block));
    assert_eq!(written, 6);

    f.reset();
    let mut in_place = input;
    must_ok(f.process_block_in_place(&mut in_place));
    let mut i = 0;
    while i < 6 {
        assert_eq!(out_block[i], in_place[i]);
        i += 1;
    }
}

#[test]
fn reconfigure_telemetry_and_section_stability_check() {
    let cfg = CascadeFilterConfig::butterworth(48_000.0, 1_500.0, 4, FilterTopology::LowPass);
    let mut f = must_ok(ButterworthChebyshevSosCascade::new(cfg));
    let t1 = f.telemetry();
    assert_eq!(t1.active_order, 4);
    assert_eq!(t1.section_count, 2);
    assert!(t1.all_sections_stable);
    assert_eq!(t1.processed_samples, 0);

    let cheby =
        CascadeFilterConfig::chebyshev_type1(96_000.0, 4_000.0, 8, FilterTopology::HighPass, 0.5);
    must_ok(f.reconfigure(cheby));
    assert_eq!(f.config().family, FilterFamily::ChebyshevType1);
    assert_eq!(f.section_count(), 4);
    assert!(f.is_stable());
    assert!(f.section(0).is_some());
    assert!(f.section(4).is_none());

    let unstable = SosSection::from_coefficients(1.0, 0.0, 0.0, 0.0, 1.5);
    assert_eq!(unstable.err(), Some(SosFilterError::UnstableSection));

    let expected_even_gain = 1.0 / pow10_f64(0.5 / 20.0);
    assert!(abs_f64(f.overall_gain() - expected_even_gain) < 1.0e-5);
    assert_eq!(
        FilterFamily::Butterworth.label_zh(),
        "巴特沃斯（Butterworth）"
    );
    assert_eq!(FilterTopology::HighPass.label_zh(), "高通");
}
