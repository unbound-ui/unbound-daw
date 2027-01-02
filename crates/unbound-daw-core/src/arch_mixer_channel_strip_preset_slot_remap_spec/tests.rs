use std::collections::{BTreeMap, BTreeSet};

use super::*;

fn make_layouts(items: &[ChannelLayout]) -> BTreeSet<ChannelLayout> {
    let mut set = BTreeSet::new();
    for item in items {
        set.insert(*item);
    }
    set
}

fn make_params(items: &[&str]) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for item in items {
        set.insert(String::from(*item));
    }
    set
}

fn make_registry() -> PluginRegistry {
    let mut reg = PluginRegistry::new();
    let eq = PluginDescriptor {
        plugin_id: String::from("unbound.eq.parametric"),
        vendor: String::from("Unbound Audio"),
        supported_layouts: make_layouts(&[
            ChannelLayout::Mono,
            ChannelLayout::Stereo,
            ChannelLayout::Surround51,
        ]),
        latency_samples: 64,
        supports_sidechain: false,
        parameter_ids: make_params(&["low_cut_hz", "mid_gain_db", "high_shelf_db"]),
    };
    let comp = PluginDescriptor {
        plugin_id: String::from("unbound.dyn.compressor"),
        vendor: String::from("Unbound Audio"),
        supported_layouts: make_layouts(&[ChannelLayout::Mono, ChannelLayout::Stereo]),
        latency_samples: 128,
        supports_sidechain: true,
        parameter_ids: make_params(&["threshold_db", "ratio", "attack_ms"]),
    };
    let limiter = PluginDescriptor {
        plugin_id: String::from("unbound.dyn.limiter"),
        vendor: String::from("Unbound Audio"),
        supported_layouts: make_layouts(&[ChannelLayout::Stereo]),
        latency_samples: 256,
        supports_sidechain: false,
        parameter_ids: make_params(&["ceiling_db", "release_ms"]),
    };
    let reverb = PluginDescriptor {
        plugin_id: String::from("unbound.space.reverb"),
        vendor: String::from("Unbound Audio"),
        supported_layouts: make_layouts(&[ChannelLayout::Stereo, ChannelLayout::Surround51]),
        latency_samples: 512,
        supports_sidechain: false,
        parameter_ids: make_params(&["decay_ms", "predelay_ms"]),
    };
    assert!(reg.register(eq).is_ok());
    assert!(reg.register(comp).is_ok());
    assert!(reg.register(limiter).is_ok());
    assert!(reg.register(reverb).is_ok());
    reg
}

fn make_capacities(
    pre: usize,
    post: usize,
    sends: usize,
    sidechain: usize,
) -> BTreeMap<SlotZone, usize> {
    let mut caps = BTreeMap::new();
    caps.insert(SlotZone::InputStage, 1);
    caps.insert(SlotZone::PreFaderInsert, pre);
    caps.insert(SlotZone::FaderStage, 1);
    caps.insert(SlotZone::PostFaderInsert, post);
    caps.insert(SlotZone::SendBus, sends);
    caps.insert(SlotZone::SidechainInput, sidechain);
    caps
}

fn make_base_target(layout: ChannelLayout, pre_cap: usize, post_cap: usize) -> TargetChannelSpec {
    TargetChannelSpec {
        channel_id: String::from("ch-vocal-lead"),
        layout,
        zone_capacities: make_capacities(pre_cap, post_cap, 4, 1),
        allow_spill_pre_to_post: true,
        allow_sidechain: true,
        max_latency_budget_samples: 2048,
        input_gain_centi_db: 0,
        fader_centi_db: -300,
        pan_milli: 0,
        phase_inverted: false,
        existing_slots: Vec::new(),
        automation_bindings: Vec::new(),
    }
}

fn make_vocal_preset() -> ChannelStripPreset {
    let mut eq_params = BTreeMap::new();
    eq_params.insert(String::from("low_cut_hz"), 80);
    eq_params.insert(String::from("high_shelf_db"), 250);

    let mut comp_params = BTreeMap::new();
    comp_params.insert(String::from("threshold_db"), -1800);
    comp_params.insert(String::from("ratio"), 400);

    ChannelStripPreset {
        preset_id: String::from("preset-vocal-modern"),
        name: String::from("现代主唱通道条"),
        schema_version: 1,
        authored_layout: ChannelLayout::Stereo,
        input_gain_centi_db: 150,
        fader_centi_db: -150,
        pan_milli: 120,
        phase_inverted: false,
        slots: vec![
            PresetSlotEntry {
                stable_key: String::from("slot-eq"),
                zone: SlotZone::PreFaderInsert,
                source_index: 0,
                plugin_id: String::from("unbound.eq.parametric"),
                bypassed: false,
                wet_mix_percent: 100,
                tap_point: None,
                sidechain_source_bus: None,
                parameters: eq_params,
                required_layout: ChannelLayout::Stereo,
            },
            PresetSlotEntry {
                stable_key: String::from("slot-comp"),
                zone: SlotZone::PreFaderInsert,
                source_index: 1,
                plugin_id: String::from("unbound.dyn.compressor"),
                bypassed: false,
                wet_mix_percent: 100,
                tap_point: None,
                sidechain_source_bus: Some(String::from("bus-drums")),
                parameters: comp_params,
                required_layout: ChannelLayout::Stereo,
            },
            PresetSlotEntry {
                stable_key: String::from("slot-send-rev"),
                zone: SlotZone::SendBus,
                source_index: 0,
                plugin_id: String::from("unbound.space.reverb"),
                bypassed: false,
                wet_mix_percent: 35,
                tap_point: Some(TapPoint::PostFader),
                sidechain_source_bus: None,
                parameters: BTreeMap::new(),
                required_layout: ChannelLayout::Stereo,
            },
        ],
    }
}

#[test]
fn exact_match_replace_all_and_apply_plan() {
    let reg = make_registry();
    let preset = make_vocal_preset();
    let target = make_base_target(ChannelLayout::Stereo, 4, 2);
    let policy = SlotRemapPolicy::default();

    let snapshot = ChannelStripRemapPlanner::build_rollback_snapshot(&target);
    assert_eq!(snapshot.captured_slot_count, 0);
    assert_eq!(snapshot.captured_latency_samples, 0);

    let plan_res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert_eq!(plan.layout_compatibility, LayoutCompatibility::ExactMatch);
        assert_eq!(plan.final_slots.len(), 3);
        assert_eq!(plan.total_latency_samples, 64 + 128 + 512);
        assert_eq!(plan.latency_delta_samples, 704);
        assert_eq!(plan.input_gain_centi_db, 150);
        assert_eq!(plan.fader_centi_db, -150);
        assert_eq!(plan.pan_milli, 120);
        assert!(plan.diagnostics.is_empty());

        let applied_res = ChannelStripRemapPlanner::apply_plan(&target, &plan, &policy);
        assert!(applied_res.is_ok());
        if let Ok(updated) = applied_res {
            assert_eq!(updated.existing_slots.len(), 3);
            assert_eq!(updated.current_latency_samples(), 704);
            assert_eq!(updated.fader_centi_db, -150);
        }
    }
}

#[test]
fn locked_slot_shift_and_automation_rebind() {
    let reg = make_registry();
    let preset = make_vocal_preset();
    let mut target = make_base_target(ChannelLayout::Stereo, 4, 2);
    target.existing_slots.push(TargetSlotState {
        address: SlotAddress::new(SlotZone::PreFaderInsert, 0),
        stable_key: String::from("locked-meter"),
        plugin_id: String::from("unbound.eq.parametric"),
        locked: true,
        bypassed: false,
        offline_placeholder: false,
        adaptation_matrix: None,
        latency_samples: 64,
        parameters: BTreeMap::new(),
    });
    target.automation_bindings.push(AutomationBinding {
        lane_id: String::from("lane-eq-lowcut"),
        target_stable_key: String::from("slot-eq"),
        parameter_id: String::from("low_cut_hz"),
        source_address: SlotAddress::new(SlotZone::PreFaderInsert, 0),
    });

    let policy = SlotRemapPolicy::default();
    let plan_res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert_eq!(plan.final_slots.len(), 4);
        let eq_slot = plan.final_slots.iter().find(|s| s.stable_key == "slot-eq");
        assert!(eq_slot.is_some());
        if let Some(slot) = eq_slot {
            assert_eq!(slot.address, SlotAddress::new(SlotZone::PreFaderInsert, 1));
        }
        let comp_slot = plan
            .final_slots
            .iter()
            .find(|s| s.stable_key == "slot-comp");
        assert!(comp_slot.is_some());
        if let Some(slot) = comp_slot {
            assert_eq!(slot.address, SlotAddress::new(SlotZone::PreFaderInsert, 2));
        }
        assert_eq!(plan.automation_outcomes.len(), 1);
        assert_eq!(
            plan.automation_outcomes[0].status,
            AutomationRemapStatus::Rebound(SlotAddress::new(SlotZone::PreFaderInsert, 1))
        );
    }
}

#[test]
fn locked_slot_strict_reject_returns_chinese_error() {
    let reg = make_registry();
    let preset = make_vocal_preset();
    let mut target = make_base_target(ChannelLayout::Stereo, 4, 2);
    target.existing_slots.push(TargetSlotState {
        address: SlotAddress::new(SlotZone::PreFaderInsert, 0),
        stable_key: String::from("locked-eq"),
        plugin_id: String::from("unbound.eq.parametric"),
        locked: true,
        bypassed: false,
        offline_placeholder: false,
        adaptation_matrix: None,
        latency_samples: 64,
        parameters: BTreeMap::new(),
    });

    let mut policy = SlotRemapPolicy::default();
    policy.locked_slot = LockedSlotPolicy::StrictReject;

    let res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(matches!(
        res,
        Err(PresetRemapError::LockedSlotConflict { .. })
    ));
    if let Err(err) = res {
        let msg = err.to_string();
        assert!(msg.contains("已锁定槽位冲突"));
    }
}

#[test]
fn pre_fader_overflow_spills_to_post_fader() {
    let reg = make_registry();
    let preset = make_vocal_preset();
    let target = make_base_target(ChannelLayout::Stereo, 1, 2);
    let mut policy = SlotRemapPolicy::default();
    policy.overflow = SlotOverflowPolicy::SpillToPostFader;

    let res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(res.is_ok());
    if let Ok(plan) = res {
        let comp = plan
            .final_slots
            .iter()
            .find(|s| s.stable_key == "slot-comp");
        assert!(comp.is_some());
        if let Some(slot) = comp {
            assert_eq!(slot.address, SlotAddress::new(SlotZone::PostFaderInsert, 0));
        }
        assert!(
            plan.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::SlotSpilledToPostFader)
        );
    }
}

#[test]
fn channel_layout_adaptation_and_bypass_policies() {
    let reg = make_registry();
    let preset = make_vocal_preset();
    let target = make_base_target(ChannelLayout::Surround51, 4, 2);

    let mut adapt_policy = SlotRemapPolicy::default();
    adapt_policy.channel_mismatch = ChannelMismatchPolicy::AutoAdaptMatrix;
    let adapt_res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &adapt_policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(adapt_res.is_ok());
    if let Ok(plan) = adapt_res {
        assert_eq!(
            plan.layout_compatibility,
            LayoutCompatibility::UpmixRequired
        );
        assert!(
            plan.final_slots
                .iter()
                .all(|s| s.adaptation_matrix == Some(LayoutCompatibility::UpmixRequired))
        );
    }

    let mut bypass_policy = SlotRemapPolicy::default();
    bypass_policy.channel_mismatch = ChannelMismatchPolicy::BypassIncompatible;
    let bypass_res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &bypass_policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(bypass_res.is_ok());
    if let Ok(plan) = bypass_res {
        assert!(plan.final_slots.iter().all(|s| s.bypassed));
        assert_eq!(plan.total_latency_samples, 0);
    }

    let mut strict_policy = SlotRemapPolicy::default();
    strict_policy.channel_mismatch = ChannelMismatchPolicy::StrictReject;
    let strict_res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &strict_policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(matches!(
        strict_res,
        Err(PresetRemapError::ChannelLayoutMismatch { .. })
    ));
}

#[test]
fn missing_plugin_placeholder_skip_and_strict() {
    let reg = make_registry();
    let mut preset = make_vocal_preset();
    preset.slots[0].plugin_id = String::from("thirdparty.vintage.tape");
    let target = make_base_target(ChannelLayout::Stereo, 4, 2);

    let placeholder_policy = SlotRemapPolicy::default();
    let res_placeholder = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &placeholder_policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(res_placeholder.is_ok());
    if let Ok(plan) = res_placeholder {
        let eq = plan.final_slots.iter().find(|s| s.stable_key == "slot-eq");
        assert!(eq.is_some());
        if let Some(slot) = eq {
            assert!(slot.offline_placeholder);
            assert_eq!(slot.latency_samples, 0);
            assert_eq!(slot.parameters.get("low_cut_hz").copied(), Some(80));
        }
    }

    let mut skip_policy = SlotRemapPolicy::default();
    skip_policy.missing_plugin = MissingPluginPolicy::SkipMissing;
    let res_skip = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &skip_policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(res_skip.is_ok());
    if let Ok(plan) = res_skip {
        assert_eq!(plan.final_slots.len(), 2);
        assert!(
            plan.operations
                .iter()
                .any(|op| op.action == RemapAction::SkippedMissing)
        );
    }

    let mut strict_policy = SlotRemapPolicy::default();
    strict_policy.missing_plugin = MissingPluginPolicy::StrictReject;
    let res_strict = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &strict_policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(matches!(
        res_strict,
        Err(PresetRemapError::MissingPlugin { .. })
    ));
}

#[test]
fn selective_zones_preserves_fader_and_other_zones() {
    let reg = make_registry();
    let preset = make_vocal_preset();
    let mut target = make_base_target(ChannelLayout::Stereo, 4, 2);
    target.existing_slots.push(TargetSlotState {
        address: SlotAddress::new(SlotZone::SendBus, 0),
        stable_key: String::from("existing-delay-send"),
        plugin_id: String::from("unbound.space.reverb"),
        locked: false,
        bypassed: false,
        offline_placeholder: false,
        adaptation_matrix: None,
        latency_samples: 512,
        parameters: BTreeMap::new(),
    });

    let mut zones = BTreeSet::new();
    zones.insert(SlotZone::PreFaderInsert);
    let policy = SlotRemapPolicy::default();

    let res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &policy,
        &PresetLoadMode::SelectiveZones(zones),
    );
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert_eq!(plan.fader_centi_db, -300);
        assert_eq!(plan.pan_milli, 0);
        assert!(
            plan.final_slots
                .iter()
                .any(|s| s.stable_key == "existing-delay-send")
        );
        assert!(
            !plan
                .final_slots
                .iter()
                .any(|s| s.stable_key == "slot-send-rev")
        );
    }
}

#[test]
fn latency_budget_enforced_and_dry_run_cannot_apply() {
    let reg = make_registry();
    let preset = make_vocal_preset();
    let mut target = make_base_target(ChannelLayout::Stereo, 4, 2);
    target.max_latency_budget_samples = 200;

    let strict_budget_policy = SlotRemapPolicy::default();
    let err_res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &strict_budget_policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(matches!(
        err_res,
        Err(PresetRemapError::LatencyBudgetExceeded { .. })
    ));

    let mut warn_policy = SlotRemapPolicy::default();
    warn_policy.enforce_latency_budget = false;
    let dry_res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &warn_policy,
        &PresetLoadMode::DryRunPreview,
    );
    assert!(dry_res.is_ok());
    if let Ok(plan) = dry_res {
        assert!(plan.is_dry_run);
        assert!(
            plan.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::LatencyBudgetExceededWarning)
        );
        let apply_err = ChannelStripRemapPlanner::apply_plan(&target, &plan, &warn_policy);
        assert!(matches!(
            apply_err,
            Err(PresetRemapError::DryRunPlanCannotApply)
        ));
    }
}

#[test]
fn merge_append_and_unknown_parameter_pruning() {
    let reg = make_registry();
    let mut preset = make_vocal_preset();
    preset.slots[0]
        .parameters
        .insert(String::from("legacy_obsolete_knob"), 42);

    let mut target = make_base_target(ChannelLayout::Stereo, 4, 2);
    target.existing_slots.push(TargetSlotState {
        address: SlotAddress::new(SlotZone::PreFaderInsert, 0),
        stable_key: String::from("existing-limiter"),
        plugin_id: String::from("unbound.dyn.limiter"),
        locked: false,
        bypassed: false,
        offline_placeholder: false,
        adaptation_matrix: None,
        latency_samples: 256,
        parameters: BTreeMap::new(),
    });

    let policy = SlotRemapPolicy::default();
    let res = ChannelStripRemapPlanner::plan_remap(
        &preset,
        &target,
        &reg,
        &policy,
        &PresetLoadMode::MergeAppend,
    );
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert_eq!(plan.final_slots.len(), 4);
        assert_eq!(plan.fader_centi_db, -300);
        assert!(
            plan.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::UnknownParameterDropped)
        );
        let eq = plan.final_slots.iter().find(|s| s.stable_key == "slot-eq");
        assert!(eq.is_some());
        if let Some(slot) = eq {
            assert_eq!(slot.address, SlotAddress::new(SlotZone::PreFaderInsert, 1));
            assert!(!slot.parameters.contains_key("legacy_obsolete_knob"));
        }
    }
}

#[test]
fn validation_errors_and_layout_helpers() {
    assert_eq!(ChannelLayout::Mono.channel_count(), 1);
    assert_eq!(ChannelLayout::Atmos714.channel_count(), 12);
    assert_eq!(
        ChannelLayout::Mono.compatibility_with(ChannelLayout::Stereo),
        LayoutCompatibility::DualMonoSplit
    );
    assert!(
        ChannelLayout::Surround71
            .compatibility_with(ChannelLayout::Stereo)
            .is_lossy()
    );
    assert!(SlotZone::PreFaderInsert.is_insert_zone());
    assert!(!SlotZone::SendBus.is_insert_zone());

    let mut bad_preset = make_vocal_preset();
    bad_preset.schema_version = 99;
    let target = make_base_target(ChannelLayout::Stereo, 4, 2);
    let reg = make_registry();
    let policy = SlotRemapPolicy::default();
    let err = ChannelStripRemapPlanner::plan_remap(
        &bad_preset,
        &target,
        &reg,
        &policy,
        &PresetLoadMode::ReplaceAll,
    );
    assert!(matches!(
        err,
        Err(PresetRemapError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1
        })
    ));

    let empty_zones = PresetLoadMode::SelectiveZones(BTreeSet::new());
    let empty_err = ChannelStripRemapPlanner::plan_remap(
        &make_vocal_preset(),
        &target,
        &reg,
        &policy,
        &empty_zones,
    );
    assert!(matches!(
        empty_err,
        Err(PresetRemapError::EmptySelectiveZones)
    ));
}
