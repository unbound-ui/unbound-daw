use std::collections::{BTreeMap, BTreeSet};

use super::{
    AuditionSlot, MAX_PATCH_ENTRIES, MAX_ROLLBACK_SNAPSHOTS, MIX_TWEAK_ROLLBACK_SCHEMA_VERSION,
    ParamAddress, ParamPatchEntry, RollbackHistoryState, TweakPatchDraft, TweakRollbackError,
    canonical_param_key, commit_draft_atomic, compute_param_diff_rows, decode_rollback_state_json,
    encode_rollback_state_json, preview_params_for_slot, rollback_to_snapshot,
    switch_audition_slot, toggle_draft_entry_with_deps,
};

fn make_entry(
    track: &str,
    slot: &str,
    param: &str,
    before: f32,
    after: f32,
    min: f32,
    max: f32,
    finding: Option<&str>,
    group: Option<&str>,
) -> ParamPatchEntry {
    ParamPatchEntry {
        address: ParamAddress {
            track_id: track.to_string(),
            processor_slot: slot.to_string(),
            param_id: param.to_string(),
        },
        before_value: before,
        after_value: after,
        min_value: min,
        max_value: max,
        source_finding_id: finding.map(str::to_string),
        dependency_group: group.map(str::to_string),
    }
}

fn sample_draft() -> TweakPatchDraft {
    let entries = vec![
        make_entry(
            "vocal",
            "eq1",
            "low_cut_hz",
            60.0,
            110.0,
            20.0,
            400.0,
            Some("diag-1"),
            Some("grp-mud"),
        ),
        make_entry(
            "vocal",
            "eq1",
            "low_mid_db",
            0.0,
            -2.5,
            -12.0,
            12.0,
            Some("diag-1"),
            Some("grp-mud"),
        ),
        make_entry(
            "bass",
            "comp1",
            "threshold_db",
            -14.0,
            -18.0,
            -36.0,
            0.0,
            Some("diag-2"),
            None,
        ),
    ];
    let mut selected_indices = BTreeSet::new();
    selected_indices.insert(0);
    selected_indices.insert(1);
    TweakPatchDraft {
        draft_id: "draft-1".to_string(),
        label: "人声去浑浊微调".to_string(),
        entries,
        selected_indices,
        loudness_match_enabled: true,
        loudness_trim_db: -0.5,
        active_slot: AuditionSlot::TweakedB,
    }
}

fn sample_baseline() -> BTreeMap<String, f32> {
    let mut map = BTreeMap::new();
    map.insert("vocal/eq1/low_cut_hz".to_string(), 60.0);
    map.insert("vocal/eq1/low_mid_db".to_string(), 0.0);
    map.insert("bass/comp1/threshold_db".to_string(), -14.0);
    map
}

#[test]
fn canonical_param_key_formats_deterministically() {
    let addr = ParamAddress {
        track_id: "lead".to_string(),
        processor_slot: "eq_main".to_string(),
        param_id: "air_shelf_db".to_string(),
    };
    assert_eq!(canonical_param_key(&addr), "lead/eq_main/air_shelf_db");
}

#[test]
fn toggle_dependency_group_selects_and_deselects_symmetrically() {
    let mut draft = sample_draft();
    draft.selected_indices.clear();

    toggle_draft_entry_with_deps(&mut draft, 0, true);
    assert!(draft.selected_indices.contains(&0));
    assert!(draft.selected_indices.contains(&1));
    assert!(!draft.selected_indices.contains(&2));

    toggle_draft_entry_with_deps(&mut draft, 1, false);
    assert!(draft.selected_indices.is_empty());

    toggle_draft_entry_with_deps(&mut draft, 2, true);
    assert_eq!(draft.selected_indices.len(), 1);
    assert!(draft.selected_indices.contains(&2));

    toggle_draft_entry_with_deps(&mut draft, 99, true);
    assert_eq!(draft.selected_indices.len(), 1);
}

#[test]
fn switch_audition_slot_is_idempotent() {
    let mut draft = sample_draft();
    assert_eq!(
        switch_audition_slot(&mut draft, AuditionSlot::BaselineA),
        AuditionSlot::BaselineA
    );
    assert_eq!(
        switch_audition_slot(&mut draft, AuditionSlot::BaselineA),
        AuditionSlot::BaselineA
    );
    assert_eq!(
        switch_audition_slot(&mut draft, AuditionSlot::TweakedB),
        AuditionSlot::TweakedB
    );
    assert_eq!(AuditionSlot::BaselineA.toggle(), AuditionSlot::TweakedB);
    assert_eq!(AuditionSlot::TweakedB.toggle(), AuditionSlot::BaselineA);
}

#[test]
fn preview_params_respects_active_slot_and_selected_entries() {
    let baseline = sample_baseline();
    let mut draft = sample_draft();

    draft.active_slot = AuditionSlot::BaselineA;
    let preview_a = preview_params_for_slot(&baseline, &draft);
    assert_eq!(preview_a, Ok(baseline.clone()));

    draft.active_slot = AuditionSlot::TweakedB;
    let preview_b = preview_params_for_slot(&baseline, &draft);
    assert!(preview_b.is_ok());
    if let Ok(params_b) = preview_b {
        assert_eq!(params_b.get("vocal/eq1/low_cut_hz").copied(), Some(110.0));
        assert_eq!(params_b.get("vocal/eq1/low_mid_db").copied(), Some(-2.5));
        assert_eq!(
            params_b.get("bass/comp1/threshold_db").copied(),
            Some(-14.0)
        );
    }
}

#[test]
fn compute_param_diff_rows_matches_exact_deltas_and_sources() {
    let baseline = sample_baseline();
    let draft = sample_draft();
    let candidate = match preview_params_for_slot(&baseline, &draft) {
        Ok(c) => c,
        Err(_) => return assert!(false, "预览计算应当成功"),
    };
    let rows = compute_param_diff_rows(&baseline, &candidate, Some(&draft));
    assert_eq!(rows.len(), 2);

    assert_eq!(rows[0].canonical_key, "vocal/eq1/low_cut_hz");
    assert_eq!(rows[0].before_value, 60.0);
    assert_eq!(rows[0].after_value, 110.0);
    assert_eq!(rows[0].delta_value, 50.0);
    assert_eq!(rows[0].source_finding_id.as_deref(), Some("diag-1"));

    assert_eq!(rows[1].canonical_key, "vocal/eq1/low_mid_db");
    assert_eq!(rows[1].before_value, 0.0);
    assert_eq!(rows[1].after_value, -2.5);
    assert_eq!(rows[1].delta_value, -2.5);
    assert_eq!(rows[1].source_finding_id.as_deref(), Some("diag-1"));
}

#[test]
fn commit_draft_atomic_rejects_empty_and_unselected_drafts() {
    let baseline = sample_baseline();
    let mut state = RollbackHistoryState::new(MAX_ROLLBACK_SNAPSHOTS);

    let err_no_draft = commit_draft_atomic(
        &mut state,
        &baseline,
        "snap-1".to_string(),
        "空".to_string(),
        100,
    );
    assert_eq!(err_no_draft, Err(TweakRollbackError::EmptyDraft));

    let mut empty_draft = sample_draft();
    empty_draft.entries.clear();
    empty_draft.selected_indices.clear();
    state.active_draft = Some(empty_draft);
    assert_eq!(
        commit_draft_atomic(
            &mut state,
            &baseline,
            "snap-1".to_string(),
            "空条目".to_string(),
            100
        ),
        Err(TweakRollbackError::EmptyDraft)
    );

    let mut unselected = sample_draft();
    unselected.selected_indices.clear();
    state.active_draft = Some(unselected);
    assert_eq!(
        commit_draft_atomic(
            &mut state,
            &baseline,
            "snap-1".to_string(),
            "未选中".to_string(),
            100
        ),
        Err(TweakRollbackError::NoSelectedEntries)
    );
    assert!(state.snapshots.is_empty());
}

#[test]
fn commit_draft_atomic_rejects_out_of_range_without_mutating_state() {
    let baseline = sample_baseline();
    let mut state = RollbackHistoryState::new(MAX_ROLLBACK_SNAPSHOTS);
    let mut draft = sample_draft();
    draft.entries[1].after_value = 99.0;
    state.active_draft = Some(draft);
    let before_state = state.clone();

    let res = commit_draft_atomic(
        &mut state,
        &baseline,
        "snap-bad".to_string(),
        "越界测试".to_string(),
        200,
    );
    assert_eq!(
        res,
        Err(TweakRollbackError::OutOfRange {
            key: "vocal/eq1/low_mid_db".to_string(),
            value: 99.0,
            min: -12.0,
            max: 12.0,
        })
    );
    assert_eq!(state, before_state);
}

#[test]
fn commit_draft_atomic_rejects_nan_and_inf_without_mutating_state() {
    let baseline = sample_baseline();
    let mut state = RollbackHistoryState::new(MAX_ROLLBACK_SNAPSHOTS);

    let mut draft_nan = sample_draft();
    draft_nan.entries[0].after_value = f32::NAN;
    state.active_draft = Some(draft_nan);
    let before = state.clone();
    assert_eq!(
        commit_draft_atomic(
            &mut state,
            &baseline,
            "snap-nan".to_string(),
            "NaN".to_string(),
            300
        ),
        Err(TweakRollbackError::NonFiniteValue {
            key: "vocal/eq1/low_cut_hz".to_string(),
        })
    );
    assert_eq!(state.snapshots, before.snapshots);
    assert_eq!(state.next_sequence_no, before.next_sequence_no);
    assert_eq!(state.active_slot, before.active_slot);
    assert_eq!(state.loudness_match_enabled, before.loudness_match_enabled);
    assert_eq!(format!("{state:?}"), format!("{before:?}"));

    let mut draft_inf = sample_draft();
    draft_inf.loudness_trim_db = f32::INFINITY;
    state.active_draft = Some(draft_inf);
    let before_inf = state.clone();
    assert_eq!(
        commit_draft_atomic(
            &mut state,
            &baseline,
            "snap-inf".to_string(),
            "Inf".to_string(),
            301
        ),
        Err(TweakRollbackError::NonFiniteValue {
            key: "响度补偿增益".to_string(),
        })
    );
    assert_eq!(state, before_inf);
}

#[test]
fn commit_draft_atomic_rejects_patch_limit_exceeded() {
    let baseline = sample_baseline();
    let mut state = RollbackHistoryState::new(MAX_ROLLBACK_SNAPSHOTS);
    let mut entries = Vec::new();
    for i in 0..=MAX_PATCH_ENTRIES {
        entries.push(make_entry(
            "t",
            "eq",
            &format!("p{i}"),
            0.0,
            1.0,
            -5.0,
            5.0,
            None,
            None,
        ));
    }
    let mut selected = BTreeSet::new();
    selected.insert(0);
    state.active_draft = Some(TweakPatchDraft {
        draft_id: "big".to_string(),
        label: "超限".to_string(),
        entries,
        selected_indices: selected,
        loudness_match_enabled: false,
        loudness_trim_db: 0.0,
        active_slot: AuditionSlot::TweakedB,
    });
    assert_eq!(
        commit_draft_atomic(
            &mut state,
            &baseline,
            "snap-big".to_string(),
            "超限".to_string(),
            400
        ),
        Err(TweakRollbackError::PatchLimitExceeded {
            max: MAX_PATCH_ENTRIES,
            actual: MAX_PATCH_ENTRIES + 1,
        })
    );
}

#[test]
fn fifo_eviction_caps_snapshot_stack_at_max_snapshots() {
    let mut state = RollbackHistoryState::new(MAX_ROLLBACK_SNAPSHOTS);
    let mut current = sample_baseline();

    for i in 0..(MAX_ROLLBACK_SNAPSHOTS + 5) {
        let mut draft = sample_draft();
        draft.entries[0].after_value = 60.0 + i as f32;
        state.active_draft = Some(draft);
        let res = commit_draft_atomic(
            &mut state,
            &current,
            format!("snap-{i}"),
            format!("提交 {i}"),
            1000 + i as u64,
        );
        assert!(res.is_ok());
        if let Ok(next) = res {
            current = next;
        }
    }

    assert_eq!(state.snapshots.len(), MAX_ROLLBACK_SNAPSHOTS);
    assert_eq!(state.snapshots[0].snapshot_id, "snap-5");
    assert_eq!(
        state.snapshots[MAX_ROLLBACK_SNAPSHOTS - 1].snapshot_id,
        format!("snap-{}", MAX_ROLLBACK_SNAPSHOTS + 4)
    );
}

#[test]
fn rollback_restores_params_byte_for_byte_equal() {
    let baseline = sample_baseline();
    let mut state = RollbackHistoryState::new(MAX_ROLLBACK_SNAPSHOTS);
    state.active_draft = Some(sample_draft());

    let pre_commit_json = encode_rollback_state_json(&RollbackHistoryState {
        schema_version: MIX_TWEAK_ROLLBACK_SCHEMA_VERSION,
        next_sequence_no: 1,
        active_slot: AuditionSlot::BaselineA,
        loudness_match_enabled: true,
        max_snapshots: MAX_ROLLBACK_SNAPSHOTS,
        snapshots: Vec::new(),
        active_draft: None,
    });
    assert!(pre_commit_json.is_ok());

    let committed = commit_draft_atomic(
        &mut state,
        &baseline,
        "snap-initial".to_string(),
        "提交微调".to_string(),
        2000,
    );
    assert!(committed.is_ok());
    if let Ok(after) = committed {
        assert_ne!(after, baseline);
    }

    let restored = rollback_to_snapshot(&mut state, "snap-initial");
    assert_eq!(restored, Ok(baseline));
    assert_eq!(state.active_slot, AuditionSlot::BaselineA);
    assert!(state.active_draft.is_none());

    let missing = rollback_to_snapshot(&mut state, "snap-not-exist");
    assert_eq!(
        missing,
        Err(TweakRollbackError::SnapshotNotFound(
            "snap-not-exist".to_string()
        ))
    );
}

#[test]
fn json_round_trip_preserves_unicode_and_escaped_chars() {
    let mut state = RollbackHistoryState::new(16);
    let mut draft = sample_draft();
    draft.label = "人声\"明亮\"\\微调\n第二行".to_string();
    state.active_draft = Some(draft);
    let baseline = sample_baseline();
    let committed = commit_draft_atomic(
        &mut state,
        &baseline,
        "snap-cn".to_string(),
        "中文快照 \"A/B\" \\ 测试".to_string(),
        5000,
    );
    assert!(committed.is_ok());
    state.active_draft = Some(sample_draft());

    let encoded = match encode_rollback_state_json(&state) {
        Ok(s) => s,
        Err(_) => return assert!(false, "编码应当成功"),
    };
    let decoded = match decode_rollback_state_json(&encoded) {
        Ok(s) => s,
        Err(_) => return assert!(false, "解码应当成功"),
    };
    assert_eq!(decoded, state);

    let reencoded = match encode_rollback_state_json(&decoded) {
        Ok(s) => s,
        Err(_) => return assert!(false, "二次编码应当成功"),
    };
    assert_eq!(encoded, reencoded);
}

#[test]
fn decode_rejects_schema_mismatch_and_corrupted_payload() {
    let wrong_version = r#"{"schema_version":9,"next_sequence_no":1,"active_slot":"BaselineA","loudness_match_enabled":true,"max_snapshots":8,"snapshots":[],"active_draft":null}"#;
    assert_eq!(
        decode_rollback_state_json(wrong_version),
        Err(TweakRollbackError::SchemaMismatch {
            expected: MIX_TWEAK_ROLLBACK_SCHEMA_VERSION,
            found: 9,
        })
    );

    let trailing = r#"{"schema_version":1,"next_sequence_no":1,"active_slot":"BaselineA","loudness_match_enabled":true,"max_snapshots":8,"snapshots":[],"active_draft":null} extra"#;
    assert!(matches!(
        decode_rollback_state_json(trailing),
        Err(TweakRollbackError::CodecError(_))
    ));

    let bad_slot = r#"{"schema_version":1,"next_sequence_no":1,"active_slot":"SlotC","loudness_match_enabled":true,"max_snapshots":8,"snapshots":[],"active_draft":null}"#;
    assert!(matches!(
        decode_rollback_state_json(bad_slot),
        Err(TweakRollbackError::CodecError(_))
    ));
}

#[test]
fn repeated_encoding_is_byte_identical_across_100_runs() {
    let mut state = RollbackHistoryState::new(8);
    state.active_draft = Some(sample_draft());
    let first = match encode_rollback_state_json(&state) {
        Ok(s) => s,
        Err(_) => return assert!(false, "首次编码应当成功"),
    };
    for _ in 0..100 {
        let next = match encode_rollback_state_json(&state) {
            Ok(s) => s,
            Err(_) => return assert!(false, "重复编码应当成功"),
        };
        assert_eq!(next, first);
    }
}

#[test]
fn error_and_slot_labels_use_simplified_chinese() {
    let msgs = [
        AuditionSlot::BaselineA.label_zh().to_string(),
        AuditionSlot::TweakedB.label_zh().to_string(),
        TweakRollbackError::EmptyDraft.to_string(),
        TweakRollbackError::NoSelectedEntries.to_string(),
        TweakRollbackError::EmptySnapshotId.to_string(),
        TweakRollbackError::SnapshotNotFound("s1".to_string()).to_string(),
    ];
    for msg in msgs {
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
