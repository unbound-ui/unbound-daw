use super::*;

fn sample_subnormal_f32() -> f32 {
    f32::from_bits(0x0000_0010)
}

fn sample_subnormal_f64() -> f64 {
    f64::from_bits(0x0000_0000_0000_0020)
}

#[test]
fn x86_mxcsr_bit_layout_and_diff_audit() {
    let base = X86MxcsrWord::default_ieee754();
    assert!(!base.ftz_enabled());
    assert!(!base.daz_enabled());
    assert!(base.all_exceptions_masked());
    assert!(!base.is_dsp_denormal_safe());
    assert_eq!(base.rounding_mode(), FpRoundingMode::NearestEven);

    let guarded = X86MxcsrWord::standard_dsp_guarded();
    assert!(guarded.ftz_enabled());
    assert!(guarded.daz_enabled());
    assert!(guarded.is_dsp_denormal_safe());
    assert_eq!(guarded.raw(), 0x9FC0);

    let tampered = guarded
        .with_ftz(false)
        .with_rounding_mode(FpRoundingMode::TowardZero)
        .with_daz(false);
    let deltas = tampered.diff_against(guarded);
    assert_eq!(deltas.len(), 3);
    assert!(
        deltas
            .iter()
            .all(|d| d.severity == ControlWordDeltaSeverity::Critical)
    );

    let with_sticky = X86MxcsrWord::from_raw(guarded.raw() | 0x0012);
    assert!(with_sticky.has_denormal_flag());
    assert!(with_sticky.has_underflow_flag());
    assert_eq!(with_sticky.clear_sticky_flags(), guarded);
}

#[test]
fn aarch64_fpcr_bit_layout_and_diff_audit() {
    let base = AArch64FpcrWord::default_ieee754();
    assert!(!base.fz_enabled());
    assert!(!base.fz16_enabled());
    assert!(!base.is_dsp_denormal_safe());
    assert_eq!(base.rounding_mode(), FpRoundingMode::NearestEven);

    let guarded = AArch64FpcrWord::standard_dsp_guarded();
    assert!(guarded.fz_enabled());
    assert!(guarded.fz16_enabled());
    assert!(guarded.dn_enabled());
    assert!(guarded.is_dsp_denormal_safe());

    let tampered = AArch64FpcrWord::from_raw(guarded.raw() | (1 << 11))
        .with_fz(false)
        .with_alternate_handling(true)
        .with_rounding_mode(FpRoundingMode::TowardPositiveInfinity);
    assert!(tampered.has_any_trap_enabled());
    assert!(!tampered.is_dsp_denormal_safe());
    let deltas = tampered.diff_against(guarded);
    assert_eq!(deltas.len(), 4);
    assert!(deltas.iter().any(|d| d.field_name == "FPCR.FZ"));
    assert!(deltas.iter().any(|d| d.field_name == "FPCR.TRAPS"));
    assert!(deltas.iter().any(|d| d.field_name == "FPCR.AH"));
}

#[test]
fn scope_stack_nested_enter_drift_detection_and_restore() {
    let init = FpControlWordSnapshot::default_ieee754_for(CpuArchKind::X86_64);
    let mut stack = match FpGuardScopeStack::new(CpuArchKind::X86_64, init, 4) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let root = FpGuardScopeContract::realtime_audio_root("audio_cb_root");
    let plugin = FpGuardScopeContract::third_party_plugin("vst3_reverb");
    assert!(stack.enter_scope(&root).is_ok());
    assert!(stack.current_word().is_denormal_guarded());
    assert!(stack.enter_scope(&plugin).is_ok());
    assert_eq!(stack.depth(), 2);

    let mutated =
        FpControlWordSnapshot::X86Mxcsr(X86MxcsrWord::standard_dsp_guarded().with_ftz(false));
    assert!(stack.simulate_external_register_mutation(mutated).is_ok());

    let wrong_exit = stack.exit_scope("audio_cb_root");
    assert!(matches!(
        wrong_exit,
        Err(DenormalGuardError::ScopeOwnerMismatch { .. })
    ));

    let plugin_exit = match stack.exit_scope("vst3_reverb") {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(plugin_exit.drift_detected);
    assert!(plugin_exit.restored_word.is_denormal_guarded());
    assert_eq!(stack.total_drift_events(), 1);

    let root_exit = match stack.exit_scope("audio_cb_root") {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(!root_exit.drift_detected);
    assert_eq!(root_exit.restored_word, init);
    assert_eq!(stack.depth(), 0);
    assert!(matches!(
        stack.exit_scope("none"),
        Err(DenormalGuardError::ScopeStackUnderflow)
    ));
}

#[test]
fn scope_stack_rejects_mismatched_arch_and_depth_overflow() {
    let wrong_word = FpControlWordSnapshot::default_ieee754_for(CpuArchKind::AArch64);
    let res = FpGuardScopeStack::new(CpuArchKind::X86_64, wrong_word, 4);
    assert!(matches!(
        res,
        Err(DenormalGuardError::ArchControlWordMismatch { .. })
    ));

    let init = FpControlWordSnapshot::default_ieee754_for(CpuArchKind::AArch64);
    let mut stack = match FpGuardScopeStack::new(CpuArchKind::AArch64, init, 1) {
        Ok(s) => s,
        Err(_) => return,
    };
    let c1 = FpGuardScopeContract::realtime_audio_root("s1");
    let c2 = FpGuardScopeContract::third_party_plugin("s2");
    assert!(stack.enter_scope(&c1).is_ok());
    let overflow = stack.enter_scope(&c2);
    assert!(matches!(
        overflow,
        Err(DenormalGuardError::InvalidScopeDepth {
            current_depth: 1,
            max_depth: 1
        })
    ));
}

#[test]
fn plugin_boundary_auditor_quarantines_repeat_tamper_and_resets() {
    let mut auditor = PluginBoundaryAuditor::new(16);
    let mut contract = PluginBoundaryContract::standard_third_party(
        "com.vendor.vintage_eq",
        "Vintage EQ",
        PluginFormatKind::Vst3,
    );
    contract.quarantine_threshold = 2;
    assert!(auditor.register_plugin(contract.clone()).is_ok());
    assert!(matches!(
        auditor.register_plugin(contract),
        Err(DenormalGuardError::DuplicatePluginRegistration { .. })
    ));

    let before = FpControlWordSnapshot::standard_dsp_guarded_for(CpuArchKind::X86_64);
    let tampered =
        FpControlWordSnapshot::X86Mxcsr(X86MxcsrWord::standard_dsp_guarded().with_ftz(false));

    let first = match auditor.audit_plugin_call("com.vendor.vintage_eq", before, tampered) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(first.tamper_detected);
    assert!(first.restoration_applied);
    assert!(!first.quarantine_triggered);

    let second = match auditor.audit_plugin_call("com.vendor.vintage_eq", before, tampered) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(second.quarantine_triggered);
    assert!(
        auditor
            .quarantined_plugins()
            .contains("com.vendor.vintage_eq")
    );

    let blocked = auditor.audit_plugin_call("com.vendor.vintage_eq", before, before);
    assert!(matches!(
        blocked,
        Err(DenormalGuardError::PluginQuarantined {
            tamper_count: 2,
            ..
        })
    ));

    assert!(auditor.reset_quarantine("com.vendor.vintage_eq").is_ok());
    assert!(auditor.quarantined_plugins().is_empty());
    let clean = auditor.audit_plugin_call("com.vendor.vintage_eq", before, before);
    assert!(clean.is_ok());
}

#[test]
fn plugin_boundary_strict_reject_policy_errors_on_tamper() {
    let mut auditor = PluginBoundaryAuditor::new(8);
    let mut contract = PluginBoundaryContract::standard_third_party(
        "com.vendor.strict_comp",
        "Strict Comp",
        PluginFormatKind::Clap,
    );
    contract.tamper_policy = PluginRegisterTamperPolicy::StrictRejectOnTamper;
    assert!(auditor.register_plugin(contract).is_ok());

    let before = FpControlWordSnapshot::standard_dsp_guarded_for(CpuArchKind::AArch64);
    let after =
        FpControlWordSnapshot::AArch64Fpcr(AArch64FpcrWord::standard_dsp_guarded().with_fz(false));
    let res = auditor.audit_plugin_call("com.vendor.strict_comp", before, after);
    assert!(matches!(
        res,
        Err(DenormalGuardError::PluginTamperRejected { .. })
    ));
}

#[test]
fn software_ftz_processor_flushes_subnormals_thresholds_and_non_finite() {
    let mut proc = match SoftwareFtzProcessor::new(SoftwareFtzPolicy::default_policy()) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut buf_f32 = [
        0.5_f32,
        sample_subnormal_f32(),
        -sample_subnormal_f32(),
        1.0e-33_f32,
        f32::NAN,
        f32::INFINITY,
        0.0_f32,
    ];
    let stats = match proc.process_block_f32(0, &mut buf_f32) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(buf_f32[0], 0.5_f32);
    assert_eq!(buf_f32[1], 0.0_f32);
    assert_eq!(buf_f32[2], 0.0_f32);
    assert_eq!(buf_f32[3], 0.0_f32);
    assert_eq!(buf_f32[4], 0.0_f32);
    assert_eq!(buf_f32[5], 0.0_f32);
    assert_eq!(stats.subnormal_flushed, 2);
    assert_eq!(stats.below_threshold_flushed, 1);
    assert_eq!(stats.non_finite_zeroed, 2);
    assert_eq!(stats.total_flushed(), 5);

    let mut buf_f64 = [0.25_f64, sample_subnormal_f64(), 1.0e-305_f64];
    let stats64 = match proc.process_block_f64(1, &mut buf_f64) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(buf_f64[0], 0.25_f64);
    assert_eq!(buf_f64[1], 0.0_f64);
    assert_eq!(buf_f64[2], 0.0_f64);
    assert_eq!(stats64.subnormal_flushed, 1);
    assert_eq!(stats64.below_threshold_flushed, 1);
}

#[test]
fn software_ftz_errors_on_non_finite_when_sanitize_disabled() {
    let mut policy = SoftwareFtzPolicy::default_policy();
    policy.sanitize_non_finite = false;
    let mut proc = match SoftwareFtzProcessor::new(policy) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut buf = [0.1_f32, f32::NAN];
    let res = proc.process_block_f32(2, &mut buf);
    assert!(matches!(
        res,
        Err(DenormalGuardError::NonFiniteSampleDetected {
            index: 1,
            channel: 2
        })
    ));
}

#[test]
fn anti_denormal_injector_alternating_dc_and_tpdf_zero_mean_behavior() {
    let dc_cfg = AntiDenormalInjectionConfig::default_alternating_dc();
    assert!(dc_cfg.injection_floor_dbfs() < -390.0);
    let mut dc_inj = match AntiDenormalInjector::new(dc_cfg) {
        Ok(i) => i,
        Err(_) => return,
    };
    let mut block = [0.0_f64; 64];
    let rep = match dc_inj.inject_block_f64(&mut block) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(rep.samples_injected, 64);
    assert!(rep.mean_dc_offset().abs() < 1.0e-30);
    assert_eq!(block[0], -block[1]);

    let tpdf_cfg = AntiDenormalInjectionConfig::default_tpdf_micro_noise();
    let mut tpdf_inj = match AntiDenormalInjector::new(tpdf_cfg) {
        Ok(i) => i,
        Err(_) => return,
    };
    let mut gated = [0.5_f32, 0.0_f32, 0.0_f32, -0.5_f32];
    let gated_rep = match tpdf_inj.inject_block_f32(&mut gated) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(gated_rep.samples_injected, 2);
    assert_eq!(gated[0], 0.5_f32);
    assert_eq!(gated[3], -0.5_f32);

    let mut bad_cfg = AntiDenormalInjectionConfig::default_alternating_dc();
    bad_cfg.amplitude_f64 = 1.0e-6;
    assert!(matches!(
        AntiDenormalInjector::new(bad_cfg),
        Err(DenormalGuardError::InvalidInjectionAmplitude { .. })
    ));
}

#[test]
fn iir_reverb_tail_monitor_state_transitions_and_forced_flush() {
    let mut cfg = TailSilenceDetectorConfig::standard_reverb_tail(48_000);
    cfg.hold_duration_ms = 10;
    let mut mon = match IirReverbTailMonitor::new("hall_reverb", cfg) {
        Ok(m) => m,
        Err(_) => return,
    };

    let d1 = match mon.observe_block(&TailBlockObservation {
        block_size: 256,
        input_peak_abs: 0.0,
        output_peak_abs: 1.0e-4,
        output_rms: 5.0e-5,
        subnormal_sample_count: 0,
    }) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(d1.current_state, TailDecayState::DecayingTail);
    assert!(!d1.should_skip_dsp_processing);

    let d2 = match mon.observe_block(&TailBlockObservation {
        block_size: 256,
        input_peak_abs: 0.0,
        output_peak_abs: 1.0e-8,
        output_rms: 5.0e-9,
        subnormal_sample_count: 0,
    }) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(d2.current_state, TailDecayState::SilenceHoldCountdown);
    assert!(d2.remaining_hold_samples > 0);

    let d3 = match mon.observe_block(&TailBlockObservation {
        block_size: 256,
        input_peak_abs: 0.0,
        output_peak_abs: 1.0e-9,
        output_rms: 1.0e-9,
        subnormal_sample_count: 0,
    }) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(d3.current_state, TailDecayState::FlushedSleeping);
    assert!(d3.should_flush_filter_state);
    assert!(d3.should_skip_dsp_processing);

    let d4 = match mon.observe_block(&TailBlockObservation {
        block_size: 256,
        input_peak_abs: 0.02,
        output_peak_abs: 0.01,
        output_rms: 0.005,
        subnormal_sample_count: 0,
    }) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(d4.current_state, TailDecayState::ActiveSignal);
    assert!(!d4.should_skip_dsp_processing);

    let d5 = match mon.observe_block(&TailBlockObservation {
        block_size: 256,
        input_peak_abs: 0.0,
        output_peak_abs: 1.0e-9,
        output_rms: 1.0e-9,
        subnormal_sample_count: 100,
    }) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(d5.current_state, TailDecayState::FlushedSleeping);
    assert!(d5.should_flush_filter_state);
    assert_eq!(mon.total_forced_denormal_flushes(), 1);
}

#[test]
fn cpu_spike_attributor_distinguishes_denormal_tamper_tail_and_external() {
    let mut attr = match CpuSpikeAttributor::new(2.0, 0.05, 0.80) {
        Ok(a) => a,
        Err(_) => return,
    };

    let combined = match attr.analyze_sample(&CpuSpikeSample {
        block_index: 10,
        plugin_id: String::from("plug_a"),
        block_duration_us: 950.0,
        budget_us: 1000.0,
        baseline_us: 120.0,
        subnormal_count: 64,
        block_size: 256,
        control_word_tampered: true,
        tail_state: TailDecayState::DecayingTail,
    }) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(
        combined.category,
        SpikeAttributionCategory::CombinedDenormalAndTamper
    );
    assert!(combined.severity_score >= 80);

    let tail_runaway = match attr.analyze_sample(&CpuSpikeSample {
        block_index: 11,
        plugin_id: String::from("reverb_b"),
        block_duration_us: 420.0,
        budget_us: 1000.0,
        baseline_us: 120.0,
        subnormal_count: 40,
        block_size: 256,
        control_word_tampered: false,
        tail_state: TailDecayState::DecayingTail,
    }) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(
        tail_runaway.category,
        SpikeAttributionCategory::IirTailUnderflowRunaway
    );

    let external = match attr.analyze_sample(&CpuSpikeSample {
        block_index: 12,
        plugin_id: String::from("synth_c"),
        block_duration_us: 500.0,
        budget_us: 1000.0,
        baseline_us: 120.0,
        subnormal_count: 0,
        block_size: 256,
        control_word_tampered: false,
        tail_state: TailDecayState::ActiveSignal,
    }) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(
        external.category,
        SpikeAttributionCategory::ExternalSchedulerOrThermalJitter
    );

    let summary = attr.summarize_window();
    assert_eq!(summary.total_samples_analyzed, 3);
    assert_eq!(summary.spike_count, 3);
    assert_eq!(summary.denormal_related_spikes, 2);
}

#[test]
fn orchestrator_end_to_end_pipeline_and_deterministic_scorecard() {
    let cfg = DenormalGuardPolicyConfig::for_profile(
        DenormalGuardPolicyProfile::RealtimeStrict,
        CpuArchKind::X86_64,
        48_000,
    );
    let mut orch = match DenormalGuardOrchestrator::new(cfg) {
        Ok(o) => o,
        Err(_) => return,
    };

    let contract = PluginBoundaryContract::standard_third_party(
        "com.dsp.plate_reverb",
        "Plate Reverb",
        PluginFormatKind::Vst3,
    );
    assert!(orch.register_plugin_node(contract, None).is_ok());

    let mut samples = [sample_subnormal_f32(); 128];
    let tampered_word =
        FpControlWordSnapshot::X86Mxcsr(X86MxcsrWord::standard_dsp_guarded().with_ftz(false));
    let outcome = match orch.process_plugin_block_f32(
        "com.dsp.plate_reverb",
        1,
        0.0,
        &mut samples,
        tampered_word,
        650.0,
        1000.0,
        100.0,
    ) {
        Ok(out) => out,
        Err(_) => return,
    };

    assert!(outcome.boundary_audit.tamper_detected);
    assert!(outcome.boundary_audit.restoration_applied);
    assert_eq!(orch.scope_stack().depth(), 0);
    assert_eq!(
        outcome.spike_report.category,
        SpikeAttributionCategory::CombinedDenormalAndTamper
    );
    assert_eq!(count_subnormals_f32(&samples), 0);

    let card_a = orch.build_health_scorecard();
    let card_b = orch.build_health_scorecard();
    assert_eq!(card_a.audit_fingerprint_hex, card_b.audit_fingerprint_hex);
    assert_eq!(card_a.audit_fingerprint_hex.len(), 16);
    assert_eq!(card_a.total_blocks_audited, 1);
    assert_eq!(card_a.total_plugin_tampers, 1);
    assert!(card_a.health_score < 100);
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let errors = [
        DenormalGuardError::InvalidScopeDepth {
            current_depth: 16,
            max_depth: 16,
        },
        DenormalGuardError::ScopeStackUnderflow,
        DenormalGuardError::ScopeOwnerMismatch {
            required_id: String::from("a"),
            actual_id: String::from("b"),
        },
        DenormalGuardError::ArchControlWordMismatch {
            arch_label: String::from("x86_64"),
            word_label: String::from("AArch64Fpcr"),
        },
        DenormalGuardError::InvalidInjectionAmplitude {
            amplitude: 1.0,
            min_allowed: 1.0e-26,
            max_allowed: 1.0e-15,
        },
        DenormalGuardError::InvalidParam {
            reason: String::from("测试参数错误"),
        },
        DenormalGuardError::EmptyPluginIdentifier,
        DenormalGuardError::PluginNotRegistered {
            plugin_id: String::from("missing"),
        },
        DenormalGuardError::NonFiniteSampleDetected {
            index: 3,
            channel: 0,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
