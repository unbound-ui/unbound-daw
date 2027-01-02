use super::{
    FilterOrder, PhaseRotatorConfig, PhaseRotatorError, StageCoefficients, StageConfig,
    StereoPhaseRotator, cos_f64, evaluate_asymmetry_improvement, measure_peak_asymmetry,
    measure_stereo_peak_asymmetry, sin_f64,
};

const TEST_SR: f64 = 48_000.0;
const TEST_TAU: f64 = core::f64::consts::TAU;

fn make_rotator(cfg: PhaseRotatorConfig) -> StereoPhaseRotator {
    match StereoPhaseRotator::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化旋转器失败: {}", e);
            match StereoPhaseRotator::new(PhaseRotatorConfig::vocal_default(TEST_SR)) {
                Ok(fallback) => fallback,
                Err(_) => loop {},
            }
        }
    }
}

#[test]
fn first_and_second_order_allpass_flat_magnitude_response() {
    let freqs = [
        30.0, 60.0, 120.0, 250.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0, 18_000.0,
    ];
    let stages = [
        StageConfig::first_order(110.0),
        StageConfig::first_order(480.0),
        StageConfig::second_order(220.0, 0.7071067811865476),
        StageConfig::second_order(1_200.0, 2.5),
    ];
    for stage in stages {
        let coeffs = match StageCoefficients::from_stage(stage, TEST_SR) {
            Ok(c) => c,
            Err(e) => {
                assert!(false, "系数计算失败: {}", e);
                return;
            }
        };
        assert_eq!(coeffs.validate_stability(), Ok(()));
        for f in freqs {
            let mag = coeffs.magnitude_at(f, TEST_SR);
            assert!(
                (mag - 1.0).abs() < 1.0e-12,
                "幅频偏移过大: freq={}, mag={}",
                f,
                mag
            );
        }
    }
}

#[test]
fn cascade_one_to_eight_stages_flat_magnitude_and_phase_rotation() {
    let mut count = 1;
    while count <= 8 {
        let mut cfg = PhaseRotatorConfig::vocal_default(TEST_SR);
        cfg.stage_count = count;
        let rot = make_rotator(cfg);
        let mag_low = rot.cascade_magnitude_at(80.0);
        let mag_mid = rot.cascade_magnitude_at(1_000.0);
        let mag_hi = rot.cascade_magnitude_at(12_000.0);
        assert!((mag_low - 1.0).abs() < 1.0e-11);
        assert!((mag_mid - 1.0).abs() < 1.0e-11);
        assert!((mag_hi - 1.0).abs() < 1.0e-11);

        let gd = rot.cascade_group_delay_samples_at(300.0);
        assert!(gd > 0.0, "级数 {} 在 300Hz 的群延迟应为正值: {}", count, gd);
        count += 1;
    }

    let first_only = match StageCoefficients::from_stage(StageConfig::first_order(1_000.0), TEST_SR)
    {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "一阶系数计算失败: {}", e);
            return;
        }
    };
    let phase_at_fc = first_only.phase_rad_at(1_000.0, TEST_SR);
    assert!(
        (phase_at_fc.abs() - core::f64::consts::FRAC_PI_2).abs() < 1.0e-10,
        "一阶全通在特征频率处相位应为 90 度: {}",
        phase_at_fc
    );

    let second_only =
        match StageCoefficients::from_stage(StageConfig::second_order(1_000.0, 1.2), TEST_SR) {
            Ok(c) => c,
            Err(e) => {
                assert!(false, "二阶系数计算失败: {}", e);
                return;
            }
        };
    let phase2_at_fc = second_only.phase_rad_at(1_000.0, TEST_SR);
    assert!(
        (phase2_at_fc.abs() - core::f64::consts::PI).abs() < 1.0e-9,
        "二阶全通在特征频率处相位应为 180 度: {}",
        phase2_at_fc
    );
}

#[test]
fn vocal_asymmetry_peak_reduction_and_rms_preservation() {
    const N: usize = 4_096;
    const WARMUP: usize = 1_024;
    let mut input = [0.0_f64; N];
    let mut output = [0.0_f64; N];
    let f0 = 150.0;
    let mut i = 0;
    while i < N {
        let t = (i as f64) / TEST_SR;
        let w = TEST_TAU * f0 * t;
        input[i] = 0.60 * cos_f64(w) + 0.35 * cos_f64(2.0 * w) + 0.15 * cos_f64(3.0 * w);
        i += 1;
    }

    let mut cfg = PhaseRotatorConfig::broadcast_tight(TEST_SR);
    cfg.stage_count = 6;
    let mut rot = make_rotator(cfg);
    i = 0;
    while i < N {
        output[i] = rot.process_sample_mono(input[i]);
        i += 1;
    }

    let eval = evaluate_asymmetry_improvement(&input[WARMUP..], &output[WARMUP..]);
    assert!(
        eval.before.asymmetry_ratio > 0.25,
        "测试人声波形应存在明显正负峰值不对称: {}",
        eval.before.asymmetry_ratio
    );
    assert!(
        eval.after.max_abs_peak < eval.before.max_abs_peak,
        "旋转后最大绝对峰值应下降: before={}, after={}",
        eval.before.max_abs_peak,
        eval.after.max_abs_peak
    );
    assert!(
        eval.peak_reduction_db > 0.5,
        "峰值降低 dB 应大于 0.5: {}",
        eval.peak_reduction_db
    );
    assert!(
        eval.after.asymmetry_ratio < eval.before.asymmetry_ratio,
        "旋转后峰值不对称度应改善: before={}, after={}",
        eval.before.asymmetry_ratio,
        eval.after.asymmetry_ratio
    );
    let rms_diff = (eval.after.rms - eval.before.rms).abs();
    assert!(
        rms_diff < 0.02,
        "全通级联应保持 RMS 能量基本不变: before={}, after={}",
        eval.before.rms,
        eval.after.rms
    );
}

#[test]
fn stereo_dual_channel_processing_and_buffer_checks() {
    let mut rot = make_rotator(PhaseRotatorConfig::vocal_default(TEST_SR));
    let mut left = [0.0_f64; 256];
    let mut right = [0.0_f64; 256];
    let mut i = 0;
    while i < 256 {
        let t = (i as f64) / TEST_SR;
        left[i] = 0.6 * sin_f64(TEST_TAU * 220.0 * t);
        right[i] = -0.6 * sin_f64(TEST_TAU * 220.0 * t);
        i += 1;
    }

    assert_eq!(rot.process_stereo_in_place(&mut left, &mut right), Ok(()));
    i = 0;
    while i < 256 {
        assert!(
            (left[i] + right[i]).abs() < 1.0e-12,
            "反相立体声经对称全通处理后应保持反相抵消"
        );
        i += 1;
    }

    let (ml, mr) = measure_stereo_peak_asymmetry(&left, &right);
    assert!((ml.rms - mr.rms).abs() < 1.0e-12);

    let mut short_r = [0.0_f64; 128];
    assert_eq!(
        rot.process_stereo_in_place(&mut left, &mut short_r),
        Err(PhaseRotatorError::InvalidBufferLength)
    );

    let mut bad_l = [0.1_f64; 4];
    let mut bad_r = [0.1_f64; 4];
    bad_l[2] = f64::NAN;
    assert_eq!(
        rot.process_stereo_in_place(&mut bad_l, &mut bad_r),
        Err(PhaseRotatorError::NonFiniteInput)
    );

    rot.reset();
    let mut f32_l = [0.5_f32; 64];
    let mut f32_r = [-0.5_f32; 64];
    assert_eq!(
        rot.process_stereo_f32_in_place(&mut f32_l, &mut f32_r),
        Ok(())
    );
    assert!((f32_l[10] + f32_r[10]).abs() < 1.0e-5);
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let mut bad_sr = PhaseRotatorConfig::vocal_default(0.0);
    assert_eq!(
        StereoPhaseRotator::new(bad_sr),
        Err(PhaseRotatorError::InvalidSampleRate)
    );
    bad_sr.sample_rate_hz = 500_000.0;
    assert_eq!(
        StereoPhaseRotator::new(bad_sr),
        Err(PhaseRotatorError::InvalidSampleRate)
    );

    let mut bad_stages = PhaseRotatorConfig::vocal_default(TEST_SR);
    bad_stages.stage_count = 0;
    assert_eq!(
        StereoPhaseRotator::new(bad_stages),
        Err(PhaseRotatorError::InvalidStageCount)
    );
    bad_stages.stage_count = 9;
    assert_eq!(
        StereoPhaseRotator::new(bad_stages),
        Err(PhaseRotatorError::InvalidStageCount)
    );

    let mut bad_freq = PhaseRotatorConfig::vocal_default(TEST_SR);
    bad_freq.stages[0] = StageConfig::first_order(24_000.0);
    assert_eq!(
        StereoPhaseRotator::new(bad_freq),
        Err(PhaseRotatorError::InvalidFrequency)
    );

    let mut bad_q = PhaseRotatorConfig::vocal_default(TEST_SR);
    bad_q.stages[0] = StageConfig::second_order(500.0, 25.0);
    assert_eq!(
        StereoPhaseRotator::new(bad_q),
        Err(PhaseRotatorError::InvalidQ)
    );

    let mut bad_mix = PhaseRotatorConfig::vocal_default(TEST_SR);
    bad_mix.wet_mix = 1.5;
    assert_eq!(
        StereoPhaseRotator::new(bad_mix),
        Err(PhaseRotatorError::InvalidMix)
    );

    let mut bad_gain = PhaseRotatorConfig::vocal_default(TEST_SR);
    bad_gain.output_gain_linear = 5.0;
    assert_eq!(
        StereoPhaseRotator::new(bad_gain),
        Err(PhaseRotatorError::InvalidGain)
    );

    let unstable = StageCoefficients {
        order: FilterOrder::FirstOrder,
        a1: 1.0,
        a2: 0.0,
        enabled: true,
    };
    assert_eq!(
        unstable.validate_stability(),
        Err(PhaseRotatorError::InvalidCoefficient)
    );

    let errs = [
        PhaseRotatorError::InvalidSampleRate,
        PhaseRotatorError::InvalidStageCount,
        PhaseRotatorError::InvalidStageIndex,
        PhaseRotatorError::InvalidFrequency,
        PhaseRotatorError::InvalidQ,
        PhaseRotatorError::InvalidCoefficient,
        PhaseRotatorError::InvalidMix,
        PhaseRotatorError::InvalidGain,
        PhaseRotatorError::InvalidBufferLength,
        PhaseRotatorError::NonFiniteInput,
    ];
    for e in errs {
        let msg = e.as_str();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn impulse_stability_and_bypass_controls() {
    let cfg = match PhaseRotatorConfig::second_order_cascade(96_000.0, 8, 80.0, 1.45, 3.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "二阶级联配置失败: {}", e);
            return;
        }
    };
    let mut rot = make_rotator(cfg);
    let mut energy = 0.0_f64;
    let mut i = 0;
    while i < 8_192 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = rot.process_sample_mono(x);
        assert!(y.is_finite());
        assert!(y.abs() <= 2.0, "脉冲响应发散: i={}, y={}", i, y);
        energy += y * y;
        i += 1;
    }
    assert!(
        (energy - 1.0).abs() < 0.01,
        "全通脉冲响应总能量应接近 1.0: {}",
        energy
    );

    rot.reset();
    rot.set_bypass(true);
    assert_eq!(rot.process_frame_stereo(0.25, -0.75), (0.25, -0.75));
    rot.set_bypass(false);
    rot.set_invert_phase(true);
    assert_eq!(rot.set_wet_mix(0.0), Ok(()));
    assert_eq!(rot.set_output_gain_linear(2.0), Ok(()));
    assert_eq!(rot.process_frame_stereo(0.25, -0.5), (-0.5, 1.0));

    assert_eq!(
        rot.set_stage(8, StageConfig::first_order(200.0)),
        Err(PhaseRotatorError::InvalidStageIndex)
    );
    assert_eq!(
        rot.stage_coefficients(8),
        Err(PhaseRotatorError::InvalidStageIndex)
    );
    let empty_metrics = measure_peak_asymmetry(&[]);
    assert_eq!(empty_metrics.max_abs_peak, 0.0);
    assert_eq!(empty_metrics.asymmetry_ratio, 0.0);
}
