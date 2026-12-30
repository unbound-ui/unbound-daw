use serde::{Deserialize, Serialize};

use crate::dj_deck_model::{
    BeatFxType, CrossfaderCurve, DJ_STEM_EXTRA_FIELD_KEY, DJ_STEM_SCHEMA_VERSION,
    DeckTransportState, DjDeckModelError, DjStemStudioState, HotCueSlot, MAX_DJ_DECKS,
    QuantizeGrid as ModelQuantizeGrid, StemKind, compute_dj_stem_fingerprint_fnv1a64,
    load_dj_stem_state, save_dj_stem_state,
};
use crate::dj_sync_harmonic_planner::{
    CamelotKey, DeckSyncRequest, DeckSyncSolution, DjPlannerError, HarmonicMatchReport,
    QuantizeGrid as PlannerQuantizeGrid, SyncMode, TransitionAutomationPlan, TransitionPlanRequest,
    TransitionStyle, build_transition_automation_plan, evaluate_harmonic_compatibility,
    solve_deck_sync,
};
use crate::model::Project;

pub use crate::dj_deck_model::DeckSlot;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DjStemHealthReport {
    pub valid: bool,
    pub present_in_project: bool,
    pub extra_key: String,
    pub schema_version: u32,
    pub deck_count: usize,
    pub fingerprint_fnv1a64: u64,
    pub error_message: Option<String>,
}

pub fn load_project_dj_stem_state(
    project: &Project,
) -> Result<DjStemStudioState, DjDeckModelError> {
    load_dj_stem_state(project)
}

pub fn save_project_dj_stem_state(
    project: &mut Project,
    state: &DjStemStudioState,
) -> Result<u64, DjDeckModelError> {
    save_dj_stem_state(project, state)?;
    Ok(compute_dj_stem_fingerprint_fnv1a64(state))
}

pub fn store_project_dj_stem_optional(
    project: &mut Project,
    state: Option<&DjStemStudioState>,
) -> Result<(), DjDeckModelError> {
    match state {
        Some(studio_state) => save_dj_stem_state(project, studio_state),
        None => {
            project.extra_fields.remove(DJ_STEM_EXTRA_FIELD_KEY);
            Ok(())
        }
    }
}

pub fn project_dj_stem_fingerprint(project: &Project) -> Result<u64, DjDeckModelError> {
    let state = load_dj_stem_state(project)?;
    Ok(compute_dj_stem_fingerprint_fnv1a64(&state))
}

#[must_use]
pub fn dj_stem_health_check(project: &Project) -> DjStemHealthReport {
    let present_in_project = project.extra_fields.contains_key(DJ_STEM_EXTRA_FIELD_KEY);
    match load_dj_stem_state(project) {
        Ok(state) => {
            let fingerprint_fnv1a64 = compute_dj_stem_fingerprint_fnv1a64(&state);
            DjStemHealthReport {
                valid: state.decks.len() == MAX_DJ_DECKS && fingerprint_fnv1a64 != 0,
                present_in_project,
                extra_key: DJ_STEM_EXTRA_FIELD_KEY.to_owned(),
                schema_version: state.schema_version,
                deck_count: state.decks.len(),
                fingerprint_fnv1a64,
                error_message: None,
            }
        }
        Err(err) => DjStemHealthReport {
            valid: false,
            present_in_project,
            extra_key: DJ_STEM_EXTRA_FIELD_KEY.to_owned(),
            schema_version: DJ_STEM_SCHEMA_VERSION,
            deck_count: 0,
            fingerprint_fnv1a64: 0,
            error_message: Some(err.to_string()),
        },
    }
}

#[must_use]
pub const fn map_quantize_grid_to_planner(grid: ModelQuantizeGrid) -> PlannerQuantizeGrid {
    match grid {
        ModelQuantizeGrid::Off => PlannerQuantizeGrid::Off,
        ModelQuantizeGrid::Beat1Over4 => PlannerQuantizeGrid::BeatQuarter,
        ModelQuantizeGrid::Beat1Over2 => PlannerQuantizeGrid::BeatHalf,
        ModelQuantizeGrid::Beat1 => PlannerQuantizeGrid::Beat1,
        ModelQuantizeGrid::Bar1 => PlannerQuantizeGrid::Bar1,
    }
}

pub fn solve_studio_deck_sync(
    state: &DjStemStudioState,
    target_deck: DeckSlot,
    mode: SyncMode,
    sample_rate_hz: u32,
) -> Result<DeckSyncSolution, DjPlannerError> {
    let deck = state
        .decks
        .get(&target_deck)
        .ok_or(DjPlannerError::InvalidParameter {
            field: "target_deck",
            reason: "missing target deck slot in studio state",
        })?;
    let master_slot = state.master_deck.unwrap_or(DeckSlot::A);
    let master_deck = state.decks.get(&master_slot).unwrap_or(deck);

    let master_bpm = f64::from(state.master_bpm_milli) / 1000.0;
    let deck_bpm_milli = deck.effective_bpm_milli().unwrap_or(state.master_bpm_milli);
    let deck_bpm = f64::from(deck_bpm_milli) / 1000.0;

    let master_beat = master_deck
        .beatgrid
        .sample_to_beat(master_deck.playhead_sample)
        .unwrap_or(0.0);
    let deck_beat = deck
        .beatgrid
        .sample_to_beat(deck.playhead_sample)
        .unwrap_or(0.0);
    let master_phase = master_beat.rem_euclid(1.0);
    let deck_phase = deck_beat.rem_euclid(1.0);

    let beats_per_bar = deck
        .beatgrid
        .anchors
        .first()
        .map_or(4, |anchor| anchor.beats_per_bar.max(1));

    let mut request = DeckSyncRequest::new(
        mode,
        master_bpm,
        deck_bpm,
        master_phase,
        deck_phase,
        sample_rate_hz,
        deck.playhead_sample,
    );
    request.quantize_grid = if deck.quantize_enabled {
        map_quantize_grid_to_planner(deck.quantize_grid)
    } else {
        PlannerQuantizeGrid::Off
    };
    request.beats_per_bar = beats_per_bar;
    solve_deck_sync(&request)
}

pub fn plan_studio_transition(
    state: &DjStemStudioState,
    style: TransitionStyle,
    duration_beats: u32,
    start_sample: u64,
    sample_rate_hz: u32,
) -> Result<TransitionAutomationPlan, DjPlannerError> {
    let bpm = f64::from(state.master_bpm_milli) / 1000.0;
    let req = TransitionPlanRequest::new(style, sample_rate_hz, bpm, duration_beats, start_sample);
    build_transition_automation_plan(&req)
}

#[must_use]
pub fn evaluate_studio_harmonic_pair(from: CamelotKey, to: CamelotKey) -> HarmonicMatchReport {
    evaluate_harmonic_compatibility(from, to)
}

#[must_use]
pub fn showcase_dj_stem_studio_state() -> DjStemStudioState {
    let mut state = DjStemStudioState {
        master_deck: Some(DeckSlot::A),
        master_bpm_milli: 128_000,
        crossfader_position: 0.42,
        crossfader_curve: CrossfaderCurve::ConstantPower,
        cue_master_mix: 0.35,
        ..Default::default()
    };

    if let Some(deck_a) = state.decks.get_mut(&DeckSlot::A) {
        deck_a.transport = DeckTransportState::Playing;
        deck_a.playhead_sample = 48_000 * 16;
        deck_a.key_lock_enabled = true;
        deck_a.sync_enabled = true;
        deck_a.mixer.channel_fader = 0.92;
        deck_a.mixer.pfl_cue_enabled = false;
        deck_a.mixer.beat_fx.effect = BeatFxType::BeatEcho;
        deck_a.mixer.beat_fx.enabled = true;
        deck_a.mixer.beat_fx.wet_mix = 0.32;
        let _ = deck_a.cues_loops.set_hot_cue(HotCueSlot {
            index: 0,
            label: "前奏入拍".to_owned(),
            start_sample: 0,
            loop_end_sample: None,
            color_role_index: 0,
        });
        let _ = deck_a.cues_loops.set_hot_cue(HotCueSlot {
            index: 1,
            label: "副歌爆发".to_owned(),
            start_sample: 48_000 * 16,
            loop_end_sample: Some(48_000 * 24),
            color_role_index: 2,
        });
    }

    if let Some(deck_b) = state.decks.get_mut(&DeckSlot::B) {
        deck_b.transport = DeckTransportState::Playing;
        deck_b.playhead_sample = 48_000 * 8;
        deck_b.key_lock_enabled = true;
        deck_b.sync_enabled = true;
        deck_b.mixer.channel_fader = 0.86;
        deck_b.mixer.pfl_cue_enabled = true;
        if let Some(bass) = deck_b.mixer.stems.get_mut(&StemKind::Bass) {
            bass.gain = 0.25;
        }
        if let Some(vocals) = deck_b.mixer.stems.get_mut(&StemKind::Vocals) {
            vocals.gain = 1.15;
            vocals.fx_send_enabled = true;
        }
    }

    if let Some(deck_c) = state.decks.get_mut(&DeckSlot::C) {
        deck_c.transport = DeckTransportState::Paused;
        deck_c.key_lock_enabled = true;
        deck_c.mixer.channel_fader = 0.72;
        if let Some(drums) = deck_c.mixer.stems.get_mut(&StemKind::Drums) {
            drums.gain = 1.1;
        }
    }

    if let Some(deck_d) = state.decks.get_mut(&DeckSlot::D) {
        deck_d.transport = DeckTransportState::Stopped;
        deck_d.key_lock_enabled = true;
        deck_d.mixer.channel_fader = 0.68;
        if let Some(other) = deck_d.mixer.stems.get_mut(&StemKind::Other) {
            other.gain = 0.9;
        }
    }

    state
}
