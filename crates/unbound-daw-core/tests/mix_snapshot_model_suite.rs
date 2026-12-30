#[allow(dead_code)]
#[path = "../src/mix_snapshot_matrix/mod.rs"]
mod mix_snapshot_matrix;

use mix_snapshot_matrix::{
    ChannelSnapshot, DEFAULT_DIFF_EPSILON, HistoryAction, MAX_CHANNELS, MAX_HISTORY_LIMIT,
    MAX_PARAMS_PER_CHANNEL, MAX_SNAPSHOT_SLOTS, MixSnapshotError, MixSnapshotMatrix, MixState,
    ParamValue, apply_diff, compute_diff, morph_states,
};
use std::error::Error;

fn fnv1a64_ref(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn build_channel(
    id: &str,
    name: &str,
    gain_db: f64,
    pan: f64,
    mute: bool,
    solo: bool,
) -> Result<ChannelSnapshot, MixSnapshotError> {
    let mut ch = ChannelSnapshot::new(id, name, gain_db, pan, mute, solo)?;
    ch.set_param("eq_low", ParamValue::Float(1.25))?;
    ch.set_param("ratio", ParamValue::Int(4))?;
    ch.set_param("bypass", ParamValue::Bool(false))?;
    ch.set_param("label", ParamValue::Text("默认".to_owned()))?;
    Ok(ch)
}

fn build_state_alpha() -> Result<MixState, MixSnapshotError> {
    let mut state = MixState::new();
    state.insert_channel(build_channel("ch_vocal", "主唱", -3.0, 0.0, false, false)?)?;
    state.insert_channel(build_channel("ch_bass", "贝斯", -6.0, -0.2, false, false)?)?;
    Ok(state)
}

fn build_state_beta() -> Result<MixState, MixSnapshotError> {
    let mut state = MixState::new();
    let mut vocal = build_channel("ch_vocal", "主唱", -1.0, 0.25, true, false)?;
    vocal.set_param("eq_low", ParamValue::Float(3.25))?;
    vocal.set_param("ratio", ParamValue::Int(8))?;
    vocal.set_param("bypass", ParamValue::Bool(true))?;
    vocal.set_param("label", ParamValue::Text("副歌".to_owned()))?;
    vocal.set_param("air", ParamValue::Float(0.5))?;
    state.insert_channel(vocal)?;
    state.insert_channel(build_channel("ch_drum", "鼓组", -2.5, 0.1, false, true)?)?;
    Ok(state)
}

fn assert_zh_error(result: Result<(), MixSnapshotError>, expected_fragment: &str) {
    assert!(result.is_err());
    if let Err(err) = result {
        let dyn_err: &dyn Error = &err;
        assert!(dyn_err.source().is_none());
        let text = err.to_string();
        assert!(text.contains(expected_fragment));
    }
}

fn assert_json_err(input: &str) {
    let res = MixSnapshotMatrix::from_deterministic_json(input);
    assert!(matches!(res, Err(MixSnapshotError::JsonParseError { .. })));
    if let Err(err) = res {
        assert!(err.to_string().contains("JSON 解析失败"));
    }
}

#[test]
fn rfc8259_deterministic_json_roundtrip_and_key_order() -> Result<(), MixSnapshotError> {
    let special_text = "混音\"母带\"\\\n\r\t\u{08}\u{0C}\u{01}🎵";

    let mut ch_b = ChannelSnapshot::new("ch_b", "合成器", -0.0, -0.0, false, true)?;
    ch_b.set_param("z_drive", ParamValue::Float(-0.0))?;
    ch_b.set_param("a_note", ParamValue::Text(special_text.to_owned()))?;
    ch_b.set_param("m_flag", ParamValue::Bool(true))?;
    ch_b.set_param("k_int", ParamValue::Int(-12))?;

    let mut ch_a = ChannelSnapshot::new("ch_a", "钢琴", -5.5, 0.3, false, false)?;
    ch_a.set_param("cutoff", ParamValue::Float(880.25))?;

    let mut s1 = MixState::new();
    s1.insert_channel(ch_b.clone())?;
    s1.insert_channel(ch_a.clone())?;

    let mut s2 = MixState::new();
    s2.insert_channel(ch_a)?;
    s2.insert_channel(ch_b)?;

    let mut m1 = MixSnapshotMatrix::new();
    m1.store_state_to_slot(
        0,
        "母带基准",
        vec!["热".to_owned(), "冷".to_owned(), "热".to_owned()],
        s1,
        100,
    )?;
    m1.recall_slot(0, 200)?;

    let mut m2 = MixSnapshotMatrix::new();
    m2.store_state_to_slot(
        0,
        "母带基准",
        vec!["冷".to_owned(), "热".to_owned()],
        s2,
        100,
    )?;
    m2.recall_slot(0, 200)?;

    let j1 = m1.to_deterministic_json();
    let j2 = m2.to_deterministic_json();
    assert_eq!(j1, j2);
    assert!(!j1.contains("-0.0"));
    assert!(j1.contains("\\u0001"));
    assert!(j1.contains("\\b"));
    assert!(j1.contains("\\f"));
    assert!(j1.contains("\\n"));
    assert!(j1.contains("\\r"));
    assert!(j1.contains("\\t"));

    let ordered_keys = [
        "\"active_slot\":",
        "\"current_state\":",
        "\"history\":",
        "\"history_limit\":",
        "\"next_history_seq\":",
        "\"next_snapshot_id\":",
        "\"schema_version\":",
        "\"slots\":",
    ];
    let mut prev_pos = 0usize;
    for key in ordered_keys {
        let found = j1.find(key);
        assert!(found.is_some());
        if let Some(pos) = found {
            assert!(pos >= prev_pos);
            prev_pos = pos;
        }
    }

    let parsed = MixSnapshotMatrix::from_deterministic_json(&j1)?;
    assert_eq!(parsed, m1);
    assert_eq!(parsed.to_deterministic_json(), j1);

    let pretty = m1.to_deterministic_json_pretty();
    let parsed_pretty = MixSnapshotMatrix::from_deterministic_json(&pretty)?;
    assert_eq!(parsed_pretty, m1);
    assert_eq!(parsed_pretty.to_deterministic_json(), j1);

    let escaped = j1.replace("混音", "\\u6df7\\u97f3").replace("🎵", "\\uD83C\\uDFB5");
    let parsed_escaped = MixSnapshotMatrix::from_deterministic_json(&escaped)?;
    assert_eq!(parsed_escaped, m1);

    Ok(())
}

#[test]
fn rfc8259_invalid_inputs_rejected_with_chinese_errors() -> Result<(), MixSnapshotError> {
    assert_json_err("{");
    assert_json_err("null trailing");
    assert_json_err("{\"schema_version\":999}");
    assert_json_err("\"a\nb\"");
    assert_json_err("\"\\x\"");
    assert_json_err("\"\\uD800\"");
    assert_json_err("\"\\uD800\\u0041\"");
    assert_json_err("01");
    assert_json_err("1.");
    assert_json_err("1e");

    let mut deep = "[".repeat(66);
    deep.push_str(&"]".repeat(66));
    assert_json_err(&deep);

    let base = MixSnapshotMatrix::new();
    let base_json = base.to_deterministic_json();
    let bad_limit = base_json.replace("\"history_limit\":64", "\"history_limit\":0");
    let limit_res = MixSnapshotMatrix::from_deterministic_json(&bad_limit);
    assert!(matches!(
        limit_res,
        Err(MixSnapshotError::HistoryLimitInvalid { limit: 0 })
    ));

    let bad_slots = base_json.replace(
        "[null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null]",
        "[]",
    );
    assert_json_err(&bad_slots);

    let mut m = MixSnapshotMatrix::new();
    m.store_state_to_slot(0, "甲", vec![], build_state_alpha()?, 10)?;
    m.store_state_to_slot(1, "乙", vec![], build_state_beta()?, 20)?;
    let json = m.to_deterministic_json();
    let dup_json = json.replace("\"id\":2,", "\"id\":1,");
    let dup_res = MixSnapshotMatrix::from_deterministic_json(&dup_json);
    assert!(matches!(
        dup_res,
        Err(MixSnapshotError::DuplicateSnapshotId { snapshot_id: 1 })
    ));
    if let Err(err) = dup_res {
        assert!(err.to_string().contains("快照编号重复"));
    }

    Ok(())
}

#[test]
fn rollback_to_sequence_restores_exact_state_and_active_slot() -> Result<(), MixSnapshotError> {
    let mut matrix = MixSnapshotMatrix::with_history_limit(8)?;
    matrix.store_state_to_slot(0, "主歌", vec!["a".to_owned()], build_state_alpha()?, 10)?;
    matrix.recall_slot(0, 20)?;
    matrix.store_state_to_slot(1, "副歌", vec!["b".to_owned()], build_state_beta()?, 30)?;

    let expected_state = matrix.current_state().clone();
    let expected_active = matrix.active_slot();
    assert_eq!(expected_active, Some(1));

    matrix.recall_slot(1, 40)?;
    matrix.morph_current_toward_slot(0, 0.5, 50)?;
    matrix.swap_slots(0, 1, 60)?;
    let diff = matrix.diff_slots(0, 1, DEFAULT_DIFF_EPSILON)?;
    matrix.apply_diff_to_current(&diff, 70, "应用差量")?;
    assert_eq!(matrix.history().len(), 7);

    let rolled = matrix.rollback_to_sequence(4)?;
    assert_eq!(rolled.len(), 4);
    assert_eq!(rolled[0].sequence, 7);
    assert_eq!(rolled[0].action, HistoryAction::ApplyDiff);
    assert_eq!(rolled[1].sequence, 6);
    assert_eq!(rolled[1].action, HistoryAction::SwapSlots);
    assert_eq!(rolled[2].sequence, 5);
    assert_eq!(rolled[2].action, HistoryAction::MorphSlot);
    assert_eq!(rolled[3].sequence, 4);
    assert_eq!(rolled[3].action, HistoryAction::RecallSlot);

    assert_eq!(matrix.current_state(), &expected_state);
    assert_eq!(matrix.active_slot(), expected_active);
    assert_eq!(matrix.history().len(), 3);
    assert_eq!(matrix.history().back().map(|e| e.sequence), Some(3));

    let missing_err = matrix.rollback_to_sequence(4);
    assert!(matches!(
        missing_err,
        Err(MixSnapshotError::HistorySequenceNotFound { sequence: 4 })
    ));
    if let Err(err) = missing_err {
        assert!(err.to_string().contains("未找到序号为 4"));
    }

    let mut bounded = MixSnapshotMatrix::with_history_limit(2)?;
    bounded.store_state_to_slot(0, "一", vec![], build_state_alpha()?, 1)?;
    bounded.store_state_to_slot(1, "二", vec![], build_state_beta()?, 2)?;
    bounded.recall_slot(0, 3)?;
    let evicted = bounded.rollback_to_sequence(1);
    assert!(matches!(
        evicted,
        Err(MixSnapshotError::HistorySequenceNotFound { sequence: 1 })
    ));

    Ok(())
}

#[test]
fn fnv1a64_checksum_matches_reference_implementation() -> Result<(), MixSnapshotError> {
    let empty = MixSnapshotMatrix::new();
    assert_eq!(
        empty.checksum_fnv1a64(),
        fnv1a64_ref(empty.to_deterministic_json().as_bytes())
    );

    let mut m1 = MixSnapshotMatrix::new();
    let mut s1 = MixState::new();
    s1.insert_channel(build_channel("ch_2", "贝斯", -4.0, -0.1, false, false)?)?;
    s1.insert_channel(build_channel("ch_1", "主唱", -2.0, 0.0, false, false)?)?;
    m1.store_state_to_slot(
        0,
        "校验",
        vec!["y".to_owned(), "x".to_owned()],
        s1,
        500,
    )?;

    let mut m2 = MixSnapshotMatrix::new();
    let mut s2 = MixState::new();
    s2.insert_channel(build_channel("ch_1", "主唱", -2.0, 0.0, false, false)?)?;
    s2.insert_channel(build_channel("ch_2", "贝斯", -4.0, -0.1, false, false)?)?;
    m2.store_state_to_slot(
        0,
        "校验",
        vec!["x".to_owned(), "y".to_owned()],
        s2,
        500,
    )?;

    let expected = fnv1a64_ref(m1.to_deterministic_json().as_bytes());
    assert_eq!(m1.checksum_fnv1a64(), expected);
    assert_eq!(m2.checksum_fnv1a64(), expected);

    let restored = MixSnapshotMatrix::from_deterministic_json(&m1.to_deterministic_json())?;
    assert_eq!(restored.checksum_fnv1a64(), expected);

    m1.recall_slot(0, 600)?;
    assert_ne!(m1.checksum_fnv1a64(), expected);

    Ok(())
}

#[test]
fn simplified_chinese_error_messages_cover_all_variants() -> Result<(), MixSnapshotError> {
    let mut matrix = MixSnapshotMatrix::new();
    assert_zh_error(matrix.slot(MAX_SNAPSHOT_SLOTS).map(|_| ()), "越界");
    assert_zh_error(matrix.recall_slot(0, 0).map(|_| ()), "为空");
    assert_zh_error(matrix.store_slot(0, "   ", vec![], 0).map(|_| ()), "不能为空");
    assert_zh_error(
        ChannelSnapshot::new("非法!", "通道", 0.0, 0.0, false, false).map(|_| ()),
        "通道标识无效",
    );

    let mut ch = ChannelSnapshot::new("ch_ok", "通道", 0.0, 0.0, false, false)?;
    assert_zh_error(ch.set_param("bad key", ParamValue::Int(1)), "参数键无效");
    assert_zh_error(
        ChannelSnapshot::new("ch_ok", "通道", f64::INFINITY, 0.0, false, false).map(|_| ()),
        "有限数值",
    );
    assert_zh_error(
        ChannelSnapshot::new("ch_ok", "通道", 0.0, -1.5, false, false).map(|_| ()),
        "声像值无效",
    );
    assert_zh_error(matrix.store_slot(0, "时间", vec![], -5).map(|_| ()), "时间戳无效");
    assert_zh_error(
        compute_diff(&build_state_alpha()?, &build_state_beta()?, None, None, -0.1).map(|_| ()),
        "差量阈值无效",
    );
    assert_zh_error(
        morph_states(&build_state_alpha()?, &build_state_beta()?, 1.5).map(|_| ()),
        "插值系数无效",
    );

    for i in 0..MAX_PARAMS_PER_CHANNEL {
        ch.set_param(format!("p_{i}"), ParamValue::Int(i as i64))?;
    }
    assert_zh_error(ch.set_param("p_overflow", ParamValue::Int(0)), "超过上限");

    let mut full_state = MixState::new();
    for i in 0..MAX_CHANNELS {
        full_state.insert_channel(ChannelSnapshot::new(
            format!("c_{i}"),
            "轨",
            0.0,
            0.0,
            false,
            false,
        )?)?;
    }
    assert_zh_error(
        full_state.insert_channel(ChannelSnapshot::new("c_over", "轨", 0.0, 0.0, false, false)?),
        "超过上限",
    );

    assert_zh_error(matrix.rollback_last().map(|_| ()), "回滚历史为空");
    assert_zh_error(matrix.rollback_to_sequence(42).map(|_| ()), "未找到序号");
    assert_zh_error(
        MixSnapshotMatrix::with_history_limit(MAX_HISTORY_LIMIT + 1).map(|_| ()),
        "回滚历史容量",
    );

    Ok(())
}

#[test]
fn diff_apply_and_morph_edge_cases() -> Result<(), MixSnapshotError> {
    let a = build_state_alpha()?;
    let mut a_jitter = a.clone();
    if let Some(v) = a_jitter.get_channel_mut("ch_vocal") {
        v.gain_db += 1e-7;
    }
    let ignored = compute_diff(&a, &a_jitter, None, None, 1e-6)?;
    assert!(ignored.is_empty());

    let detected = compute_diff(&a, &a_jitter, None, None, 1e-8)?;
    assert_eq!(detected.modified_channels, 1);

    let b = build_state_beta()?;
    let diff = compute_diff(&MixState::new(), &b, None, Some(2), DEFAULT_DIFF_EPSILON)?;
    let built = apply_diff(&MixState::new(), &diff)?;
    assert_eq!(built, b);

    assert_eq!(morph_states(&a, &b, 0.0)?, a);
    assert_eq!(morph_states(&a, &b, 1.0)?, b);

    let mid = morph_states(&a, &b, 0.5)?;
    let vocal = mid.get_channel("ch_vocal");
    assert!(vocal.is_some());
    if let Some(v) = vocal {
        assert_eq!(v.get_param("eq_low"), Some(&ParamValue::Float(2.25)));
        assert_eq!(v.get_param("ratio"), Some(&ParamValue::Int(6)));
        assert_eq!(v.get_param("bypass"), Some(&ParamValue::Bool(true)));
        assert_eq!(v.get_param("label"), Some(&ParamValue::Text("副歌".to_owned())));
        assert!(v.mute);
    }

    Ok(())
}
