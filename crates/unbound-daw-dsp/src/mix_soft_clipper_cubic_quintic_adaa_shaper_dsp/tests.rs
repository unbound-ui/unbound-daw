use super::{
    AdaaOrder, ClipperConfig, ClipperCurve, ClipperError, CubicQuinticAdaaShaper,
    compute_dc_block_coeff, db_to_linear, eval_adaa1, eval_adaa2, eval_antiderivative_1,
    eval_antiderivative_2, eval_derivative, eval_transfer, linear_to_db, sanitize_f64,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn cubic_and_quintic_boundaries_and_smoothness() {
    assert!(approx_eq(
        eval_transfer(ClipperCurve::Cubic, 0.0, 0.0),
        0.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_transfer(ClipperCurve::Cubic, 0.0, 1.5),
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_transfer(ClipperCurve::Cubic, 0.0, -1.5),
        -1.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_transfer(ClipperCurve::Cubic, 0.0, 5.0),
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_derivative(ClipperCurve::Cubic, 0.0, 0.0),
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_derivative(ClipperCurve::Cubic, 0.0, 1.5),
        0.0,
        1e-12
    ));

    assert!(approx_eq(
        eval_transfer(ClipperCurve::Quintic, 0.0, 0.0),
        0.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_transfer(ClipperCurve::Quintic, 0.0, 1.875),
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_transfer(ClipperCurve::Quintic, 0.0, -1.875),
        -1.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_transfer(ClipperCurve::Quintic, 0.0, -4.0),
        -1.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_derivative(ClipperCurve::Quintic, 0.0, 0.0),
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        eval_derivative(ClipperCurve::Quintic, 0.0, 1.875),
        0.0,
        1e-12
    ));

    let blend_val = eval_transfer(ClipperCurve::Blend, 0.35, 0.8);
    let expected = 0.65 * eval_transfer(ClipperCurve::Cubic, 0.0, 0.8)
        + 0.35 * eval_transfer(ClipperCurve::Quintic, 0.0, 0.8);
    assert!(approx_eq(blend_val, expected, 1e-12));
}

#[test]
fn antiderivatives_match_numerical_differentiation() {
    let curves = [
        (ClipperCurve::Cubic, 0.0),
        (ClipperCurve::Quintic, 0.0),
        (ClipperCurve::Blend, 0.4),
    ];
    let h = 1.0e-6;
    let points = [
        -3.0, -1.875, -1.5, -0.7, -0.1, 0.0, 0.1, 0.7, 1.5, 1.875, 3.0,
    ];

    for (curve, blend) in curves {
        for &u in &points {
            let num_f = (eval_antiderivative_1(curve, blend, u + h)
                - eval_antiderivative_1(curve, blend, u - h))
                / (2.0 * h);
            let exact_f = eval_transfer(curve, blend, u);
            assert!(
                approx_eq(num_f, exact_f, 1.0e-5),
                "F1 导数校验失败: u={u}, num={num_f}, exact={exact_f}"
            );

            let num_f1 = (eval_antiderivative_2(curve, blend, u + h)
                - eval_antiderivative_2(curve, blend, u - h))
                / (2.0 * h);
            let exact_f1 = eval_antiderivative_1(curve, blend, u);
            assert!(
                approx_eq(num_f1, exact_f1, 1.0e-4),
                "F2 导数校验失败: u={u}, num={num_f1}, exact={exact_f1}"
            );
        }
    }
}

#[test]
fn adaa_ill_conditioned_fallback_is_continuous() {
    let curves = [
        (ClipperCurve::Cubic, 0.0),
        (ClipperCurve::Quintic, 0.0),
        (ClipperCurve::Blend, 0.5),
    ];
    let eps = 1.0e-5;
    for (curve, blend) in curves {
        let base = 0.65;
        let y_direct = eval_transfer(curve, blend, base);
        let y_a1_eq = eval_adaa1(curve, blend, base, base, eps);
        let y_a1_near = eval_adaa1(curve, blend, base + 2.0e-4, base, eps);
        assert!(approx_eq(y_a1_eq, y_direct, 1.0e-12));
        assert!(approx_eq(y_a1_near, y_direct, 1.0e-3));

        let y_a2_eq = eval_adaa2(curve, blend, base, base, base, eps);
        let y_a2_near = eval_adaa2(curve, blend, base + 4.0e-4, base + 2.0e-4, base, eps);
        assert!(approx_eq(y_a2_eq, y_direct, 1.0e-12));
        assert!(approx_eq(y_a2_near, y_direct, 2.0e-3));
    }
}

#[test]
fn validation_rejects_out_of_range_with_chinese_errors() {
    let mut cfg = ClipperConfig::default();
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidSampleRate));
    assert!(
        ClipperError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = ClipperConfig::default();
    cfg.drive_db = 99.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidDriveDb));

    cfg = ClipperConfig::default();
    cfg.ceiling_db = -60.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidCeilingDb));

    cfg = ClipperConfig::default();
    cfg.output_gain_db = f64::NAN;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidOutputGainDb));

    cfg = ClipperConfig::default();
    cfg.curve_blend = 1.5;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidCurveBlend));

    cfg = ClipperConfig::default();
    cfg.bias = -0.8;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidBias));

    cfg = ClipperConfig::default();
    cfg.mix = -0.1;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidMix));

    cfg = ClipperConfig::default();
    cfg.epsilon = 1.0e-10;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidEpsilon));
}

#[test]
fn shaper_processes_stereo_and_sanitizes_non_finite_inputs() {
    let cfg = ClipperConfig {
        sample_rate_hz: 48000.0,
        curve: ClipperCurve::Quintic,
        adaa_order: AdaaOrder::SecondOrder,
        drive_db: 12.0,
        ceiling_db: -1.0,
        dc_block_enabled: true,
        ..ClipperConfig::default()
    };
    let mut shaper = CubicQuinticAdaaShaper::new(cfg).expect("创建塑形器失败");
    assert!(approx_eq(shaper.latency_samples(), 1.0, 1e-12));

    let mut left = [0.0f32, 0.5, 1.5, f32::NAN, f32::INFINITY, -0.8];
    let mut right = [0.0f32, -0.5, -1.5, f32::NEG_INFINITY, 0.2, 0.8];
    shaper
        .process_stereo_block(&mut left, &mut right)
        .expect("立体声处理失败");

    for v in left.iter().chain(right.iter()) {
        assert!(v.is_finite());
        assert!(v.abs() <= 1.5);
    }

    assert_eq!(
        shaper.process_sample(8, 0.0),
        Err(ClipperError::ChannelOutOfRange)
    );
    let mut short_r = [0.0f32; 2];
    assert_eq!(
        shaper.process_stereo_block(&mut left, &mut short_r),
        Err(ClipperError::StereoLengthMismatch)
    );
}

#[test]
fn adaa_reduces_high_frequency_energy_on_hard_driven_sine() {
    let sr = 48000.0;
    let freq = 6700.0;
    let n = 1024;
    let make_shaper = |order: AdaaOrder| {
        CubicQuinticAdaaShaper::new(ClipperConfig {
            sample_rate_hz: sr,
            curve: ClipperCurve::Cubic,
            adaa_order: order,
            drive_db: 18.0,
            ceiling_db: 0.0,
            dc_block_enabled: false,
            ..ClipperConfig::default()
        })
        .expect("创建对比塑形器失败")
    };

    let mut s_none = make_shaper(AdaaOrder::None);
    let mut s_a1 = make_shaper(AdaaOrder::FirstOrder);
    let mut s_a2 = make_shaper(AdaaOrder::SecondOrder);

    let mut energy_none = 0.0;
    let mut energy_a1 = 0.0;
    let mut energy_a2 = 0.0;
    let mut prev_none = 0.0;
    let mut prev_a1 = 0.0;
    let mut prev_a2 = 0.0;

    for i in 0..n {
        let phase = 2.0 * core::f64::consts::PI * freq * (i as f64) / sr;
        let x = phase.sin();
        let y0 = s_none.process_sample(0, x).expect("无 ADAA 处理失败");
        let y1 = s_a1.process_sample(0, x).expect("一阶 ADAA 处理失败");
        let y2 = s_a2.process_sample(0, x).expect("二阶 ADAA 处理失败");
        if i >= 16 {
            let d0 = y0 - prev_none;
            let d1 = y1 - prev_a1;
            let d2 = y2 - prev_a2;
            energy_none += d0 * d0;
            energy_a1 += d1 * d1;
            energy_a2 += d2 * d2;
        }
        prev_none = y0;
        prev_a1 = y1;
        prev_a2 = y2;
    }

    assert!(energy_a1 < energy_none);
    assert!(energy_a2 < energy_a1);
}

#[test]
fn core_math_helpers_and_fingerprint_are_stable() {
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(db_to_linear(6.020599913279624), 2.0, 1.0e-9));
    assert!(approx_eq(linear_to_db(0.5), -6.020599913279624, 1.0e-9));
    assert_eq!(sanitize_f64(1.0e-35), 0.0);
    assert_eq!(sanitize_f64(f64::NAN), 0.0);

    let c = compute_dc_block_coeff(48000.0, 20.0);
    assert!(c > 0.99 && c < 1.0);

    let cfg_a = ClipperConfig::default();
    let mut cfg_b = ClipperConfig::default();
    cfg_b.drive_db = 3.0;
    assert_eq!(cfg_a.fingerprint_fnv1a64(), cfg_a.fingerprint_fnv1a64());
    assert_ne!(cfg_a.fingerprint_fnv1a64(), cfg_b.fingerprint_fnv1a64());
}

#[test]
fn dc_block_removes_bias_offset_and_reset_clears_state() {
    let cfg = ClipperConfig {
        sample_rate_hz: 48000.0,
        curve: ClipperCurve::Cubic,
        adaa_order: AdaaOrder::FirstOrder,
        bias: 0.35,
        dc_block_enabled: true,
        ..ClipperConfig::default()
    };
    let mut shaper = CubicQuinticAdaaShaper::new(cfg).expect("创建偏置塑形器失败");
    let mut last = 0.0;
    for _ in 0..8000 {
        last = shaper.process_sample(0, 0.0).expect("直流抑制处理失败");
    }
    assert!(last.abs() < 1.0e-3);
    shaper.reset();
    assert_eq!(shaper.metrics().total_samples, 0);
}
