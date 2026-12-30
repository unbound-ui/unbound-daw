use unbound_daw_core::algorithmic_polyrhythm_model::{
    AlgorithmicPolyrhythmStudioState, LSystemGrammarSpec, MarkovMatrixSpec,
};
use unbound_daw_core::algorithmic_variation_solver::clip_baker::CompiledPolyrhythmTable;
use unbound_daw_core::polyrhythm_studio_bridge::{PolyrhythmBridgeError, plan_studio_bars};
use unbound_daw_core::tempo_map::TempoMap;

use crate::polyrhythm_midi_gen_dsp::{
    CompiledLSystemBuffer, CompiledLane, CompiledMarkovTable, CompiledStep, CompiledStudioSnapshot,
    LSystemSymbol, MAX_LANES, MAX_LSYSTEM_SYMBOLS, MAX_MARKOV_STATES, MAX_STEPS, PolymeterRatio,
    sanitize_bpm,
};

fn char_to_lsystem_symbol(ch: char) -> Option<LSystemSymbol> {
    match ch {
        'F' | 'G' => Some(LSystemSymbol::Trigger),
        '.' => Some(LSystemSymbol::Rest),
        '+' => Some(LSystemSymbol::PitchUp),
        '-' => Some(LSystemSymbol::PitchDown),
        '!' => Some(LSystemSymbol::Accent),
        '[' => Some(LSystemSymbol::Push),
        ']' => Some(LSystemSymbol::Pop),
        '>' => Some(LSystemSymbol::GateDouble),
        '<' => Some(LSystemSymbol::GateHalf),
        _ => None,
    }
}

#[must_use]
pub fn compile_lsystem_buffer_from_model(spec: &LSystemGrammarSpec) -> CompiledLSystemBuffer {
    let expanded = spec.expand_bounded().unwrap_or_else(|_| spec.axiom.clone());
    let mut symbols = [LSystemSymbol::Trigger; MAX_LSYSTEM_SYMBOLS];
    let mut len = 0usize;
    for ch in expanded.chars() {
        if len >= MAX_LSYSTEM_SYMBOLS {
            break;
        }
        if let Some(sym) = char_to_lsystem_symbol(ch) {
            symbols[len] = sym;
            len += 1;
        }
    }
    let accent_boost = ((spec.turtle.velocity_gain * 16.0).round() as u8).min(64);
    CompiledLSystemBuffer::from_slice(&symbols[..len], spec.turtle.degree_step, accent_boost)
}

#[must_use]
pub fn compile_markov_table_from_model(spec: &MarkovMatrixSpec) -> CompiledMarkovTable {
    let state_count = spec.state_count.clamp(1, MAX_MARKOV_STATES as u8);
    let mut offsets = [0_i8; MAX_MARKOV_STATES];
    let count_usize = usize::from(state_count);
    for (idx, slot) in offsets.iter_mut().enumerate().take(count_usize) {
        let centered = (idx as i32) - ((count_usize as i32) / 2);
        *slot = (centered * 2).clamp(-24, 24) as i8;
    }

    let mut weights = [[0.0_f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES];
    for (r, row_weights) in weights.iter_mut().enumerate().take(count_usize) {
        if let Ok(norm) = spec.normalize_row(r as u8) {
            for (c, &w) in norm.iter().enumerate().take(count_usize) {
                row_weights[c] = w;
            }
        }
    }

    CompiledMarkovTable::from_weights(state_count, offsets, weights)
}

#[must_use]
pub fn compile_dsp_snapshot_from_studio(
    state: &AlgorithmicPolyrhythmStudioState,
    compiled_table: &CompiledPolyrhythmTable,
    bpm: f64,
    revision: u64,
) -> CompiledStudioSnapshot {
    let mut lanes = [CompiledLane::default(); MAX_LANES];
    let lane_count = usize::from(compiled_table.lane_count).min(MAX_LANES);
    let any_solo = state.lanes.iter().any(|l| l.solo);

    let mut primary_markov = CompiledMarkovTable::default();
    let mut primary_lsystem = CompiledLSystemBuffer::default();
    let mut markov_bound = false;
    let mut lsystem_bound = false;

    for idx in 0..lane_count {
        let table_lane = &compiled_table.lanes[idx];
        let model_lane = state
            .lanes
            .iter()
            .find(|l| l.lane_id == table_lane.lane_index)
            .or_else(|| state.lanes.get(idx));

        let mut steps = [CompiledStep::default(); MAX_STEPS];
        let step_count = table_lane.step_count.clamp(1, MAX_STEPS as u8);

        let (enabled, muted, base_pitch, swing, microtiming_ms, markov_enabled, lsystem_enabled) =
            if let Some(ml) = model_lane {
                let eff_muted = if any_solo {
                    !ml.solo || ml.muted || !ml.enabled
                } else {
                    ml.muted || !ml.enabled
                };
                let has_markov = !ml.markov.transitions.is_empty();
                let has_lsystem = ml.lsystem.rules.iter().any(|r| r.enabled);
                if has_markov && !markov_bound {
                    primary_markov = compile_markov_table_from_model(&ml.markov);
                    markov_bound = true;
                }
                if has_lsystem && !lsystem_bound {
                    primary_lsystem = compile_lsystem_buffer_from_model(&ml.lsystem);
                    lsystem_bound = true;
                }
                (
                    ml.enabled,
                    eff_muted,
                    ml.base_pitch.min(127),
                    (ml.humanize.swing_amount * 0.5).clamp(0.0, 0.5),
                    ml.humanize.micro_timing_ms,
                    has_markov,
                    has_lsystem,
                )
            } else {
                (true, table_lane.muted, 60, 0.0, 0.0, false, false)
            };

        for s in 0..usize::from(step_count) {
            let active = table_lane.pulses[s] != 0;
            let prob = f32::from(table_lane.probabilities_permille[s]) / 1000.0;
            steps[s] = CompiledStep {
                active,
                pitch: table_lane.pitches[s].min(127),
                velocity: table_lane.velocities[s].clamp(1, 127),
                probability: prob.clamp(0.0, 1.0),
                gate_ratio: if table_lane.accents[s] != 0 {
                    0.65
                } else {
                    0.5
                },
                microtiming_ms,
                ratchet_count: table_lane.ratchets[s].clamp(1, 4),
                markov_pitch_enabled: markov_enabled,
                lsystem_mod_enabled: lsystem_enabled,
            };
        }

        lanes[idx] = CompiledLane {
            enabled,
            muted,
            mono_legato: false,
            step_count,
            rotation: 0,
            ratio: PolymeterRatio::new(table_lane.ratio_num, table_lane.ratio_den),
            base_pitch,
            min_pitch: state.scale.min_pitch.min(state.scale.max_pitch),
            max_pitch: state.scale.max_pitch.min(127),
            swing,
            steps,
        };
    }

    CompiledStudioSnapshot {
        revision,
        bpm: sanitize_bpm(bpm),
        lanes,
        markov: primary_markov,
        lsystem: primary_lsystem,
    }
    .sanitized()
}

pub fn compile_dsp_snapshot_from_core_state(
    state: &AlgorithmicPolyrhythmStudioState,
    tempo_map: &TempoMap,
    bpm: f64,
    revision: u64,
) -> Result<CompiledStudioSnapshot, PolyrhythmBridgeError> {
    let planned = plan_studio_bars(state, 0, 0, tempo_map)?;
    Ok(compile_dsp_snapshot_from_studio(
        state,
        &planned.compiled_table,
        bpm,
        revision,
    ))
}
