#[path = "../src/mix_tweak_preview_engine/error.rs"]
mod error;
#[path = "../src/mix_tweak_preview_engine/model.rs"]
mod model;
#[path = "../src/mix_tweak_preview_engine/patch.rs"]
mod patch;
#[path = "../src/mix_tweak_preview_engine/persistence.rs"]
mod persistence;
#[path = "../src/mix_tweak_preview_engine/stack.rs"]
mod stack;

use std::collections::{BTreeMap, BTreeSet};

use error::TweakRollbackError;
use model::{
    AuditionSlot, MAX_PATCH_ENTRIES, MAX_ROLLBACK_SNAPSHOTS, MIX_TWEAK_ROLLBACK_SCHEMA_VERSION,
    MIX_TWEAK_ROLLBACK_STORAGE_KEY, MixRollbackSnapshot, ParamAddress, ParamPatchEntry,
    RollbackHistoryState, TweakPatchDraft,
};
use patch::{
    canonical_param_key, compute_param_diff_rows, preview_params_for_slot, switch_audition_slot,
    toggle_draft_entry_with_deps, validate_draft, validate_param_entry,
};
use persistence::{decode_rollback_state_json, encode_rollback_state_json};
use stack::{commit_draft_atomic, rollback_to_snapshot};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn make_entry(
    track_id: &str,
    processor_slot: &str,
    param_id: &str,
    before_value: f32,
    after_value: f32,
    min_value: f32,
    max_value: f32,
    source_finding_id: Option<&str>,
    dependency_group: Option<&str>,
) -> ParamPatchEntry {
    ParamPatchEntry {
        address: ParamAddress {
            track_id: track_id.to_string(),
            processor_slot: processor_slot.to_string(),
            param_id: param_id.to_string(),
        },
        before_value,
        after_value,
        min_value,
        max_value,
        source_finding_id: source_finding_id.map(str::to_string),
        dependency_group: dependency_group.map(str::to_string),
    }
}

fn make_sample_draft() -> TweakPatchDraft {
    let entries = vec![
        make_entry(
            "vocal_lead",
            "eq_main",
            "low_cut_hz",
            60.0,
            110.0,
            20.0,
            300.0,
            Some("finding-mud-01"),
            Some("vocal-cleanup"),
        ),
        make_entry(
            "vocal_lead",
            "eq_main",
            "band_2_gain_db",
            0.0,
            -2.5,
            -12.0,
            12.0,
            Some("finding-mud-01"),
            Some("vocal-cleanup"),
        ),
        make_entry(
            "bass_di",
            "comp_bus",
            "threshold_db",
            -12.0,
            -16.0,
            -40.0,
            0.0,
            Some("finding-dyn-02"),
            Some(""),
        ),
        make_entry(
            "drum_bus",
            "limiter",
            "ceiling_db",
            -0.3,
            -1.0,
            -6.0,
            0.0,
            None,
            None,
        ),
    ];
    TweakPatchDraft {
        draft_id: "draft-aiassist-01".to_string(),
        label: "人声与鼓组自动建议".to_string(),
        entries,
        selected_indices: BTreeSet::new(),
        loudness_match_enabled: true,
        loudness_trim_db: -0.8,
        active_slot: AuditionSlot::BaselineA,
    }
}

fn make_sample_baseline() -> BTreeMap<String, f32> {
    let mut params = BTreeMap::new();
    params.insert("vocal_lead/eq_main/low_cut_hz".to_string(), 60.0);
    params.insert("vocal_lead/eq_main/band_2_gain_db".to_string(), 0.0);
    params.insert("bass_di/comp_bus/threshold_db".to_string(), -12.0);
    params.insert("drum_bus/limiter/ceiling_db".to_string(), -0.3);
    params.insert("master/gain/trim_db".to_string(), 0.0);
    params
}

#[test]
fn rule_suggestion_dependency_groups_and_slot_preview() -> TestResult {
    assert_eq!(MIX_TWEAK_ROLLBACK_STORAGE_KEY, "mix_tweak_rollback_v1");
    assert_eq!(MIX_TWEAK_ROLLBACK_SCHEMA_VERSION, 1);
    assert_eq!(AuditionSlot::BaselineA.toggle(), AuditionSlot::TweakedB);
    assert_eq!(AuditionSlot::TweakedB.toggle(), AuditionSlot::BaselineA);
    assert_eq!(
        AuditionSlot::from_code("BaselineA"),
        Some(AuditionSlot::BaselineA)
    );
    assert_eq!(
        AuditionSlot::from_code("TweakedB"),
        Some(AuditionSlot::TweakedB)
    );
    assert_eq!(AuditionSlot::from_code("UnknownSlot"), None);
    assert!(!AuditionSlot::BaselineA.label_zh().is_empty());
    assert!(!AuditionSlot::TweakedB.label_zh().is_empty());

    let baseline = make_sample_baseline();
    let mut draft = make_sample_draft();

    toggle_draft_entry_with_deps(&mut draft, 0, true);
    assert_eq!(
        draft.selected_indices,
        BTreeSet::from([0usize, 1usize]),
        "selecting one item in a dependency group must select all members"
    );

    toggle_draft_entry_with_deps(&mut draft, 2, true);
    assert_eq!(
        draft.selected_indices,
        BTreeSet::from([0usize, 1usize, 2usize]),
        "empty dependency group must behave independently"
    );

    toggle_draft_entry_with_deps(&mut draft, 99, true);
    assert_eq!(
        draft.selected_indices,
        BTreeSet::from([0usize, 1usize, 2usize])
    );

    let preview_a = preview_params_for_slot(&baseline, &draft)?;
    assert_eq!(preview_a, baseline);

    let next_slot = switch_audition_slot(&mut draft, AuditionSlot::TweakedB);
    assert_eq!(next_slot, AuditionSlot::TweakedB);
    let preview_b = preview_params_for_slot(&baseline, &draft)?;
    assert_eq!(preview_b.get("vocal_lead/eq_main/low_cut_hz"), Some(&110.0));
    assert_eq!(
        preview_b.get("vocal_lead/eq_main/band_2_gain_db"),
        Some(&-2.5)
    );
    assert_eq!(preview_b.get("bass_di/comp_bus/threshold_db"), Some(&-16.0));
    assert_eq!(preview_b.get("drum_bus/limiter/ceiling_db"), Some(&-0.3));
    assert_eq!(preview_b.get("master/gain/trim_db"), Some(&0.0));

    toggle_draft_entry_with_deps(&mut draft, 1, false);
    assert_eq!(draft.selected_indices, BTreeSet::from([2usize]));
    let preview_b_after_deselect = preview_params_for_slot(&baseline, &draft)?;
    assert_eq!(
        preview_b_after_deselect.get("vocal_lead/eq_main/low_cut_hz"),
        Some(&60.0)
    );
    assert_eq!(
        preview_b_after_deselect.get("vocal_lead/eq_main/band_2_gain_db"),
        Some(&0.0)
    );
    assert_eq!(
        preview_b_after_deselect.get("bass_di/comp_bus/threshold_db"),
        Some(&-16.0)
    );

    Ok(())
}

#[test]
fn rule_suggestion_diff_rows_and_source_attribution() -> TestResult {
    let mut baseline = make_sample_baseline();
    let mut draft = make_sample_draft();
    draft.active_slot = AuditionSlot::TweakedB;
    toggle_draft_entry_with_deps(&mut draft, 0, true);
    toggle_draft_entry_with_deps(&mut draft, 3, true);

    let mut candidate = preview_params_for_slot(&baseline, &draft)?;
    candidate.insert("extra_bus/reverb/wet".to_string(), 0.25);
    baseline.insert("legacy_bus/fx/mix".to_string(), 0.5);

    let rows = compute_param_diff_rows(&baseline, &candidate, Some(&draft));
    assert_eq!(rows.len(), 4);

    let keys: Vec<&str> = rows.iter().map(|r| r.canonical_key.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "drum_bus/limiter/ceiling_db",
            "extra_bus/reverb/wet",
            "vocal_lead/eq_main/band_2_gain_db",
            "vocal_lead/eq_main/low_cut_hz",
        ]
    );

    assert_eq!(rows[0].source_finding_id, None);
    assert!((rows[0].delta_value - (-0.7)).abs() < 1e-5);

    assert_eq!(rows[1].before_value, 0.0);
    assert_eq!(rows[1].after_value, 0.25);
    assert_eq!(rows[1].source_finding_id, None);

    assert_eq!(rows[2].source_finding_id.as_deref(), Some("finding-mud-01"));
    assert!((rows[2].delta_value - (-2.5)).abs() < 1e-5);

    assert_eq!(rows[3].source_finding_id.as_deref(), Some("finding-mud-01"));
    assert!((rows[3].delta_value - 50.0).abs() < 1e-5);

    let no_draft_rows = compute_param_diff_rows(&baseline, &candidate, None);
    assert_eq!(no_draft_rows.len(), 4);
    assert!(no_draft_rows.iter().all(|r| r.source_finding_id.is_none()));

    Ok(())
}

#[test]
fn persistence_json_round_trip_and_determinism() -> TestResult {
    let baseline = make_sample_baseline();
    let mut state = RollbackHistoryState::new(8);
    let mut draft = make_sample_draft();
    toggle_draft_entry_with_deps(&mut draft, 0, true);
    state.active_draft = Some(draft);

    let committed = commit_draft_atomic(
        &mut state,
        &baseline,
        "snap-001".to_string(),
        "首次人声建议提交".to_string(),
        1_735_600_000_001,
    )?;

    let mut next_draft = make_sample_draft();
    next_draft.draft_id = "draft-aiassist-02".to_string();
    next_draft.active_slot = AuditionSlot::TweakedB;
    toggle_draft_entry_with_deps(&mut next_draft, 2, true);
    state.active_draft = Some(next_draft);
    state.snapshots.push(MixRollbackSnapshot {
        snapshot_id: "snap-000-manual".to_string(),
        sequence_no: 99,
        label: "人工参考节点".to_string(),
        restored_from_id: Some("snap-001".to_string()),
        captured_params: committed,
        applied_patch_entries: 1,
        created_epoch_ms: 1_735_600_000_500,
    });

    let encoded_first = encode_rollback_state_json(&state)?;
    let encoded_second = encode_rollback_state_json(&state)?;
    assert_eq!(encoded_first, encoded_second);

    let decoded = decode_rollback_state_json(&encoded_first)?;
    assert_eq!(decoded, state);

    let re_encoded = encode_rollback_state_json(&decoded)?;
    assert_eq!(re_encoded, encoded_first);

    Ok(())
}

#[test]
fn persistence_unicode_escaping_and_negative_zero_normalization() -> TestResult {
    let mut state = RollbackHistoryState::new(4);
    let mut captured = BTreeMap::new();
    captured.insert("track\"a\\b\n/c\t".to_string(), -0.0_f32);
    captured.insert("中文轨道/均衡器/频点".to_string(), 125.5_f32);
    state.snapshots.push(MixRollbackSnapshot {
        snapshot_id: "snap-esc\u{0007}".to_string(),
        sequence_no: 1,
        label: "包含\"引号\"\\反斜杠\n换行\r回车\t制表".to_string(),
        restored_from_id: Some("源\"节点\"".to_string()),
        captured_params: captured,
        applied_patch_entries: 2,
        created_epoch_ms: 42,
    });

    let json = encode_rollback_state_json(&state)?;
    assert!(json.contains("\\u0007"));
    assert!(!json.contains("-0,"));
    assert!(!json.contains("-0}"));

    let decoded = decode_rollback_state_json(&json)?;
    assert_eq!(decoded.snapshots.len(), 1);
    let snap = &decoded.snapshots[0];
    assert_eq!(snap.snapshot_id, "snap-esc\u{0007}");
    assert_eq!(snap.label, "包含\"引号\"\\反斜杠\n换行\r回车\t制表");
    assert_eq!(snap.restored_from_id.as_deref(), Some("源\"节点\""));
    assert_eq!(
        snap.captured_params.get("track\"a\\b\n/c\t"),
        Some(&0.0_f32)
    );
    assert_eq!(
        snap.captured_params.get("中文轨道/均衡器/频点"),
        Some(&125.5_f32)
    );

    let unicode_escaped = json.replace("均衡器", "\\u5747\\u8861\\u5668");
    let decoded_u = decode_rollback_state_json(&unicode_escaped)?;
    assert_eq!(decoded_u, decoded);

    Ok(())
}

#[test]
fn persistence_rejects_malformed_and_mismatched_payloads() -> TestResult {
    let base_state = RollbackHistoryState::new(4);
    let valid_json = encode_rollback_state_json(&base_state)?;

    let mismatch_json = valid_json.replace("\"schema_version\":1", "\"schema_version\":2");
    assert_eq!(
        decode_rollback_state_json(&mismatch_json),
        Err(TweakRollbackError::SchemaMismatch {
            expected: 1,
            found: 2,
        })
    );

    let trailing = format!("{valid_json} extra");
    assert!(matches!(
        decode_rollback_state_json(&trailing),
        Err(TweakRollbackError::CodecError(_))
    ));

    let unknown_slot = valid_json.replace("\"BaselineA\"", "\"SlotC\"");
    assert!(matches!(
        decode_rollback_state_json(&unknown_slot),
        Err(TweakRollbackError::CodecError(_))
    ));

    let invalid_escape = valid_json.replace("\"schema_version\"", "\"schema_\\xversion\"");
    assert!(matches!(
        decode_rollback_state_json(&invalid_escape),
        Err(TweakRollbackError::CodecError(_))
    ));

    let missing_field = valid_json.replace("\"max_snapshots\":4,", "");
    assert!(matches!(
        decode_rollback_state_json(&missing_field),
        Err(TweakRollbackError::CodecError(_))
    ));

    let unknown_field = valid_json.replace(
        "\"schema_version\":1,",
        "\"schema_version\":1,\"unexpected_key\":true,",
    );
    assert!(matches!(
        decode_rollback_state_json(&unknown_field),
        Err(TweakRollbackError::CodecError(_))
    ));

    let mut nan_state = RollbackHistoryState::new(4);
    let mut bad_params = BTreeMap::new();
    bad_params.insert("track/eq/gain".to_string(), f32::NAN);
    nan_state.snapshots.push(MixRollbackSnapshot {
        snapshot_id: "snap-nan".to_string(),
        sequence_no: 1,
        label: "非法数值".to_string(),
        restored_from_id: None,
        captured_params: bad_params,
        applied_patch_entries: 1,
        created_epoch_ms: 1,
    });
    assert_eq!(
        encode_rollback_state_json(&nan_state),
        Err(TweakRollbackError::NonFiniteValue {
            key: "track/eq/gain".to_string(),
        })
    );

    let mut inf_draft_state = RollbackHistoryState::new(4);
    let mut bad_draft = make_sample_draft();
    bad_draft.loudness_trim_db = f32::INFINITY;
    inf_draft_state.active_draft = Some(bad_draft);
    assert_eq!(
        encode_rollback_state_json(&inf_draft_state),
        Err(TweakRollbackError::NonFiniteValue {
            key: "响度补偿增益".to_string(),
        })
    );

    Ok(())
}

#[test]
fn undo_redo_commit_rollback_recommit_workflow() -> TestResult {
    let initial = make_sample_baseline();
    let mut state = RollbackHistoryState::new(8);

    let mut d1 = make_sample_draft();
    d1.loudness_match_enabled = false;
    toggle_draft_entry_with_deps(&mut d1, 0, true);
    state.active_draft = Some(d1);

    let after_c1 = commit_draft_atomic(
        &mut state,
        &initial,
        "snap-1".to_string(),
        "第一步：人声去浑浊".to_string(),
        100,
    )?;
    assert_eq!(state.active_slot, AuditionSlot::TweakedB);
    assert!(!state.loudness_match_enabled);
    assert!(state.active_draft.is_none());
    assert_eq!(state.next_sequence_no, 2);
    assert_eq!(after_c1.get("vocal_lead/eq_main/low_cut_hz"), Some(&110.0));

    let mut d2 = make_sample_draft();
    d2.draft_id = "draft-2".to_string();
    toggle_draft_entry_with_deps(&mut d2, 2, true);
    state.active_draft = Some(d2);

    let after_c2 = commit_draft_atomic(
        &mut state,
        &after_c1,
        "snap-2".to_string(),
        "第二步：贝斯压缩".to_string(),
        200,
    )?;
    assert_eq!(after_c2.get("bass_di/comp_bus/threshold_db"), Some(&-16.0));
    assert_eq!(state.snapshots.len(), 2);
    assert_eq!(state.next_sequence_no, 3);

    let rolled_back_to_c1 = rollback_to_snapshot(&mut state, "snap-2")?;
    assert_eq!(rolled_back_to_c1, after_c1);
    assert_eq!(state.active_slot, AuditionSlot::BaselineA);
    assert!(state.active_draft.is_none());

    let rolled_back_to_initial = rollback_to_snapshot(&mut state, "snap-1")?;
    assert_eq!(rolled_back_to_initial, initial);

    let missing_err = rollback_to_snapshot(&mut state, "snap-does-not-exist");
    assert_eq!(
        missing_err,
        Err(TweakRollbackError::SnapshotNotFound(
            "snap-does-not-exist".to_string()
        ))
    );

    let mut d3 = make_sample_draft();
    d3.draft_id = "draft-3".to_string();
    toggle_draft_entry_with_deps(&mut d3, 3, true);
    state.active_draft = Some(d3);

    let recommitted = commit_draft_atomic(
        &mut state,
        &rolled_back_to_c1,
        "snap-3".to_string(),
        "重做分支：鼓组限幅".to_string(),
        300,
    )?;
    assert_eq!(
        recommitted.get("vocal_lead/eq_main/low_cut_hz"),
        Some(&110.0)
    );
    assert_eq!(recommitted.get("drum_bus/limiter/ceiling_db"), Some(&-1.0));
    assert_eq!(
        recommitted.get("bass_di/comp_bus/threshold_db"),
        Some(&-12.0)
    );
    assert_eq!(state.snapshots.len(), 3);
    assert_eq!(state.snapshots[2].sequence_no, 3);

    Ok(())
}

#[test]
fn fifo_eviction_and_snapshot_capacity_boundaries() -> TestResult {
    let clamped_low = RollbackHistoryState::new(0);
    assert_eq!(clamped_low.max_snapshots, 1);

    let clamped_high = RollbackHistoryState::new(MAX_ROLLBACK_SNAPSHOTS + 50);
    assert_eq!(clamped_high.max_snapshots, MAX_ROLLBACK_SNAPSHOTS);

    let mut zero_cap_state = RollbackHistoryState::new(1);
    zero_cap_state.max_snapshots = 0;
    let mut draft = make_sample_draft();
    toggle_draft_entry_with_deps(&mut draft, 3, true);
    zero_cap_state.active_draft = Some(draft.clone());
    let params = make_sample_baseline();
    assert_eq!(
        commit_draft_atomic(
            &mut zero_cap_state,
            &params,
            "snap-zero".to_string(),
            "无效容量".to_string(),
            1,
        ),
        Err(TweakRollbackError::InvalidSnapshotCapacity { actual: 0 })
    );

    let mut blank_id_state = RollbackHistoryState::new(2);
    blank_id_state.active_draft = Some(draft.clone());
    assert_eq!(
        commit_draft_atomic(
            &mut blank_id_state,
            &params,
            "   \t  ".to_string(),
            "空白标识".to_string(),
            1,
        ),
        Err(TweakRollbackError::EmptySnapshotId)
    );

    let mut fifo_state = RollbackHistoryState::new(2);
    let mut current = params;
    for seq in 1..=5u64 {
        let mut step_draft = make_sample_draft();
        step_draft.draft_id = format!("d-{seq}");
        toggle_draft_entry_with_deps(&mut step_draft, 3, true);
        fifo_state.active_draft = Some(step_draft);
        current = commit_draft_atomic(
            &mut fifo_state,
            &current,
            format!("snap-{seq}"),
            format!("快照 {seq}"),
            seq * 1000,
        )?;
    }

    let retained_ids: Vec<&str> = fifo_state
        .snapshots
        .iter()
        .map(|s| s.snapshot_id.as_str())
        .collect();
    assert_eq!(retained_ids, vec!["snap-4", "snap-5"]);
    assert_eq!(
        rollback_to_snapshot(&mut fifo_state, "snap-1").is_err(),
        true
    );
    assert_eq!(
        rollback_to_snapshot(&mut fifo_state, "snap-4").is_ok(),
        true
    );

    Ok(())
}

#[test]
fn boundary_inputs_limits_ranges_and_non_finite_guards() -> TestResult {
    let point_entry = make_entry("trk", "slot", "fixed", 5.0, 5.0, 5.0, 5.0, None, None);
    assert_eq!(validate_param_entry(&point_entry), Ok(()));
    assert_eq!(canonical_param_key(&point_entry.address), "trk/slot/fixed");

    let inverted_entry = make_entry("trk", "slot", "inv", 1.0, 1.0, 10.0, 2.0, None, None);
    assert_eq!(
        validate_param_entry(&inverted_entry),
        Err(TweakRollbackError::InvalidRangeBounds {
            key: "trk/slot/inv".to_string(),
            min: 10.0,
            max: 2.0,
        })
    );

    let below_min = make_entry("trk", "slot", "low", 1.0, -0.5, 0.0, 10.0, None, None);
    assert_eq!(
        validate_param_entry(&below_min),
        Err(TweakRollbackError::OutOfRange {
            key: "trk/slot/low".to_string(),
            value: -0.5,
            min: 0.0,
            max: 10.0,
        })
    );

    let neg_inf_before = make_entry(
        "trk",
        "slot",
        "ninf",
        f32::NEG_INFINITY,
        1.0,
        0.0,
        10.0,
        None,
        None,
    );
    assert_eq!(
        validate_param_entry(&neg_inf_before),
        Err(TweakRollbackError::NonFiniteValue {
            key: "trk/slot/ninf".to_string(),
        })
    );

    let mut invalid_only_selected = make_sample_draft();
    invalid_only_selected.selected_indices.insert(999);
    assert_eq!(
        validate_draft(&invalid_only_selected),
        Err(TweakRollbackError::NoSelectedEntries)
    );

    let mut max_entries = Vec::with_capacity(MAX_PATCH_ENTRIES);
    for idx in 0..MAX_PATCH_ENTRIES {
        max_entries.push(make_entry(
            "bulk",
            "eq",
            &format!("p_{idx}"),
            0.0,
            1.0,
            -10.0,
            10.0,
            None,
            None,
        ));
    }
    let mut exact_limit_draft = TweakPatchDraft {
        draft_id: "bulk-128".to_string(),
        label: "上限验证".to_string(),
        entries: max_entries.clone(),
        selected_indices: BTreeSet::from([0usize]),
        loudness_match_enabled: true,
        loudness_trim_db: 0.0,
        active_slot: AuditionSlot::TweakedB,
    };
    assert_eq!(validate_draft(&exact_limit_draft), Ok(()));

    exact_limit_draft.entries.push(make_entry(
        "bulk", "eq", "p_128", 0.0, 1.0, -10.0, 10.0, None, None,
    ));
    assert_eq!(
        validate_draft(&exact_limit_draft),
        Err(TweakRollbackError::PatchLimitExceeded {
            max: MAX_PATCH_ENTRIES,
            actual: MAX_PATCH_ENTRIES + 1,
        })
    );

    let mut bad_baseline = BTreeMap::new();
    bad_baseline.insert("trk/eq/gain".to_string(), f32::INFINITY);
    let clean_draft = TweakPatchDraft {
        draft_id: "clean".to_string(),
        label: "基准异常".to_string(),
        entries: vec![point_entry],
        selected_indices: BTreeSet::from([0usize]),
        loudness_match_enabled: true,
        loudness_trim_db: 0.0,
        active_slot: AuditionSlot::BaselineA,
    };
    assert_eq!(
        preview_params_for_slot(&bad_baseline, &clean_draft),
        Err(TweakRollbackError::NonFiniteValue {
            key: "trk/eq/gain".to_string(),
        })
    );

    let mut trim_nan_draft = clean_draft;
    trim_nan_draft.loudness_trim_db = f32::NAN;
    assert_eq!(
        validate_draft(&trim_nan_draft),
        Err(TweakRollbackError::NonFiniteValue {
            key: "响度补偿增益".to_string(),
        })
    );

    let empty_err = TweakRollbackError::EmptyDraft;
    assert!(!empty_err.to_string().is_empty());

    Ok(())
}
