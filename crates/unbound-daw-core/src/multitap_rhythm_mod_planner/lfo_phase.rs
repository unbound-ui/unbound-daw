use super::patch_dto::{
    MODFX_PLANNER_MOD_STAGES, PlannerModEffectKind, PlannerModFxPatch, PlannerModStageSpec,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedModLfoPhase {
    pub rate_hz: f64,
    pub phase_inc_per_sample: f64,
    pub initial_phase_l_norm: f64,
    pub initial_phase_r_norm: f64,
}

pub fn plan_synced_lfo_phases(
    patch: &PlannerModFxPatch,
    bpm: f64,
    sample_rate: u32,
    transport_beat_pos: f64,
) -> [PlannedModLfoPhase; MODFX_PLANNER_MOD_STAGES] {
    let safe_bpm = if bpm.is_finite() && bpm > 0.0 {
        bpm
    } else {
        120.0
    };
    let safe_sr = f64::from(sample_rate.max(1));
    let safe_beat = if transport_beat_pos.is_finite() {
        transport_beat_pos
    } else {
        0.0
    };

    [
        plan_single_stage(&patch.mod_stages[0], safe_bpm, safe_sr, safe_beat),
        plan_single_stage(&patch.mod_stages[1], safe_bpm, safe_sr, safe_beat),
    ]
}

fn plan_single_stage(
    stage: &PlannerModStageSpec,
    bpm: f64,
    sample_rate: f64,
    transport_beat_pos: f64,
) -> PlannedModLfoPhase {
    let stereo_deg = if stage.stereo_phase_deg.is_finite() {
        f64::from(stage.stereo_phase_deg)
    } else {
        0.0
    };
    let stereo_offset = (stereo_deg / 360.0).rem_euclid(1.0);

    if !stage.enabled || stage.kind == PlannerModEffectKind::Bypass {
        return PlannedModLfoPhase {
            rate_hz: 0.0,
            phase_inc_per_sample: 0.0,
            initial_phase_l_norm: 0.0,
            initial_phase_r_norm: stereo_offset,
        };
    }

    let (rate_hz, initial_phase_l_norm) = if stage.tempo_sync {
        let cycle_beats = stage.sync_division.beats();
        let rate = (bpm / 60.0) / cycle_beats;
        let phase_l = (transport_beat_pos / cycle_beats).rem_euclid(1.0);
        (rate, phase_l)
    } else {
        let rate = if stage.rate_hz.is_finite() && stage.rate_hz >= 0.0 {
            f64::from(stage.rate_hz)
        } else {
            0.0
        };
        let elapsed_secs = transport_beat_pos * (60.0 / bpm);
        let phase_l = (elapsed_secs * rate).rem_euclid(1.0);
        (rate, phase_l)
    };

    let phase_inc_per_sample = rate_hz / sample_rate;
    let initial_phase_r_norm = (initial_phase_l_norm + stereo_offset).rem_euclid(1.0);

    PlannedModLfoPhase {
        rate_hz,
        phase_inc_per_sample,
        initial_phase_l_norm,
        initial_phase_r_norm,
    }
}
