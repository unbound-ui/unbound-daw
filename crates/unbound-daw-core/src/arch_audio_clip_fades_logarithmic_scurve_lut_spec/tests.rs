use super::*;

#[test]
fn test_all_curve_kinds_endpoints_and_strict_monotonicity() {
    let curves = [
        CurveParameterSpec::linear(),
        CurveParameterSpec::logarithmic(8.0),
        CurveParameterSpec::exponential(5.0),
        CurveParameterSpec::cosine(),
        CurveParameterSpec::equal_power_sine(),
        CurveParameterSpec::s_curve(2.5, 0.5, SCurveFormula::PiecewisePower),
        CurveParameterSpec::s_curve(3.2, 0.35, SCurveFormula::PiecewisePower),
        CurveParameterSpec::s_curve(4.0, 0.5, SCurveFormula::NormalizedLogistic),
        CurveParameterSpec::s_curve(5.0, 0.65, SCurveFormula::NormalizedLogistic),
    ];

    let policy = MonotonicityAuditPolicy::strict_default();

    for curve in curves {
        for direction in [FadeDirection::FadeIn, FadeDirection::FadeOut] {
            let cfg = FadeLutConfig::standard(513, direction, curve);
            let lut = match FadeLutTable::build(cfg) {
                Ok(table) => table,
                Err(err) => {
                    assert!(false, "构建查表失败: {err}");
                    return;
                }
            };

            let first = lut.samples()[0];
            let last = lut.samples()[lut.len() - 1];
            assert_eq!(first, direction.start_target());
            assert_eq!(last, direction.end_target());
            assert!(!first.is_sign_negative());
            assert!(!last.is_sign_negative());

            let report = match audit_lut_monotonicity(&lut, &policy) {
                Ok(rep) => rep,
                Err(err) => {
                    assert!(false, "单调性审计失败: {err}");
                    return;
                }
            };
            assert!(
                report.passed,
                "曲线 {:?} ({:?}) 单调性未通过: {:?}",
                curve.curve_kind, direction, report.violations
            );
            assert!(report.endpoint_zero_exact);
            assert!(report.endpoint_one_exact);
            assert!(report.strictly_monotonic);
            assert!(report.weakly_monotonic);
            assert_eq!(report.reversal_count, 0);
            assert_eq!(report.flat_segment_count, 0);
        }
    }
}

#[test]
fn test_curve_shape_characteristics_log_exp_scurve() {
    let log_lut = match FadeLutTable::build(FadeLutConfig::standard(
        257,
        FadeDirection::FadeIn,
        CurveParameterSpec::logarithmic(12.0),
    )) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建对数查表失败: {err}");
            return;
        }
    };
    let exp_lut = match FadeLutTable::build(FadeLutConfig::standard(
        257,
        FadeDirection::FadeIn,
        CurveParameterSpec::exponential(5.0),
    )) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建指数查表失败: {err}");
            return;
        }
    };
    let scurve_lut = match FadeLutTable::build(FadeLutConfig::standard(
        257,
        FadeDirection::FadeIn,
        CurveParameterSpec::s_curve(3.0, 0.5, SCurveFormula::PiecewisePower),
    )) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建S曲线查表失败: {err}");
            return;
        }
    };

    assert!(log_lut.midpoint_value() > 0.65);
    assert!(exp_lut.midpoint_value() < 0.25);
    assert!((scurve_lut.midpoint_value() - 0.5).abs() < 1.0e-12);

    let q1 = match scurve_lut.sample_at(0.25, InterpolationMode::Linear) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "采样失败: {err}");
            return;
        }
    };
    let q3 = match scurve_lut.sample_at(0.75, InterpolationMode::Linear) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "采样失败: {err}");
            return;
        }
    };
    assert!(q1 < 0.25);
    assert!(q3 > 0.75);
    assert!(((q1 + q3) - 1.0).abs() < 1.0e-12);
}

#[test]
fn test_monotonicity_audit_detects_reversal_plateau_and_bad_endpoints() {
    let cfg = FadeLutConfig::standard(17, FadeDirection::FadeIn, CurveParameterSpec::linear());
    let mut bad_samples = Vec::with_capacity(17);
    for idx in 0..17 {
        bad_samples.push((idx as f64) / 16.0);
    }
    bad_samples[0] = -0.0;
    bad_samples[5] = bad_samples[4];
    bad_samples[10] = bad_samples[9] - 0.05;
    bad_samples[16] = 0.999;

    let bad_lut = match FadeLutTable::from_raw_samples(cfg, bad_samples) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构造测试查表失败: {err}");
            return;
        }
    };

    let policy = MonotonicityAuditPolicy::strict_default();
    let report = match audit_lut_monotonicity(&bad_lut, &policy) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "执行单调性审计失败: {err}");
            return;
        }
    };

    assert!(!report.passed);
    assert!(!report.strictly_monotonic);
    assert!(!report.weakly_monotonic);
    assert!(!report.endpoint_zero_exact);
    assert!(!report.endpoint_one_exact);
    assert!(report.reversal_count >= 1);
    assert!(report.flat_segment_count >= 1);

    let mut kinds = BTreeSet::new();
    for item in &report.violations {
        kinds.insert(item.kind);
    }
    assert!(kinds.contains(&AuditViolationKind::NegativeZeroEndpoint));
    assert!(kinds.contains(&AuditViolationKind::EndEndpointMismatch));
    assert!(kinds.contains(&AuditViolationKind::MonotonicityReversal));
    assert!(kinds.contains(&AuditViolationKind::FlatPlateauDetected));
}

#[test]
fn test_equal_power_and_equal_gain_crossfade_complement_audit() {
    let ep_sine_out = match FadeLutTable::build(FadeLutConfig::standard(
        1025,
        FadeDirection::FadeOut,
        CurveParameterSpec::equal_power_sine(),
    )) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建等功率正弦淡出表失败: {err}");
            return;
        }
    };
    let ep_sine_in = match FadeLutTable::build(FadeLutConfig::standard(
        1025,
        FadeDirection::FadeIn,
        CurveParameterSpec::equal_power_sine(),
    )) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建等功率正弦淡入表失败: {err}");
            return;
        }
    };

    let ep_cfg = CrossfadeComplementAuditConfig::equal_power_default();
    let ep_report = match audit_crossfade_complement(&ep_sine_out, &ep_sine_in, &ep_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "等功率审计失败: {err}");
            return;
        }
    };
    assert!(ep_report.passed, "违规: {:?}", ep_report.violations);
    assert!(ep_report.max_power_deviation_db < 1.0e-3);
    assert!((ep_report.midpoint_fade_in_gain - core::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-6);
    assert!(ep_report.midpoint_power_db.abs() < 1.0e-5);
    assert!(ep_report.max_symmetry_error < 1.0e-9);

    let scurve_ep_pair = match CrossfadeLutPair::build(
        CurveParameterSpec::s_curve(2.5, 0.5, SCurveFormula::PiecewisePower),
        1025,
        CrossfadeComplementLaw::EqualPower,
    ) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "构建S曲线等功率配对失败: {err}");
            return;
        }
    };
    let scurve_ep_report = match audit_crossfade_complement(
        &scurve_ep_pair.fade_out,
        &scurve_ep_pair.fade_in,
        &ep_cfg,
    ) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "S曲线等功率审计失败: {err}");
            return;
        }
    };
    assert!(
        scurve_ep_report.passed,
        "S曲线等功率审计未通过: {:?}",
        scurve_ep_report.violations
    );
    assert!(scurve_ep_report.max_power_deviation_db < 0.01);

    let eg_pair = match CrossfadeLutPair::build(
        CurveParameterSpec::cosine(),
        1025,
        CrossfadeComplementLaw::EqualGain,
    ) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "构建余弦等增益配对失败: {err}");
            return;
        }
    };
    let eg_cfg = CrossfadeComplementAuditConfig::equal_gain_default();
    let eg_report = match audit_crossfade_complement(&eg_pair.fade_out, &eg_pair.fade_in, &eg_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "余弦等增益审计失败: {err}");
            return;
        }
    };
    assert!(
        eg_report.passed,
        "余弦等增益未通过: {:?}",
        eg_report.violations
    );
    assert!(eg_report.max_gain_sum_error < 1.0e-6);
    assert!((eg_report.midpoint_fade_in_gain - 0.5).abs() < 1.0e-9);

    let linear_as_ep =
        match audit_crossfade_complement(&eg_pair.fade_out, &eg_pair.fade_in, &ep_cfg) {
            Ok(rep) => rep,
            Err(err) => {
                assert!(false, "交叉审计失败: {err}");
                return;
            }
        };
    assert!(!linear_as_ep.passed);
    assert!(linear_as_ep.max_power_deviation_db > 2.9);
}

#[test]
fn test_interpolation_error_audit_and_table_len_recommendation() {
    let curve = CurveParameterSpec::s_curve(3.5, 0.5, SCurveFormula::NormalizedLogistic);
    let cfg = FadeLutConfig::standard(257, FadeDirection::FadeIn, curve);
    let lut = match FadeLutTable::build(cfg) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建查表失败: {err}");
            return;
        }
    };

    let nearest_rep = match audit_interpolation_error(
        &lut,
        &InterpolationAuditConfig::standard(InterpolationMode::Nearest, 0.05),
    ) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "最近邻插值审计失败: {err}");
            return;
        }
    };
    let linear_rep = match audit_interpolation_error(
        &lut,
        &InterpolationAuditConfig::standard(InterpolationMode::Linear, 1.0e-3),
    ) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "线性插值审计失败: {err}");
            return;
        }
    };
    let cubic_rep = match audit_interpolation_error(
        &lut,
        &InterpolationAuditConfig::standard(InterpolationMode::CubicHermite, 1.0e-4),
    ) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "三次插值审计失败: {err}");
            return;
        }
    };

    assert!(linear_rep.passed);
    assert!(cubic_rep.passed);
    assert!(nearest_rep.max_abs_error > linear_rep.max_abs_error);
    assert!(linear_rep.max_abs_error > cubic_rep.max_abs_error);
    assert!(cubic_rep.sqnr_db > linear_rep.sqnr_db);

    let rec = match recommend_min_table_len(
        CurveParameterSpec::exponential(6.0),
        FadeDirection::FadeIn,
        InterpolationMode::Linear,
        5.0e-5,
        &[65, 129, 257, 513, 1025, 2049],
    ) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "最小表长推荐失败: {err}");
            return;
        }
    };
    assert!(rec.recommended_max_error <= 5.0e-5);
    assert!(rec.recommended_len >= 129);
    assert_eq!(rec.benchmark_by_len.len(), 6);

    let impossible = recommend_min_table_len(
        CurveParameterSpec::exponential(10.0),
        FadeDirection::FadeIn,
        InterpolationMode::Nearest,
        1.0e-6,
        &[33, 65],
    );
    assert!(matches!(
        impossible,
        Err(FadeLutError::NoCandidateSatisfiesBudget { .. })
    ));
}

#[test]
fn test_buffer_apply_and_crossfade_mix_exact_boundaries() {
    let fade_in = match FadeLutTable::build(FadeLutConfig::standard(
        513,
        FadeDirection::FadeIn,
        CurveParameterSpec::cosine(),
    )) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建余弦淡入表失败: {err}");
            return;
        }
    };

    let mut samples = vec![0.8_f64; 129];
    let summary = match fade_in.apply_to_buffer(&mut samples, InterpolationMode::CubicHermite) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "缓冲区应用淡入失败: {err}");
            return;
        }
    };
    assert_eq!(summary.processed_frames, 129);
    assert_eq!(summary.start_gain, 0.0);
    assert_eq!(summary.end_gain, 1.0);
    assert_eq!(samples[0], 0.0);
    assert!((samples[128] - 0.8).abs() < 1.0e-12);

    let pair = match CrossfadeLutPair::build(
        CurveParameterSpec::linear(),
        257,
        CrossfadeComplementLaw::EqualGain,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建线性交叉淡化配对失败: {err}");
            return;
        }
    };
    let out_src = vec![1.0_f64; 65];
    let in_src = vec![1.0_f64; 65];
    let mut dst = vec![0.0_f64; 65];
    let mix_summary = match pair.mix_buffers(&out_src, &in_src, &mut dst, InterpolationMode::Linear)
    {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "交叉淡化混音失败: {err}");
            return;
        }
    };
    assert_eq!(mix_summary.processed_frames, 65);
    for &sample in &dst {
        assert!((sample - 1.0).abs() < 1.0e-12);
    }
}

#[test]
fn test_registry_audit_suite_and_manifest_integrity() {
    let registry = match FadeLutSpecRegistry::with_daw_standard_presets(513) {
        Ok(reg) => reg,
        Err(err) => {
            assert!(false, "创建标准预设注册表失败: {err}");
            return;
        }
    };
    assert_eq!(registry.len(), 9);
    assert_eq!(
        registry.covered_curve_kinds().len(),
        FadeCurveKind::all_kinds().len()
    );

    let policy = MonotonicityAuditPolicy::strict_default();
    let results = match registry.audit_all(&policy, 5.0e-4, 5.0e-5) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "全量预设审计失败: {err}");
            return;
        }
    };
    assert_eq!(results.len(), 9);
    for (name, res) in &results {
        assert!(
            res.overall_passed,
            "预设 {name} 综合审计失败: mono={:?}, lin={:?}, cub={:?}",
            res.monotonicity.violations, res.linear_interp.violations, res.cubic_interp.violations
        );
    }

    let manifest = registry.export_manifest();
    let entry_count = match FadeLutSpecRegistry::verify_manifest(&manifest) {
        Ok(cnt) => cnt,
        Err(err) => {
            assert!(false, "清单校验失败: {err}");
            return;
        }
    };
    assert_eq!(entry_count, 9);

    let tampered = manifest.replacen("linear_fade_in", "linear_fade_xx", 1);
    let tamper_res = FadeLutSpecRegistry::verify_manifest(&tampered);
    assert!(matches!(
        tamper_res,
        Err(FadeLutError::ManifestChecksumMismatch { .. })
    ));
}

#[test]
fn test_error_validation_and_chinese_messages() {
    let bad_len = FadeLutTable::build(FadeLutConfig::standard(
        8,
        FadeDirection::FadeIn,
        CurveParameterSpec::linear(),
    ));
    assert!(matches!(
        bad_len,
        Err(FadeLutError::TableLenOutOfRange { actual: 8, .. })
    ));
    if let Err(err) = bad_len {
        assert!(err.to_string().contains("查表长度"));
    }

    let even_len = FadeLutTable::build(FadeLutConfig::standard(
        256,
        FadeDirection::FadeIn,
        CurveParameterSpec::linear(),
    ));
    assert!(matches!(
        even_len,
        Err(FadeLutError::MidpointAlignmentRequired { actual: 256 })
    ));
    if let Err(err) = even_len {
        assert!(err.to_string().contains("奇数"));
    }

    let bad_curve = evaluate_base_fade_in(&CurveParameterSpec::logarithmic(f64::NAN), 0.5);
    assert!(matches!(
        bad_curve,
        Err(FadeLutError::InvalidCurvature { .. })
    ));

    let bad_phase = evaluate_exact_curve(&CurveParameterSpec::cosine(), FadeDirection::FadeIn, 1.5);
    assert!(matches!(
        bad_phase,
        Err(FadeLutError::PhaseOutOfRange { .. })
    ));

    let mut nan_buf = [0.2, f64::NAN, 0.5];
    let lut = match FadeLutTable::build(FadeLutConfig::standard(
        65,
        FadeDirection::FadeIn,
        CurveParameterSpec::linear(),
    )) {
        Ok(table) => table,
        Err(err) => {
            assert!(false, "构建测试表失败: {err}");
            return;
        }
    };
    let nan_res = lut.apply_to_buffer(&mut nan_buf, InterpolationMode::Linear);
    assert!(matches!(
        nan_res,
        Err(FadeLutError::NonFiniteAudioSample { index: 1 })
    ));
}
