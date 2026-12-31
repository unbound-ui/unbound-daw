use super::*;

fn sample_channel(
    id: &str,
    name: &str,
    gain_db: f64,
    pan: f64,
) -> Result<ChannelSnapshot, MixSnapshotError> {
    let mut ch = ChannelSnapshot::new(id, name, gain_db, pan, false, false)?;
    ch.set_param("eq_low_gain", ParamValue::Float(1.5))?;
    ch.set_param("comp_ratio", ParamValue::Int(4))?;
    ch.set_param("limiter_on", ParamValue::Bool(true))?;
    ch.set_param("preset", ParamValue::Text("默认人声".to_owned()))?;
    Ok(ch)
}

fn sample_state_a() -> Result<MixState, MixSnapshotError> {
    let mut state = MixState::new();
    state.insert_channel(sample_channel("ch_vocal", "主唱", -3.0, 0.0)?)?;
    state.insert_channel(sample_channel("ch_bass", "贝斯", -6.5, -0.1)?)?;
    Ok(state)
}

fn sample_state_b() -> Result<MixState, MixSnapshotError> {
    let mut state = MixState::new();
    let mut vocal = sample_channel("ch_vocal", "主唱", -1.5, 0.2)?;
    vocal.mute = true;
    vocal.set_param("eq_low_gain", ParamValue::Float(3.0))?;
    vocal.set_param("comp_ratio", ParamValue::Int(6))?;
    vocal.remove_param("limiter_on");
    vocal.set_param("reverb_mix", ParamValue::Float(0.25))?;
    state.insert_channel(vocal)?;
    state.insert_channel(sample_channel("ch_drums", "鼓组", -2.0, -0.05)?)?;
    Ok(state)
}

#[test]
fn fixed_slot_store_recall_swap_clear() -> Result<(), MixSnapshotError> {
    let mut matrix = MixSnapshotMatrix::new();
    assert_eq!(matrix.slots().len(), MAX_SNAPSHOT_SLOTS);
    assert_eq!(matrix.occupied_slot_count(), 0);
    assert_eq!(matrix.active_slot(), None);

    let id_a = matrix.store_state_to_slot(
        0,
        "主歌基准",
        vec!["人声".to_owned(), "主歌".to_owned(), "人声".to_owned()],
        sample_state_a()?,
        1000,
    )?;
    assert_eq!(id_a, 1);
    assert_eq!(matrix.occupied_slot_count(), 1);
    assert_eq!(matrix.active_slot(), Some(0));

    let slot_0 = matrix.slot(0)?;
    assert!(slot_0.is_some());
    if let Some(snap) = slot_0 {
        assert_eq!(snap.tags.len(), 2);
        assert!(snap.tags.contains("主歌"));
        assert!(snap.tags.contains("人声"));
    }

    let id_b = matrix.store_state_to_slot(
        3,
        "副歌推高",
        vec!["副歌".to_owned()],
        sample_state_b()?,
        2000,
    )?;
    assert_eq!(id_b, 2);
    assert_eq!(matrix.occupied_slot_count(), 2);

    let recall_diff = matrix.recall_slot(0, 3000)?;
    assert_eq!(recall_diff.added_channels, 2);
    assert_eq!(matrix.active_slot(), Some(0));
    assert_eq!(matrix.current_state().channel_count(), 2);

    matrix.swap_slots(0, 3, 4000)?;
    assert_eq!(matrix.active_slot(), Some(3));
    assert_eq!(matrix.slot(3)?.map(|s| s.label.as_str()), Some("主歌基准"));
    assert_eq!(matrix.slot(0)?.map(|s| s.label.as_str()), Some("副歌推高"));

    let removed = matrix.clear_slot(3, 5000)?;
    assert_eq!(removed.label, "主歌基准");
    assert_eq!(matrix.active_slot(), None);
    assert_eq!(matrix.occupied_slot_count(), 1);

    Ok(())
}

#[test]
fn slot_validation_and_chinese_errors() {
    let mut matrix = MixSnapshotMatrix::new();
    let idx_err = matrix.slot(MAX_SNAPSHOT_SLOTS);
    assert!(matches!(
        idx_err,
        Err(MixSnapshotError::InvalidSlotIndex { .. })
    ));
    if let Err(err) = idx_err {
        assert!(err.to_string().contains("越界"));
    }

    let empty_err = matrix.recall_slot(2, 100);
    assert!(matches!(
        empty_err,
        Err(MixSnapshotError::EmptySlot { index: 2 })
    ));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("为空"));
    }

    let ts_err = matrix.store_slot(0, "无效时间戳", vec![], -1);
    assert!(matches!(
        ts_err,
        Err(MixSnapshotError::InvalidTimestamp { timestamp_ms: -1 })
    ));
    if let Err(err) = ts_err {
        assert!(err.to_string().contains("时间戳"));
    }

    let name_err = matrix.store_slot(0, "   ", vec![], 10);
    assert!(matches!(name_err, Err(MixSnapshotError::EmptyName { .. })));

    let pan_err = ChannelSnapshot::new("ch1", "通道1", 0.0, 1.5, false, false);
    assert!(matches!(pan_err, Err(MixSnapshotError::InvalidPan { .. })));
    if let Err(err) = pan_err {
        assert!(err.to_string().contains("声像"));
    }

    let nan_err = ChannelSnapshot::new("ch1", "通道1", f64::NAN, 0.0, false, false);
    assert!(matches!(
        nan_err,
        Err(MixSnapshotError::NonFiniteValue { .. })
    ));
}

#[test]
fn diff_compute_and_apply_roundtrip() -> Result<(), MixSnapshotError> {
    let a = sample_state_a()?;
    let b = sample_state_b()?;

    let diff = compute_diff(&a, &b, Some(1), Some(2), DEFAULT_DIFF_EPSILON)?;
    assert!(!diff.is_empty());
    assert_eq!(diff.added_channels, 1);
    assert_eq!(diff.removed_channels, 1);
    assert_eq!(diff.modified_channels, 1);

    let vocal_delta = diff
        .channel_deltas
        .iter()
        .find(|d| d.channel_id == "ch_vocal");
    assert!(vocal_delta.is_some());
    if let Some(vd) = vocal_delta {
        assert_eq!(vd.kind, ParamChangeKind::Modified);
        assert_eq!(vd.gain_db_delta, Some(1.5));
        assert_eq!(vd.pan_delta, Some(0.2));
        assert_eq!(vd.mute_changed, Some((false, true)));
        assert_eq!(vd.param_deltas.len(), 4);
    }

    let applied = apply_diff(&a, &diff)?;
    let verify_diff = compute_diff(&applied, &b, None, None, DEFAULT_DIFF_EPSILON)?;
    assert!(verify_diff.is_empty());
    assert_eq!(verify_diff.total_param_changes, 0);

    Ok(())
}

#[test]
fn morph_states_interpolates_deterministically() -> Result<(), MixSnapshotError> {
    let a = sample_state_a()?;
    let b = sample_state_b()?;

    let mid = morph_states(&a, &b, 0.5)?;
    let vocal = mid.get_channel("ch_vocal");
    assert!(vocal.is_some());
    if let Some(v) = vocal {
        assert!((v.gain_db - (-2.25)).abs() < 1e-9);
        assert!((v.pan - 0.1).abs() < 1e-9);
        assert!(v.mute);
        assert_eq!(v.get_param("eq_low_gain"), Some(&ParamValue::Float(2.25)));
        assert_eq!(v.get_param("comp_ratio"), Some(&ParamValue::Int(5)));
    }

    let invalid = morph_states(&a, &b, 1.2);
    assert!(matches!(
        invalid,
        Err(MixSnapshotError::InvalidMorphFactor { .. })
    ));

    Ok(())
}

#[test]
fn rollback_history_and_limit_enforcement() -> Result<(), MixSnapshotError> {
    let mut matrix = MixSnapshotMatrix::with_history_limit(3)?;
    assert_eq!(matrix.history_limit(), 3);

    matrix.store_state_to_slot(0, "快照A", vec![], sample_state_a()?, 10)?;
    matrix.store_state_to_slot(1, "快照B", vec![], sample_state_b()?, 20)?;
    matrix.recall_slot(0, 30)?;
    assert_eq!(matrix.history().len(), 3);
    assert_eq!(matrix.active_slot(), Some(0));

    matrix.recall_slot(1, 40)?;
    assert_eq!(matrix.history().len(), 3);
    assert_eq!(matrix.history().front().map(|h| h.sequence), Some(2));
    assert_eq!(matrix.active_slot(), Some(1));

    let undone = matrix.rollback_last()?;
    assert_eq!(undone.action, HistoryAction::RecallSlot);
    assert_eq!(matrix.active_slot(), Some(0));
    assert_eq!(matrix.current_state().channel_count(), 2);

    let rolled = matrix.rollback_to_sequence(2)?;
    assert_eq!(rolled.len(), 2);
    assert!(matrix.history().is_empty());

    let empty_rb = matrix.rollback_last();
    assert!(matches!(empty_rb, Err(MixSnapshotError::HistoryEmpty)));

    let invalid_limit = MixSnapshotMatrix::with_history_limit(0);
    assert!(matches!(
        invalid_limit,
        Err(MixSnapshotError::HistoryLimitInvalid { limit: 0 })
    ));

    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_checksum() -> Result<(), MixSnapshotError> {
    let mut m1 = MixSnapshotMatrix::new();
    let mut m2 = MixSnapshotMatrix::new();

    let mut ch_x = ChannelSnapshot::new("ch_z", "吉他", -4.0, -0.0, false, true)?;
    ch_x.set_param("drive", ParamValue::Float(-0.0))?;
    ch_x.set_param("mode", ParamValue::Text("温暖\"过载\"\n双行".to_owned()))?;

    let mut ch_y = ChannelSnapshot::new("ch_a", "合成器", -8.0, 0.4, false, false)?;
    ch_y.set_param("cutoff", ParamValue::Float(1200.5))?;

    let mut s1 = MixState::new();
    s1.insert_channel(ch_x.clone())?;
    s1.insert_channel(ch_y.clone())?;

    let mut s2 = MixState::new();
    s2.insert_channel(ch_y)?;
    s2.insert_channel(ch_x)?;

    m1.store_state_to_slot(0, "对称测试", vec!["b".to_owned(), "a".to_owned()], s1, 100)?;
    m2.store_state_to_slot(0, "对称测试", vec!["a".to_owned(), "b".to_owned()], s2, 100)?;
    m1.recall_slot(0, 200)?;
    m2.recall_slot(0, 200)?;

    let j1 = m1.to_deterministic_json();
    let j2 = m2.to_deterministic_json();
    assert_eq!(j1, j2);
    assert_eq!(m1.checksum_fnv1a64(), m2.checksum_fnv1a64());

    let parsed_compact = MixSnapshotMatrix::from_deterministic_json(&j1)?;
    assert_eq!(parsed_compact, m1);
    assert_eq!(parsed_compact.to_deterministic_json(), j1);

    let pretty = m1.to_deterministic_json_pretty();
    let parsed_pretty = MixSnapshotMatrix::from_deterministic_json(&pretty)?;
    assert_eq!(parsed_pretty, m1);

    Ok(())
}

#[test]
fn invalid_json_is_rejected() {
    assert!(matches!(
        MixSnapshotMatrix::from_deterministic_json("{"),
        Err(MixSnapshotError::JsonParseError { .. })
    ));
    assert!(matches!(
        MixSnapshotMatrix::from_deterministic_json("{\"schema_version\":999}"),
        Err(MixSnapshotError::JsonParseError { .. })
    ));
    assert!(matches!(
        MixSnapshotMatrix::from_deterministic_json("null trailing"),
        Err(MixSnapshotError::JsonParseError { .. })
    ));
}
