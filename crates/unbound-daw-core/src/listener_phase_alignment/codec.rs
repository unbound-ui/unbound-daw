use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::{
    AlignmentSummary, LISTENER_PHASE_ALIGNMENT_EXTRA_KEY, ListenerPhaseAlignmentState,
    ListenerPhaseError, validate_alignment_state,
};

pub fn encode_state_json(
    state: &ListenerPhaseAlignmentState,
) -> Result<String, ListenerPhaseError> {
    validate_alignment_state(state)?;
    serde_json::to_string_pretty(state)
        .map_err(|err| ListenerPhaseError::CodecError(err.to_string()))
}

pub fn decode_state_json(raw: &str) -> Result<ListenerPhaseAlignmentState, ListenerPhaseError> {
    let state: ListenerPhaseAlignmentState =
        serde_json::from_str(raw).map_err(|err| ListenerPhaseError::CodecError(err.to_string()))?;
    validate_alignment_state(&state)?;
    Ok(state)
}

pub fn write_state_extra(
    extra_fields: &mut BTreeMap<String, String>,
    state: &ListenerPhaseAlignmentState,
) -> Result<(), ListenerPhaseError> {
    let encoded = encode_state_json(state)?;
    extra_fields.insert(LISTENER_PHASE_ALIGNMENT_EXTRA_KEY.to_string(), encoded);
    Ok(())
}

pub fn read_state_extra(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<ListenerPhaseAlignmentState>, ListenerPhaseError> {
    match extra_fields.get(LISTENER_PHASE_ALIGNMENT_EXTRA_KEY) {
        Some(raw) => Ok(Some(decode_state_json(raw)?)),
        None => Ok(None),
    }
}

pub fn export_alignment_summary_table(summary: &AlignmentSummary) -> String {
    let mut output = String::new();
    let _ = writeln!(
        output,
        "听音位相位对齐摘要（采样率 {} Hz，声速 {:.2} m/s，最大补偿 {:.3} ms / {:.2} 样本）",
        summary.sample_rate_hz,
        summary.speed_of_sound_mps,
        summary.max_delay_ms,
        summary.max_delay_samples,
    );
    output.push_str("声道索引,声道名称,距离(米),延时(毫秒),延时(样本),100Hz相位(度),1kHz相位(度),极性反转,电平修剪(分贝)\n");
    for ch in &summary.channels {
        let inverted_text = if ch.polarity_inverted { "是" } else { "否" };
        let _ = writeln!(
            output,
            "{},{},{:.3},{:.3},{:.2},{:.1},{:.1},{},{:.2}",
            ch.channel_index,
            ch.label,
            ch.distance_m,
            ch.delay_ms,
            ch.delay_samples,
            ch.phase_at_100hz_deg,
            ch.phase_at_1khz_deg,
            inverted_text,
            ch.trim_db,
        );
    }
    output
}
