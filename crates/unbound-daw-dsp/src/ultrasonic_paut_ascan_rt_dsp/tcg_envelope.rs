use super::config::{MAX_TCG_NODES, PAUT_DENORMAL_FLOOR, TcgGainNodeRt};

#[inline]
pub(crate) fn evaluate_tcg_gain_db(
    tcg_nodes: &[TcgGainNodeRt; MAX_TCG_NODES],
    tcg_node_count: usize,
    sample_index: usize,
) -> f32 {
    if tcg_node_count == 0 {
        return 0.0;
    }
    let first = tcg_nodes[0];
    if tcg_node_count == 1 || sample_index <= first.sample_index {
        return first.gain_db;
    }
    let last = tcg_nodes[tcg_node_count - 1];
    if sample_index >= last.sample_index {
        return last.gain_db;
    }
    for idx in 0..(tcg_node_count - 1) {
        let left = tcg_nodes[idx];
        let right = tcg_nodes[idx + 1];
        if sample_index >= left.sample_index && sample_index <= right.sample_index {
            let span = (right.sample_index - left.sample_index) as f32;
            let ratio = (sample_index - left.sample_index) as f32 / span;
            return left.gain_db + ratio * (right.gain_db - left.gain_db);
        }
    }
    last.gain_db
}

#[inline]
pub(crate) fn db_to_linear(gain_db: f32) -> f32 {
    10.0_f32.powf(gain_db * 0.05)
}

#[inline]
pub(crate) fn apply_tcg_and_envelope(
    beam_sample: f32,
    sample_index: usize,
    tcg_nodes: &[TcgGainNodeRt; MAX_TCG_NODES],
    tcg_node_count: usize,
    envelope_smoothing_alpha: f32,
    envelope_state: &mut f32,
) -> f32 {
    let gain_db = evaluate_tcg_gain_db(tcg_nodes, tcg_node_count, sample_index);
    let gain_lin = db_to_linear(gain_db);
    let compensated = beam_sample * gain_lin;
    let rectified = if compensated.is_finite() {
        compensated.abs()
    } else {
        0.0
    };
    let alpha = if envelope_smoothing_alpha.is_finite() {
        envelope_smoothing_alpha.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let next = *envelope_state + alpha * (rectified - *envelope_state);
    if !next.is_finite() || next.abs() < PAUT_DENORMAL_FLOOR {
        *envelope_state = 0.0;
    } else {
        *envelope_state = next;
    }
    *envelope_state
}
