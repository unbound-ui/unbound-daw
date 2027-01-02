use super::*;

fn sample_spec(link_id: u64) -> ParameterModulationLinkSpec {
    ParameterModulationLinkSpec {
        link_id,
        target_plugin_id: 100,
        target_parameter_id: 7,
        label: String::from("主滤波截止频率调制"),
        base_value_normalized: 0.5,
        fusion_mode: ModulationFusionMode::Additive,
        clamp_policy: TargetParameterClampPolicy::Clamp,
        lfo: LfoBaselineConfig::default(),
        sidechain: AudioSidechainConfig::default(),
        smoothing_ms: 0.0,
        bypass: false,
        priority_order: 1,
    }
}

fn make_input(position: u64, left: f64, right: f64) -> ModulationSampleInput {
    ModulationSampleInput {
        sample_rate_hz: 48_000.0,
        tempo_bpm: 120.0,
        sample_position: position,
        left_sample: left,
        right_sample: right,
        transport_retriggered: false,
        base_value_override: None,
    }
}

#[test]
fn validates_spec_and_rejects_invalid_values() -> Result<(), ModulationLinkError> {
    let valid = sample_spec(1);
    valid.validate()?;

    let mut empty_label = sample_spec(2);
    empty_label.label = String::from("   ");
    assert!(matches!(
        empty_label.validate(),
        Err(ModulationLinkError::EmptyName { .. })
    ));

    let mut bad_base = sample_spec(3);
    bad_base.base_value_normalized = 1.2;
    assert!(matches!(
        bad_base.validate(),
        Err(ModulationLinkError::InvalidRange { .. })
    ));

    let mut bad_sync = sample_spec(4);
    bad_sync.lfo.sync_mode = LfoSyncMode::TempoSynced {
        beat_division_numerator: 1,
        beat_division_denominator: 0,
    };
    assert!(matches!(
        bad_sync.validate(),
        Err(ModulationLinkError::InvalidBeatDivision { .. })
    ));

    let mut nan_attack = sample_spec(5);
    nan_attack.sidechain.attack_ms = f64::NAN;
    assert!(matches!(
        nan_attack.validate(),
        Err(ModulationLinkError::NonFiniteValue { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_localized_in_simplified_chinese() {
    let err = ModulationLinkError::InvalidSampleRate {
        sample_rate_hz: 100.0,
    };
    let text = err.to_string();
    assert!(text.contains("采样率"));
    assert!(text.contains("无效"));

    let err_cycle = ModulationLinkError::CycleDetected { link_id: 42 };
    assert!(err_cycle.to_string().contains("循环依赖"));
}

#[test]
fn additive_fusion_combines_lfo_baseline_and_sidechain() -> Result<(), ModulationLinkError> {
    let mut spec = sample_spec(10);
    spec.base_value_normalized = 0.4;
    spec.lfo.waveform = LfoWaveform::Square;
    spec.lfo.polarity = LfoPhasePolarity::UnipolarPositive;
    spec.lfo.strength = 0.2;
    spec.lfo.baseline_offset = 0.1;
    spec.sidechain.threshold_db = -60.0;
    spec.sidechain.attack_ms = 0.1;
    spec.sidechain.direction = 0.3;

    let mut runtime = ParameterModulationRuntime::new(spec)?;
    let frame = runtime.process_sample(&make_input(0, 1.0, 1.0))?;
    assert!(!frame.bypassed);
    assert!(frame.lfo_weighted > 0.29 && frame.lfo_weighted < 0.31);
    assert!(frame.sidechain_envelope > 0.1);
    assert!(frame.output_normalized > 0.7);
    assert!(frame.output_normalized <= 1.0);
    Ok(())
}

#[test]
fn sidechain_duck_and_drive_modes_respond_oppositely() -> Result<(), ModulationLinkError> {
    let mut duck_spec = sample_spec(11);
    duck_spec.fusion_mode = ModulationFusionMode::SidechainDuckLfo;
    duck_spec.lfo.waveform = LfoWaveform::Square;
    duck_spec.lfo.strength = 0.4;
    duck_spec.sidechain.threshold_db = -60.0;
    duck_spec.sidechain.attack_ms = 0.05;

    let mut drive_spec = duck_spec.clone();
    drive_spec.link_id = 12;
    drive_spec.fusion_mode = ModulationFusionMode::SidechainDriveLfo;

    let mut duck_rt = ParameterModulationRuntime::new(duck_spec)?;
    let mut drive_rt = ParameterModulationRuntime::new(drive_spec)?;

    let mut last_duck = 0.0;
    let mut last_drive = 0.0;
    for i in 0..32 {
        let input = make_input(i, 1.0, 1.0);
        last_duck = duck_rt.process_sample(&input)?.output_normalized;
        last_drive = drive_rt.process_sample(&input)?.output_normalized;
    }

    assert!(last_duck < 0.6);
    assert!(last_drive > 0.8);
    Ok(())
}

#[test]
fn clamp_policies_handle_out_of_range_values() -> Result<(), ModulationLinkError> {
    let mut clamp_spec = sample_spec(20);
    clamp_spec.base_value_normalized = 0.9;
    clamp_spec.lfo.waveform = LfoWaveform::Square;
    clamp_spec.lfo.strength = 0.4;
    clamp_spec.sidechain.enabled = false;
    clamp_spec.clamp_policy = TargetParameterClampPolicy::Clamp;

    let mut fold_spec = clamp_spec.clone();
    fold_spec.link_id = 21;
    fold_spec.clamp_policy = TargetParameterClampPolicy::FoldBack;

    let mut hold_spec = clamp_spec.clone();
    hold_spec.link_id = 22;
    hold_spec.clamp_policy = TargetParameterClampPolicy::HoldLastValid;

    let input = make_input(0, 0.0, 0.0);
    let clamp_frame = ParameterModulationRuntime::new(clamp_spec)?.process_sample(&input)?;
    let fold_frame = ParameterModulationRuntime::new(fold_spec)?.process_sample(&input)?;
    let hold_frame = ParameterModulationRuntime::new(hold_spec)?.process_sample(&input)?;

    assert!(clamp_frame.was_clamped);
    assert!((clamp_frame.output_normalized - 1.0).abs() < 1e-9);
    assert!(fold_frame.was_clamped);
    assert!((fold_frame.output_normalized - 0.7).abs() < 1e-9);
    assert!(hold_frame.was_clamped);
    assert!((hold_frame.output_normalized - 0.9).abs() < 1e-9);
    Ok(())
}

#[test]
fn tempo_sync_calculates_exact_hz() -> Result<(), ModulationLinkError> {
    let mut lfo = LfoBaselineConfig::default();
    lfo.sync_mode = LfoSyncMode::TempoSynced {
        beat_division_numerator: 1,
        beat_division_denominator: 4,
    };
    let rate_hz = lfo.effective_rate_hz(120.0)?;
    assert!((rate_hz - 8.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn registry_indexes_and_audits_deterministically() -> Result<(), ModulationLinkError> {
    let mut registry = ParameterModulationRegistry::new();
    let mut spec_a = sample_spec(30);
    spec_a.priority_order = 2;
    let mut spec_b = sample_spec(31);
    spec_b.priority_order = 1;
    spec_b.bypass = true;

    registry.register_link(spec_a.clone())?;
    registry.register_link(spec_b)?;
    assert_eq!(registry.link_count(), 2);

    assert!(matches!(
        registry.register_link(spec_a),
        Err(ModulationLinkError::DuplicateLinkId { link_id: 30 })
    ));

    let mut cycle_spec = sample_spec(32);
    cycle_spec.target_plugin_id = 1;
    cycle_spec.sidechain.source_bus_id = 1;
    assert!(matches!(
        registry.register_link(cycle_spec),
        Err(ModulationLinkError::CycleDetected { link_id: 32 })
    ));

    let ordered = registry.list_links_for_parameter(100, 7);
    assert_eq!(ordered.len(), 2);
    assert_eq!(ordered[0].link_id, 31);
    assert_eq!(ordered[1].link_id, 30);

    let bus_links = registry.list_links_by_source_bus(1);
    assert_eq!(bus_links, vec![30, 31]);

    let mut rt = ParameterModulationRuntime::new(sample_spec(30))?;
    let inputs = [make_input(0, 0.2, 0.2), make_input(1, 0.5, 0.5)];
    let frames = rt.process_block(&inputs)?;
    let report_a = registry.build_audit_report(&frames);
    let report_b = registry.build_audit_report(&frames);

    assert_eq!(report_a.active_link_count, 1);
    assert_eq!(report_a.bypassed_link_count, 1);
    assert_eq!(report_a.evaluated_frame_count, 2);
    assert_eq!(report_a.determinism_checksum, report_b.determinism_checksum);

    let removed = registry.unregister_link(31)?;
    assert_eq!(removed.link_id, 31);
    assert_eq!(registry.link_count(), 1);
    Ok(())
}

#[test]
fn bypass_and_retrigger_preserve_deterministic_state() -> Result<(), ModulationLinkError> {
    let mut spec = sample_spec(40);
    spec.bypass = true;
    let mut rt = ParameterModulationRuntime::new(spec)?;
    let frame = rt.process_sample(&make_input(0, 0.9, -0.9))?;
    assert!(frame.bypassed);
    assert!((frame.output_normalized - 0.5).abs() < 1e-9);

    let mut active_spec = sample_spec(41);
    active_spec.lfo.waveform = LfoWaveform::SawUp;
    active_spec.sidechain.enabled = false;
    let mut rt_a = ParameterModulationRuntime::new(active_spec)?;
    let first = rt_a.process_sample(&make_input(0, 0.0, 0.0))?;
    let _mid = rt_a.process_sample(&make_input(1, 0.0, 0.0))?;
    let mut retrigger_input = make_input(2, 0.0, 0.0);
    retrigger_input.transport_retriggered = true;
    let after_retrigger = rt_a.process_sample(&retrigger_input)?;
    assert!((first.lfo_raw - after_retrigger.lfo_raw).abs() < 1e-9);
    Ok(())
}
