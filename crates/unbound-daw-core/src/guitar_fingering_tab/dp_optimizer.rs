use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::GuitarFingeringTabError;
use super::tab_document::{FretPosition, MAX_GUITAR_STRINGS, StringTuningProfile};

const MAX_CANDIDATES_PER_EVENT: usize = 24;
const LEGATO_MISMATCH_PENALTY: f32 = 1000.0;
const LEGATO_MATCH_BONUS: f32 = -0.75;
const TIE_EPSILON: f32 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FingeringStylePreset {
    Balanced,
    OpenPosition,
    HighFretLead,
    ShredEconomy,
    BassGroove,
}

impl FingeringStylePreset {
    pub fn weights(self) -> FingeringCostWeights {
        match self {
            Self::Balanced => FingeringCostWeights {
                fret_span_weight: 2.0,
                position_shift_weight: 1.4,
                open_string_bonus: 1.2,
                high_fret_penalty: 0.25,
                string_cross_penalty: 0.45,
                ergonomics_penalty: 1.5,
                max_comfortable_span: 4,
                preferred_hand_position: None,
            },
            Self::OpenPosition => FingeringCostWeights {
                fret_span_weight: 2.2,
                position_shift_weight: 1.5,
                open_string_bonus: 4.0,
                high_fret_penalty: 0.75,
                string_cross_penalty: 0.35,
                ergonomics_penalty: 1.6,
                max_comfortable_span: 4,
                preferred_hand_position: Some(1),
            },
            Self::HighFretLead => FingeringCostWeights {
                fret_span_weight: 1.8,
                position_shift_weight: 1.3,
                open_string_bonus: 0.0,
                high_fret_penalty: 0.05,
                string_cross_penalty: 0.55,
                ergonomics_penalty: 1.4,
                max_comfortable_span: 4,
                preferred_hand_position: Some(12),
            },
            Self::ShredEconomy => FingeringCostWeights {
                fret_span_weight: 1.6,
                position_shift_weight: 2.4,
                open_string_bonus: 0.2,
                high_fret_penalty: 0.1,
                string_cross_penalty: 1.2,
                ergonomics_penalty: 1.3,
                max_comfortable_span: 4,
                preferred_hand_position: Some(7),
            },
            Self::BassGroove => FingeringCostWeights {
                fret_span_weight: 2.8,
                position_shift_weight: 1.8,
                open_string_bonus: 2.4,
                high_fret_penalty: 0.65,
                string_cross_penalty: 0.7,
                ergonomics_penalty: 2.2,
                max_comfortable_span: 3,
                preferred_hand_position: Some(2),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FingeringCostWeights {
    pub fret_span_weight: f32,
    pub position_shift_weight: f32,
    pub open_string_bonus: f32,
    pub high_fret_penalty: f32,
    pub string_cross_penalty: f32,
    pub ergonomics_penalty: f32,
    pub max_comfortable_span: u8,
    pub preferred_hand_position: Option<u8>,
}

impl Default for FingeringCostWeights {
    fn default() -> Self {
        FingeringStylePreset::Balanced.weights()
    }
}

impl FingeringCostWeights {
    pub fn validate(&self) -> Result<(), GuitarFingeringTabError> {
        let fields = [
            ("fret_span_weight", self.fret_span_weight),
            ("position_shift_weight", self.position_shift_weight),
            ("open_string_bonus", self.open_string_bonus),
            ("high_fret_penalty", self.high_fret_penalty),
            ("string_cross_penalty", self.string_cross_penalty),
            ("ergonomics_penalty", self.ergonomics_penalty),
        ];
        for (name, val) in fields {
            if !val.is_finite() || val < 0.0 {
                return Err(GuitarFingeringTabError::InvalidWeights {
                    reason: format!("权重 {name}={val} 必须为非负有限数"),
                });
            }
        }
        if self.max_comfortable_span == 0 || self.max_comfortable_span > 12 {
            return Err(GuitarFingeringTabError::InvalidWeights {
                reason: format!("最大舒适品位跨度 {} 超出 1..=12", self.max_comfortable_span),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiFingeringInputEvent {
    pub event_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitches: Vec<u8>,
    pub prefer_legato_from_prev: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizedFingeringSolution {
    pub assigned_positions: Vec<Vec<FretPosition>>,
    pub total_cost: f32,
    pub max_fret_span_used: u8,
    pub hand_position_shifts: u32,
    pub unplayable_event_ids: Vec<u64>,
}

#[derive(Debug, Clone)]
struct CandidateState {
    positions: Vec<FretPosition>,
    static_cost: f32,
    hand_anchor: u8,
    has_fretted: bool,
    span: u8,
    avg_string: f32,
}

pub fn optimize_midi_fingering(
    events: &[MidiFingeringInputEvent],
    tuning: &StringTuningProfile,
    weights: FingeringCostWeights,
) -> Result<OptimizedFingeringSolution, GuitarFingeringTabError> {
    tuning.validate()?;
    weights.validate()?;

    if events.is_empty() {
        return Ok(OptimizedFingeringSolution {
            assigned_positions: Vec::new(),
            total_cost: 0.0,
            max_fret_span_used: 0,
            hand_position_shifts: 0,
            unplayable_event_ids: Vec::new(),
        });
    }

    let mut unplayable_event_ids = Vec::new();
    let mut playable_indices = Vec::new();
    let mut layers: Vec<Vec<CandidateState>> = Vec::new();

    for (idx, event) in events.iter().enumerate() {
        if event.pitches.is_empty() {
            playable_indices.push(idx);
            layers.push(vec![CandidateState {
                positions: Vec::new(),
                static_cost: 0.0,
                hand_anchor: tuning.capo_fret,
                has_fretted: false,
                span: 0,
                avg_string: 0.0,
            }]);
            continue;
        }
        let candidates = build_candidates_for_event(event, tuning, weights);
        if candidates.is_empty() {
            unplayable_event_ids.push(event.event_id);
        } else {
            playable_indices.push(idx);
            layers.push(candidates);
        }
    }

    let mut assigned_positions = vec![Vec::new(); events.len()];
    if layers.is_empty() {
        return Ok(OptimizedFingeringSolution {
            assigned_positions,
            total_cost: 0.0,
            max_fret_span_used: 0,
            hand_position_shifts: 0,
            unplayable_event_ids,
        });
    }

    let layer_count = layers.len();
    let mut dp_costs: Vec<Vec<f32>> = Vec::with_capacity(layer_count);
    let mut back_ptrs: Vec<Vec<usize>> = Vec::with_capacity(layer_count);

    let first_costs: Vec<f32> = layers[0].iter().map(|c| c.static_cost).collect();
    let first_ptrs = vec![0usize; layers[0].len()];
    dp_costs.push(first_costs);
    back_ptrs.push(first_ptrs);

    for step in 1..layer_count {
        let prev_layer = &layers[step - 1];
        let curr_layer = &layers[step];
        let prev_costs = &dp_costs[step - 1];
        let curr_event = &events[playable_indices[step]];
        let contiguous = playable_indices[step] == playable_indices[step - 1] + 1;
        let require_legato = contiguous && curr_event.prefer_legato_from_prev;

        let mut curr_costs = vec![f32::INFINITY; curr_layer.len()];
        let mut curr_ptrs = vec![0usize; curr_layer.len()];

        for (curr_idx, curr_state) in curr_layer.iter().enumerate() {
            let mut best_cost = f32::INFINITY;
            let mut best_prev = 0usize;

            for (prev_idx, prev_state) in prev_layer.iter().enumerate() {
                let trans = transition_cost(prev_state, curr_state, weights, require_legato);
                let total = prev_costs[prev_idx] + trans + curr_state.static_cost;
                if total + TIE_EPSILON < best_cost {
                    best_cost = total;
                    best_prev = prev_idx;
                }
            }

            curr_costs[curr_idx] = best_cost;
            curr_ptrs[curr_idx] = best_prev;
        }

        dp_costs.push(curr_costs);
        back_ptrs.push(curr_ptrs);
    }

    let last_costs = &dp_costs[layer_count - 1];
    let mut best_final_idx = 0usize;
    let mut best_final_cost = f32::INFINITY;
    for (idx, &cost) in last_costs.iter().enumerate() {
        if cost + TIE_EPSILON < best_final_cost {
            best_final_cost = cost;
            best_final_idx = idx;
        }
    }

    let mut chosen_states = vec![0usize; layer_count];
    chosen_states[layer_count - 1] = best_final_idx;
    for step in (1..layer_count).rev() {
        chosen_states[step - 1] = back_ptrs[step][chosen_states[step]];
    }

    let mut max_fret_span_used = 0u8;
    let mut hand_position_shifts = 0u32;
    let mut current_box_start: Option<u8> = None;
    let box_width = weights.max_comfortable_span.max(3);

    for (step, &state_idx) in chosen_states.iter().enumerate() {
        let state = &layers[step][state_idx];
        let event_idx = playable_indices[step];
        assigned_positions[event_idx] = state.positions.clone();
        if state.span > max_fret_span_used {
            max_fret_span_used = state.span;
        }
        if state.has_fretted {
            let state_max_fret = state.hand_anchor.saturating_add(state.span);
            if let Some(box_start) = current_box_start {
                let box_end = box_start.saturating_add(box_width.saturating_sub(1));
                if state.hand_anchor < box_start || state_max_fret > box_end {
                    hand_position_shifts = hand_position_shifts.saturating_add(1);
                    current_box_start = Some(state.hand_anchor);
                }
            } else {
                current_box_start = Some(state.hand_anchor);
            }
        }
    }

    Ok(OptimizedFingeringSolution {
        assigned_positions,
        total_cost: if best_final_cost.is_finite() {
            best_final_cost
        } else {
            0.0
        },
        max_fret_span_used,
        hand_position_shifts,
        unplayable_event_ids,
    })
}

fn build_candidates_for_event(
    event: &MidiFingeringInputEvent,
    tuning: &StringTuningProfile,
    weights: FingeringCostWeights,
) -> Vec<CandidateState> {
    let unique_pitches: Vec<u8> = event
        .pitches
        .iter()
        .copied()
        .collect::<BTreeSet<u8>>()
        .into_iter()
        .collect();

    if unique_pitches.len() > tuning.string_count() {
        return Vec::new();
    }

    if unique_pitches.len() == 1 {
        let pitch = unique_pitches[0];
        let mut out: Vec<CandidateState> = tuning
            .positions_for_pitch(pitch)
            .into_iter()
            .map(|pos| evaluate_candidate(vec![pos], tuning, weights))
            .collect();
        sort_and_trim_candidates(&mut out);
        return out;
    }

    let mut per_pitch_positions: Vec<Vec<FretPosition>> = Vec::with_capacity(unique_pitches.len());
    for &pitch in &unique_pitches {
        let positions = tuning.positions_for_pitch(pitch);
        if positions.is_empty() {
            return Vec::new();
        }
        per_pitch_positions.push(positions);
    }

    let tight_limit = weights.max_comfortable_span.max(4);
    let mut raw_combos = Vec::new();
    let mut current = Vec::with_capacity(unique_pitches.len());
    let mut used_strings = [false; MAX_GUITAR_STRINGS];

    search_chord_combinations(
        &per_pitch_positions,
        0,
        tuning.capo_fret,
        tight_limit,
        &mut used_strings,
        &mut current,
        &mut raw_combos,
    );

    if raw_combos.is_empty() {
        search_chord_combinations(
            &per_pitch_positions,
            0,
            tuning.capo_fret,
            8,
            &mut used_strings,
            &mut current,
            &mut raw_combos,
        );
    }

    let mut out: Vec<CandidateState> = raw_combos
        .into_iter()
        .map(|mut combo| {
            combo.sort();
            evaluate_candidate(combo, tuning, weights)
        })
        .collect();

    sort_and_trim_candidates(&mut out);
    out
}

fn search_chord_combinations(
    per_pitch_positions: &[Vec<FretPosition>],
    depth: usize,
    capo_fret: u8,
    span_limit: u8,
    used_strings: &mut [bool; MAX_GUITAR_STRINGS],
    current: &mut Vec<FretPosition>,
    out: &mut Vec<Vec<FretPosition>>,
) {
    if out.len() >= 192 {
        return;
    }
    if depth == per_pitch_positions.len() {
        out.push(current.clone());
        return;
    }
    for &pos in &per_pitch_positions[depth] {
        let s_idx = usize::from(pos.string_index);
        if s_idx >= MAX_GUITAR_STRINGS || used_strings[s_idx] {
            continue;
        }
        if !within_span_limit(current, pos, capo_fret, span_limit) {
            continue;
        }
        used_strings[s_idx] = true;
        current.push(pos);
        search_chord_combinations(
            per_pitch_positions,
            depth + 1,
            capo_fret,
            span_limit,
            used_strings,
            current,
            out,
        );
        current.pop();
        used_strings[s_idx] = false;
    }
}

fn within_span_limit(
    current: &[FretPosition],
    next: FretPosition,
    capo_fret: u8,
    span_limit: u8,
) -> bool {
    let mut min_f = u8::MAX;
    let mut max_f = 0u8;
    for pos in current.iter().copied().chain(std::iter::once(next)) {
        if pos.fret > capo_fret {
            if pos.fret < min_f {
                min_f = pos.fret;
            }
            if pos.fret > max_f {
                max_f = pos.fret;
            }
        }
    }
    if min_f == u8::MAX {
        true
    } else {
        max_f.saturating_sub(min_f) <= span_limit
    }
}

fn evaluate_candidate(
    positions: Vec<FretPosition>,
    tuning: &StringTuningProfile,
    weights: FingeringCostWeights,
) -> CandidateState {
    let capo = tuning.capo_fret;
    let mut min_fretted = u8::MAX;
    let mut max_fretted = 0u8;
    let mut fretted_sum = 0u32;
    let mut fretted_count = 0usize;
    let mut open_count = 0usize;
    let mut string_sum = 0u32;
    let mut min_string = u8::MAX;
    let mut max_string = 0u8;

    for pos in &positions {
        string_sum = string_sum.saturating_add(u32::from(pos.string_index));
        if pos.string_index < min_string {
            min_string = pos.string_index;
        }
        if pos.string_index > max_string {
            max_string = pos.string_index;
        }
        if pos.fret == capo {
            open_count = open_count.saturating_add(1);
        } else {
            fretted_count = fretted_count.saturating_add(1);
            fretted_sum = fretted_sum.saturating_add(u32::from(pos.fret));
            if pos.fret < min_fretted {
                min_fretted = pos.fret;
            }
            if pos.fret > max_fretted {
                max_fretted = pos.fret;
            }
        }
    }

    let has_fretted = fretted_count > 0;
    let span = if has_fretted {
        max_fretted.saturating_sub(min_fretted)
    } else {
        0
    };
    let hand_anchor = if has_fretted { min_fretted } else { capo };
    let avg_fret = if has_fretted {
        (fretted_sum as f32) / (fretted_count as f32)
    } else {
        f32::from(capo)
    };
    let avg_string = if positions.is_empty() {
        0.0
    } else {
        (string_sum as f32) / (positions.len() as f32)
    };

    let comfort = weights.max_comfortable_span;
    let span_cost = if span > comfort {
        let excess = f32::from(span - comfort);
        weights.fret_span_weight * (excess * excess * 4.5 + f32::from(span) * 0.3)
    } else {
        let soft_excess = f32::from(span.saturating_sub(3));
        weights.fret_span_weight * (soft_excess * soft_excess * 0.6 + f32::from(span) * 0.15)
    };

    let high_cost = weights.high_fret_penalty * (avg_fret - f32::from(capo)).max(0.0);
    let open_bonus = -weights.open_string_bonus * (open_count as f32);

    let pref_cost = if let Some(pref) = weights.preferred_hand_position {
        let effective_pref = pref.max(capo);
        let anchor_for_pref = if has_fretted { hand_anchor } else { capo };
        let dist = (f32::from(anchor_for_pref) - f32::from(effective_pref)).abs();
        0.45 * weights.position_shift_weight * dist
    } else {
        0.0
    };

    let mut ergo_penalty = 0.0_f32;
    if has_fretted {
        if fretted_count > 4 {
            let barre_count = positions.iter().filter(|p| p.fret == min_fretted).count();
            let fingers_needed = fretted_count.saturating_sub(barre_count).saturating_add(1);
            if fingers_needed > 4 {
                ergo_penalty += weights.ergonomics_penalty * 25.0 * ((fingers_needed - 4) as f32);
            } else {
                ergo_penalty += weights.ergonomics_penalty * 0.8;
            }
        }
        if min_fretted <= capo.saturating_add(3) && span >= 4 {
            ergo_penalty += weights.ergonomics_penalty * 0.45;
        }
    }
    if positions.len() >= 2 {
        let string_range = usize::from(max_string.saturating_sub(min_string)).saturating_add(1);
        let gaps = string_range.saturating_sub(positions.len());
        if gaps > 0 {
            ergo_penalty += weights.ergonomics_penalty * 0.35 * (gaps as f32);
        }
    }

    let static_cost = span_cost + high_cost + open_bonus + pref_cost + ergo_penalty;

    CandidateState {
        positions,
        static_cost,
        hand_anchor,
        has_fretted,
        span,
        avg_string,
    }
}

fn transition_cost(
    prev: &CandidateState,
    curr: &CandidateState,
    weights: FingeringCostWeights,
    require_legato: bool,
) -> f32 {
    if prev.positions.is_empty() || curr.positions.is_empty() {
        return 0.0;
    }

    let shift_dist = (f32::from(curr.hand_anchor) - f32::from(prev.hand_anchor)).abs();
    let shift_cost = if prev.has_fretted && curr.has_fretted {
        weights.position_shift_weight * shift_dist.powf(1.5)
    } else {
        weights.position_shift_weight * shift_dist * 0.2
    };

    let string_delta = (curr.avg_string - prev.avg_string).abs();
    let cross_cost = weights.string_cross_penalty * string_delta;

    let legato_cost = if require_legato {
        let shares_string = curr.positions.iter().any(|c| {
            prev.positions
                .iter()
                .any(|p| p.string_index == c.string_index)
        });
        if shares_string {
            LEGATO_MATCH_BONUS
        } else {
            LEGATO_MISMATCH_PENALTY
        }
    } else {
        0.0
    };

    shift_cost + cross_cost + legato_cost
}

fn sort_and_trim_candidates(candidates: &mut Vec<CandidateState>) {
    candidates.sort_by(|a, b| {
        a.static_cost
            .total_cmp(&b.static_cost)
            .then_with(|| a.positions.cmp(&b.positions))
    });
    if candidates.len() > MAX_CANDIDATES_PER_EVENT {
        candidates.truncate(MAX_CANDIDATES_PER_EVENT);
    }
}
