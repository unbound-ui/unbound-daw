use super::{
    VcaGroupSpec, VcaGroupSpecError, VcaMasterAutomationPoint, VcaMemberChannel, VcaMutePriority,
    VcaMuteReason, VcaNestingGraph, VcaTrimMode, evaluate_nested_vca_graph, evaluate_vca_group,
    preview_coalesce_vca_trim, sample_master_automation_at, validate_group_spec,
    validate_nesting_graph, verify_relative_offset_invariance,
};
use std::collections::BTreeMap;

fn make_member(
    id: &str,
    base_gain_db: f64,
    trim_offset_db: f64,
    muted: bool,
    soloed: bool,
    bypass: bool,
) -> VcaMemberChannel {
    VcaMemberChannel {
        member_id: String::from(id),
        base_gain_db,
        trim_offset_db,
        member_muted: muted,
        member_soloed: soloed,
        bypass_vca_link: bypass,
    }
}

fn make_drum_group() -> VcaGroupSpec {
    let mut members = BTreeMap::new();
    members.insert(
        String::from("kick"),
        make_member("kick", -6.0, 1.5, false, false, false),
    );
    members.insert(
        String::from("snare"),
        make_member("snare", -4.5, -0.5, false, true, false),
    );
    members.insert(
        String::from("oh"),
        make_member("oh", -10.0, 0.0, false, false, true),
    );
    VcaGroupSpec {
        group_id: String::from("vca_drums"),
        display_name: String::from("鼓组 VCA"),
        master_gain_db: 0.0,
        master_muted: false,
        trim_mode: VcaTrimMode::RelativeOffsetLock,
        mute_priority: VcaMutePriority::SoloOverridesGroupMute,
        max_offset_drift_db: 0.01,
        members,
        nested_parent_id: None,
    }
}

#[test]
fn validate_accepts_well_formed_group() {
    let spec = make_drum_group();
    assert!(validate_group_spec(&spec).is_ok());
}

#[test]
fn validate_rejects_empty_and_invalid_fields() {
    let mut empty = make_drum_group();
    empty.members.clear();
    assert_eq!(
        validate_group_spec(&empty),
        Err(VcaGroupSpecError::EmptyGroup)
    );

    let mut bad_id = make_drum_group();
    bad_id.group_id = String::from("bad id");
    assert_eq!(
        validate_group_spec(&bad_id),
        Err(VcaGroupSpecError::InvalidGroupId)
    );

    let mut mismatch = make_drum_group();
    mismatch.members.insert(
        String::from("wrong_key"),
        make_member("actual_id", -3.0, 0.0, false, false, false),
    );
    assert!(matches!(
        validate_group_spec(&mismatch),
        Err(VcaGroupSpecError::MemberKeyMismatch { .. })
    ));

    let mut nan_gain = make_drum_group();
    nan_gain.master_gain_db = f64::NAN;
    assert_eq!(
        validate_group_spec(&nan_gain),
        Err(VcaGroupSpecError::NonFiniteDb {
            field: "master_gain_db"
        })
    );

    let mut out_of_range = make_drum_group();
    out_of_range.master_gain_db = 30.0;
    assert!(matches!(
        validate_group_spec(&out_of_range),
        Err(VcaGroupSpecError::GainOutOfRange { .. })
    ));
}

#[test]
fn evaluate_preserves_relative_offset_and_bypass() -> Result<(), VcaGroupSpecError> {
    let spec = make_drum_group();
    let before = evaluate_vca_group(&spec, 0.0)?;
    let after = evaluate_vca_group(&spec, -3.5)?;
    verify_relative_offset_invariance(&before, &after, 0.001)?;

    let kick_after = after.resolved_members.get("kick");
    assert!(kick_after.is_some());
    if let Some(kick) = kick_after {
        assert!((kick.effective_gain_db - (-8.0)).abs() < 1e-6);
        assert!(kick.link_applied);
        assert!(!kick.clamped_to_rail);
    }

    let oh_after = after.resolved_members.get("oh");
    assert!(oh_after.is_some());
    if let Some(oh) = oh_after {
        assert!((oh.effective_gain_db - (-10.0)).abs() < 1e-6);
        assert!(!oh.link_applied);
    }
    Ok(())
}

#[test]
fn evaluate_mute_priorities_follow_spec() -> Result<(), VcaGroupSpecError> {
    let mut spec = make_drum_group();
    spec.master_muted = true;
    spec.mute_priority = VcaMutePriority::SoloOverridesGroupMute;
    let solo_wins = evaluate_vca_group(&spec, 0.0)?;
    if let Some(kick) = solo_wins.resolved_members.get("kick") {
        assert!(kick.effective_muted);
        assert_eq!(kick.mute_reason, VcaMuteReason::GroupMuted);
    }
    if let Some(snare) = solo_wins.resolved_members.get("snare") {
        assert!(!snare.effective_muted);
        assert_eq!(snare.mute_reason, VcaMuteReason::SoloProtected);
    }
    if let Some(oh) = solo_wins.resolved_members.get("oh") {
        assert!(!oh.effective_muted);
        assert_eq!(oh.mute_reason, VcaMuteReason::BypassedGroupMute);
    }

    spec.mute_priority = VcaMutePriority::GroupMuteOverridesMemberSolo;
    let group_wins = evaluate_vca_group(&spec, 0.0)?;
    if let Some(snare) = group_wins.resolved_members.get("snare") {
        assert!(snare.effective_muted);
        assert_eq!(snare.mute_reason, VcaMuteReason::GroupMuted);
    }

    spec.mute_priority = VcaMutePriority::MemberMuteOnly;
    let member_only = evaluate_vca_group(&spec, 0.0)?;
    if let Some(kick) = member_only.resolved_members.get("kick") {
        assert!(!kick.effective_muted);
        assert_eq!(kick.mute_reason, VcaMuteReason::Audible);
    }
    Ok(())
}

#[test]
fn nesting_graph_propagates_gain_and_mute_and_detects_cycles() -> Result<(), VcaGroupSpecError> {
    let mut parent = make_drum_group();
    parent.group_id = String::from("vca_band");
    parent.master_gain_db = -2.0;
    parent.master_muted = true;
    parent.mute_priority = VcaMutePriority::GroupMuteOverridesMemberSolo;

    let mut child = make_drum_group();
    child.group_id = String::from("vca_drums");
    child.master_gain_db = -3.0;
    child.nested_parent_id = Some(String::from("vca_band"));
    child.mute_priority = VcaMutePriority::GroupMuteOverridesMemberSolo;

    let mut graph = VcaNestingGraph::default();
    graph.groups.insert(parent.group_id.clone(), parent);
    graph.groups.insert(child.group_id.clone(), child);

    let depths = validate_nesting_graph(&graph, 3)?;
    assert_eq!(depths.get("vca_band"), Some(&0));
    assert_eq!(depths.get("vca_drums"), Some(&1));

    let reports = evaluate_nested_vca_graph(&graph, 3)?;
    if let Some(drums) = reports.get("vca_drums") {
        assert!((drums.effective_master_gain_db - (-5.0)).abs() < 1e-6);
        assert!(drums.effective_master_muted);
        if let Some(kick) = drums.resolved_members.get("kick") {
            assert!((kick.effective_gain_db - (-9.5)).abs() < 1e-6);
            assert_eq!(kick.mute_reason, VcaMuteReason::ParentGroupMuted);
        }
    }

    if let Some(band) = graph.groups.get_mut("vca_band") {
        band.nested_parent_id = Some(String::from("vca_drums"));
    }
    assert!(matches!(
        validate_nesting_graph(&graph, 3),
        Err(VcaGroupSpecError::CycleDetected { .. })
    ));
    Ok(())
}

#[test]
fn coalesce_preview_bakes_master_and_clears_offsets() -> Result<(), VcaGroupSpecError> {
    let mut spec = make_drum_group();
    spec.master_gain_db = 2.0;
    let preview = preview_coalesce_vca_trim(&spec)?;
    assert!((preview.committed_master_gain_db - 0.0).abs() < 1e-6);
    assert_eq!(preview.updated_member_bases_db.get("kick"), Some(&-2.5));
    assert_eq!(preview.updated_member_bases_db.get("snare"), Some(&-3.0));
    assert_eq!(preview.updated_member_bases_db.get("oh"), Some(&-10.0));
    assert!(preview.cleared_trim_offsets.contains("kick"));
    assert!(preview.cleared_trim_offsets.contains("snare"));
    assert!(!preview.cleared_trim_offsets.contains("oh"));
    Ok(())
}

#[test]
fn automation_sampling_interpolates_gain_and_steps_mute() -> Result<(), VcaGroupSpecError> {
    let points = vec![
        VcaMasterAutomationPoint {
            sample_frame: 0,
            master_gain_db: 0.0,
            master_muted: false,
        },
        VcaMasterAutomationPoint {
            sample_frame: 1000,
            master_gain_db: -6.0,
            master_muted: true,
        },
    ];
    let (mid_gain, mid_mute) = sample_master_automation_at(&points, 500)?;
    assert!((mid_gain - (-3.0)).abs() < 1e-6);
    assert!(!mid_mute);

    let (end_gain, end_mute) = sample_master_automation_at(&points, 1500)?;
    assert!((end_gain - (-6.0)).abs() < 1e-6);
    assert!(end_mute);

    assert_eq!(
        sample_master_automation_at(&[], 0),
        Err(VcaGroupSpecError::EmptyAutomationLane)
    );
    Ok(())
}

#[test]
fn error_display_is_simplified_chinese() {
    let err = VcaGroupSpecError::EmptyGroup;
    assert!(err.to_string().contains("编组"));
    let err2 = VcaGroupSpecError::CycleDetected {
        group_id: String::from("g1"),
    };
    assert!(err2.to_string().contains("循环依赖"));
}
