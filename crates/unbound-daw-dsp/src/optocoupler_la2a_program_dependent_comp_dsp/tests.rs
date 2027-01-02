use super::*;

fn sine_approx(phase_rad: f64) -> f64 {
    let pi = core::f64::consts::PI;
    let two_pi = 2.0 * pi;
    let cycles = (phase_rad / two_pi) as i64;
    let mut x = phase_rad - (cycles as f64) * two_pi;
    if x > pi {
        x -= two_pi;
    } else if x < -pi {
        x += two_pi;
    }
    if x > 0.5 * pi {
        x = pi - x;
    } else if x < -0.5 * pi {
        x = -pi - x;
    }
    let x2 = x * x;
    x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5_040.0 - x2 / 362_880.0))))
}

fn create_mono_ok(config: OptoCompressorConfig) -> OptocouplerLa2aCompressor {
    match OptocouplerLa2aCompressor::new(config) {
        Ok(comp) => comp,
        Err(err) => {
            assert!(false, "初始化单声道光电压缩器失败: {}", err.message_zh());
            loop {}
        }
    }
}

fn create_stereo_ok(config: OptoStereoConfig) -> OptocouplerLa2aStereoCompressor {
    match OptocouplerLa2aStereoCompressor::new(config) {
        Ok(comp) => comp,
        Err(err) => {
            assert!(false, "初始化立体声光电压缩器失败: {}", err.message_zh());
            loop {}
        }
    }
}

#[test]
fn test_config_validation_and_chinese_diagnostics() {
    let mut cfg = OptoCompressorConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(
        OptocouplerLa2aCompressor::new(cfg).err(),
        Some(OptoError::InvalidSampleRate)
    );

    let mut cfg = OptoCompressorConfig::default();
    cfg.peak_reduction = 120.0;
    assert_eq!(
        OptocouplerLa2aCompressor::new(cfg).err(),
        Some(OptoError::InvalidPeakReduction)
    );

    let mut cfg = OptoCompressorConfig::default();
    cfg.makeup_gain_db = 48.0;
    assert_eq!(
        OptocouplerLa2aCompressor::new(cfg).err(),
        Some(OptoError::InvalidMakeupGain)
    );

    let mut cfg = OptoCompressorConfig::default();
    cfg.r37_emphasis = -0.1;
    assert_eq!(
        OptocouplerLa2aCompressor::new(cfg).err(),
        Some(OptoError::InvalidR37Emphasis)
    );

    let mut cfg = OptoCompressorConfig::default();
    cfg.sidechain_hpf_hz = 10.0;
    assert_eq!(
        OptocouplerLa2aCompressor::new(cfg).err(),
        Some(OptoError::InvalidSidechainHpf)
    );

    let mut cfg = OptoCompressorConfig::default();
    cfg.mix = f64::NAN;
    assert_eq!(
        OptocouplerLa2aCompressor::new(cfg).err(),
        Some(OptoError::InvalidMix)
    );

    let mut cfg = OptoCompressorConfig::default();
    cfg.tube_warmth = 1.5;
    assert_eq!(
        OptocouplerLa2aCompressor::new(cfg).err(),
        Some(OptoError::InvalidTubeWarmth)
    );

    let mut stereo_cfg = OptoStereoConfig::default();
    stereo_cfg.stereo_link = 1.2;
    assert_eq!(
        OptocouplerLa2aStereoCompressor::new(stereo_cfg).err(),
        Some(OptoError::InvalidStereoLink)
    );

    assert_eq!(OptoMode::Compress.label_zh(), "压缩模式");
    assert_eq!(OptoMode::Limit.label_zh(), "限制模式");
    assert_eq!(T4bCellProfile::VintageStandard.label_zh(), "经典标准光电管");
    assert_eq!(SidechainTopology::Feedback.label_zh(), "经典反馈侧链");
    assert!(OptoError::InvalidSampleRate.message_zh().contains("采样率"));
    assert!(
        OptoError::MismatchedBufferLength
            .message_zh()
            .contains("缓冲区")
    );
}

#[test]
fn test_bypass_and_zero_peak_reduction_unity() {
    let mut bypass_cfg = OptoCompressorConfig::default();
    bypass_cfg.peak_reduction = 90.0;
    bypass_cfg.makeup_gain_db = 12.0;
    bypass_cfg.bypassed = true;
    let mut comp_bypass = create_mono_ok(bypass_cfg);

    let input = [0.25_f32, -0.5, 0.85, -0.95, 0.12];
    let mut output = [0.0_f32; 5];
    assert!(comp_bypass.process_block(&input, &mut output).is_ok());
    let mut idx = 0usize;
    while idx < input.len() {
        assert!((output[idx] - input[idx]).abs() < 1e-6);
        idx += 1;
    }
    assert_eq!(comp_bypass.metrics().gain_reduction_db, 0.0);
    assert!(comp_bypass.metrics().bypassed);

    let mut zero_pr_cfg = OptoCompressorConfig::default();
    zero_pr_cfg.peak_reduction = 0.0;
    zero_pr_cfg.makeup_gain_db = 0.0;
    zero_pr_cfg.tube_warmth = 0.0;
    let mut comp_unity = create_mono_ok(zero_pr_cfg);
    for &sample in &input {
        let out = comp_unity.process_sample(sample);
        assert!((out - sample).abs() < 1e-6);
    }
    assert_eq!(comp_unity.metrics().gain_reduction_db, 0.0);
}

#[test]
fn test_program_dependent_dual_stage_release_short_vs_sustained() {
    let mut cfg = OptoCompressorConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.peak_reduction = 75.0;
    cfg.tube_warmth = 0.0;
    cfg.r37_emphasis = 0.0;

    let mut short_comp = create_mono_ok(cfg);
    let mut sustained_comp = create_mono_ok(cfg);

    let short_samples = 1_200usize;
    let sustained_samples = 57_600usize;
    let mut i = 0usize;
    while i < short_samples {
        let s = (0.8 * sine_approx(2.0 * core::f64::consts::PI * 1_000.0 * (i as f64) / 48_000.0))
            as f32;
        let _ = short_comp.process_sample(s);
        i += 1;
    }

    i = 0;
    while i < sustained_samples {
        let s = (0.8 * sine_approx(2.0 * core::f64::consts::PI * 1_000.0 * (i as f64) / 48_000.0))
            as f32;
        let _ = sustained_comp.process_sample(s);
        i += 1;
    }

    let short_before_rel = short_comp.metrics();
    let sust_before_rel = sustained_comp.metrics();
    assert!(short_before_rel.gain_reduction_db > 3.0);
    assert!(sust_before_rel.slow_memory_state > short_before_rel.slow_memory_state + 0.25);
    assert!(sust_before_rel.effective_release_ms > short_before_rel.effective_release_ms + 800.0);

    let stage1_window = 3_840usize;
    let mut step = 0usize;
    while step < stage1_window {
        let _ = short_comp.process_sample(0.0);
        let _ = sustained_comp.process_sample(0.0);
        step += 1;
    }
    let sust_after_stage1 = sustained_comp.metrics().gain_reduction_db;
    let stage1_drop = sust_before_rel.gain_reduction_db - sust_after_stage1;

    step = 0;
    while step < stage1_window {
        let _ = short_comp.process_sample(0.0);
        let _ = sustained_comp.process_sample(0.0);
        step += 1;
    }
    let sust_after_stage2_slice = sustained_comp.metrics().gain_reduction_db;
    let stage2_drop = sust_after_stage1 - sust_after_stage2_slice;

    assert!(stage1_drop > stage2_drop * 1.35);

    let short_after_160ms = short_comp.metrics().gain_reduction_db;
    assert!(sust_after_stage2_slice > short_after_160ms * 1.8);
}

#[test]
fn test_compress_vs_limit_mode_depth() {
    let mut comp_cfg = OptoCompressorConfig::default();
    comp_cfg.mode = OptoMode::Compress;
    comp_cfg.peak_reduction = 70.0;
    comp_cfg.tube_warmth = 0.0;

    let mut limit_cfg = comp_cfg;
    limit_cfg.mode = OptoMode::Limit;

    let mut comp = create_mono_ok(comp_cfg);
    let mut lim = create_mono_ok(limit_cfg);

    let mut i = 0usize;
    while i < 16_000 {
        let s =
            (0.9 * sine_approx(2.0 * core::f64::consts::PI * 440.0 * (i as f64) / 48_000.0)) as f32;
        let _ = comp.process_sample(s);
        let _ = lim.process_sample(s);
        i += 1;
    }

    assert!(lim.metrics().gain_reduction_db > comp.metrics().gain_reduction_db + 2.0);
}

#[test]
fn test_r37_hf_emphasis_and_sidechain_hpf() {
    let mut r37_cfg = OptoCompressorConfig::default();
    r37_cfg.peak_reduction = 60.0;
    r37_cfg.r37_emphasis = 1.0;
    r37_cfg.tube_warmth = 0.0;
    r37_cfg.topology = SidechainTopology::Feedforward;

    let mut low_comp = create_mono_ok(r37_cfg);
    let mut high_comp = create_mono_ok(r37_cfg);

    let mut i = 0usize;
    while i < 12_000 {
        let t = (i as f64) / 48_000.0;
        let low_s = (0.35 * sine_approx(2.0 * core::f64::consts::PI * 150.0 * t)) as f32;
        let high_s = (0.35 * sine_approx(2.0 * core::f64::consts::PI * 6_000.0 * t)) as f32;
        let _ = low_comp.process_sample(low_s);
        let _ = high_comp.process_sample(high_s);
        i += 1;
    }
    assert!(high_comp.metrics().gain_reduction_db > low_comp.metrics().gain_reduction_db + 2.5);

    let mut hpf_off_cfg = OptoCompressorConfig::default();
    hpf_off_cfg.peak_reduction = 65.0;
    hpf_off_cfg.r37_emphasis = 0.0;
    hpf_off_cfg.sidechain_hpf_hz = 0.0;
    hpf_off_cfg.topology = SidechainTopology::Feedforward;

    let mut hpf_on_cfg = hpf_off_cfg;
    hpf_on_cfg.sidechain_hpf_hz = 220.0;

    let mut comp_off = create_mono_ok(hpf_off_cfg);
    let mut comp_on = create_mono_ok(hpf_on_cfg);

    i = 0;
    while i < 16_000 {
        let t = (i as f64) / 48_000.0;
        let sub_s = (0.55 * sine_approx(2.0 * core::f64::consts::PI * 50.0 * t)) as f32;
        let _ = comp_off.process_sample(sub_s);
        let _ = comp_on.process_sample(sub_s);
        i += 1;
    }
    assert!(comp_off.metrics().gain_reduction_db > comp_on.metrics().gain_reduction_db + 3.0);
}

#[test]
fn test_stereo_link_vs_dual_mono_imaging() {
    let mut linked_cfg = OptoStereoConfig::default();
    linked_cfg.mono.peak_reduction = 75.0;
    linked_cfg.mono.tube_warmth = 0.0;
    linked_cfg.stereo_link = 1.0;

    let mut dual_cfg = linked_cfg;
    dual_cfg.stereo_link = 0.0;

    let mut linked = create_stereo_ok(linked_cfg);
    let mut dual = create_stereo_ok(dual_cfg);

    let mut i = 0usize;
    while i < 12_000 {
        let t = (i as f64) / 48_000.0;
        let left = (0.85 * sine_approx(2.0 * core::f64::consts::PI * 800.0 * t)) as f32;
        let right = (0.005 * sine_approx(2.0 * core::f64::consts::PI * 800.0 * t)) as f32;
        let _ = linked.process_frame(left, right);
        let _ = dual.process_frame(left, right);
        i += 1;
    }

    let linked_diff =
        (linked.metrics_left().gain_reduction_db - linked.metrics_right().gain_reduction_db).abs();
    assert!(linked_diff < 1e-6);
    assert!(linked.metrics_right().gain_reduction_db > 4.0);

    assert!(dual.metrics_left().gain_reduction_db > 4.0);
    assert!(dual.metrics_right().gain_reduction_db < 0.5);
}

#[test]
fn test_external_sidechain_and_parallel_mix() {
    let mut cfg = OptoCompressorConfig::default();
    cfg.peak_reduction = 80.0;
    cfg.tube_warmth = 0.0;
    cfg.mix = 1.0;

    let mut wet_comp = create_mono_ok(cfg);
    let mut parallel_cfg = cfg;
    parallel_cfg.mix = 0.5;
    let mut parallel_comp = create_mono_ok(parallel_cfg);

    let mut last_wet = 0.0_f32;
    let mut last_par = 0.0_f32;
    let carrier = 0.2_f32;
    let mut i = 0usize;
    while i < 10_000 {
        let t = (i as f64) / 48_000.0;
        let key = (0.9 * sine_approx(2.0 * core::f64::consts::PI * 500.0 * t)) as f32;
        last_wet = wet_comp.process_sample_with_sidechain(carrier, key);
        last_par = parallel_comp.process_sample_with_sidechain(carrier, key);
        i += 1;
    }

    assert!(wet_comp.metrics().gain_reduction_db > 5.0);
    assert!(last_wet < carrier * 0.6);
    let target_par = 0.5 * carrier + 0.5 * last_wet;
    assert!((last_par - target_par).abs() < 1e-5);
}

#[test]
fn test_tube_warmth_saturation_and_dc_stability() {
    let mut cfg = OptoCompressorConfig::default();
    cfg.peak_reduction = 0.0;
    cfg.makeup_gain_db = 6.0;
    cfg.tube_warmth = 0.8;
    let mut comp = create_mono_ok(cfg);

    assert_eq!(comp.process_sample(0.0), 0.0);

    let mut sum = 0.0_f64;
    let mut peak_out = 0.0_f64;
    let mut i = 0usize;
    while i < 24_000 {
        let t = (i as f64) / 48_000.0;
        let s = (0.75 * sine_approx(2.0 * core::f64::consts::PI * 200.0 * t)) as f32;
        let out = comp.process_sample(s) as f64;
        if i >= 12_000 {
            sum += out;
            if out.abs() > peak_out {
                peak_out = out.abs();
            }
        }
        i += 1;
    }
    let dc_mean = (sum / 12_000.0).abs();
    assert!(dc_mean < 0.01);
    assert!(peak_out < 0.75 * 1.995);
    assert!(peak_out > 0.4);
}

#[test]
fn test_non_finite_sanitization_and_determinism() {
    let cfg = OptoCompressorConfig::default();
    let mut comp_a = create_mono_ok(cfg);
    let mut comp_b = create_mono_ok(cfg);

    let samples = [
        0.4_f32,
        f32::NAN,
        -0.6,
        f32::INFINITY,
        0.3,
        f32::NEG_INFINITY,
        0.2,
    ];
    let mut out_a = [0.0_f32; 7];
    let mut out_b = [0.0_f32; 7];
    assert!(comp_a.process_block(&samples, &mut out_a).is_ok());
    assert!(comp_b.process_block(&samples, &mut out_b).is_ok());

    let mut i = 0usize;
    while i < samples.len() {
        assert!(out_a[i].is_finite());
        assert_eq!(out_a[i].to_bits(), out_b[i].to_bits());
        i += 1;
    }
    assert_eq!(comp_a.metrics().sanitized_samples, 3);
    assert_eq!(comp_a.metrics().processed_samples, 7);

    comp_a.reset();
    let mut out_reset = [0.0_f32; 7];
    assert!(comp_a.process_block(&samples, &mut out_reset).is_ok());
    i = 0;
    while i < samples.len() {
        assert_eq!(out_reset[i].to_bits(), out_b[i].to_bits());
        i += 1;
    }
}

#[test]
fn test_t4b_profiles_and_static_transfer_curve() {
    let fast_ms = estimate_effective_release_ms(T4bCellProfile::FastModern, 0.7);
    let std_ms = estimate_effective_release_ms(T4bCellProfile::VintageStandard, 0.7);
    let slow_ms = estimate_effective_release_ms(T4bCellProfile::SlowMastering, 0.7);
    assert!(fast_ms < std_ms);
    assert!(std_ms < slow_ms);

    let mut cfg = OptoCompressorConfig::default();
    cfg.peak_reduction = 70.0;
    cfg.mode = OptoMode::Compress;
    let mut points = [OptoTransferPoint {
        input_db: 0.0,
        output_db: 0.0,
        gain_reduction_db: 0.0,
    }; 9];
    assert!(sample_static_transfer_curve(&cfg, -48.0, 0.0, &mut points).is_ok());

    let mut i = 1usize;
    while i < points.len() {
        assert!(points[i].input_db > points[i - 1].input_db);
        assert!(points[i].gain_reduction_db + 1e-9 >= points[i - 1].gain_reduction_db);
        i += 1;
    }
    assert!(points[points.len() - 1].gain_reduction_db > 3.0);

    let mut empty_points: [OptoTransferPoint; 0] = [];
    assert_eq!(
        sample_static_transfer_curve(&cfg, -48.0, 0.0, &mut empty_points),
        Err(OptoError::EmptyProbeBuffer)
    );
}
