use std::collections::BTreeMap;

use thiserror::Error;
use unbound_daw_audio::recording_engine::{
    InputMonitorMode, InputMonitorRouter, MonitorTransportState, RecordingEngineError,
};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::recording_pipeline::{
    CompCrossfadeCurve, CompSeamConfig, LatencyCompensationPlan, OrphanAuditReport, PunchConfig,
    RecordingLatencyConfig, RecordingPhase, RecordingPipelineError, RecordingTransportFsm,
    TakePoolEntry, TakePoolRegistry, MAX_SEAM_DURATION_MS, MIN_SEAM_DURATION_MS,
};
use unbound_daw_dsp::recording_dsp::{
    CompSeamCurve, MetronomeMode, MetronomeSoundPreset, TunerReading,
};

use crate::views::recording_studio::state::{
    CompAlternativeSlot, CompLanePreview, CompSeamCurveUi, MetronomePresetUi, MonitorModeUi,
    RecordingPhaseUi, RecordingStudioAction, RecordingStudioState, TakePoolItemUi,
};

const DEFAULT_PRE_ROLL_BARS: u8 = 0;
const DEFAULT_POST_ROLL_BARS: u8 = 0;
const DEFAULT_COUNT_IN_BARS: u8 = 0;
const DEFAULT_PUNCH_OUT_TICK: u64 = 3_840;
const DEFAULT_BEATS_PER_BAR: u8 = 4;
const DEFAULT_BPM: f64 = 120.0;
const DEFAULT_METRONOME_VOLUME: f32 = 0.75;
const DEFAULT_SEAM_DURATION_MS: f64 = 12.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RecordingStudioBridgeError {
    #[error(transparent)]
    Pipeline(#[from] RecordingPipelineError),
    #[error(transparent)]
    Engine(#[from] RecordingEngineError),
    #[error("invalid recording studio bridge parameter '{name}': {reason}")]
    InvalidParameter { name: &'static str, reason: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingTakeRecord {
    pub take_number: u32,
    pub asset_id: AudioAssetId,
    pub track_id: TrackId,
    pub pass_index: u32,
    pub label: String,
    pub frame_count: u64,
    pub peak_dbfs: f64,
    pub clipped: bool,
    pub recorded_timestamp_ms: u64,
    pub compensation: LatencyCompensationPlan,
}

#[must_use]
pub const fn map_phase_core_to_ui(phase: RecordingPhase) -> RecordingPhaseUi {
    match phase {
        RecordingPhase::Idle => RecordingPhaseUi::Idle,
        RecordingPhase::Armed => RecordingPhaseUi::Armed,
        RecordingPhase::CountIn { .. } => RecordingPhaseUi::CountIn,
        RecordingPhase::PreRoll { .. } => RecordingPhaseUi::PreRoll,
        RecordingPhase::PunchWait => RecordingPhaseUi::PunchWait,
        RecordingPhase::Recording { .. } => RecordingPhaseUi::Recording,
        RecordingPhase::PostRoll { .. } => RecordingPhaseUi::PostRoll,
        RecordingPhase::Finalizing => RecordingPhaseUi::Finalizing,
    }
}

#[must_use]
pub const fn map_monitor_mode_ui_to_engine(mode: MonitorModeUi) -> InputMonitorMode {
    match mode {
        MonitorModeUi::Off => InputMonitorMode::Off,
        MonitorModeUi::In => InputMonitorMode::In,
        MonitorModeUi::Auto => InputMonitorMode::Auto,
        MonitorModeUi::HardwareDirectBypass => InputMonitorMode::HardwareDirectBypass,
    }
}

#[must_use]
pub const fn map_monitor_mode_engine_to_ui(mode: InputMonitorMode) -> MonitorModeUi {
    match mode {
        InputMonitorMode::Off => MonitorModeUi::Off,
        InputMonitorMode::In => MonitorModeUi::In,
        InputMonitorMode::Auto => MonitorModeUi::Auto,
        InputMonitorMode::HardwareDirectBypass => MonitorModeUi::HardwareDirectBypass,
    }
}

#[must_use]
pub const fn map_seam_curve_core_to_ui(curve: CompCrossfadeCurve) -> CompSeamCurveUi {
    match curve {
        CompCrossfadeCurve::EqualPower => CompSeamCurveUi::EqualPower,
        CompCrossfadeCurve::Linear => CompSeamCurveUi::Linear,
        CompCrossfadeCurve::SCurve => CompSeamCurveUi::SCurve,
        CompCrossfadeCurve::Logarithmic => CompSeamCurveUi::Logarithmic,
    }
}

#[must_use]
pub const fn map_seam_curve_ui_to_core(curve: CompSeamCurveUi) -> CompCrossfadeCurve {
    match curve {
        CompSeamCurveUi::EqualPower => CompCrossfadeCurve::EqualPower,
        CompSeamCurveUi::Linear => CompCrossfadeCurve::Linear,
        CompSeamCurveUi::SCurve => CompCrossfadeCurve::SCurve,
        CompSeamCurveUi::Logarithmic => CompCrossfadeCurve::Logarithmic,
    }
}

#[must_use]
pub const fn map_seam_curve_core_to_dsp(curve: CompCrossfadeCurve) -> CompSeamCurve {
    match curve {
        CompCrossfadeCurve::EqualPower => CompSeamCurve::EqualPower,
        CompCrossfadeCurve::Linear => CompSeamCurve::Linear,
        CompCrossfadeCurve::SCurve => CompSeamCurve::SCurve,
        CompCrossfadeCurve::Logarithmic => CompSeamCurve::Logarithmic,
    }
}

#[must_use]
pub const fn map_metronome_preset_ui_to_dsp(preset: MetronomePresetUi) -> MetronomeSoundPreset {
    match preset {
        MetronomePresetUi::Woodblock => MetronomeSoundPreset::Woodblock,
        MetronomePresetUi::DigitalClick => MetronomeSoundPreset::DigitalClick,
        MetronomePresetUi::Rimshot => MetronomeSoundPreset::Rimshot,
    }
}

#[must_use]
pub const fn map_metronome_preset_dsp_to_ui(preset: MetronomeSoundPreset) -> MetronomePresetUi {
    match preset {
        MetronomeSoundPreset::Woodblock => MetronomePresetUi::Woodblock,
        MetronomeSoundPreset::DigitalClick => MetronomePresetUi::DigitalClick,
        MetronomeSoundPreset::Rimshot => MetronomePresetUi::Rimshot,
    }
}

#[must_use]
pub const fn map_phase_to_monitor_transport(
    phase: RecordingPhase,
    transport_playing: bool,
) -> MonitorTransportState {
    match phase {
        RecordingPhase::Recording { .. } => MonitorTransportState::Recording,
        RecordingPhase::PunchWait => MonitorTransportState::Playing,
        RecordingPhase::CountIn { .. }
        | RecordingPhase::PreRoll { .. }
        | RecordingPhase::PostRoll { .. } => MonitorTransportState::PunchActive,
        RecordingPhase::Idle | RecordingPhase::Armed | RecordingPhase::Finalizing => {
            if transport_playing {
                MonitorTransportState::Playing
            } else {
                MonitorTransportState::Stopped
            }
        }
    }
}

#[must_use]
pub fn format_take_label(take_number: u32) -> String {
    format!("第 {take_number} 遍录音")
}

#[derive(Debug, Clone)]
pub struct RecordingStudioBridge {
    fsm: RecordingTransportFsm,
    latency: RecordingLatencyConfig,
    monitor_mode: InputMonitorMode,
    monitor_router: InputMonitorRouter,
    metronome_preset: MetronomeSoundPreset,
    metronome_mode: MetronomeMode,
    metronome_volume: f32,
    hpf_enabled: bool,
    soft_clip_enabled: bool,
    take_pool: TakePoolRegistry,
    takes: BTreeMap<u32, RecordingTakeRecord>,
    next_take_number: u32,
    next_asset_id: u64,
    active_track_id: TrackId,
    transport_playing: bool,
    sample_rate_hz: u32,
    beats_per_bar: u8,
    bpm: f64,
    active_comp: CompAlternativeSlot,
    zero_cross_snap: bool,
    seam_duration_ms: f64,
    seam_curve: CompCrossfadeCurve,
    latest_tuner: Option<TunerReading>,
    purge_confirm_armed: bool,
}

impl RecordingStudioBridge {
    pub fn new(
        punch_config: PunchConfig,
        latency: RecordingLatencyConfig,
        active_track_id: TrackId,
        beats_per_bar: u8,
        bpm: f64,
        sample_rate_hz: u32,
    ) -> Result<Self, RecordingStudioBridgeError> {
        latency.validate()?;
        let fsm = RecordingTransportFsm::new(punch_config, beats_per_bar, bpm, sample_rate_hz)?;
        let monitor_router = InputMonitorRouter::new(sample_rate_hz)?;
        Ok(Self {
            fsm,
            latency,
            monitor_mode: InputMonitorMode::Auto,
            monitor_router,
            metronome_preset: MetronomeSoundPreset::Woodblock,
            metronome_mode: MetronomeMode::RecordOnly,
            metronome_volume: DEFAULT_METRONOME_VOLUME,
            hpf_enabled: true,
            soft_clip_enabled: true,
            take_pool: TakePoolRegistry::new(),
            takes: BTreeMap::new(),
            next_take_number: 1,
            next_asset_id: 1,
            active_track_id,
            transport_playing: false,
            sample_rate_hz,
            beats_per_bar: beats_per_bar.max(1),
            bpm,
            active_comp: CompAlternativeSlot::A,
            zero_cross_snap: true,
            seam_duration_ms: DEFAULT_SEAM_DURATION_MS,
            seam_curve: CompCrossfadeCurve::EqualPower,
            latest_tuner: None,
            purge_confirm_armed: false,
        })
    }

    pub fn default_for_track(
        active_track_id: TrackId,
        sample_rate_hz: u32,
    ) -> Result<Self, RecordingStudioBridgeError> {
        let punch_config = PunchConfig {
            enabled: false,
            auto_punch_in: false,
            auto_punch_out: false,
            punch_in_tick: 0,
            punch_out_tick: DEFAULT_PUNCH_OUT_TICK,
            pre_roll_bars: DEFAULT_PRE_ROLL_BARS,
            post_roll_bars: DEFAULT_POST_ROLL_BARS,
            count_in_bars: DEFAULT_COUNT_IN_BARS,
            ..PunchConfig::default()
        };
        Self::new(
            punch_config,
            RecordingLatencyConfig::default(),
            active_track_id,
            DEFAULT_BEATS_PER_BAR,
            DEFAULT_BPM,
            sample_rate_hz,
        )
    }

    #[must_use]
    pub const fn phase(&self) -> RecordingPhase {
        self.fsm.phase()
    }

    #[must_use]
    pub const fn punch_config(&self) -> &PunchConfig {
        self.fsm.config()
    }

    #[must_use]
    pub const fn latency_config(&self) -> RecordingLatencyConfig {
        self.latency
    }

    #[must_use]
    pub const fn active_track_id(&self) -> TrackId {
        self.active_track_id
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn next_take_number(&self) -> u32 {
        self.next_take_number
    }

    #[must_use]
    pub const fn total_recorded_frames(&self) -> u64 {
        self.fsm.total_recorded_frames()
    }

    #[must_use]
    pub const fn monitor_mode(&self) -> InputMonitorMode {
        self.monitor_mode
    }

    #[must_use]
    pub const fn metronome_preset(&self) -> MetronomeSoundPreset {
        self.metronome_preset
    }

    #[must_use]
    pub const fn metronome_mode(&self) -> MetronomeMode {
        self.metronome_mode
    }

    #[must_use]
    pub const fn metronome_volume(&self) -> f32 {
        self.metronome_volume
    }

    #[must_use]
    pub const fn hpf_enabled(&self) -> bool {
        self.hpf_enabled
    }

    #[must_use]
    pub const fn soft_clip_enabled(&self) -> bool {
        self.soft_clip_enabled
    }

    #[must_use]
    pub const fn active_comp(&self) -> CompAlternativeSlot {
        self.active_comp
    }

    #[must_use]
    pub const fn zero_cross_snap(&self) -> bool {
        self.zero_cross_snap
    }

    #[must_use]
    pub const fn seam_duration_ms(&self) -> f64 {
        self.seam_duration_ms
    }

    #[must_use]
    pub const fn seam_curve(&self) -> CompCrossfadeCurve {
        self.seam_curve
    }

    #[must_use]
    pub const fn seam_config(&self) -> CompSeamConfig {
        CompSeamConfig {
            duration_ms: self.seam_duration_ms,
            offset_ratio: 0.0,
            curve: self.seam_curve,
            zero_cross_snap: self.zero_cross_snap,
        }
    }

    #[must_use]
    pub const fn take_pool(&self) -> &TakePoolRegistry {
        &self.take_pool
    }

    #[must_use]
    pub const fn takes(&self) -> &BTreeMap<u32, RecordingTakeRecord> {
        &self.takes
    }

    #[must_use]
    pub const fn purge_confirm_armed(&self) -> bool {
        self.purge_confirm_armed
    }

    #[must_use]
    pub const fn monitor_transport_state(&self) -> MonitorTransportState {
        map_phase_to_monitor_transport(self.fsm.phase(), self.transport_playing)
    }

    #[must_use]
    pub const fn effective_monitor_gains(&self) -> (f32, f32) {
        InputMonitorRouter::target_gains(self.monitor_mode, self.monitor_transport_state())
    }

    pub fn set_transport_playing(&mut self, playing: bool) {
        self.transport_playing = playing;
    }

    pub fn set_active_track_id(&mut self, track_id: TrackId) {
        self.active_track_id = track_id;
    }

    pub fn set_monitor_mode(&mut self, mode: InputMonitorMode) {
        self.monitor_mode = mode;
    }

    pub fn cycle_monitor_mode(&mut self) -> InputMonitorMode {
        let next = match self.monitor_mode {
            InputMonitorMode::Off => InputMonitorMode::In,
            InputMonitorMode::In => InputMonitorMode::Auto,
            InputMonitorMode::Auto => InputMonitorMode::HardwareDirectBypass,
            InputMonitorMode::HardwareDirectBypass => InputMonitorMode::Off,
        };
        self.monitor_mode = next;
        next
    }

    pub fn set_low_latency_bypass(&mut self, enabled: bool) {
        self.monitor_router.set_low_latency_bypass(enabled);
    }

    #[must_use]
    pub const fn low_latency_bypass_enabled(&self) -> bool {
        self.monitor_router.low_latency_bypass_enabled()
    }

    pub fn set_metronome_preset(&mut self, preset: MetronomeSoundPreset) {
        self.metronome_preset = preset;
    }

    pub fn set_metronome_mode(&mut self, mode: MetronomeMode) {
        self.metronome_mode = mode;
    }

    pub fn set_metronome_volume(&mut self, volume: f32) -> Result<(), RecordingStudioBridgeError> {
        if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
            return Err(RecordingStudioBridgeError::InvalidParameter {
                name: "metronome_volume",
                reason: format!("expected finite value in 0.0..=1.0, got {volume}"),
            });
        }
        self.metronome_volume = volume;
        Ok(())
    }

    pub fn set_latency_config(
        &mut self,
        latency: RecordingLatencyConfig,
    ) -> Result<(), RecordingStudioBridgeError> {
        latency.validate()?;
        self.latency = latency;
        Ok(())
    }

    pub fn configure_punch(
        &mut self,
        config: PunchConfig,
    ) -> Result<(), RecordingStudioBridgeError> {
        self.fsm.update_config(config)?;
        Ok(())
    }

    pub fn pre_roll_frames(&self) -> Result<u64, RecordingStudioBridgeError> {
        Ok(self
            .fsm
            .config()
            .pre_roll_frames(self.beats_per_bar, self.bpm, self.sample_rate_hz)?)
    }

    pub fn post_roll_frames(&self) -> Result<u64, RecordingStudioBridgeError> {
        Ok(self
            .fsm
            .config()
            .post_roll_frames(self.beats_per_bar, self.bpm, self.sample_rate_hz)?)
    }

    pub fn handle_frames(&self) -> Result<u64, RecordingStudioBridgeError> {
        Ok(self.fsm.config().handle_frames(self.sample_rate_hz)?)
    }

    pub fn arm(&mut self) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        Ok(self.fsm.arm()?)
    }

    pub fn disarm(&mut self) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        Ok(self.fsm.disarm()?)
    }

    pub fn start_transport(
        &mut self,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        let phase = self.fsm.start_transport(current_tick)?;
        self.transport_playing = true;
        Ok(phase)
    }

    pub fn advance_count_in_beat(
        &mut self,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        Ok(self.fsm.advance_count_in_beat(current_tick)?)
    }

    pub fn advance_frames(
        &mut self,
        frames: u64,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        let phase = self.fsm.advance_frames(frames, current_tick)?;
        if matches!(phase, RecordingPhase::Finalizing | RecordingPhase::Idle) {
            self.transport_playing = false;
        }
        Ok(phase)
    }

    pub fn trigger_quick_punch_in(&mut self) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        Ok(self.fsm.trigger_quick_punch_in()?)
    }

    pub fn trigger_quick_punch_out(
        &mut self,
    ) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        let phase = self.fsm.trigger_quick_punch_out()?;
        if phase == RecordingPhase::Finalizing {
            self.transport_playing = false;
        }
        Ok(phase)
    }

    pub fn stop_transport(&mut self) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        let phase = self.fsm.stop_transport()?;
        self.transport_playing = false;
        Ok(phase)
    }

    pub fn complete_finalizing(&mut self) -> Result<RecordingPhase, RecordingStudioBridgeError> {
        let phase = self.fsm.complete_finalizing()?;
        self.transport_playing = false;
        Ok(phase)
    }

    pub fn commit_take(
        &mut self,
        frame_count: u64,
        peak_dbfs: f64,
        clipped: bool,
        recorded_timestamp_ms: u64,
        channels: u16,
        initial_ref_count: u32,
    ) -> Result<RecordingTakeRecord, RecordingStudioBridgeError> {
        if channels == 0 {
            return Err(RecordingStudioBridgeError::InvalidParameter {
                name: "channels",
                reason: "channel count must be >= 1".to_string(),
            });
        }
        if !peak_dbfs.is_finite() {
            return Err(RecordingStudioBridgeError::InvalidParameter {
                name: "peak_dbfs",
                reason: "peak_dbfs must be finite".to_string(),
            });
        }
        let pass_index = match self.fsm.phase() {
            RecordingPhase::Recording { pass_index, .. } => pass_index,
            _ => 0,
        };
        let recorded_usize = usize::try_from(frame_count).unwrap_or(usize::MAX);
        let compensation = self.latency.build_compensation_plan(recorded_usize)?;

        let take_number = self.next_take_number;
        self.next_take_number = self.next_take_number.saturating_add(1);
        let asset_id = AudioAssetId::new(self.next_asset_id);
        self.next_asset_id = self.next_asset_id.saturating_add(1);

        let byte_size = frame_count
            .saturating_mul(u64::from(channels))
            .saturating_mul(4);
        let pool_entry = TakePoolEntry {
            asset_id,
            track_id: self.active_track_id,
            recorded_timestamp_ms,
            channels,
            sample_rate_hz: self.sample_rate_hz,
            frame_count,
            peak_dbfs,
            clipped,
            byte_size,
            ref_count: initial_ref_count,
            trashed: false,
        };
        self.take_pool.register_take(pool_entry)?;

        let record = RecordingTakeRecord {
            take_number,
            asset_id,
            track_id: self.active_track_id,
            pass_index,
            label: format_take_label(take_number),
            frame_count,
            peak_dbfs,
            clipped,
            recorded_timestamp_ms,
            compensation,
        };
        self.takes.insert(take_number, record.clone());
        Ok(record)
    }

    pub fn advance_cycle_pass_and_commit_take(
        &mut self,
        frame_count: u64,
        peak_dbfs: f64,
        clipped: bool,
        recorded_timestamp_ms: u64,
        channels: u16,
        initial_ref_count: u32,
    ) -> Result<(RecordingPhase, RecordingTakeRecord), RecordingStudioBridgeError> {
        let record = self.commit_take(
            frame_count,
            peak_dbfs,
            clipped,
            recorded_timestamp_ms,
            channels,
            initial_ref_count,
        )?;
        let next_phase = self.fsm.advance_cycle_pass()?;
        Ok((next_phase, record))
    }

    #[must_use]
    pub fn audit_orphans(&self) -> OrphanAuditReport {
        self.take_pool.audit_orphan_assets()
    }

    pub fn undo_last_take_to_trash(
        &mut self,
    ) -> Result<Option<AudioAssetId>, RecordingStudioBridgeError> {
        let candidate = self.takes.values().rev().find_map(|take| {
            let entry = self.take_pool.get(take.asset_id)?;
            if entry.ref_count == 0 && !entry.trashed {
                Some(take.asset_id)
            } else {
                None
            }
        });
        if let Some(asset_id) = candidate {
            self.take_pool.soft_delete_asset(asset_id)?;
            Ok(Some(asset_id))
        } else {
            Ok(None)
        }
    }

    pub fn restore_pool_asset(&mut self, asset_id: u64) -> Result<(), RecordingStudioBridgeError> {
        self.take_pool
            .restore_from_trash(AudioAssetId::new(asset_id))?;
        Ok(())
    }

    pub fn purge_trashed_assets(&mut self) -> Vec<TakePoolEntry> {
        let purged = self.take_pool.purge_trash();
        for entry in &purged {
            self.takes.retain(|_, take| take.asset_id != entry.asset_id);
        }
        purged
    }

    pub fn update_tuner_reading(&mut self, reading: TunerReading) {
        self.latest_tuner = Some(reading);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_monitor_block(
        &mut self,
        input_l: &[f32],
        input_r: &[f32],
        playback_l: &[f32],
        playback_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let transport = self.monitor_transport_state();
        self.monitor_router.process_block(
            self.monitor_mode,
            transport,
            input_l,
            input_r,
            playback_l,
            playback_r,
            out_l,
            out_r,
        );
    }

    pub fn apply_ui_action(
        &mut self,
        action: RecordingStudioAction,
    ) -> Result<(), RecordingStudioBridgeError> {
        match action {
            RecordingStudioAction::SetTheme(_) | RecordingStudioAction::SlidePrimarySeam { .. } => {
            }
            RecordingStudioAction::ToggleAutoPunchIn => {
                let mut config = *self.fsm.config();
                config.auto_punch_in = !config.auto_punch_in;
                config.enabled = config.auto_punch_in || config.auto_punch_out;
                self.fsm.update_config(config)?;
            }
            RecordingStudioAction::ToggleAutoPunchOut => {
                let mut config = *self.fsm.config();
                config.auto_punch_out = !config.auto_punch_out;
                config.enabled = config.auto_punch_in || config.auto_punch_out;
                self.fsm.update_config(config)?;
            }
            RecordingStudioAction::SetMonitorMode(mode) => {
                self.monitor_mode = map_monitor_mode_ui_to_engine(mode);
            }
            RecordingStudioAction::ToggleHpf => {
                self.hpf_enabled = !self.hpf_enabled;
            }
            RecordingStudioAction::ToggleSoftClip => {
                self.soft_clip_enabled = !self.soft_clip_enabled;
            }
            RecordingStudioAction::SwitchCompAlternative(slot) => {
                self.active_comp = slot;
            }
            RecordingStudioAction::ToggleZeroCrossSnap => {
                self.zero_cross_snap = !self.zero_cross_snap;
            }
            RecordingStudioAction::SetSeamDurationMs(ms) => {
                let duration_ms = f64::from(ms);
                if !duration_ms.is_finite()
                    || !(MIN_SEAM_DURATION_MS..=MAX_SEAM_DURATION_MS).contains(&duration_ms)
                {
                    return Err(RecordingPipelineError::InvalidSeamDuration { duration_ms }.into());
                }
                self.seam_duration_ms = duration_ms;
            }
            RecordingStudioAction::SetSeamCurve(curve) => {
                self.seam_curve = map_seam_curve_ui_to_core(curve);
            }
            RecordingStudioAction::UndoLastTakeToTrash => {
                let _ = self.undo_last_take_to_trash()?;
            }
            RecordingStudioAction::RestorePoolAsset(asset_id) => {
                self.restore_pool_asset(asset_id)?;
            }
            RecordingStudioAction::ArmOrConfirmPurgeTrash => {
                if self.purge_confirm_armed {
                    let _ = self.purge_trashed_assets();
                    self.purge_confirm_armed = false;
                } else {
                    self.purge_confirm_armed = true;
                }
            }
        }
        Ok(())
    }

    pub fn sync_to_ui_state(&self, state: &mut RecordingStudioState) {
        let config = self.fsm.config();
        state.punch.phase = map_phase_core_to_ui(self.fsm.phase());
        state.punch.auto_punch_in = config.auto_punch_in;
        state.punch.auto_punch_out = config.auto_punch_out;
        state.punch.pre_roll_bars = config.pre_roll_bars;
        state.punch.post_roll_bars = config.post_roll_bars;
        state.punch.count_in_bars = config.count_in_bars;
        state.punch.metronome_preset = map_metronome_preset_dsp_to_ui(self.metronome_preset);
        state.punch.metronome_volume = self.metronome_volume;

        state.tuner.monitor_mode = map_monitor_mode_engine_to_ui(self.monitor_mode);
        state.tuner.hpf_enabled = self.hpf_enabled;
        state.tuner.soft_clip_enabled = self.soft_clip_enabled;
        if let Some(reading) = self.latest_tuner {
            state.tuner.freq_hz = reading.freq_hz;
            state.tuner.cents_offset = reading.cents_offset;
            state.tuner.locked = reading.locked;
        }

        state.active_comp = self.active_comp;
        state.zero_cross_snap = self.zero_cross_snap;
        state.seam_duration_ms = self.seam_duration_ms as f32;
        state.seam_curve = map_seam_curve_core_to_ui(self.seam_curve);
        state.purge_confirm_armed = self.purge_confirm_armed;

        if !self.takes.is_empty() {
            state.comp_lanes = self
                .takes
                .values()
                .map(|take| CompLanePreview {
                    take_number: take.take_number,
                    label: take.label.clone(),
                    peak_dbfs: take.peak_dbfs as f32,
                    waveform_peaks: Vec::new(),
                })
                .collect();
            state.take_pool = self
                .takes
                .values()
                .filter_map(|take| {
                    let entry = self.take_pool.get(take.asset_id)?;
                    Some(TakePoolItemUi {
                        asset_id: take.asset_id.get(),
                        label: take.label.clone(),
                        peak_dbfs: entry.peak_dbfs as f32,
                        clipped: entry.clipped,
                        ref_count: entry.ref_count,
                        trashed: entry.trashed,
                    })
                })
                .collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::studio_theme::ssot::DawThemeId;

    fn sample_punch_config() -> PunchConfig {
        PunchConfig {
            enabled: true,
            auto_punch_in: true,
            auto_punch_out: true,
            punch_in_tick: 960,
            punch_out_tick: 2_880,
            pre_roll_bars: 1,
            post_roll_bars: 1,
            count_in_bars: 1,
            handle_ms: 50.0,
        }
    }

    fn build_bridge(
        config: PunchConfig,
    ) -> Result<RecordingStudioBridge, RecordingStudioBridgeError> {
        RecordingStudioBridge::new(
            config,
            RecordingLatencyConfig::default(),
            TrackId::new(7),
            4,
            120.0,
            48_000,
        )
    }

    #[test]
    fn phase_and_mode_mappings_round_trip() {
        let modes = [
            MonitorModeUi::Off,
            MonitorModeUi::In,
            MonitorModeUi::Auto,
            MonitorModeUi::HardwareDirectBypass,
        ];
        for mode in modes {
            assert_eq!(
                map_monitor_mode_engine_to_ui(map_monitor_mode_ui_to_engine(mode)),
                mode
            );
        }

        let curves = [
            CompCrossfadeCurve::EqualPower,
            CompCrossfadeCurve::Linear,
            CompCrossfadeCurve::SCurve,
            CompCrossfadeCurve::Logarithmic,
        ];
        for curve in curves {
            assert_eq!(
                map_seam_curve_ui_to_core(map_seam_curve_core_to_ui(curve)),
                curve
            );
        }
        assert_eq!(
            map_seam_curve_core_to_dsp(CompCrossfadeCurve::SCurve),
            CompSeamCurve::SCurve
        );

        let presets = [
            MetronomePresetUi::Woodblock,
            MetronomePresetUi::DigitalClick,
            MetronomePresetUi::Rimshot,
        ];
        for preset in presets {
            assert_eq!(
                map_metronome_preset_dsp_to_ui(map_metronome_preset_ui_to_dsp(preset)),
                preset
            );
        }

        assert_eq!(
            map_phase_core_to_ui(RecordingPhase::PunchWait),
            RecordingPhaseUi::PunchWait
        );
        assert_eq!(
            map_phase_core_to_ui(RecordingPhase::Recording {
                pass_index: 2,
                active_frames: 512,
            }),
            RecordingPhaseUi::Recording
        );
    }

    #[test]
    fn pre_roll_and_auto_punch_in_out_lifecycle() -> Result<(), RecordingStudioBridgeError> {
        let mut bridge = build_bridge(sample_punch_config())?;
        assert_eq!(bridge.pre_roll_frames()?, 96_000);
        assert_eq!(bridge.post_roll_frames()?, 96_000);
        assert_eq!(bridge.handle_frames()?, 2_400);

        assert_eq!(bridge.arm()?, RecordingPhase::Armed);
        assert_eq!(
            bridge.start_transport(0)?,
            RecordingPhase::CountIn { remaining_beats: 4 }
        );
        for _ in 0..3 {
            let phase = bridge.advance_count_in_beat(0)?;
            assert!(matches!(phase, RecordingPhase::CountIn { .. }));
        }
        assert_eq!(
            bridge.advance_count_in_beat(0)?,
            RecordingPhase::PreRoll {
                remaining_frames: 96_000
            }
        );
        assert_eq!(
            bridge.advance_frames(96_000, 480)?,
            RecordingPhase::PunchWait
        );
        assert_eq!(bridge.effective_monitor_gains(), (0.0, 1.0));
        assert_eq!(
            bridge.advance_frames(256, 960)?,
            RecordingPhase::Recording {
                pass_index: 0,
                active_frames: 0
            }
        );
        assert_eq!(bridge.effective_monitor_gains(), (1.0, 0.0));
        assert_eq!(
            bridge.advance_frames(1_024, 2_880)?,
            RecordingPhase::PostRoll {
                remaining_frames: 96_000
            }
        );
        assert_eq!(
            bridge.advance_frames(96_000, 3_600)?,
            RecordingPhase::Finalizing
        );
        assert_eq!(bridge.complete_finalizing()?, RecordingPhase::Idle);
        Ok(())
    }

    #[test]
    fn quick_punch_in_and_out_transitions() -> Result<(), RecordingStudioBridgeError> {
        let mut config = sample_punch_config();
        config.count_in_bars = 0;
        config.pre_roll_bars = 0;
        config.post_roll_bars = 0;
        let mut bridge = build_bridge(config)?;

        bridge.arm()?;
        assert_eq!(bridge.start_transport(0)?, RecordingPhase::PunchWait);
        assert_eq!(
            bridge.trigger_quick_punch_in()?,
            RecordingPhase::Recording {
                pass_index: 0,
                active_frames: 0
            }
        );
        assert_eq!(
            bridge.trigger_quick_punch_out()?,
            RecordingPhase::Finalizing
        );
        assert_eq!(bridge.complete_finalizing()?, RecordingPhase::Idle);
        Ok(())
    }

    #[test]
    fn take_auto_numbering_is_monotonic_across_cycles_and_purge(
    ) -> Result<(), RecordingStudioBridgeError> {
        let mut bridge = RecordingStudioBridge::default_for_track(TrackId::new(1), 48_000)?;
        bridge.arm()?;
        bridge.start_transport(0)?;

        let (phase1, take1) =
            bridge.advance_cycle_pass_and_commit_take(4_800, -3.5, false, 1_000, 2, 0)?;
        assert_eq!(take1.take_number, 1);
        assert_eq!(take1.pass_index, 0);
        assert_eq!(take1.label, "第 1 遍录音");
        assert_eq!(
            phase1,
            RecordingPhase::Recording {
                pass_index: 1,
                active_frames: 0
            }
        );

        let (_, take2) =
            bridge.advance_cycle_pass_and_commit_take(4_800, -1.2, true, 2_000, 2, 1)?;
        assert_eq!(take2.take_number, 2);
        assert_eq!(take2.pass_index, 1);
        assert_eq!(bridge.next_take_number(), 3);

        let trashed = bridge.undo_last_take_to_trash()?;
        assert_eq!(trashed, Some(take1.asset_id));
        let purged = bridge.purge_trashed_assets();
        assert_eq!(purged.len(), 1);
        assert_eq!(purged[0].asset_id, take1.asset_id);

        let take3 = bridge.commit_take(4_800, -4.0, false, 3_000, 2, 0)?;
        assert_eq!(take3.take_number, 3);
        assert_eq!(take3.label, "第 3 遍录音");
        Ok(())
    }

    #[test]
    fn commit_take_applies_latency_compensation_plan() -> Result<(), RecordingStudioBridgeError> {
        let latency = RecordingLatencyConfig {
            driver_round_trip_frames: 256,
            measured_round_trip_frames: Some(512),
            manual_offset_frames: -12,
            auto_compensate: true,
        };
        let mut bridge = RecordingStudioBridge::new(
            PunchConfig::default(),
            latency,
            TrackId::new(3),
            4,
            120.0,
            48_000,
        )?;
        let take = bridge.commit_take(2_000, -6.0, false, 5_000, 2, 0)?;
        assert_eq!(take.compensation.effective_offset_frames, 500);
        assert_eq!(take.compensation.trim_leading_frames, 500);
        assert_eq!(take.compensation.prepend_silence_frames, 0);

        let negative = RecordingLatencyConfig {
            driver_round_trip_frames: 0,
            measured_round_trip_frames: None,
            manual_offset_frames: -128,
            auto_compensate: true,
        };
        bridge.set_latency_config(negative)?;
        let take2 = bridge.commit_take(2_000, -6.0, false, 6_000, 2, 0)?;
        assert_eq!(take2.compensation.effective_offset_frames, -128);
        assert_eq!(take2.compensation.trim_leading_frames, 0);
        assert_eq!(take2.compensation.prepend_silence_frames, 128);
        Ok(())
    }

    #[test]
    fn monitor_mode_switching_and_auto_transport_gains() -> Result<(), RecordingStudioBridgeError> {
        let mut bridge = RecordingStudioBridge::default_for_track(TrackId::new(2), 48_000)?;
        assert_eq!(bridge.monitor_mode(), InputMonitorMode::Auto);
        assert_eq!(bridge.effective_monitor_gains(), (1.0, 0.0));

        bridge.set_transport_playing(true);
        assert_eq!(bridge.effective_monitor_gains(), (0.0, 1.0));

        bridge.set_monitor_mode(InputMonitorMode::In);
        assert_eq!(bridge.effective_monitor_gains(), (1.0, 0.0));

        assert_eq!(bridge.cycle_monitor_mode(), InputMonitorMode::Auto);
        assert_eq!(
            bridge.cycle_monitor_mode(),
            InputMonitorMode::HardwareDirectBypass
        );
        assert_eq!(bridge.effective_monitor_gains(), (0.0, 0.0));
        assert_eq!(bridge.cycle_monitor_mode(), InputMonitorMode::Off);
        assert_eq!(bridge.effective_monitor_gains(), (0.0, 1.0));
        Ok(())
    }

    #[test]
    fn hardware_direct_bypass_mutes_software_monitor_output(
    ) -> Result<(), RecordingStudioBridgeError> {
        let mut bridge = RecordingStudioBridge::default_for_track(TrackId::new(4), 48_000)?;
        bridge.set_monitor_mode(InputMonitorMode::HardwareDirectBypass);
        bridge.set_low_latency_bypass(true);
        assert!(bridge.low_latency_bypass_enabled());

        let input = [0.75_f32; 16];
        let playback = [0.5_f32; 16];
        let mut out_l = [1.0_f32; 16];
        let mut out_r = [1.0_f32; 16];
        bridge.process_monitor_block(&input, &input, &playback, &playback, &mut out_l, &mut out_r);
        assert!(out_l.iter().all(|&sample| sample == 0.0));
        assert!(out_r.iter().all(|&sample| sample == 0.0));
        Ok(())
    }

    #[test]
    fn ui_action_dispatch_and_state_sync() -> Result<(), RecordingStudioBridgeError> {
        let mut bridge = RecordingStudioBridge::default_for_track(TrackId::new(5), 48_000)?;
        bridge.apply_ui_action(RecordingStudioAction::ToggleAutoPunchIn)?;
        bridge.apply_ui_action(RecordingStudioAction::SetMonitorMode(MonitorModeUi::In))?;
        bridge.apply_ui_action(RecordingStudioAction::ToggleHpf)?;
        bridge.apply_ui_action(RecordingStudioAction::SwitchCompAlternative(
            CompAlternativeSlot::B,
        ))?;
        bridge.apply_ui_action(RecordingStudioAction::SetSeamDurationMs(24.0))?;
        bridge.apply_ui_action(RecordingStudioAction::SetSeamCurve(
            CompSeamCurveUi::Logarithmic,
        ))?;
        bridge.apply_ui_action(RecordingStudioAction::ToggleZeroCrossSnap)?;
        bridge.commit_take(1_024, -2.5, false, 10_000, 2, 0)?;

        let mut ui = RecordingStudioState::showcase(DawThemeId::Dark);
        bridge.sync_to_ui_state(&mut ui);
        assert!(ui.punch.auto_punch_in);
        assert_eq!(ui.tuner.monitor_mode, MonitorModeUi::In);
        assert!(!ui.tuner.hpf_enabled);
        assert_eq!(ui.active_comp, CompAlternativeSlot::B);
        assert!((ui.seam_duration_ms - 24.0).abs() <= f32::EPSILON);
        assert_eq!(ui.seam_curve, CompSeamCurveUi::Logarithmic);
        assert!(!ui.zero_cross_snap);
        assert_eq!(ui.comp_lanes.len(), 1);
        assert_eq!(ui.take_pool.len(), 1);
        Ok(())
    }

    #[test]
    fn trash_restore_and_two_step_purge_flow() -> Result<(), RecordingStudioBridgeError> {
        let mut bridge = RecordingStudioBridge::default_for_track(TrackId::new(6), 48_000)?;
        let take = bridge.commit_take(1_024, -3.0, false, 1_000, 2, 0)?;
        assert_eq!(bridge.audit_orphans().unreferenced_active_assets.len(), 1);

        bridge.apply_ui_action(RecordingStudioAction::UndoLastTakeToTrash)?;
        assert_eq!(bridge.audit_orphans().trashed_count, 1);

        bridge.apply_ui_action(RecordingStudioAction::RestorePoolAsset(take.asset_id.get()))?;
        assert_eq!(bridge.audit_orphans().trashed_count, 0);

        bridge.apply_ui_action(RecordingStudioAction::UndoLastTakeToTrash)?;
        bridge.apply_ui_action(RecordingStudioAction::ArmOrConfirmPurgeTrash)?;
        assert!(bridge.purge_confirm_armed());
        assert_eq!(bridge.audit_orphans().trashed_count, 1);

        bridge.apply_ui_action(RecordingStudioAction::ArmOrConfirmPurgeTrash)?;
        assert!(!bridge.purge_confirm_armed());
        assert_eq!(bridge.audit_orphans().trashed_count, 0);
        assert!(bridge.takes().is_empty());
        Ok(())
    }

    #[test]
    fn invalid_punch_range_and_seam_duration_are_rejected() {
        let invalid_punch = PunchConfig {
            enabled: true,
            auto_punch_in: true,
            auto_punch_out: false,
            punch_in_tick: 1_920,
            punch_out_tick: 960,
            ..PunchConfig::default()
        };
        assert!(matches!(
            build_bridge(invalid_punch),
            Err(RecordingStudioBridgeError::Pipeline(
                RecordingPipelineError::InvalidPunchRange { .. }
            ))
        ));

        let bridge = RecordingStudioBridge::default_for_track(TrackId::new(8), 48_000);
        assert!(bridge.is_ok());
        if let Ok(mut b) = bridge {
            assert!(matches!(
                b.apply_ui_action(RecordingStudioAction::SetSeamDurationMs(250.0)),
                Err(RecordingStudioBridgeError::Pipeline(
                    RecordingPipelineError::InvalidSeamDuration { .. }
                ))
            ));
            assert!(matches!(
                b.set_metronome_volume(1.5),
                Err(RecordingStudioBridgeError::InvalidParameter {
                    name: "metronome_volume",
                    ..
                })
            ));
        }
    }
}
