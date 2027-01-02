use super::*;

#[test]
fn test_math_helpers_accuracy() {
    let eps = 1.0e-11;
    assert!((sqrt_core(0.0) - 0.0).abs() < eps);
    assert!((sqrt_core(2.0) - 2.0_f64.sqrt()).abs() < eps);
    assert!((sqrt_core(144.0) - 12.0).abs() < eps);
    assert!((sqrt_core(0.0025) - 0.05).abs() < eps);

    let angles = [-3.0, -1.5, -0.7, 0.0, 0.5, 1.2, 2.4, 3.1, 10.0];
    for a in angles {
        let (s, c) = sin_cos_core(a);
        assert!((s - a.sin()).abs() < eps);
        assert!((c - a.cos()).abs() < eps);
    }

    let vals = [0.01, 0.25, 0.5, 1.0, 2.0, 10.0, 123.45];
    for v in vals {
        assert!((ln_core(v) - v.ln()).abs() < eps);
        assert!((log10_core(v) - v.log10()).abs() < eps);
    }

    let exps = [-10.0, -2.5, -0.3, 0.0, 0.5, 2.5, 10.0];
    for e in exps {
        assert!((exp_core(e) - e.exp()).abs() / e.exp().max(1.0) < eps);
    }
    assert!((pow10_core(0.3) - 10.0_f64.powf(0.3)).abs() < eps);
    assert!((sinh_core(0.7) - 0.7_f64.sinh()).abs() < eps);
    assert!((asinh_core(1.3) - 1.3_f64.asinh()).abs() < eps);

    let pairs = [
        (0.0, 1.0),
        (1.0, 1.0),
        (1.0, 0.0),
        (1.0, -1.0),
        (-1.0, -1.0),
        (-1.0, 0.0),
        (-1.0, 1.0),
        (0.3, 2.0),
        (-3.5, 0.4),
    ];
    for (y, x) in pairs {
        assert!((atan2_core(y, x) - y.atan2(x)).abs() < eps);
    }
}

#[test]
fn test_bandwidth_and_q_roundtrip() {
    let qs = [0.25, 0.5, 0.70710678, 1.0, 2.0, 4.0, 8.0, 16.0];
    for q in qs {
        let bw = q_to_bandwidth_octaves(q);
        assert!(bw.is_ok());
        if let Ok(oct) = bw {
            let recovered = bandwidth_octaves_to_q(oct);
            assert!(recovered.is_ok());
            if let Ok(rq) = recovered {
                assert!((rq - q).abs() < 1.0e-8);
            }
        }
    }
    assert_eq!(q_to_bandwidth_octaves(0.0), Err(PeakingEqError::InvalidQ));
    assert_eq!(
        bandwidth_octaves_to_q(-1.0),
        Err(PeakingEqError::InvalidBandwidthOctaves)
    );
}

#[test]
fn test_constant_q_vs_proportional_q_behavior() {
    let curve = ProportionalCurveParams::default();
    let base_q = 1.0;

    let small_cmp = compare_constant_vs_proportional_q(base_q, 2.0, &curve);
    assert!(small_cmp.is_ok());
    let large_cmp = compare_constant_vs_proportional_q(base_q, 12.0, &curve);
    assert!(large_cmp.is_ok());

    if let (Ok((sc, sp)), Ok((lc, lp))) = (small_cmp, large_cmp) {
        assert!((sc - base_q).abs() < 1.0e-12);
        assert!((lc - base_q).abs() < 1.0e-12);
        assert!(sp > sc);
        assert!(lp > sp);
    }

    let asym_boost =
        compute_effective_q(PeakingEqMode::AsymmetricProportionalQ, base_q, 12.0, &curve);
    let asym_cut = compute_effective_q(
        PeakingEqMode::AsymmetricProportionalQ,
        base_q,
        -12.0,
        &curve,
    );
    assert!(asym_boost.is_ok());
    assert!(asym_cut.is_ok());
    if let (Ok(qb), Ok(qc)) = (asym_boost, asym_cut) {
        assert!(qc > qb);
    }
}

#[test]
fn test_peaking_bell_frequency_response_constant_and_proportional() {
    let sr = 48_000.0;
    let params_const = PeakingBellParams {
        mode: PeakingEqMode::ConstantQ,
        center_freq_hz: 1_000.0,
        gain_db: 9.0,
        base_q: 1.4,
        proportional: ProportionalCurveParams::default(),
        smoothing_ms: 0.0,
        bypass: false,
    };
    let c_const = design_peaking_bell(&params_const, sr);
    assert!(c_const.is_ok());
    if let Ok(c) = c_const {
        assert!(c.is_stable());
        assert!((c.magnitude_db_at(1_000.0, sr) - 9.0).abs() < 0.05);
        assert!(c.magnitude_db_at(20.0, sr).abs() < 0.1);
        assert!(c.magnitude_db_at(23_500.0, sr).abs() < 0.1);
        assert!(c.phase_rad_at(1_000.0, sr).abs() < 0.02);
    }

    let params_prop = PeakingBellParams {
        mode: PeakingEqMode::ProportionalQ,
        ..params_const
    };
    let c_prop = design_peaking_bell(&params_prop, sr);
    assert!(c_prop.is_ok());
    if let (Ok(cc), Ok(cp)) = (c_const, c_prop) {
        assert!(cp.is_stable());
        assert!((cp.magnitude_db_at(1_000.0, sr) - 9.0).abs() < 0.05);
        assert!(cp.magnitude_db_at(500.0, sr) < cc.magnitude_db_at(500.0, sr));
        assert!(cp.magnitude_db_at(2_000.0, sr) < cc.magnitude_db_at(2_000.0, sr));
    }
}

#[test]
fn test_zero_gain_returns_identity() {
    let params = PeakingBellParams {
        gain_db: 0.0,
        ..PeakingBellParams::default()
    };
    let coeffs = design_peaking_bell(&params, 48_000.0);
    assert_eq!(coeffs, Ok(BiquadCoeffs::identity()));
}

#[test]
fn test_processor_smoothing_and_convergence() {
    let sr = 48_000.0;
    let initial = PeakingBellParams {
        mode: PeakingEqMode::ProportionalQ,
        center_freq_hz: 1_000.0,
        gain_db: 0.0,
        base_q: 1.0,
        proportional: ProportionalCurveParams::default(),
        smoothing_ms: 5.0,
        bypass: false,
    };
    let mut proc = match PeakingBellProcessor::new(sr, initial) {
        Ok(p) => p,
        Err(_) => return,
    };
    let target = PeakingBellParams {
        gain_db: 12.0,
        ..initial
    };
    assert!(proc.set_params(target).is_ok());
    assert!(proc.is_smoothing());

    for i in 0..6_000 {
        let phase = TWO_PI * 1_000.0 * (i as f64) / sr;
        let (s, _) = sin_cos_core(phase);
        let out = proc.process_sample(0.2 * s);
        assert!(out.is_ok());
    }
    let tel = proc.telemetry();
    assert!(!tel.is_smoothing);
    assert!(tel.is_stable);
    assert!((tel.peak_magnitude_db - 12.0).abs() < 0.05);
}

#[test]
fn test_processor_sine_gain_measurement() {
    let sr = 48_000.0;
    let params = PeakingBellParams {
        mode: PeakingEqMode::ConstantQ,
        center_freq_hz: 2_000.0,
        gain_db: 6.0,
        base_q: 2.0,
        proportional: ProportionalCurveParams::default(),
        smoothing_ms: 0.0,
        bypass: false,
    };
    let mut proc = match PeakingBellProcessor::new(sr, params) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut max_out = 0.0_f64;
    for i in 0..2_400 {
        let phase = TWO_PI * 2_000.0 * (i as f64) / sr;
        let (s, _) = sin_cos_core(phase);
        if let Ok(y) = proc.process_sample(0.1 * s) {
            if i > 1_200 && y.abs() > max_out {
                max_out = y.abs();
            }
        }
    }
    let measured_db = 20.0 * log10_core(max_out / 0.1);
    assert!((measured_db - 6.0).abs() < 0.1);
}

#[test]
fn test_stereo_processor_and_bypass_and_errors() {
    let sr = 44_100.0;
    let params = PeakingBellParams {
        mode: PeakingEqMode::AsymmetricProportionalQ,
        center_freq_hz: 800.0,
        gain_db: -6.0,
        base_q: 1.2,
        proportional: ProportionalCurveParams::default(),
        smoothing_ms: 0.0,
        bypass: true,
    };
    let mut stereo = match StereoPeakingBellProcessor::new(sr, params) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(stereo.process_frame(0.25, -0.5), Ok((0.25, -0.5)));

    let mut left = [0.1, 0.2, 0.3];
    let mut right = [0.1, 0.2];
    assert_eq!(
        stereo.process_block(&mut left, &mut right),
        Err(PeakingEqError::InvalidBlockSize)
    );

    assert_eq!(
        stereo.process_frame(f64::NAN, 0.0),
        Err(PeakingEqError::NonFiniteSample)
    );
    let tel = stereo.telemetry();
    assert_eq!(tel.non_finite_error_count, 1);
    assert!(tel.bypassed);
}

#[test]
fn test_error_messages_are_chinese_and_validation_rejects_bad_inputs() {
    let errs = [
        PeakingEqError::InvalidSampleRate,
        PeakingEqError::InvalidFrequency,
        PeakingEqError::InvalidQ,
        PeakingEqError::InvalidGainDb,
        PeakingEqError::InvalidBandwidthOctaves,
        PeakingEqError::InvalidProportionalConfig,
        PeakingEqError::InvalidSmoothingMs,
        PeakingEqError::InvalidBlockSize,
        PeakingEqError::UnstableCoefficients,
        PeakingEqError::NonFiniteSample,
    ];
    for err in errs {
        let text = format!("{err}");
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }

    let mut p = PeakingBellParams::default();
    p.center_freq_hz = 30_000.0;
    assert_eq!(
        design_peaking_bell(&p, 48_000.0),
        Err(PeakingEqError::InvalidFrequency)
    );
    p.center_freq_hz = 1_000.0;
    p.gain_db = 80.0;
    assert_eq!(
        design_peaking_bell(&p, 48_000.0),
        Err(PeakingEqError::InvalidGainDb)
    );
    p.gain_db = 6.0;
    p.base_q = -1.0;
    assert_eq!(
        design_peaking_bell(&p, 48_000.0),
        Err(PeakingEqError::InvalidQ)
    );
}
