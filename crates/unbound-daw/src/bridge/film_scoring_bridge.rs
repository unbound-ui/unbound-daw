use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::film_hitpoint_solver::{HitPointImportance, HitPointMarker};
use unbound_daw_core::film_scoring_studio_bridge::{
    FilmScoringStudioState, frame_rate_as_f64, set_studio_frame_rate, solve_studio_tempo_candidates,
};
use unbound_daw_core::film_timecode::{ALL_FILM_FRAME_RATES, FilmFrameRate, SubframeMode};
use unbound_daw_dsp::film_cue_audio_dsp::CueBlockTelemetry;

use crate::views::film_conformer_cuesheet_ui::{
    FilmConformerCuesheetState, FilmConformerPanelAction,
};
use crate::views::film_timeline_ruler_ui::{
    FilmHitPointVm, FilmTimelineRulerAction, FilmTimelineRulerState, PunchFlashState,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilmScoringTelemetrySnapshot {
    pub playhead_sample: u64,
    pub last_ltc_frame: u64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub active_two_pops: u32,
    pub active_streamers: u32,
    pub active_clicks: u32,
    pub ltc_locked: bool,
    pub generation: u64,
}

impl Default for FilmScoringTelemetrySnapshot {
    fn default() -> Self {
        Self {
            playhead_sample: 0,
            last_ltc_frame: 0,
            peak_l: 0.0,
            peak_r: 0.0,
            active_two_pops: 0,
            active_streamers: 0,
            active_clicks: 0,
            ltc_locked: false,
            generation: 0,
        }
    }
}

pub struct FilmScoringLockFreeBridge {
    playhead_sample: AtomicU64,
    frame_rate_index: AtomicU8,
    subframe_mode_index: AtomicU8,
    frame_offset: AtomicI64,
    ltc_enabled: AtomicBool,
    ltc_locked: AtomicBool,
    streamer_enabled: AtomicBool,
    punch_enabled: AtomicBool,
    click_enabled: AtomicBool,
    active_bpm_bits: AtomicU32,
    ltc_gain_bits: AtomicU32,
    cue_gain_bits: AtomicU32,
    last_ltc_frame: AtomicU64,
    peak_l_bits: AtomicU32,
    peak_r_bits: AtomicU32,
    active_two_pops: AtomicU32,
    active_streamers: AtomicU32,
    active_clicks: AtomicU32,
    generation: AtomicU64,
}

impl Default for FilmScoringLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl FilmScoringLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            playhead_sample: AtomicU64::new(0),
            frame_rate_index: AtomicU8::new(1),
            subframe_mode_index: AtomicU8::new(0),
            frame_offset: AtomicI64::new(0),
            ltc_enabled: AtomicBool::new(true),
            ltc_locked: AtomicBool::new(true),
            streamer_enabled: AtomicBool::new(true),
            punch_enabled: AtomicBool::new(true),
            click_enabled: AtomicBool::new(true),
            active_bpm_bits: AtomicU32::new(120.0_f32.to_bits()),
            ltc_gain_bits: AtomicU32::new(0.35_f32.to_bits()),
            cue_gain_bits: AtomicU32::new(0.55_f32.to_bits()),
            last_ltc_frame: AtomicU64::new(0),
            peak_l_bits: AtomicU32::new(0.0_f32.to_bits()),
            peak_r_bits: AtomicU32::new(0.0_f32.to_bits()),
            active_two_pops: AtomicU32::new(0),
            active_streamers: AtomicU32::new(0),
            active_clicks: AtomicU32::new(0),
            generation: AtomicU64::new(0),
        }
    }

    pub fn push_studio_state(&self, state: &FilmScoringStudioState) {
        let rate_idx = frame_rate_to_index(state.settings.frame_rate);
        let sf_idx = match state.settings.subframe_mode {
            SubframeMode::Bit80 => 0,
            SubframeMode::Hundred => 1,
        };
        self.frame_rate_index.store(rate_idx, Ordering::Relaxed);
        self.subframe_mode_index.store(sf_idx, Ordering::Relaxed);
        self.frame_offset
            .store(state.settings.frame_offset, Ordering::Relaxed);
        self.ltc_enabled.store(state.ltc_enabled, Ordering::Relaxed);
        self.streamer_enabled
            .store(state.streamer_enabled, Ordering::Relaxed);
        self.punch_enabled
            .store(state.punch_enabled, Ordering::Relaxed);
        self.click_enabled
            .store(state.click_enabled, Ordering::Relaxed);
        let bpm = if state.active_bpm.is_finite() {
            (state.active_bpm as f32).clamp(20.0, 300.0)
        } else {
            120.0
        };
        let ltc_gain = if state.ltc_gain.is_finite() {
            state.ltc_gain.clamp(0.0, 1.0)
        } else {
            0.35
        };
        let cue_gain = if state.cue_gain.is_finite() {
            state.cue_gain.clamp(0.0, 1.0)
        } else {
            0.55
        };
        self.active_bpm_bits.store(bpm.to_bits(), Ordering::Relaxed);
        self.ltc_gain_bits
            .store(ltc_gain.to_bits(), Ordering::Relaxed);
        self.cue_gain_bits
            .store(cue_gain.to_bits(), Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::Release);
    }

    pub fn publish_rt_telemetry(&self, playhead_sample: u64, telemetry: &CueBlockTelemetry) {
        self.playhead_sample
            .store(playhead_sample, Ordering::Relaxed);
        self.last_ltc_frame
            .store(telemetry.last_ltc_frame, Ordering::Relaxed);
        let peak_l = if telemetry.peak_l.is_finite() {
            telemetry.peak_l.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let peak_r = if telemetry.peak_r.is_finite() {
            telemetry.peak_r.clamp(0.0, 2.0)
        } else {
            0.0
        };
        self.peak_l_bits.store(peak_l.to_bits(), Ordering::Relaxed);
        self.peak_r_bits.store(peak_r.to_bits(), Ordering::Relaxed);
        self.active_two_pops
            .store(telemetry.active_two_pops as u32, Ordering::Relaxed);
        self.active_streamers
            .store(telemetry.active_streamers as u32, Ordering::Relaxed);
        self.active_clicks
            .store(telemetry.active_clicks as u32, Ordering::Relaxed);
        self.ltc_locked
            .store(self.ltc_enabled.load(Ordering::Relaxed), Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn read_telemetry_snapshot(&self) -> FilmScoringTelemetrySnapshot {
        let generation = self.generation.load(Ordering::Acquire);
        FilmScoringTelemetrySnapshot {
            playhead_sample: self.playhead_sample.load(Ordering::Relaxed),
            last_ltc_frame: self.last_ltc_frame.load(Ordering::Relaxed),
            peak_l: f32::from_bits(self.peak_l_bits.load(Ordering::Relaxed)),
            peak_r: f32::from_bits(self.peak_r_bits.load(Ordering::Relaxed)),
            active_two_pops: self.active_two_pops.load(Ordering::Relaxed),
            active_streamers: self.active_streamers.load(Ordering::Relaxed),
            active_clicks: self.active_clicks.load(Ordering::Relaxed),
            ltc_locked: self.ltc_locked.load(Ordering::Relaxed),
            generation,
        }
    }

    #[must_use]
    pub fn current_frame_rate(&self) -> FilmFrameRate {
        let idx = usize::from(self.frame_rate_index.load(Ordering::Acquire));
        ALL_FILM_FRAME_RATES
            .get(idx)
            .copied()
            .unwrap_or(FilmFrameRate::Fps24)
    }

    #[must_use]
    pub fn current_active_bpm(&self) -> f32 {
        f32::from_bits(self.active_bpm_bits.load(Ordering::Acquire))
    }

    #[must_use]
    pub fn current_frame_offset(&self) -> i64 {
        self.frame_offset.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }
}

fn frame_rate_to_index(rate: FilmFrameRate) -> u8 {
    for (idx, candidate) in ALL_FILM_FRAME_RATES.iter().enumerate() {
        if *candidate == rate {
            return idx as u8;
        }
    }
    1
}

pub fn sync_film_views_from_studio_state(
    studio: &FilmScoringStudioState,
    ruler: &mut FilmTimelineRulerState,
    conformer: &mut FilmConformerCuesheetState,
) {
    ruler.frame_rate = studio.settings.frame_rate;
    ruler.subframe_mode = studio.settings.subframe_mode;
    ruler.frame_offset = studio.settings.frame_offset;
    ruler.ltc_locked = studio.ltc_enabled;
    ruler.streamer_enabled = studio.streamer_enabled;
    ruler.punch_enabled = studio.punch_enabled;
    ruler.streamer_duration_seconds = (studio.streamer_duration_ms / 1000.0) as f32;
    ruler.hitpoints = studio
        .hitpoints
        .iter()
        .map(|hp| FilmHitPointVm {
            id: hp.id.clone(),
            title: hp.title.clone(),
            frame_index: hp.frame_index,
            importance: hp.importance,
            locked: hp.locked,
            force_downbeat: hp.force_downbeat,
        })
        .collect();
    if let Some(first) = ruler.hitpoints.first()
        && ruler.selected_hitpoint_id.is_none()
    {
        ruler.selected_hitpoint_id = Some(first.id.clone());
    }

    let candidates = solve_studio_tempo_candidates(studio).unwrap_or_default();
    let theme_id = conformer.theme_id;
    let export_format = conformer.export_format;
    let mut rebuilt = FilmConformerCuesheetState::from_solver_outputs(
        theme_id,
        frame_rate_as_f64(studio.settings.frame_rate),
        studio.settings.frame_rate.is_drop_frame(),
        studio.hitpoints.len(),
        &candidates,
        studio.cue_sheet.clone(),
    );
    rebuilt.export_format = export_format;
    rebuilt.recompute_export_and_compliance();
    *conformer = rebuilt;
}

pub fn apply_ruler_action_to_studio_state(
    studio: &mut FilmScoringStudioState,
    ruler: &mut FilmTimelineRulerState,
    action: &FilmTimelineRulerAction,
) {
    ruler.apply_action(action.clone());
    match action {
        FilmTimelineRulerAction::SelectFrameRate(rate) => {
            let _ = set_studio_frame_rate(studio, *rate);
        }
        FilmTimelineRulerAction::CycleFrameRate => {
            let _ = set_studio_frame_rate(studio, ruler.frame_rate);
        }
        FilmTimelineRulerAction::ToggleSubframeMode => {
            studio.settings.subframe_mode = ruler.subframe_mode;
            studio.settings.session_start_tc.subframe_mode = ruler.subframe_mode;
        }
        FilmTimelineRulerAction::AdjustFrameOffset(_) => {
            studio.settings.frame_offset = ruler.frame_offset;
        }
        FilmTimelineRulerAction::ToggleStreamer(enabled) => {
            studio.streamer_enabled = *enabled;
        }
        FilmTimelineRulerAction::TogglePunch(enabled) => {
            studio.punch_enabled = *enabled;
        }
        FilmTimelineRulerAction::ToggleLtcLock(enabled) => {
            studio.ltc_enabled = *enabled;
        }
        FilmTimelineRulerAction::AddHitPointAtPlayhead => {
            let fps = frame_rate_as_f64(studio.settings.frame_rate);
            let next_idx = studio.hitpoints.len() + 1;
            let frame_index = ruler.playhead_frame;
            let time_seconds = if fps > 0.0 {
                frame_index as f64 / fps
            } else {
                0.0
            };
            studio.hitpoints.push(HitPointMarker {
                id: format!("hp_{next_idx:02}"),
                title: format!("切点 {next_idx}"),
                time_seconds,
                frame_index,
                importance: HitPointImportance::Major,
                weight_override: None,
                force_downbeat: false,
                locked: true,
                notes: String::new(),
            });
        }
        FilmTimelineRulerAction::DragHitPointFrame { id, frame_index } => {
            let fps = frame_rate_as_f64(studio.settings.frame_rate);
            for hp in &mut studio.hitpoints {
                if hp.id == *id {
                    hp.frame_index = *frame_index;
                    hp.time_seconds = if fps > 0.0 {
                        *frame_index as f64 / fps
                    } else {
                        0.0
                    };
                }
            }
        }
        FilmTimelineRulerAction::ToggleHitPointLock(id) => {
            for hp in &mut studio.hitpoints {
                if hp.id == *id {
                    hp.locked = !hp.locked;
                }
            }
        }
        FilmTimelineRulerAction::ToggleHitPointDownbeat(id) => {
            for hp in &mut studio.hitpoints {
                if hp.id == *id {
                    hp.force_downbeat = !hp.force_downbeat;
                }
            }
        }
        FilmTimelineRulerAction::SeekPlayheadFrame(_)
        | FilmTimelineRulerAction::SelectHitPoint(_) => {}
    }
}

pub fn apply_conformer_action_to_studio_state(
    studio: &mut FilmScoringStudioState,
    conformer: &mut FilmConformerCuesheetState,
    action: &FilmConformerPanelAction,
) {
    let next = conformer.apply_action(action);
    if let FilmConformerPanelAction::AdoptCandidate(_) = action
        && let Some(adopted) = next.adopted_candidate()
    {
        studio.active_bpm = adopted.bpm;
        studio.active_meter = adopted.meter;
        for entry in &mut studio.cue_sheet.entries {
            entry.bpm = adopted.bpm;
            entry.meter = adopted.meter;
        }
    }
    if let FilmConformerPanelAction::ToggleDropFrame = action {
        let target_rate = if next.drop_frame {
            FilmFrameRate::Fps29_97Drop
        } else {
            FilmFrameRate::Fps29_97NonDrop
        };
        let _ = set_studio_frame_rate(studio, target_rate);
    }
    *conformer = next;
}

pub fn feed_cue_telemetry_to_timeline(
    telemetry: &CueBlockTelemetry,
    ruler: &mut FilmTimelineRulerState,
) {
    ruler.playhead_frame = telemetry.last_ltc_frame;
    if telemetry.active_two_pops > 0 {
        ruler.punch_state = PunchFlashState::Flashing { intensity: 1.0 };
    } else if telemetry.active_streamers > 0 {
        ruler.punch_state = PunchFlashState::PreRoll {
            remaining_frames: 12,
        };
    } else {
        ruler.punch_state = PunchFlashState::Idle;
    }
}
