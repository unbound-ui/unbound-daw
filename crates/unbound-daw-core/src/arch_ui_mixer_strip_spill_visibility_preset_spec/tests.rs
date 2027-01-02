use std::collections::BTreeSet;

use super::{
    MixerSpillError, SpillPriorityPolicy, SpillReason, SpillZone, StripDescriptor,
    StripFilterCriteria, StripKind, StripStateFlags, StripWidthMode, ViewportBudget,
    VisibilityPreset, VisibilityPresetKind, VisibilityPresetRegistry, diff_spill_plans,
    evaluate_strip_visibility, find_slot, resolve_spill_plan, validate_strips,
    validate_viewport_budget,
};

fn build_sample_strips() -> Vec<StripDescriptor> {
    let mut vca = StripDescriptor::new("vca_drums", "鼓组 VCA", StripKind::VcaMaster);
    vca.order_index = 0;
    vca.preferred_zone = SpillZone::LeftPinned;
    vca.flags = StripStateFlags {
        is_pinned_by_user: true,
        is_selected: false,
        ..StripStateFlags::default()
    };

    let mut kick = StripDescriptor::new("trk_kick", "底鼓 Kick", StripKind::Audio);
    kick.order_index = 1;
    kick.group_id = Some("drums".to_string());
    kick.parent_vca_id = Some("vca_drums".to_string());
    kick.flags = StripStateFlags {
        has_inserts: true,
        is_record_armed: true,
        is_selected: true,
        ..StripStateFlags::default()
    };

    let mut snare = StripDescriptor::new("trk_snare", "军鼓 Snare", StripKind::Audio);
    snare.order_index = 2;
    snare.group_id = Some("drums".to_string());
    snare.parent_vca_id = Some("vca_drums".to_string());
    snare.flags = StripStateFlags {
        is_muted: true,
        has_sends: true,
        ..StripStateFlags::default()
    };

    let mut bass = StripDescriptor::new("trk_bass", "贝斯 Bass", StripKind::Instrument);
    bass.order_index = 3;
    bass.group_id = Some("rhythm".to_string());
    bass.flags = StripStateFlags {
        is_soloed: true,
        has_active_automation: true,
        ..StripStateFlags::default()
    };

    let mut aux = StripDescriptor::new("bus_reverb", "混响返回", StripKind::AuxReturn);
    aux.order_index = 4;
    aux.flags = StripStateFlags {
        has_inserts: true,
        ..StripStateFlags::default()
    };

    let mut master = StripDescriptor::new("out_master", "主输出 Master", StripKind::MasterOut);
    master.order_index = 5;
    master.preferred_zone = SpillZone::RightPinned;

    vec![vca, kick, snare, bass, aux, master]
}

#[test]
fn registry_loads_builtins_and_protects_them() -> Result<(), String> {
    let mut registry = VisibilityPresetRegistry::with_builtins();
    assert_eq!(registry.active_preset_id(), "builtin.all");
    assert!(registry.list().len() >= 6);

    let err = registry.remove("builtin.all");
    assert_eq!(
        err,
        Err(MixerSpillError::BuiltInPresetProtected {
            preset_id: "builtin.all".to_string(),
        })
    );

    let custom = VisibilityPreset {
        id: "user.drums".to_string(),
        name: "鼓组检查".to_string(),
        kind: VisibilityPresetKind::Custom,
        criteria: StripFilterCriteria {
            required_groups: BTreeSet::from(["drums".to_string()]),
            include_pinned_always: false,
            ..StripFilterCriteria::default()
        },
        collapse_empty_groups: true,
        prefer_compact_in_overflow: true,
        built_in: false,
    };
    registry.register(custom).map_err(|e| e.to_string())?;
    registry
        .set_active_preset("user.drums")
        .map_err(|e| e.to_string())?;
    assert_eq!(registry.active_preset_id(), "user.drums");

    let removed = registry.remove("user.drums").map_err(|e| e.to_string())?;
    assert_eq!(removed.name, "鼓组检查");
    assert_eq!(registry.active_preset_id(), "builtin.all");
    Ok(())
}

#[test]
fn validation_rejects_duplicates_and_bad_vca_refs() {
    let s1 = StripDescriptor::new("a", "通道 A", StripKind::Audio);
    let s2 = StripDescriptor::new("a", "通道 B", StripKind::Audio);
    assert_eq!(
        validate_strips(&[s1, s2]),
        Err(MixerSpillError::DuplicateStripId {
            strip_id: "a".to_string(),
        })
    );

    let mut self_vca = StripDescriptor::new("vca1", "自引用 VCA", StripKind::VcaMaster);
    self_vca.parent_vca_id = Some("vca1".to_string());
    assert_eq!(
        validate_strips(&[self_vca]),
        Err(MixerSpillError::SelfVcaReference {
            strip_id: "vca1".to_string(),
        })
    );

    let mut orphan = StripDescriptor::new("trk1", "孤立轨", StripKind::Audio);
    orphan.parent_vca_id = Some("missing_vca".to_string());
    assert_eq!(
        validate_strips(&[orphan]),
        Err(MixerSpillError::InvalidVcaReference {
            strip_id: "trk1".to_string(),
            vca_id: "missing_vca".to_string(),
        })
    );
}

#[test]
fn visibility_evaluation_respects_explicit_and_keyword_filters() {
    let strips = build_sample_strips();
    let criteria = StripFilterCriteria {
        name_keyword: Some("kick".to_string()),
        explicit_hide_ids: BTreeSet::from(["out_master".to_string()]),
        explicit_show_ids: BTreeSet::from(["bus_reverb".to_string()]),
        include_pinned_always: true,
        ..StripFilterCriteria::default()
    };

    assert!(evaluate_strip_visibility(&strips[0], &criteria));
    assert!(evaluate_strip_visibility(&strips[1], &criteria));
    assert!(!evaluate_strip_visibility(&strips[2], &criteria));
    assert!(evaluate_strip_visibility(&strips[4], &criteria));
    assert!(!evaluate_strip_visibility(&strips[5], &criteria));
}

#[test]
fn spill_plan_handles_budget_overflow_and_auto_narrow() -> Result<(), String> {
    let mut strips = Vec::new();
    for idx in 0..8u32 {
        let mut s = StripDescriptor::new(
            format!("trk_{idx}"),
            format!("轨道 {idx}"),
            StripKind::Audio,
        );
        s.order_index = idx;
        s.width_mode = StripWidthMode::Standard;
        strips.push(s);
    }

    let budget = ViewportBudget {
        total_width_px: 360,
        left_pin_max_px: 80,
        right_pin_max_px: 80,
        gap_px: 4,
        min_scrollable_px: 120,
        allow_auto_narrow: true,
    };
    validate_viewport_budget(&budget).map_err(|e| e.to_string())?;

    let preset = VisibilityPreset::preset_all();
    let plan = resolve_spill_plan(
        &strips,
        &preset,
        &budget,
        SpillPriorityPolicy::PreferPinnedThenSelected,
    )
    .map_err(|e| e.to_string())?;

    assert!(plan.auto_narrow_applied);
    assert!(plan.requires_horizontal_scroll);
    assert!(plan.overflow_count > 0);
    let last_slot = find_slot(&plan, "trk_7").map_err(|e| e.to_string())?;
    assert!(last_slot.is_spilled);
    assert_eq!(
        last_slot.spill_reason,
        Some(SpillReason::MainViewportOverflow)
    );
    assert_eq!(last_slot.effective_width_mode, StripWidthMode::Narrow);
    Ok(())
}

#[test]
fn pin_budget_exceeded_spills_to_main_zone() -> Result<(), String> {
    let mut s1 = StripDescriptor::new("pin_1", "固定 1", StripKind::Audio);
    s1.preferred_zone = SpillZone::LeftPinned;
    s1.order_index = 0;
    s1.flags.is_pinned_by_user = true;

    let mut s2 = StripDescriptor::new("pin_2", "固定 2", StripKind::Audio);
    s2.preferred_zone = SpillZone::LeftPinned;
    s2.order_index = 1;

    let budget = ViewportBudget {
        total_width_px: 640,
        left_pin_max_px: 90,
        right_pin_max_px: 90,
        gap_px: 4,
        min_scrollable_px: 300,
        allow_auto_narrow: false,
    };

    let plan = resolve_spill_plan(
        &[s1, s2],
        &VisibilityPreset::preset_all(),
        &budget,
        SpillPriorityPolicy::PreferPinnedThenSelected,
    )
    .map_err(|e| e.to_string())?;

    let first = find_slot(&plan, "pin_1").map_err(|e| e.to_string())?;
    let second = find_slot(&plan, "pin_2").map_err(|e| e.to_string())?;
    assert_eq!(first.zone, SpillZone::LeftPinned);
    assert!(!first.is_spilled);
    assert_eq!(second.zone, SpillZone::MainScrollable);
    assert!(second.is_spilled);
    assert_eq!(
        second.spill_reason,
        Some(SpillReason::LeftPinBudgetExceeded)
    );
    Ok(())
}

#[test]
fn diff_spill_plans_detects_visibility_changes() -> Result<(), String> {
    let strips = build_sample_strips();
    let budget = ViewportBudget::default();

    let all_plan = resolve_spill_plan(
        &strips,
        &VisibilityPreset::preset_all(),
        &budget,
        SpillPriorityPolicy::PreserveOrder,
    )
    .map_err(|e| e.to_string())?;

    let muted_plan = resolve_spill_plan(
        &strips,
        &VisibilityPreset::preset_muted_or_soloed(),
        &budget,
        SpillPriorityPolicy::PreserveOrder,
    )
    .map_err(|e| e.to_string())?;

    let diff = diff_spill_plans(&all_plan, &muted_plan);
    assert!(diff.newly_shown.is_empty());
    assert!(diff.newly_hidden.contains("trk_kick"));
    assert!(!diff.newly_hidden.contains("trk_snare"));
    assert!(!diff.newly_hidden.contains("trk_bass"));
    Ok(())
}

#[test]
fn error_display_messages_are_chinese() {
    let err = MixerSpillError::InvalidViewportBudget {
        detail: "宽度不能为负".to_string(),
    };
    let text = err.to_string();
    assert!(text.contains("视口宽度预算配置无效"));
    assert!(text.contains("宽度不能为负"));

    let missing = MixerSpillError::PresetNotFound {
        preset_id: "x".to_string(),
    };
    assert!(missing.to_string().contains("未找到可见性预设"));
}
