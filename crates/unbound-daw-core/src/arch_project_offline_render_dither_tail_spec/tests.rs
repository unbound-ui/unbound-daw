use super::*;

#[test]
fn target_bit_depth_metadata_and_codes() {
    assert!(TargetBitDepth::Int16.is_integer());
    assert!(TargetBitDepth::Int24.is_integer());
    assert!(TargetBitDepth::Int32.is_integer());
    assert!(!TargetBitDepth::Float32.is_integer());
    assert!(!TargetBitDepth::Float64.is_integer());

    assert_eq!(TargetBitDepth::Int16.bits(), 16);
    assert_eq!(TargetBitDepth::Int24.bits(), 24);
    assert_eq!(TargetBitDepth::Int32.bits(), 32);
    assert_eq!(TargetBitDepth::Float32.bits(), 32);
    assert_eq!(TargetBitDepth::Float64.bits(), 64);

    assert_eq!(TargetBitDepth::Int16.min_negative_code(), Some(-32_768));
    assert_eq!(TargetBitDepth::Int16.max_positive_code(), Some(32_767));
    assert_eq!(TargetBitDepth::Int24.min_negative_code(), Some(-8_388_608));
    assert_eq!(TargetBitDepth::Int24.max_positive_code(), Some(8_388_607));
    assert!(TargetBitDepth::Float32.lsb_step().is_none());
    assert!(TargetBitDepth::Float64.lsb_step().is_none());

    assert!(TargetBitDepth::Int16.theoretical_snr_db() > 97.0);
    assert!(TargetBitDepth::Int24.theoretical_snr_db() > 145.0);
}

#[test]
fn default_spec_validates_and_builds_plan() {
    let spec = OfflineRenderDitherTailSpec::default();
    assert!(spec.validate().is_ok());
    let plan = match spec.build_plan() {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "构建默认计划失败：{e}");
            return;
        }
    };
    assert_eq!(plan.sample_rate_hz, 48_000);
    assert_eq!(plan.channel_count, 2);
    assert_eq!(plan.effective_dither_channels, vec![0, 1]);
    assert_eq!(plan.effective_shaping_channels, vec![0, 1]);
    assert!(plan.bypassed_channels.is_empty());
    assert_eq!(plan.hold_silence_frames, 9_600);
    assert_eq!(plan.fade_out_frames, 480);
    assert_eq!(plan.max_tail_frames, 240_000);
}

#[test]
fn validation_rejects_invalid_rates_channels_and_blocks() {
    let mut spec = OfflineRenderDitherTailSpec::default();
    spec.sample_rate_hz = 1_000;
    assert_eq!(
        spec.validate(),
        Err(SpecError::InvalidSampleRate {
            sample_rate_hz: 1_000
        })
    );

    spec = OfflineRenderDitherTailSpec::default();
    spec.channel_count = 0;
    assert_eq!(
        spec.validate(),
        Err(SpecError::InvalidChannelCount { channel_count: 0 })
    );

    spec = OfflineRenderDitherTailSpec::default();
    spec.block_size_frames = 8;
    assert_eq!(
        spec.validate(),
        Err(SpecError::InvalidBlockSize {
            block_size_frames: 8
        })
    );
}

#[test]
fn validation_rejects_dither_and_shaping_on_float_targets() {
    let mut spec = OfflineRenderDitherTailSpec::default();
    spec.target_bit_depth = TargetBitDepth::Float32;
    assert_eq!(
        spec.validate(),
        Err(SpecError::DitherOnFloatTarget {
            target_bit_depth: TargetBitDepth::Float32
        })
    );

    spec.dither_mode = DitherMode::None;
    spec.dither_amplitude_lsb = 0.0;
    assert_eq!(
        spec.validate(),
        Err(SpecError::ShapingWithoutIntegerTarget {
            target_bit_depth: TargetBitDepth::Float32
        })
    );

    spec.noise_shaping = NoiseShapingProfile::Flat;
    assert!(spec.validate().is_ok());
}

#[test]
fn validation_checks_custom_noise_shaping_coefficients() {
    let mut spec = OfflineRenderDitherTailSpec::default();
    spec.noise_shaping = NoiseShapingProfile::Custom;
    spec.custom_shaping_coeffs = Vec::new();
    assert_eq!(
        spec.validate(),
        Err(SpecError::EmptyCustomShapingCoefficients)
    );

    spec.custom_shaping_coeffs = vec![0.1; 17];
    assert_eq!(
        spec.validate(),
        Err(SpecError::CustomShapingTooLong {
            len: 17,
            max_len: 16
        })
    );

    spec.custom_shaping_coeffs = vec![f64::NAN];
    assert!(matches!(
        spec.validate(),
        Err(SpecError::NonFiniteShapingCoefficient { index: 0, .. })
    ));

    spec.custom_shaping_coeffs = vec![2.5, -2.0];
    assert!(matches!(
        spec.validate(),
        Err(SpecError::UnstableShapingCoefficients { .. })
    ));

    spec.custom_shaping_coeffs = vec![1.5, -0.75];
    assert!(spec.validate().is_ok());
}

#[test]
fn validation_checks_tail_policy_and_channel_overrides() {
    let mut spec = OfflineRenderDitherTailSpec::default();
    spec.tail_policy = TailPolicy::FixedTailMs {
        tail_ms: 50.0,
        fade_out_ms: 80.0,
    };
    assert_eq!(
        spec.validate(),
        Err(SpecError::FadeLongerThanTail {
            fade_out_ms: 80.0,
            tail_ms: 50.0
        })
    );

    spec.tail_policy = TailPolicy::AutoThresholdSilence {
        threshold_dbfs: -5.0,
        hold_silence_ms: 100.0,
        fade_out_ms: 10.0,
    };
    assert_eq!(
        spec.validate(),
        Err(SpecError::InvalidTailThreshold {
            threshold_dbfs: -5.0
        })
    );

    spec = OfflineRenderDitherTailSpec::default();
    spec.bypass_channels.insert(2);
    assert_eq!(
        spec.validate(),
        Err(SpecError::ChannelIndexOutOfRange {
            channel_index: 2,
            channel_count: 2
        })
    );

    spec.bypass_channels.clear();
    spec.channel_overrides.insert(
        1,
        ChannelDitherOverride {
            dither_enabled: true,
            shaping_enabled: true,
            amplitude_scale: 9.0,
        },
    );
    assert_eq!(
        spec.validate(),
        Err(SpecError::InvalidOverrideScale {
            channel_index: 1,
            amplitude_scale: 9.0
        })
    );
}

#[test]
fn error_messages_are_chinese() {
    let err = SpecError::InvalidSampleRate {
        sample_rate_hz: 123,
    };
    let msg = err.to_string();
    assert!(msg.contains("采样率无效"));
    assert!(msg.contains("123"));

    let err2 = SpecError::EmptyCustomShapingCoefficients;
    assert!(err2.to_string().contains("自定义噪声整形系数不能为空"));
}

#[test]
fn deterministic_prng_is_reproducible_and_bounded() {
    let mut a = DeterministicPrng::new(42);
    let mut b = DeterministicPrng::new(42);
    for _ in 0..128 {
        let sa = a.sample_offset(DitherMode::Tpdf, 1.0);
        let sb = b.sample_offset(DitherMode::Tpdf, 1.0);
        assert_eq!(sa.to_bits(), sb.to_bits());
        assert!((-1.0..=1.0).contains(&sa));
    }

    let mut r = DeterministicPrng::new(0);
    for _ in 0..64 {
        let s = r.sample_offset(DitherMode::Rpdf, 0.5);
        assert!((-0.5..=0.5).contains(&s));
    }

    let mut g = DeterministicPrng::new(7);
    for _ in 0..64 {
        let s = g.sample_offset(DitherMode::GaussianApprox, 0.5);
        assert!(s.is_finite());
    }
}

#[test]
fn noise_shaper_feedback_order_and_reset() {
    let coeffs = [2.0, -1.0];
    let mut state = NoiseShaperState::new(coeffs.len());
    assert_eq!(state.feedback(&coeffs), 0.0);

    state.push_error(0.25);
    assert!((state.feedback(&coeffs) - 0.5).abs() < 1e-12);

    state.push_error(0.5);
    assert!((state.feedback(&coeffs) - 0.75).abs() < 1e-12);

    state.reset();
    assert_eq!(state.feedback(&coeffs), 0.0);
    assert_eq!(state.history_snapshot(), &[0.0, 0.0]);
}

#[test]
fn strict_region_end_truncates_at_boundary() {
    let spec = OfflineRenderDitherTailSpec {
        sample_rate_hz: 48_000,
        channel_count: 2,
        block_size_frames: 64,
        region_end_frame: 10,
        target_bit_depth: TargetBitDepth::Int16,
        dither_mode: DitherMode::Tpdf,
        dither_amplitude_lsb: 1.0,
        noise_shaping: NoiseShapingProfile::FirstOrder,
        tail_policy: TailPolicy::StrictRegionEnd,
        ..OfflineRenderDitherTailSpec::default()
    };
    let mut engine = match OfflineRenderEngine::new(spec) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "引擎初始化失败：{e}");
            return;
        }
    };
    let block = vec![vec![0.1; 16], vec![-0.1; 16]];
    let res = match engine.process_block(&block) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "处理块失败：{e}");
            return;
        }
    };
    assert!(res.truncated);
    assert_eq!(res.frames_written, 10);
    let summary = engine.finalize();
    assert_eq!(summary.total_frames_written, 10);
    assert_eq!(summary.region_frames, 10);
    assert_eq!(summary.tail_frames_written, 0);
    assert_eq!(summary.final_phase, TailPhase::Truncated);
    assert_eq!(summary.truncated_at_frame, Some(10));
}

#[test]
fn auto_threshold_tail_detects_silence_and_fades_out() {
    let spec = OfflineRenderDitherTailSpec {
        sample_rate_hz: 10_000,
        channel_count: 1,
        block_size_frames: 32,
        region_end_frame: 10,
        target_bit_depth: TargetBitDepth::Int24,
        dither_mode: DitherMode::None,
        dither_amplitude_lsb: 0.0,
        noise_shaping: NoiseShapingProfile::Flat,
        tail_policy: TailPolicy::AutoThresholdWithHardCap {
            threshold_dbfs: -60.0,
            hold_silence_ms: 0.5,
            fade_out_ms: 0.4,
            max_tail_ms: 5.0,
        },
        ..OfflineRenderDitherTailSpec::default()
    };
    let mut engine = match OfflineRenderEngine::new(spec) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "引擎初始化失败：{e}");
            return;
        }
    };
    let mut samples = vec![0.5; 10];
    samples.extend(vec![0.2; 3]);
    samples.extend(vec![0.0; 20]);
    let res = match engine.process_block(&[samples]) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "处理尾音块失败：{e}");
            return;
        }
    };
    assert!(res.truncated);
    assert_eq!(res.frames_written, 21);
    assert_eq!(res.fade_frames_applied, 4);
    let summary = engine.finalize();
    assert_eq!(summary.region_frames, 10);
    assert_eq!(summary.tail_frames_written, 11);
    assert_eq!(summary.final_phase, TailPhase::Truncated);
}

#[test]
fn bypass_and_channel_overrides_affect_processing() {
    let mut bypass = BTreeSet::new();
    bypass.insert(1);
    let mut overrides = BTreeMap::new();
    overrides.insert(
        0,
        ChannelDitherOverride {
            dither_enabled: true,
            shaping_enabled: false,
            amplitude_scale: 0.5,
        },
    );
    let spec = OfflineRenderDitherTailSpec {
        sample_rate_hz: 48_000,
        channel_count: 2,
        block_size_frames: 32,
        region_end_frame: 8,
        target_bit_depth: TargetBitDepth::Int16,
        dither_mode: DitherMode::Tpdf,
        dither_amplitude_lsb: 1.0,
        noise_shaping: NoiseShapingProfile::SecondOrder,
        tail_policy: TailPolicy::StrictRegionEnd,
        bypass_channels: bypass,
        channel_overrides: overrides,
        ..OfflineRenderDitherTailSpec::default()
    };
    let mut engine = match OfflineRenderEngine::new(spec) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "引擎初始化失败：{e}");
            return;
        }
    };
    assert_eq!(engine.plan().effective_dither_channels, vec![0]);
    assert!(engine.plan().effective_shaping_channels.is_empty());
    assert_eq!(engine.plan().bypassed_channels, vec![1]);

    let block = vec![vec![0.0; 8], vec![0.25; 8]];
    let _ = engine.process_block(&block);
    let summary = engine.finalize();
    assert_eq!(summary.dither_applied_samples, 8);
    assert_eq!(summary.shaping_applied_samples, 0);
}

#[test]
fn hard_clamp_and_soft_saturation_track_clips() {
    let spec_hard = OfflineRenderDitherTailSpec {
        sample_rate_hz: 48_000,
        channel_count: 1,
        block_size_frames: 16,
        region_end_frame: 4,
        target_bit_depth: TargetBitDepth::Int16,
        dither_mode: DitherMode::None,
        dither_amplitude_lsb: 0.0,
        noise_shaping: NoiseShapingProfile::Flat,
        tail_policy: TailPolicy::StrictRegionEnd,
        clip_mode: ClipMode::HardClamp,
        ..OfflineRenderDitherTailSpec::default()
    };
    let mut engine_hard = match OfflineRenderEngine::new(spec_hard) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "硬削波引擎初始化失败：{e}");
            return;
        }
    };
    let res_hard = match engine_hard.process_block(&[vec![1.5, -1.5, 0.5, 0.0]]) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "硬削波处理失败：{e}");
            return;
        }
    };
    assert_eq!(res_hard.clipped_samples, 2);
    assert!(res_hard.channels[0][0] <= 1.0);
    assert!(res_hard.channels[0][1] >= -1.0);

    let spec_soft = OfflineRenderDitherTailSpec {
        sample_rate_hz: 48_000,
        channel_count: 1,
        block_size_frames: 16,
        region_end_frame: 4,
        target_bit_depth: TargetBitDepth::Int16,
        dither_mode: DitherMode::None,
        dither_amplitude_lsb: 0.0,
        noise_shaping: NoiseShapingProfile::Flat,
        tail_policy: TailPolicy::StrictRegionEnd,
        clip_mode: ClipMode::SoftSaturation,
        ..OfflineRenderDitherTailSpec::default()
    };
    let mut engine_soft = match OfflineRenderEngine::new(spec_soft) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "软饱和引擎初始化失败：{e}");
            return;
        }
    };
    let res_soft = match engine_soft.process_block(&[vec![1.5, -1.5, 0.5, 0.0]]) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "软饱和处理失败：{e}");
            return;
        }
    };
    assert_eq!(res_soft.clipped_samples, 2);
    assert!(res_soft.channels[0][0] < 0.95);
    assert!(res_soft.channels[0][1] > -0.95);
}

#[test]
fn digest_and_checksum_are_deterministic() {
    let spec = OfflineRenderDitherTailSpec::default();
    let d1 = spec.digest_snapshot();
    let d2 = spec.digest_snapshot();
    assert_eq!(d1, d2);
    assert!(d1.starts_with("fnv1a64:"));

    let mut mutated = spec.clone();
    mutated.seed = spec.seed.wrapping_add(1);
    assert_ne!(d1, mutated.digest_snapshot());

    let input = vec![vec![0.1234; 32], vec![-0.4321; 32]];
    let mut e1 = match OfflineRenderEngine::new(spec.clone()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "引擎1初始化失败：{e}");
            return;
        }
    };
    let mut e2 = match OfflineRenderEngine::new(spec) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "引擎2初始化失败：{e}");
            return;
        }
    };
    let _ = e1.process_block(&input);
    let _ = e2.process_block(&input);
    assert_eq!(e1.finalize().output_checksum, e2.finalize().output_checksum);
}
