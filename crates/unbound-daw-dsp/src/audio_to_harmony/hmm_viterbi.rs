use serde::{Deserialize, Serialize};

use super::beat_sync::{BeatChromaFrame, BeatSyncChromagram};
use super::chromagram::{CHROMA_BINS, l2_normalize_chroma};
use super::{
    ChordLabel, HarmonyAnalysisError, RecognizedChordQuality, compare_f64_deterministic,
    sanitize_f64,
};

pub const HMM_STATE_COUNT: usize = 73;
pub const HMM_TRIAD_STATE_COUNT: usize = 25;

const KS_MAJOR_PROFILE: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const KS_MINOR_PROFILE: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];
const MAJOR_SCALE_INTERVALS: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR_SCALE_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HmmConfig {
    pub include_sevenths: bool,
    pub self_transition_prob: f64,
    pub emission_temperature: f64,
    pub seventh_complexity_penalty: f64,
    pub no_chord_baseline_cosine: f64,
}

impl Default for HmmConfig {
    fn default() -> Self {
        Self {
            include_sevenths: true,
            self_transition_prob: 0.80,
            emission_temperature: 0.075,
            seventh_complexity_penalty: 0.28,
            no_chord_baseline_cosine: 0.52,
        }
    }
}

impl HmmConfig {
    pub fn validate(&self) -> Result<(), HarmonyAnalysisError> {
        if !self.self_transition_prob.is_finite()
            || self.self_transition_prob <= 0.0
            || self.self_transition_prob >= 1.0
        {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "self_transition_prob",
                reason: "must be finite and in (0.0, 1.0)",
            });
        }
        if !self.emission_temperature.is_finite() || self.emission_temperature <= 0.0 {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "emission_temperature",
                reason: "must be finite and > 0.0",
            });
        }
        if !self.seventh_complexity_penalty.is_finite() || self.seventh_complexity_penalty < 0.0 {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "seventh_complexity_penalty",
                reason: "must be finite and >= 0.0",
            });
        }
        if !self.no_chord_baseline_cosine.is_finite()
            || self.no_chord_baseline_cosine < 0.0
            || self.no_chord_baseline_cosine > 1.0
        {
            return Err(HarmonyAnalysisError::InvalidParameter {
                name: "no_chord_baseline_cosine",
                reason: "must be finite and in [0.0, 1.0]",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EstimatedKey {
    pub tonic: u8,
    pub is_minor: bool,
    pub correlation: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonyChordSegment {
    pub chord: ChordLabel,
    pub start_beat: usize,
    pub end_beat: usize,
    pub start_sample: usize,
    pub end_sample: usize,
    pub start_sec: f64,
    pub end_sec: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViterbiDecodeOutput {
    pub estimated_key: EstimatedKey,
    pub beat_states: Vec<usize>,
    pub beat_labels: Vec<ChordLabel>,
    pub beat_confidences: Vec<f64>,
    pub segments: Vec<HarmonyChordSegment>,
}

pub const fn state_to_chord_label(state: usize) -> ChordLabel {
    match state {
        0 => ChordLabel::NoChord,
        1..=12 => ChordLabel::chord((state - 1) as u8, RecognizedChordQuality::Major),
        13..=24 => ChordLabel::chord((state - 13) as u8, RecognizedChordQuality::Minor),
        25..=36 => ChordLabel::chord((state - 25) as u8, RecognizedChordQuality::Major7),
        37..=48 => ChordLabel::chord((state - 37) as u8, RecognizedChordQuality::Minor7),
        49..=60 => ChordLabel::chord((state - 49) as u8, RecognizedChordQuality::Dominant7),
        61..=72 => ChordLabel::chord((state - 61) as u8, RecognizedChordQuality::HalfDiminished7),
        _ => ChordLabel::NoChord,
    }
}

pub fn chord_template(label: ChordLabel) -> [f64; CHROMA_BINS] {
    let mut raw = [0.0_f64; CHROMA_BINS];
    let ChordLabel::Chord { root, quality } = label else {
        return raw;
    };
    let root_idx = usize::from(root % 12);
    let tone_weights: &[(u8, f64)] = match quality {
        RecognizedChordQuality::Major => &[(0, 1.0), (4, 0.85), (7, 0.80)],
        RecognizedChordQuality::Minor => &[(0, 1.0), (3, 0.85), (7, 0.80)],
        RecognizedChordQuality::Major7 => &[(0, 1.0), (4, 0.85), (7, 0.80), (11, 0.72)],
        RecognizedChordQuality::Minor7 => &[(0, 1.0), (3, 0.85), (7, 0.80), (10, 0.72)],
        RecognizedChordQuality::Dominant7 => &[(0, 1.0), (4, 0.85), (7, 0.80), (10, 0.72)],
        RecognizedChordQuality::HalfDiminished7 => &[(0, 1.0), (3, 0.85), (6, 0.80), (10, 0.72)],
    };

    for &(interval, weight) in tone_weights {
        let pc = (root_idx + usize::from(interval)) % CHROMA_BINS;
        raw[pc] += weight;
    }

    l2_normalize_chroma(raw)
}

pub fn estimate_global_key(beats: &[BeatChromaFrame]) -> EstimatedKey {
    let mut mean_chroma = [0.0_f64; CHROMA_BINS];
    let mut active_count = 0usize;
    for beat in beats {
        if !beat.is_silent {
            active_count += 1;
            for (pc, slot) in mean_chroma.iter_mut().enumerate() {
                *slot += sanitize_f64(beat.chroma[pc], 0.0);
            }
        }
    }

    if active_count == 0 {
        return EstimatedKey {
            tonic: 0,
            is_minor: false,
            correlation: 0.0,
        };
    }

    let inv_count = 1.0 / (active_count as f64);
    for slot in &mut mean_chroma {
        *slot *= inv_count;
    }

    let mut best_key = EstimatedKey {
        tonic: 0,
        is_minor: false,
        correlation: f64::NEG_INFINITY,
    };

    for tonic in 0..12u8 {
        for &(is_minor, profile) in &[(false, &KS_MAJOR_PROFILE), (true, &KS_MINOR_PROFILE)] {
            let mut rotated = [0.0_f64; CHROMA_BINS];
            for i in 0..CHROMA_BINS {
                rotated[(usize::from(tonic) + i) % CHROMA_BINS] = profile[i];
            }
            let corr = pearson_correlation(&mean_chroma, &rotated);
            if compare_f64_deterministic(corr, best_key.correlation).is_gt() {
                best_key = EstimatedKey {
                    tonic,
                    is_minor,
                    correlation: corr,
                };
            }
        }
    }

    EstimatedKey {
        tonic: best_key.tonic,
        is_minor: best_key.is_minor,
        correlation: sanitize_f64(best_key.correlation, 0.0).clamp(-1.0, 1.0),
    }
}

pub fn decode_viterbi_chords(
    beat_sync: &BeatSyncChromagram,
    config: &HmmConfig,
) -> Result<ViterbiDecodeOutput, HarmonyAnalysisError> {
    config.validate()?;
    let beats = &beat_sync.beats;
    let estimated_key = estimate_global_key(beats);

    if beats.is_empty() {
        return Ok(ViterbiDecodeOutput {
            estimated_key,
            beat_states: Vec::new(),
            beat_labels: Vec::new(),
            beat_confidences: Vec::new(),
            segments: Vec::new(),
        });
    }

    let num_states = if config.include_sevenths {
        HMM_STATE_COUNT
    } else {
        HMM_TRIAD_STATE_COUNT
    };

    let mut templates = Vec::with_capacity(num_states);
    for s in 0..num_states {
        templates.push(chord_template(state_to_chord_label(s)));
    }

    let log_trans = build_transition_log_matrix(num_states, estimated_key, config);
    let init_log_prob = -(num_states as f64).ln();

    let mut emissions: Vec<Vec<f64>> = Vec::with_capacity(beats.len());
    for beat in beats {
        emissions.push(compute_beat_emissions(beat, &templates, config));
    }

    let t_len = beats.len();
    let mut dp = vec![vec![f64::NEG_INFINITY; num_states]; t_len];
    let mut backptr = vec![vec![0usize; num_states]; t_len];

    for s in 0..num_states {
        dp[0][s] = init_log_prob + emissions[0][s];
    }

    for t in 1..t_len {
        for curr in 0..num_states {
            let mut best_prev = 0usize;
            let mut best_score = f64::NEG_INFINITY;
            for prev in 0..num_states {
                let candidate = dp[t - 1][prev] + log_trans[prev * num_states + curr];
                if compare_f64_deterministic(candidate, best_score).is_gt() {
                    best_score = candidate;
                    best_prev = prev;
                }
            }
            dp[t][curr] = best_score + emissions[t][curr];
            backptr[t][curr] = best_prev;
        }
    }

    let mut best_final_state = 0usize;
    let mut best_final_score = f64::NEG_INFINITY;
    for (s, &score) in dp[t_len - 1].iter().enumerate() {
        if compare_f64_deterministic(score, best_final_score).is_gt() {
            best_final_score = score;
            best_final_state = s;
        }
    }

    let mut beat_states = vec![0usize; t_len];
    beat_states[t_len - 1] = best_final_state;
    for t in (1..t_len).rev() {
        beat_states[t - 1] = backptr[t][beat_states[t]];
    }

    let mut beat_labels = Vec::with_capacity(t_len);
    let mut beat_margins = Vec::with_capacity(t_len);
    let mut beat_confidences = Vec::with_capacity(t_len);

    for t in 0..t_len {
        let chosen = beat_states[t];
        let label = state_to_chord_label(chosen);
        beat_labels.push(label);

        let chosen_emit = emissions[t][chosen];
        let mut runner_up = f64::NEG_INFINITY;
        for (s, &val) in emissions[t].iter().enumerate() {
            if s != chosen && compare_f64_deterministic(val, runner_up).is_gt() {
                runner_up = val;
            }
        }
        let margin = if runner_up.is_finite() {
            sanitize_f64(chosen_emit - runner_up, 0.0)
        } else {
            0.0
        };
        beat_margins.push(margin);
        beat_confidences.push(margin_to_confidence(
            margin,
            beats[t].is_silent && chosen == 0,
        ));
    }

    let segments = merge_segments(beats, &beat_states, &beat_labels, &beat_margins);

    Ok(ViterbiDecodeOutput {
        estimated_key,
        beat_states,
        beat_labels,
        beat_confidences,
        segments,
    })
}

fn compute_beat_emissions(
    beat: &BeatChromaFrame,
    templates: &[[f64; CHROMA_BINS]],
    config: &HmmConfig,
) -> Vec<f64> {
    let num_states = templates.len();
    let mut out = vec![0.0_f64; num_states];
    if beat.is_silent {
        out[0] = 0.0;
        for slot in out.iter_mut().skip(1) {
            *slot = -24.0;
        }
        return out;
    }

    let inv_tau = 1.0 / config.emission_temperature;
    out[0] = config.no_chord_baseline_cosine * inv_tau;

    for s in 1..num_states {
        let mut dot = 0.0_f64;
        for pc in 0..CHROMA_BINS {
            dot += sanitize_f64(beat.chroma[pc], 0.0) * templates[s][pc];
        }
        let label = state_to_chord_label(s);
        let penalty = match label {
            ChordLabel::Chord { quality, .. } if quality.is_seventh() => {
                config.seventh_complexity_penalty
            }
            _ => 0.0,
        };
        out[s] = sanitize_f64(dot * inv_tau - penalty, -24.0);
    }

    out
}

fn build_transition_log_matrix(
    num_states: usize,
    key: EstimatedKey,
    config: &HmmConfig,
) -> Vec<f64> {
    let mut matrix = vec![0.0_f64; num_states * num_states];
    let p_self = config.self_transition_prob;
    let p_change = 1.0 - p_self;
    let scale_mask = build_scale_mask(key);

    for prev in 0..num_states {
        let mut row_weights = vec![0.0_f64; num_states];
        let mut other_sum = 0.0_f64;
        let prev_label = state_to_chord_label(prev);

        for (curr, slot) in row_weights.iter_mut().enumerate() {
            if curr == prev {
                continue;
            }
            let curr_label = state_to_chord_label(curr);
            let weight = match (prev_label, curr_label) {
                (ChordLabel::NoChord, ChordLabel::Chord { .. }) => {
                    if is_chord_diatonic(curr_label, scale_mask) {
                        1.25
                    } else {
                        1.0
                    }
                }
                (ChordLabel::Chord { .. }, ChordLabel::NoChord) => 0.25,
                (
                    ChordLabel::Chord { root: r1, .. },
                    ChordLabel::Chord {
                        root: r2,
                        quality: q2,
                    },
                ) => {
                    let d5 = circle_of_fifths_distance(r1, r2);
                    let fifth_weight = (-0.22 * f64::from(d5)).exp();
                    let diatonic_bonus = if is_chord_diatonic(curr_label, scale_mask) {
                        1.20
                    } else {
                        1.0
                    };
                    let seventh_prior = if q2.is_seventh() { 0.85 } else { 1.0 };
                    fifth_weight * diatonic_bonus * seventh_prior
                }
                _ => 1.0,
            };
            *slot = weight;
            other_sum += weight;
        }

        for (curr, &weight) in row_weights.iter().enumerate() {
            let prob = if curr == prev {
                p_self
            } else if other_sum > 0.0 {
                p_change * (weight / other_sum)
            } else {
                p_change / ((num_states - 1).max(1) as f64)
            };
            matrix[prev * num_states + curr] = prob.max(1.0e-12).ln();
        }
    }

    matrix
}

fn build_scale_mask(key: EstimatedKey) -> u16 {
    let intervals = if key.is_minor {
        &MINOR_SCALE_INTERVALS
    } else {
        &MAJOR_SCALE_INTERVALS
    };
    let mut mask = 0u16;
    for &interval in intervals {
        let pc = (key.tonic + interval) % 12;
        mask |= 1u16 << pc;
    }
    mask
}

fn is_chord_diatonic(label: ChordLabel, scale_mask: u16) -> bool {
    let ChordLabel::Chord { root, quality } = label else {
        return false;
    };
    for &interval in quality.intervals() {
        let pc = (root + interval) % 12;
        if (scale_mask & (1u16 << pc)) == 0 {
            return false;
        }
    }
    true
}

fn circle_of_fifths_distance(pc_a: u8, pc_b: u8) -> u8 {
    let pos_a = (u16::from(pc_a % 12) * 7) % 12;
    let pos_b = (u16::from(pc_b % 12) * 7) % 12;
    let diff = pos_a.abs_diff(pos_b);
    diff.min(12 - diff) as u8
}

fn margin_to_confidence(margin: f64, is_silent_no_chord: bool) -> f64 {
    if is_silent_no_chord {
        return 0.99;
    }
    let clean = sanitize_f64(margin, 0.0);
    let sigmoid = 1.0 / (1.0 + (-1.8 * (clean - 0.10)).exp());
    sanitize_f64(sigmoid, 0.5).clamp(0.0, 1.0)
}

fn merge_segments(
    beats: &[BeatChromaFrame],
    beat_states: &[usize],
    beat_labels: &[ChordLabel],
    beat_margins: &[f64],
) -> Vec<HarmonyChordSegment> {
    if beats.is_empty() {
        return Vec::new();
    }

    let mut segments = Vec::new();
    let mut seg_start = 0usize;

    while seg_start < beats.len() {
        let label = beat_labels[seg_start];
        let state = beat_states[seg_start];
        let mut seg_end = seg_start + 1;
        let mut margin_sum = beat_margins[seg_start];
        let mut all_silent = beats[seg_start].is_silent;

        while seg_end < beats.len() && beat_labels[seg_end] == label {
            margin_sum += beat_margins[seg_end];
            all_silent = all_silent && beats[seg_end].is_silent;
            seg_end += 1;
        }

        let count = (seg_end - seg_start) as f64;
        let avg_margin = margin_sum / count;
        let confidence = margin_to_confidence(avg_margin, all_silent && state == 0);

        segments.push(HarmonyChordSegment {
            chord: label,
            start_beat: seg_start,
            end_beat: seg_end,
            start_sample: beats[seg_start].start_sample,
            end_sample: beats[seg_end - 1].end_sample,
            start_sec: beats[seg_start].start_sec,
            end_sec: beats[seg_end - 1].end_sec,
            confidence,
        });

        seg_start = seg_end;
    }

    segments
}

fn pearson_correlation(a: &[f64; CHROMA_BINS], b: &[f64; CHROMA_BINS]) -> f64 {
    let mean_a = a.iter().sum::<f64>() / (CHROMA_BINS as f64);
    let mean_b = b.iter().sum::<f64>() / (CHROMA_BINS as f64);
    let mut num = 0.0_f64;
    let mut den_a = 0.0_f64;
    let mut den_b = 0.0_f64;
    for i in 0..CHROMA_BINS {
        let da = a[i] - mean_a;
        let db = b[i] - mean_b;
        num += da * db;
        den_a += da * da;
        den_b += db * db;
    }
    let denom = (den_a * den_b).sqrt();
    if denom <= 1.0e-12 || !denom.is_finite() {
        return 0.0;
    }
    sanitize_f64(num / denom, 0.0)
}
