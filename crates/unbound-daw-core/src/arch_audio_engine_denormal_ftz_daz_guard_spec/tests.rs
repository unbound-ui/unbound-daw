use super::{
    AntiDenormalConfig, AntiDenormalInjector, AntiDenormalStrategy, BusSanitizerConfig,
    CpuArchitecture, DenormalGuardError, DenormalGuardRegistry, DenormalGuardRuntime,
    DenormalGuardSpec, DiagnosticSeverity, FtzDazMode, FtzDazScopePolicy, FtzDazScopeStack,
    HardwareFpControlWord, IsolationPolicy, OutputBusSanitizer, PluginFaultIsolator,
    PluginHealthState, RoundingMode, SampleAnomalyKind, SanitizationAction, dbfs_to_linear,
    is_f32_subnormal_value, is_f64_subnormal_value, linear_to_dbfs,
};

#[test]
fn ftz_daz_scope_lifo_and_register_restore_on_x86_and_aarch64() {
    for arch in [CpuArchitecture::X86_64, CpuArchitecture::Aarch64] {
        let mut stack = FtzDazScopeStack::new(arch);
        assert!(!stack.is_ftz_effective());
        assert!(!stack.is_daz_effective());
        assert_eq!(stack.active_depth(), 0);

        let outer_policy = FtzDazScopePolicy::default();
        let Ok(outer_token) = stack.enter_scope(&outer_policy) else {
            assert!(false, "进入外层 FTZ/DAZ 作用域失败");
            return;
        };
        assert!(stack.is_ftz_effective());
        assert!(stack.is_daz_effective());
        assert!(!outer_token.software_fallback_active);
        assert_eq!(stack.active_depth(), 1);

        let inner_policy = FtzDazScopePolicy {
            mode: FtzDazMode::FlushToZeroOnly,
            ..FtzDazScopePolicy::default()
        };
        let Ok(inner_token) = stack.enter_scope(&inner_policy) else {
            assert!(false, "进入内层 FTZ 作用域失败");
            return;
        };
        assert!(stack.is_ftz_effective());
        assert!(!stack.is_daz_effective());
        assert_eq!(stack.active_depth(), 2);

        let wrong_order = stack.exit_scope(outer_token, true);
        assert!(matches!(
            wrong_order,
            Err(DenormalGuardError::ScopeMismatchOnRestore { .. })
        ));

        let Ok(inner_restore) = stack.exit_scope(inner_token, true) else {
            assert!(false, "退出内层作用域失败");
            return;
        };
        assert!(!inner_restore.register_clobber_detected);
        assert!(stack.is_ftz_effective());
        assert!(stack.is_daz_effective());

        let Ok(outer_restore) = stack.exit_scope(outer_token, true) else {
            assert!(false, "退出外层作用域失败");
            return;
        };
        assert!(!outer_restore.register_clobber_detected);
        assert!(!stack.is_ftz_effective());
        assert!(!stack.is_daz_effective());
        assert_eq!(stack.active_depth(), 0);
        assert_eq!(stack.total_scopes_entered(), 2);
    }
}

#[test]
fn ftz_daz_scope_detects_plugin_register_clobber_and_wasm_fallback() {
    let mut stack = FtzDazScopeStack::new(CpuArchitecture::X86_64);
    let policy = FtzDazScopePolicy::default();
    let Ok(token) = stack.enter_scope(&policy) else {
        assert!(false, "进入作用域失败");
        return;
    };

    let clobbered = HardwareFpControlWord {
        arch: CpuArchitecture::X86_64,
        ftz_enabled: false,
        daz_enabled: false,
        rounding_mode: RoundingMode::TowardZero,
        exception_mask_bits: 0x1F80,
        raw_register_image: 0x1F80,
    };
    stack.simulate_plugin_register_clobber(clobbered);

    let Ok(restore) = stack.exit_scope(token, true) else {
        assert!(false, "恢复作用域失败");
        return;
    };
    assert!(restore.register_clobber_detected);
    assert_eq!(stack.clobber_count(), 1);
    assert!(!stack.is_ftz_effective());

    let mut wasm_stack = FtzDazScopeStack::new(CpuArchitecture::Wasm32);
    let Ok(wasm_token) = wasm_stack.enter_scope(&policy) else {
        assert!(false, "进入 Wasm32 作用域失败");
        return;
    };
    assert!(wasm_token.software_fallback_active);
    assert!(!wasm_stack.is_ftz_effective());
    let Ok(wasm_restore) = wasm_stack.exit_scope(wasm_token, true) else {
        assert!(false, "退出 Wasm32 作用域失败");
        return;
    };
    assert!(wasm_restore.software_fallback_was_active);
}

#[test]
fn ftz_daz_scope_enforces_nesting_depth_and_empty_exit_error() {
    let mut stack = FtzDazScopeStack::new(CpuArchitecture::X86_64);
    let policy = FtzDazScopePolicy {
        max_nesting_depth: 2,
        ..FtzDazScopePolicy::default()
    };
    let Ok(t1) = stack.enter_scope(&policy) else {
        assert!(false, "第 1 层进入失败");
        return;
    };
    let Ok(t2) = stack.enter_scope(&policy) else {
        assert!(false, "第 2 层进入失败");
        return;
    };
    let overflow = stack.enter_scope(&policy);
    assert!(matches!(
        overflow,
        Err(DenormalGuardError::NestedGuardDepthExceeded { max_depth: 2 })
    ));

    assert!(stack.exit_scope(t2, true).is_ok());
    assert!(stack.exit_scope(t1, true).is_ok());
    let underflow = stack.exit_scope(t1, true);
    assert!(matches!(
        underflow,
        Err(DenormalGuardError::EmptyScopeStack)
    ));
}

#[test]
fn anti_denormal_alternating_nyquist_dc_is_zero_mean_and_below_minus_490_dbfs() {
    let cfg = AntiDenormalConfig::default();
    assert!(cfg.peak_noise_floor_dbfs() <= -299.0);
    let Ok(mut injector) = AntiDenormalInjector::new(cfg) else {
        assert!(false, "构造偏置注入器失败");
        return;
    };

    let mut block = vec![0.0_f64; 256];
    let report = injector.inject_f64_block(&mut block);
    assert_eq!(report.samples_visited, 256);
    assert_eq!(report.samples_modified, 256);
    assert!(report.cumulative_dc_bias.abs() < 1.0e-36);
    assert!((report.max_abs_bias_applied - 1.0e-25).abs() < 1.0e-36);
    assert!((block[0] - 1.0e-25).abs() < 1.0e-36);
    assert!((block[1] + 1.0e-25).abs() < 1.0e-36);
}

#[test]
fn anti_denormal_adaptive_and_triangular_strategies_behave_deterministically() {
    let adaptive_cfg = AntiDenormalConfig {
        strategy: AntiDenormalStrategy::AdaptiveSilentChannelOnly,
        amplitude: 1.0e-25,
        subnormal_guard_threshold: 1.0e-20,
        ..AntiDenormalConfig::default()
    };
    let Ok(mut adaptive) = AntiDenormalInjector::new(adaptive_cfg) else {
        assert!(false, "构造自适应注入器失败");
        return;
    };

    let mut samples = vec![0.5_f64, 0.0, -0.25, 1.0e-24];
    let report = adaptive.inject_f64_block(&mut samples);
    assert_eq!(report.samples_modified, 2);
    assert_eq!(samples[0], 0.5);
    assert_eq!(samples[2], -0.25);
    assert!(samples[1].abs() > 0.0);

    let dither_cfg = AntiDenormalConfig {
        strategy: AntiDenormalStrategy::TriangularDitherMicroNoise,
        amplitude: 1.0e-25,
        seed: 0x1234_5678_9ABC_DEF0,
        ..AntiDenormalConfig::default()
    };
    let Ok(mut inj_a) = AntiDenormalInjector::new(dither_cfg.clone()) else {
        assert!(false, "构造三角噪声注入器 A 失败");
        return;
    };
    let Ok(mut inj_b) = AntiDenormalInjector::new(dither_cfg) else {
        assert!(false, "构造三角噪声注入器 B 失败");
        return;
    };

    let mut buf_a = vec![0.0_f64; 64];
    let mut buf_b = vec![0.0_f64; 64];
    let rep_a = inj_a.inject_f64_block(&mut buf_a);
    let rep_b = inj_b.inject_f64_block(&mut buf_b);
    assert_eq!(buf_a, buf_b);
    assert!(rep_a.max_abs_bias_applied <= 1.0e-25);
    assert_eq!(rep_a.samples_modified, rep_b.samples_modified);
}

#[test]
fn output_bus_sanitizer_trips_breaker_on_nan_inf_and_recovers_with_ramp() {
    let cfg = BusSanitizerConfig {
        channel_count: 2,
        max_block_size: 16,
        nan_inf_action: SanitizationAction::MuteAllChannelsBlock,
        latch_mute_blocks_after_trip: 1,
        mute_decay_ramp_samples: 4,
        ..BusSanitizerConfig::default()
    };
    let Ok(mut sanitizer) = OutputBusSanitizer::new(cfg) else {
        assert!(false, "构造总线清洗器失败");
        return;
    };

    let mut block1 = vec![
        0.2_f32,
        0.2,
        f32::NAN,
        0.3,
        0.4,
        f32::NEG_INFINITY,
        0.1,
        0.1,
    ];
    let Ok(rep1) = sanitizer.sanitize_interleaved_f32(&mut block1, 4) else {
        assert!(false, "第 1 块清洗失败");
        return;
    };
    assert_eq!(rep1.nan_count, 1);
    assert_eq!(rep1.neg_inf_count, 1);
    assert!(rep1.circuit_breaker_tripped);
    assert_eq!(rep1.first_fault_frame, Some(1));
    assert_eq!(rep1.first_fault_channel, Some(0));
    assert!(block1.iter().all(|&s| s == 0.0));

    let mut block2 = vec![0.5_f32; 8];
    let Ok(rep2) = sanitizer.sanitize_interleaved_f32(&mut block2, 4) else {
        assert!(false, "第 2 块清洗失败");
        return;
    };
    assert!(rep2.latch_mute_active);
    assert!(block2.iter().all(|&s| s == 0.0));

    let mut block3 = vec![1.0_f32; 8];
    let Ok(rep3) = sanitizer.sanitize_interleaved_f32(&mut block3, 4) else {
        assert!(false, "第 3 块恢复清洗失败");
        return;
    };
    assert!(!rep3.latch_mute_active);
    assert!((block3[0] - 0.25).abs() < 1.0e-5);
    assert!((block3[2] - 0.50).abs() < 1.0e-5);
    assert!((block3[4] - 0.75).abs() < 1.0e-5);
    assert!((block3[6] - 1.00).abs() < 1.0e-5);
}

#[test]
fn output_bus_sanitizer_detects_overload_above_24_dbfs_and_flushes_subnormals() {
    let threshold_lin = dbfs_to_linear(24.0);
    assert!((threshold_lin - 15.8489319246).abs() < 1.0e-5);
    assert!((linear_to_dbfs(threshold_lin) - 24.0).abs() < 1.0e-5);

    let cfg = BusSanitizerConfig {
        channel_count: 2,
        max_block_size: 16,
        overload_threshold_dbfs: 24.0,
        soft_clip_ceiling_dbfs: 18.0,
        overload_action: SanitizationAction::ClampToSafetyCeiling,
        flush_subnormals_in_software: true,
        normalize_negative_zero: true,
        ..BusSanitizerConfig::default()
    };
    let Ok(mut sanitizer) = OutputBusSanitizer::new(cfg) else {
        assert!(false, "构造过载限幅清洗器失败");
        return;
    };

    let subnormal_f32 = f32::from_bits(1);
    assert!(is_f32_subnormal_value(subnormal_f32));
    assert!(is_f64_subnormal_value(f64::from_bits(1)));

    let mut ch0 = [20.0_f32, subnormal_f32, -0.0_f32, 0.25_f32];
    let mut ch1 = [-25.0_f32, 0.1_f32, 0.2_f32, 0.3_f32];
    let mut planar: [&mut [f32]; 2] = [&mut ch0, &mut ch1];
    let Ok(report) = sanitizer.sanitize_planar_f32(&mut planar) else {
        assert!(false, "分轨清洗失败");
        return;
    };

    assert_eq!(report.overload_count, 2);
    assert_eq!(report.subnormal_flushed_count, 1);
    assert_eq!(report.neg_zero_normalized_count, 1);
    assert!(!report.circuit_breaker_tripped);
    let ceiling = dbfs_to_linear(18.0) as f32;
    assert!((ch0[0] - ceiling).abs() < 1.0e-3);
    assert!((ch1[0] + ceiling).abs() < 1.0e-3);
    assert_eq!(ch0[1], 0.0);
    assert_eq!(ch0[2].to_bits(), 0.0_f32.to_bits());
}

#[test]
fn plugin_fault_isolator_tracks_strikes_identifies_culprit_and_resets() {
    let policy = IsolationPolicy {
        nan_inf_strikes_to_isolate: 1,
        overload_strikes_to_isolate: 2,
        subnormal_burst_threshold: 4,
        subnormal_strikes_to_degrade: 1,
        register_clobber_strikes_to_isolate: 1,
        auto_recover_clean_blocks: 2,
        bypass_passthrough_on_quarantine: true,
    };
    let Ok(mut isolator) = PluginFaultIsolator::new(policy) else {
        assert!(false, "构造插件隔离器失败");
        return;
    };

    assert!(
        isolator
            .register_plugin("eq_01", "母带均衡", "master", 0)
            .is_ok()
    );
    assert!(
        isolator
            .register_plugin("rev_02", "混响插件", "master", 1)
            .is_ok()
    );
    assert!(matches!(
        isolator.register_plugin("eq_01", "重复", "master", 2),
        Err(DenormalGuardError::DuplicatePluginId { .. })
    ));

    let Ok(mut sanitizer) = OutputBusSanitizer::new(BusSanitizerConfig::default()) else {
        assert!(false, "构造清洗器失败");
        return;
    };

    let mut clean_buf = vec![0.1_f32; 8];
    let Ok(clean_rep) = sanitizer.sanitize_interleaved_f32(&mut clean_buf, 4) else {
        assert!(false, "干净块清洗失败");
        return;
    };

    let mut sub_buf = vec![f32::from_bits(1); 8];
    let Ok(sub_rep) = sanitizer.sanitize_interleaved_f32(&mut sub_buf, 4) else {
        assert!(false, "亚规格化块清洗失败");
        return;
    };

    let Ok(st_deg) = isolator.record_block_outcome("eq_01", 1, &sub_rep, false) else {
        assert!(false, "记录降级失败");
        return;
    };
    assert_eq!(st_deg, PluginHealthState::Degraded);
    assert_eq!(isolator.should_process_plugin("eq_01"), Ok(true));

    assert_eq!(
        isolator.record_block_outcome("eq_01", 2, &clean_rep, false),
        Ok(PluginHealthState::Degraded)
    );
    assert_eq!(
        isolator.record_block_outcome("eq_01", 3, &clean_rep, false),
        Ok(PluginHealthState::Healthy)
    );

    let mut nan_buf = vec![f32::NAN, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let Ok(nan_rep) = sanitizer.sanitize_interleaved_f32(&mut nan_buf, 4) else {
        assert!(false, "NaN 块清洗失败");
        return;
    };
    let Ok(st_iso) = isolator.record_block_outcome("rev_02", 4, &nan_rep, false) else {
        assert!(false, "记录隔离失败");
        return;
    };
    assert_eq!(st_iso, PluginHealthState::HardIsolatedMuted);
    assert_eq!(isolator.should_process_plugin("rev_02"), Ok(false));
    assert_eq!(
        isolator.identify_primary_culprit(),
        Some("rev_02".to_string())
    );
    assert!(isolator.hard_isolated_plugins().contains("rev_02"));

    let grouped = isolator.snapshot_by_bus();
    assert_eq!(grouped.get("master").map(Vec::len), Some(2));

    assert!(isolator.reset_plugin_isolation("rev_02").is_ok());
    assert_eq!(isolator.should_process_plugin("rev_02"), Ok(true));
    assert!(!isolator.hard_isolated_plugins().contains("rev_02"));
}

#[test]
fn runtime_end_to_end_guards_plugin_clobber_nan_and_updates_telemetry() {
    let spec = DenormalGuardSpec::default();
    let Ok(mut runtime) = DenormalGuardRuntime::new(spec) else {
        assert!(false, "构造守护运行时失败");
        return;
    };
    assert!(
        runtime
            .register_plugin("synth_a", "模拟合成器", "mix_bus", 0)
            .is_ok()
    );

    let mut buf1 = vec![0.0_f32; 8];
    let Ok(out1) = runtime.process_plugin_block_f32("synth_a", &mut buf1, 4, |samples, _| {
        for s in samples.iter_mut() {
            *s += 0.25;
        }
    }) else {
        assert!(false, "正常块执行失败");
        return;
    };
    assert!(!out1.skipped_due_to_isolation);
    assert_eq!(out1.plugin_state_after, PluginHealthState::Healthy);
    assert!(out1.bias_report.is_some());

    let mut buf2 = vec![0.1_f32; 8];
    let Ok(out2) = runtime.process_plugin_block_f32("synth_a", &mut buf2, 4, |samples, stack| {
        samples[2] = f32::INFINITY;
        stack.simulate_plugin_register_clobber(HardwareFpControlWord::default_ieee754(
            CpuArchitecture::X86_64,
        ));
    }) else {
        assert!(false, "故障块执行失败");
        return;
    };
    assert!(out2.restore_report.register_clobber_detected);
    assert!(out2.sanitize_report.circuit_breaker_tripped);
    assert_eq!(
        out2.plugin_state_after,
        PluginHealthState::HardIsolatedMuted
    );
    assert!(buf2.iter().all(|&s| s == 0.0));

    let mut buf3 = vec![0.5_f32; 8];
    let mut called_after_isolation = false;
    let Ok(out3) = runtime.process_plugin_block_f32("synth_a", &mut buf3, 4, |_, _| {
        called_after_isolation = true;
    }) else {
        assert!(false, "隔离后块执行失败");
        return;
    };
    assert!(out3.skipped_due_to_isolation);
    assert!(!called_after_isolation);
    assert!(buf3.iter().all(|&s| s == 0.0));

    let tel = runtime.telemetry();
    assert_eq!(tel.blocks_processed, 3);
    assert_eq!(tel.ftz_daz_scopes_entered, 3);
    assert_eq!(tel.register_clobber_detections, 1);
    assert_eq!(tel.pos_inf_samples_sanitized, 1);
    assert_eq!(tel.plugins_hard_isolated_total, 1);
    assert_eq!(
        tel.anomaly_histogram
            .get(&SampleAnomalyKind::PositiveInfinity),
        Some(&1)
    );
    assert_ne!(tel.deterministic_fingerprint_fnv1a64(), 0);
}

#[test]
fn registry_presets_audit_and_chinese_error_validation() {
    let registry = DenormalGuardRegistry::with_builtin_presets();
    let names = registry.list_names();
    assert_eq!(names.len(), 5);

    let Ok(audit_map) = registry.audit_all() else {
        assert!(false, "全量预设审计失败");
        return;
    };
    for report in audit_map.values() {
        assert!(report.compliant);
    }

    let mut weak_spec = DenormalGuardSpec {
        spec_name: "weak_wasm".to_string(),
        target_arch: CpuArchitecture::Wasm32,
        anti_denormal: AntiDenormalConfig {
            strategy: AntiDenormalStrategy::Disabled,
            ..AntiDenormalConfig::default()
        },
        bus_sanitizer: BusSanitizerConfig {
            flush_subnormals_in_software: false,
            nan_inf_action: SanitizationAction::ClampToSafetyCeiling,
            ..BusSanitizerConfig::default()
        },
        ..DenormalGuardSpec::default()
    };
    let Ok(weak_audit) = weak_spec.audit() else {
        assert!(false, "弱规范审计调用失败");
        return;
    };
    assert!(!weak_audit.compliant);
    assert!(
        weak_audit
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Critical)
    );

    weak_spec.bus_sanitizer.sample_rate_hz = 100.0;
    let err = weak_spec.validate();
    assert!(matches!(
        err,
        Err(DenormalGuardError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("采样率无效"));
    }

    let missing = registry.get("nonexistent_preset");
    assert!(matches!(
        missing,
        Err(DenormalGuardError::PresetNotFound { .. })
    ));
    if let Err(e) = missing {
        assert!(e.to_string().contains("未找到指定的防护预设名称"));
    }
}
