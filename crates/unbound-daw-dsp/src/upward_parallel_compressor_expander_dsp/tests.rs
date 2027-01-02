use super::{
    DetectorMode, DiagnosticStatus, ParallelMixLaw, StereoLinkMode,
    UpwardParallelCompressorExpander, UpwardParallelConfig, UpwardParallelError, db_to_linear,
    evaluate_static_transfer, linear_to_db,
};

fn make_processor(config: UpwardParallelConfig) -> UpwardParallelCompressorExpander {
    match UpwardParallelCompressorExpander::new(config) {
        Ok(proc_inst) => proc_inst,
        Err(err) => {
            assert_eq!(err.as_str(), "不应该在合法配置下初始化失败");
            loop {}
        }
    }
}

#[test]
fn test_math_db_linear_roundtrip_accuracy() {
    let test_dbs = [-96.0, -60.0, -24.0, -12.0, -6.0, 0.0, 6.0, 12.0, 24.0];
    for db in test_dbs {
        let lin = db_to_linear(db);
        assert!(lin > 0.0 && lin.is_finite());
        let recovered = linear_to_db(lin);
        assert!(
            (recovered - db).abs() < 1.0e-6,
            "分贝与线性幅值往返误差超限"
        );
    }
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-9);
    assert!((db_to_linear(-6.020_599_913_279_624) - 0.5).abs() < 1.0e-6);
    assert_eq!(linear_to_db(0.0), -140.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let base = UpwardParallelConfig::default_for_sample_rate(48_000.0);
    assert!(base.validate().is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(
        bad_sr.validate(),
        Err(UpwardParallelError::InvalidSampleRate)
    );
    assert!(
        UpwardParallelError::InvalidSampleRate
            .as_str()
            .contains("采样率")
    );

    let mut bad_floor = base;
    bad_floor.noise_floor_db = base.upward_threshold_db;
    assert_eq!(
        bad_floor.validate(),
        Err(UpwardParallelError::NoiseFloorNotBelowThreshold)
    );
    assert!(
        UpwardParallelError::NoiseFloorNotBelowThreshold
            .as_str()
            .contains("底噪地板门限")
    );

    let mut bad_ratio = base;
    bad_ratio.upward_ratio = 0.5;
    assert_eq!(
        bad_ratio.validate(),
        Err(UpwardParallelError::InvalidUpwardRatio)
    );

    let mut bad_mix = base;
    bad_mix.wet_mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(UpwardParallelError::InvalidWetMix));

    let mut bad_hpf = base;
    bad_hpf.sidechain_hpf_hz = 10.0;
    assert_eq!(
        bad_hpf.validate(),
        Err(UpwardParallelError::InvalidSidechainHpf)
    );

    let mut bad_boost = base;
    bad_boost.max_upward_boost_db = 48.0;
    assert_eq!(
        bad_boost.validate(),
        Err(UpwardParallelError::InvalidMaxUpwardBoost)
    );
}

#[test]
fn test_upward_soft_knee_and_max_boost_clamp() {
    let mut cfg = UpwardParallelConfig::default_for_sample_rate(48_000.0);
    cfg.upward_threshold_db = -20.0;
    cfg.upward_ratio = 4.0;
    cfg.knee_db = 8.0;
    cfg.noise_floor_db = -80.0;
    cfg.noise_floor_transition_db = 10.0;
    cfg.max_upward_boost_db = 10.0;
    cfg.below_floor_expander_ratio = 1.0;

    let above = evaluate_static_transfer(&cfg, -10.0);
    assert!((above.clamped_upward_boost_db - 0.0).abs() < 1.0e-9);
    assert!(!above.boost_clamped);

    let mid_knee = evaluate_static_transfer(&cfg, -20.0);
    assert!(mid_knee.clamped_upward_boost_db > 0.5);
    assert!(mid_knee.clamped_upward_boost_db < 3.0);

    let below_knee = evaluate_static_transfer(&cfg, -30.0);
    let expected_boost = 0.75 * 10.0;
    assert!((below_knee.clamped_upward_boost_db - expected_boost).abs() < 1.0e-6);
    assert!(!below_knee.boost_clamped);

    let clamped_region = evaluate_static_transfer(&cfg, -50.0);
    assert!((clamped_region.clamped_upward_boost_db - 10.0).abs() < 1.0e-9);
    assert!(clamped_region.boost_clamped);

    let mut prev_boost = 0.0;
    let mut level = -16.0;
    while level >= -36.0 {
        let eval = evaluate_static_transfer(&cfg, level);
        assert!(eval.clamped_upward_boost_db + 1.0e-9 >= prev_boost);
        prev_boost = eval.clamped_upward_boost_db;
        level -= 1.0;
    }
}

#[test]
fn test_noise_floor_cutoff_prevents_noise_amplification() {
    let mut cfg = UpwardParallelConfig::default_for_sample_rate(48_000.0);
    cfg.upward_threshold_db = -24.0;
    cfg.upward_ratio = 4.0;
    cfg.knee_db = 4.0;
    cfg.noise_floor_db = -66.0;
    cfg.noise_floor_transition_db = 12.0;
    cfg.max_upward_boost_db = 18.0;
    cfg.below_floor_expander_ratio = 1.0;

    let sweet_spot = evaluate_static_transfer(&cfg, -44.0);
    assert!(sweet_spot.clamped_upward_boost_db > 10.0);
    assert!(!sweet_spot.floor_protection_active);

    let transition_mid = evaluate_static_transfer(&cfg, -60.0);
    assert!(transition_mid.floor_protection_active);
    assert!((transition_mid.floor_taper_weight - 0.5).abs() < 1.0e-6);
    assert!(transition_mid.clamped_upward_boost_db < sweet_spot.clamped_upward_boost_db);

    let at_floor = evaluate_static_transfer(&cfg, -66.0);
    assert!(at_floor.floor_protection_active);
    assert!((at_floor.clamped_upward_boost_db - 0.0).abs() < 1.0e-9);
    assert!((at_floor.net_gain_db - 0.0).abs() < 1.0e-9);

    let deep_noise = evaluate_static_transfer(&cfg, -90.0);
    assert!((deep_noise.clamped_upward_boost_db - 0.0).abs() < 1.0e-9);
    assert!((deep_noise.net_gain_db - 0.0).abs() < 1.0e-9);

    cfg.below_floor_expander_ratio = 2.0;
    cfg.max_floor_attenuation_db = 15.0;
    let expanded_noise = evaluate_static_transfer(&cfg, -76.0);
    assert!((expanded_noise.clamped_upward_boost_db - 0.0).abs() < 1.0e-9);
    assert!((expanded_noise.floor_attenuation_db - 10.0).abs() < 1.0e-6);
    assert!((expanded_noise.net_gain_db + 10.0).abs() < 1.0e-6);

    let capped_atten = evaluate_static_transfer(&cfg, -100.0);
    assert!((capped_atten.floor_attenuation_db - 15.0).abs() < 1.0e-6);
}

#[test]
fn test_parallel_dry_wet_mix_behavior() {
    let mut cfg = UpwardParallelConfig::default_for_sample_rate(48_000.0);
    cfg.upward_threshold_db = -20.0;
    cfg.upward_ratio = 4.0;
    cfg.knee_db = 0.0;
    cfg.noise_floor_db = -80.0;
    cfg.noise_floor_transition_db = 6.0;
    cfg.max_upward_boost_db = 12.0;
    cfg.attack_ms = 0.5;
    cfg.release_ms = 10.0;
    cfg.hold_ms = 0.0;
    cfg.gain_smooth_ms = 0.0;
    cfg.sidechain_hpf_hz = 0.0;
    cfg.detector_mode = DetectorMode::Peak;
    cfg.output_ceiling_enabled = false;
    cfg.mix_law = ParallelMixLaw::Linear;

    let input_amp = db_to_linear(-32.0) as f32;

    cfg.wet_mix = 0.0;
    let mut dry_only = make_processor(cfg);
    let mut out_dry = 0.0_f32;
    for _ in 0..400 {
        out_dry = dry_only.process_sample_mono(input_amp);
    }
    assert!((out_dry - input_amp).abs() < 1.0e-5);

    cfg.wet_mix = 1.0;
    let mut wet_only = make_processor(cfg);
    let mut out_wet = 0.0_f32;
    for _ in 0..800 {
        out_wet = wet_only.process_sample_mono(input_amp);
    }
    let expected_wet_gain = db_to_linear(9.0) as f32;
    assert!((out_wet - input_amp * expected_wet_gain).abs() < 2.0e-3);

    cfg.wet_mix = 0.5;
    let mut parallel_half = make_processor(cfg);
    let mut out_half = 0.0_f32;
    for _ in 0..800 {
        out_half = parallel_half.process_sample_mono(input_amp);
    }
    let expected_half = 0.5 * out_dry + 0.5 * out_wet;
    assert!((out_half - expected_half).abs() < 2.0e-3);
    assert!(out_half > out_dry && out_half < out_wet);
}

#[test]
fn test_stereo_link_preserves_imaging_versus_dual_mono() {
    let mut cfg = UpwardParallelConfig::default_for_sample_rate(48_000.0);
    cfg.upward_threshold_db = -18.0;
    cfg.upward_ratio = 4.0;
    cfg.knee_db = 0.0;
    cfg.noise_floor_db = -80.0;
    cfg.noise_floor_transition_db = 4.0;
    cfg.max_upward_boost_db = 15.0;
    cfg.attack_ms = 0.5;
    cfg.release_ms = 15.0;
    cfg.hold_ms = 0.0;
    cfg.gain_smooth_ms = 1.0;
    cfg.wet_mix = 1.0;
    cfg.sidechain_hpf_hz = 0.0;
    cfg.detector_mode = DetectorMode::Peak;
    cfg.stereo_link_mode = StereoLinkMode::MaxLevel;
    cfg.output_ceiling_enabled = false;

    let left_in = db_to_linear(-12.0) as f32;
    let right_in = db_to_linear(-36.0) as f32;

    cfg.stereo_link = 1.0;
    let mut linked = make_processor(cfg);
    for _ in 0..1000 {
        let _ = linked.process_sample_stereo(left_in, right_in);
    }
    let linked_meter = linked.meter_snapshot();
    assert!((linked_meter.smoothed_gain_db[0] - linked_meter.smoothed_gain_db[1]).abs() < 1.0e-6);
    assert!(linked_meter.smoothed_gain_db[1].abs() < 0.1);

    cfg.stereo_link = 0.0;
    let mut dual_mono = make_processor(cfg);
    for _ in 0..1000 {
        let _ = dual_mono.process_sample_stereo(left_in, right_in);
    }
    let dual_meter = dual_mono.meter_snapshot();
    assert!(dual_meter.smoothed_gain_db[0].abs() < 0.1);
    assert!(dual_meter.smoothed_gain_db[1] > 10.0);
}

#[test]
fn test_block_processing_interleaved_and_error_guards() {
    let cfg = UpwardParallelConfig::new_york_drums(48_000.0);
    let mut proc_planar = make_processor(cfg);
    let mut proc_interleaved = make_processor(cfg);

    let mut left = [0.02_f32; 64];
    let mut right = [0.015_f32; 64];
    let mut interleaved = [0.0_f32; 128];
    let mut idx = 0;
    while idx < 64 {
        interleaved[idx * 2] = left[idx];
        interleaved[idx * 2 + 1] = right[idx];
        idx += 1;
    }

    assert_eq!(
        proc_planar.process_block_stereo(&mut left, &mut right),
        Ok(64)
    );
    assert_eq!(
        proc_interleaved.process_block_interleaved_stereo(&mut interleaved),
        Ok(64)
    );

    idx = 0;
    while idx < 64 {
        assert!((left[idx] - interleaved[idx * 2]).abs() < 1.0e-6);
        assert!((right[idx] - interleaved[idx * 2 + 1]).abs() < 1.0e-6);
        idx += 1;
    }

    let mut short_r = [0.0_f32; 16];
    assert_eq!(
        proc_planar.process_block_stereo(&mut left, &mut short_r),
        Err(UpwardParallelError::ChannelLengthMismatch)
    );

    let mut odd_buf = [0.0_f32; 7];
    assert_eq!(
        proc_interleaved.process_block_interleaved_stereo(&mut odd_buf),
        Err(UpwardParallelError::OddInterleavedBufferLength)
    );
}

#[test]
fn test_non_finite_sanitization_and_diagnostics_and_curve() {
    let cfg = UpwardParallelConfig::vocal_micro_detail(48_000.0);
    let mut proc_inst = make_processor(cfg);

    let (out_l, out_r) = proc_inst.process_sample_stereo(f32::NAN, f32::INFINITY);
    assert!(out_l.is_finite() && out_r.is_finite());
    assert_eq!(out_l, 0.0);
    assert_eq!(out_r, 0.0);

    let diag = proc_inst.diagnostic_report();
    assert_eq!(diag.status, DiagnosticStatus::NonFiniteSanitized);
    assert_eq!(diag.non_finite_sanitized_count, 2);
    assert!(diag.status_label_zh.contains("非有限"));

    proc_inst.reset();
    let after_reset = proc_inst.meter_snapshot();
    assert_eq!(after_reset.processed_frames, 0);
    assert_eq!(after_reset.non_finite_sanitized_count, 0);

    let curve_res = proc_inst.sample_transfer_curve::<9>(-80.0, 0.0);
    assert!(curve_res.is_ok());
    if let Ok(curve) = curve_res {
        assert!((curve[0].input_db + 80.0).abs() < 1.0e-9);
        assert!((curve[8].input_db - 0.0).abs() < 1.0e-9);
        assert!((curve[0].upward_boost_db - 0.0).abs() < 1.0e-9);
        assert!((curve[8].upward_boost_db - 0.0).abs() < 1.0e-9);
    }

    let bad_curve = proc_inst.sample_transfer_curve::<4>(0.0, -20.0);
    assert_eq!(bad_curve, Err(UpwardParallelError::InvalidCurveRange));

    let master_cfg = UpwardParallelConfig::mastering_low_level_lift(96_000.0);
    assert!(proc_inst.update_config(master_cfg).is_ok());
    assert_eq!(proc_inst.config().sample_rate_hz, 96_000.0);
}
