use std::collections::BTreeMap;

use thiserror::Error;
use unbound_daw_audio::recording_engine::{
    InputMonitorMode, InputMonitorRouter, MonitorTransportState, RecordingEngineError,
};
use unbound_daw_core::comping::{TakeLaneGroupId, TakeLaneId, TakeMediaRef};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::recording_pipeline::{
    CompCrossfadeCurve, CompPlaylistId, CompSeamConfig, CompingV2State, LatencyCompensationPlan,
    OrphanAuditReport, PunchConfig, RecordingLatencyConfig, RecordingPhase, RecordingPipelineError,
    RecordingTransportFsm, TakeLaneV2, TakePoolEntry, TakePoolRegistry,
};

const DEFAULT_PRE_ROLL_BARS: u8 = 0;
const DEFAULT_POST_ROLL_BARS: u8 = 0;
const DEFAULT_COUNT_IN_BARS: u8 = 0;
const DEFAULT_PUNCH_OUT_TICK: u64 = 3_840;
const DEFAULT_BEATS_PER_BAR: u8 = 4;
const DEFAULT_BPM: f64 = 120.0;
const DEFAULT_GROUP_NAME: &str = "默认录音编排组";
const DEFAULT_COMP_LABEL: &str = "拼轨方案一";
const MAX_RATING_STARS: u8 = 5;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RecordingTakeBridgeError {
    #[error("录音状态机或拼轨管线错误：{0}")]
    Pipeline(#[from] RecordingPipelineError),
    #[error("录音监听引擎错误：{0}")]
    Engine(#[from] RecordingEngineError),
    #[error("参数无效（{name}）：{reason}")]
    InvalidParameter { name: &'static str, reason: String },
    #[error("未找到对应的录音泳道（编号 {take_id}）")]
    TakeNotFound { take_id: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordedTakeMeta {
    pub take_id: TakeLaneId,
    pub take_number: u32,
    pub asset_id: AudioAssetId,
    pub track_id: TrackId,
    pub pass_index: u32,
    pub label: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub frame_count: u64,
    pub peak_dbfs: f64,
    pub clipped: bool,
    pub recorded_timestamp_ms: u64,
    pub compensation: LatencyCompensationPlan,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLaneRowSnapshot {
    pub take_id: TakeLaneId,
    pub take_number: u32,
    pub label: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub peak_dbfs: f64,
    pub clipped: bool,
    pub rating: u8,
    pub favorite: bool,
    pub muted: bool,
    pub selected_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuickSwipeRegionSnapshot {
    pub take_id: TakeLaneId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub seam_duration_ms: f64,
    pub seam_curve_label: &'static str,
    pub zero_cross_snap: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingTakeSnapshot {
    pub track_id: TrackId,
    pub phase_label: &'static str,
    pub is_armed: bool,
    pub is_recording: bool,
    pub auto_punch_enabled: bool,
    pub punch_in_tick: u64,
    pub punch_out_tick: u64,
    pub pre_roll_bars: u8,
    pub post_roll_bars: u8,
    pub count_in_bars: u8,
    pub monitor_mode: InputMonitorMode,
    pub monitor_mode_label: &'static str,
    pub low_latency_bypass: bool,
    pub effective_input_gain: f32,
    pub effective_playback_gain: f32,
    pub effective_latency_offset_frames: i64,
    pub active_playlist_id: CompPlaylistId,
    pub active_playlist_label: String,
    pub playlist_labels: Vec<String>,
    pub take_lanes: Vec<TakeLaneRowSnapshot>,
    pub quick_swipe_regions: Vec<QuickSwipeRegionSnapshot>,
    pub total_recorded_frames: u64,
    pub orphan_count: usize,
    pub trashed_count: usize,
    pub summary_text: String,
}

#[must_use]
pub const fn phase_label_zh(phase: RecordingPhase) -> &'static str {
    match phase {
        RecordingPhase::Idle => "空闲",
        RecordingPhase::Armed => "录音待命",
        RecordingPhase::CountIn { .. } => "预备拍倒计时",
        RecordingPhase::PreRoll { .. } => "预滚动缓冲",
        RecordingPhase::PunchWait => "等待自动打入",
        RecordingPhase::Recording { .. } => "正在录音",
        RecordingPhase::PostRoll { .. } => "后滚动收尾",
        RecordingPhase::Finalizing => "正在提交录音",
    }
}

#[must_use]
pub const fn monitor_mode_label_zh(mode: InputMonitorMode) -> &'static str {
    match mode {
        InputMonitorMode::Off => "关闭监听",
        InputMonitorMode::In => "始终直通监听",
        InputMonitorMode::Auto => "自动监听切换",
        InputMonitorMode::HardwareDirectBypass => "硬件直通旁路",
    }
}

#[must_use]
pub const fn seam_curve_label_zh(curve: CompCrossfadeCurve) -> &'static str {
    match curve {
        CompCrossfadeCurve::EqualPower => "等功率淡化",
        CompCrossfadeCurve::Linear => "线性淡化",
        CompCrossfadeCurve::SCurve => "平滑曲线淡化",
        CompCrossfadeCurve::Logarithmic => "对数曲线淡化",
    }
}

#[must_use]
pub fn take_display_label_zh(take_number: u32) -> String {
    format!("第 {take_number} 遍录音")
}

#[must_use]
pub fn comp_slot_label_zh(index: usize) -> String {
    format!("拼轨方案 {index}")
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

#[derive(Debug, Clone)]
pub struct RecordingTakeBridge {
    fsm: RecordingTransportFsm,
    latency: RecordingLatencyConfig,
    monitor_mode: InputMonitorMode,
    monitor_router: InputMonitorRouter,
    comping: CompingV2State,
    take_pool: TakePoolRegistry,
    take_records: BTreeMap<u64, RecordedTakeMeta>,
    active_track_id: TrackId,
    transport_playing: bool,
    sample_rate_hz: u32,
    beats_per_bar: u8,
    bpm: f64,
    next_take_number: u32,
    next_take_id: u64,
    next_asset_id: u64,
    next_playlist_id: u64,
}

impl RecordingTakeBridge {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        group_id: TakeLaneGroupId,
        track_id: TrackId,
        group_name: impl Into<String>,
        punch_config: PunchConfig,
        latency: RecordingLatencyConfig,
        beats_per_bar: u8,
        bpm: f64,
        sample_rate_hz: u32,
    ) -> Result<Self, RecordingTakeBridgeError> {
        latency.validate()?;
        let fsm = RecordingTransportFsm::new(punch_config, beats_per_bar, bpm, sample_rate_hz)?;
        let monitor_router = InputMonitorRouter::new(sample_rate_hz)?;
        let mut comping = CompingV2State::new(
            group_id,
            track_id,
            group_name.into(),
            punch_config.punch_in_tick,
            punch_config.punch_out_tick,
        );
        if let Some(default_playlist) = comping.playlists.get_mut(&comping.active_playlist) {
            default_playlist.label = DEFAULT_COMP_LABEL.to_string();
        }
        Ok(Self {
            fsm,
            latency,
            monitor_mode: InputMonitorMode::Auto,
            monitor_router,
            comping,
            take_pool: TakePoolRegistry::new(),
            take_records: BTreeMap::new(),
            active_track_id: track_id,
            transport_playing: false,
            sample_rate_hz,
            beats_per_bar: beats_per_bar.max(1),
            bpm,
            next_take_number: 1,
            next_take_id: 1,
            next_asset_id: 1,
            next_playlist_id: 2,
        })
    }

    pub fn default_for_track(
        track_id: TrackId,
        sample_rate_hz: u32,
    ) -> Result<Self, RecordingTakeBridgeError> {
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
            TakeLaneGroupId::new(1),
            track_id,
            DEFAULT_GROUP_NAME,
            punch_config,
            RecordingLatencyConfig::default(),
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
    pub const fn active_track_id(&self) -> TrackId {
        self.active_track_id
    }

    #[must_use]
    pub const fn monitor_mode(&self) -> InputMonitorMode {
        self.monitor_mode
    }

    #[must_use]
    pub const fn low_latency_bypass_enabled(&self) -> bool {
        self.monitor_router.low_latency_bypass_enabled()
    }

    #[must_use]
    pub const fn monitor_transport_state(&self) -> MonitorTransportState {
        map_phase_to_monitor_transport(self.fsm.phase(), self.transport_playing)
    }

    #[must_use]
    pub const fn effective_monitor_gains(&self) -> (f32, f32) {
        InputMonitorRouter::target_gains(self.monitor_mode, self.monitor_transport_state())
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
    pub fn take_count(&self) -> usize {
        self.comping.takes.len()
    }

    #[must_use]
    pub const fn comping_state(&self) -> &CompingV2State {
        &self.comping
    }

    #[must_use]
    pub const fn take_pool(&self) -> &TakePoolRegistry {
        &self.take_pool
    }

    pub fn set_transport_playing(&mut self, playing: bool) {
        self.transport_playing = playing;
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

    pub fn toggle_low_latency_bypass(&mut self) -> bool {
        let next = !self.monitor_router.low_latency_bypass_enabled();
        self.monitor_router.set_low_latency_bypass(next);
        next
    }

    pub fn set_latency_config(
        &mut self,
        latency: RecordingLatencyConfig,
    ) -> Result<(), RecordingTakeBridgeError> {
        latency.validate()?;
        self.latency = latency;
        Ok(())
    }

    pub fn configure_punch(&mut self, config: PunchConfig) -> Result<(), RecordingTakeBridgeError> {
        self.fsm.update_config(config)?;
        self.comping.start_tick = config.punch_in_tick;
        self.comping.end_tick = config.punch_out_tick;
        Ok(())
    }

    pub fn pre_roll_frames(&self) -> Result<u64, RecordingTakeBridgeError> {
        Ok(self
            .fsm
            .config()
            .pre_roll_frames(self.beats_per_bar, self.bpm, self.sample_rate_hz)?)
    }

    pub fn post_roll_frames(&self) -> Result<u64, RecordingTakeBridgeError> {
        Ok(self
            .fsm
            .config()
            .post_roll_frames(self.beats_per_bar, self.bpm, self.sample_rate_hz)?)
    }

    pub fn handle_frames(&self) -> Result<u64, RecordingTakeBridgeError> {
        Ok(self.fsm.config().handle_frames(self.sample_rate_hz)?)
    }

    pub fn arm(&mut self) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        Ok(self.fsm.arm()?)
    }

    pub fn disarm(&mut self) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        Ok(self.fsm.disarm()?)
    }

    pub fn start_transport(
        &mut self,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        let phase = self.fsm.start_transport(current_tick)?;
        self.transport_playing = true;
        Ok(phase)
    }

    pub fn advance_count_in_beat(
        &mut self,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        Ok(self.fsm.advance_count_in_beat(current_tick)?)
    }

    pub fn advance_frames(
        &mut self,
        frames: u64,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        let phase = self.fsm.advance_frames(frames, current_tick)?;
        if matches!(phase, RecordingPhase::Finalizing | RecordingPhase::Idle) {
            self.transport_playing = false;
        }
        Ok(phase)
    }

    pub fn trigger_quick_punch_in(&mut self) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        Ok(self.fsm.trigger_quick_punch_in()?)
    }

    pub fn trigger_quick_punch_out(&mut self) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        let phase = self.fsm.trigger_quick_punch_out()?;
        if phase == RecordingPhase::Finalizing {
            self.transport_playing = false;
        }
        Ok(phase)
    }

    pub fn advance_cycle_pass(&mut self) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        Ok(self.fsm.advance_cycle_pass()?)
    }

    pub fn stop_transport(&mut self) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        let phase = self.fsm.stop_transport()?;
        self.transport_playing = false;
        Ok(phase)
    }

    pub fn complete_finalizing(&mut self) -> Result<RecordingPhase, RecordingTakeBridgeError> {
        let phase = self.fsm.complete_finalizing()?;
        self.transport_playing = false;
        Ok(phase)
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

    #[allow(clippy::too_many_arguments)]
    pub fn register_recorded_take(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        frame_count: u64,
        peak_dbfs: f64,
        clipped: bool,
        recorded_timestamp_ms: u64,
        channels: u16,
    ) -> Result<RecordedTakeMeta, RecordingTakeBridgeError> {
        if start_tick >= end_tick {
            return Err(RecordingTakeBridgeError::InvalidParameter {
                name: "录音区间",
                reason: format!("起始位置 {start_tick} 必须小于结束位置 {end_tick}"),
            });
        }
        if channels == 0 {
            return Err(RecordingTakeBridgeError::InvalidParameter {
                name: "声道数",
                reason: "声道数必须大于或等于 1".to_string(),
            });
        }
        if !peak_dbfs.is_finite() {
            return Err(RecordingTakeBridgeError::InvalidParameter {
                name: "峰值电平",
                reason: "峰值电平必须为有限数值".to_string(),
            });
        }

        let pass_index = match self.fsm.phase() {
            RecordingPhase::Recording { pass_index, .. } => pass_index,
            _ => 0,
        };
        let recorded_usize = usize::try_from(frame_count).unwrap_or(usize::MAX);
        let compensation = self.latency.build_compensation_plan(recorded_usize)?;
        let handle_frames = self.handle_frames()?;

        let take_number = self.next_take_number;
        self.next_take_number = self.next_take_number.saturating_add(1);
        let take_id = TakeLaneId::new(self.next_take_id);
        self.next_take_id = self.next_take_id.saturating_add(1);
        let asset_id = AudioAssetId::new(self.next_asset_id);
        self.next_asset_id = self.next_asset_id.saturating_add(1);
        let label = take_display_label_zh(take_number);

        let name = NonEmptyString::new(label.clone()).map_err(|_| {
            RecordingTakeBridgeError::InvalidParameter {
                name: "录音泳道名称",
                reason: "名称不能为空".to_string(),
            }
        })?;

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
            ref_count: 0,
            trashed: false,
        };
        self.take_pool.register_take(pool_entry)?;

        let lane = TakeLaneV2 {
            id: take_id,
            take_number,
            name,
            media: TakeMediaRef::Audio {
                asset_id,
                source_offset_frames: u64::try_from(compensation.trim_leading_frames).unwrap_or(0),
                frame_count,
                sample_rate_hz: self.sample_rate_hz,
            },
            recorded_start_tick: start_tick,
            recorded_end_tick: end_tick,
            pre_handle_frames: handle_frames,
            post_handle_frames: handle_frames,
            recorded_timestamp_ms,
            complete: true,
            peak_dbfs,
            clipped,
            rating: 0,
            favorite: false,
            color_index: u8::try_from(take_number.saturating_sub(1) % 8).unwrap_or(0),
            muted: false,
        };
        self.comping.add_take(lane);

        let meta = RecordedTakeMeta {
            take_id,
            take_number,
            asset_id,
            track_id: self.active_track_id,
            pass_index,
            label,
            start_tick,
            end_tick,
            frame_count,
            peak_dbfs,
            clipped,
            recorded_timestamp_ms,
            compensation,
        };
        self.take_records.insert(take_id.get(), meta.clone());
        Ok(meta)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn commit_cycle_take(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        frame_count: u64,
        peak_dbfs: f64,
        clipped: bool,
        recorded_timestamp_ms: u64,
        channels: u16,
    ) -> Result<(RecordingPhase, RecordedTakeMeta), RecordingTakeBridgeError> {
        let meta = self.register_recorded_take(
            start_tick,
            end_tick,
            frame_count,
            peak_dbfs,
            clipped,
            recorded_timestamp_ms,
            channels,
        )?;
        let next_phase = self.fsm.advance_cycle_pass()?;
        Ok((next_phase, meta))
    }

    pub fn set_take_rating(
        &mut self,
        take_id: TakeLaneId,
        rating: u8,
    ) -> Result<(), RecordingTakeBridgeError> {
        if rating > MAX_RATING_STARS {
            return Err(RecordingTakeBridgeError::InvalidParameter {
                name: "星级评分",
                reason: format!("评分必须在 0 到 {MAX_RATING_STARS} 之间"),
            });
        }
        let lane = self
            .comping
            .takes
            .iter_mut()
            .find(|t| t.id == take_id)
            .ok_or(RecordingTakeBridgeError::TakeNotFound {
                take_id: take_id.get(),
            })?;
        lane.rating = rating;
        Ok(())
    }

    pub fn toggle_take_favorite(
        &mut self,
        take_id: TakeLaneId,
    ) -> Result<bool, RecordingTakeBridgeError> {
        let lane = self
            .comping
            .takes
            .iter_mut()
            .find(|t| t.id == take_id)
            .ok_or(RecordingTakeBridgeError::TakeNotFound {
                take_id: take_id.get(),
            })?;
        lane.favorite = !lane.favorite;
        Ok(lane.favorite)
    }

    pub fn toggle_take_muted(
        &mut self,
        take_id: TakeLaneId,
    ) -> Result<bool, RecordingTakeBridgeError> {
        let lane = self
            .comping
            .takes
            .iter_mut()
            .find(|t| t.id == take_id)
            .ok_or(RecordingTakeBridgeError::TakeNotFound {
                take_id: take_id.get(),
            })?;
        lane.muted = !lane.muted;
        Ok(lane.muted)
    }

    pub fn quick_swipe_select(
        &mut self,
        take_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<(), RecordingTakeBridgeError> {
        self.comping
            .quick_swipe_select(take_id, start_tick, end_tick)?;
        self.recompute_pool_ref_counts();
        Ok(())
    }

    pub fn slide_seam(
        &mut self,
        seam_index: usize,
        new_boundary_tick: u64,
    ) -> Result<(), RecordingTakeBridgeError> {
        self.comping.slide_seam(seam_index, new_boundary_tick)?;
        Ok(())
    }

    pub fn set_seam_config(
        &mut self,
        seam_index: usize,
        config: CompSeamConfig,
    ) -> Result<(), RecordingTakeBridgeError> {
        self.comping.set_seam_config(seam_index, config)?;
        Ok(())
    }

    pub fn create_comp_alternative(
        &mut self,
        label: Option<String>,
        clone_active: bool,
    ) -> Result<CompPlaylistId, RecordingTakeBridgeError> {
        let playlist_id = CompPlaylistId::new(self.next_playlist_id);
        self.next_playlist_id = self.next_playlist_id.saturating_add(1);
        let resolved_label = label
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| comp_slot_label_zh(self.comping.playlists.len() + 1));
        self.comping
            .create_alternative(playlist_id, resolved_label, clone_active)?;
        self.comping.switch_alternative(playlist_id)?;
        self.recompute_pool_ref_counts();
        Ok(playlist_id)
    }

    pub fn switch_comp_alternative(
        &mut self,
        playlist_id: CompPlaylistId,
    ) -> Result<(), RecordingTakeBridgeError> {
        self.comping.switch_alternative(playlist_id)?;
        self.recompute_pool_ref_counts();
        Ok(())
    }

    pub fn undo_comp(&mut self) -> bool {
        let changed = self.comping.undo();
        if changed {
            self.recompute_pool_ref_counts();
        }
        changed
    }

    pub fn redo_comp(&mut self) -> bool {
        let changed = self.comping.redo();
        if changed {
            self.recompute_pool_ref_counts();
        }
        changed
    }

    #[must_use]
    pub fn audit_orphans(&self) -> OrphanAuditReport {
        self.take_pool.audit_orphan_assets()
    }

    pub fn soft_delete_unused_takes(&mut self) -> Vec<AudioAssetId> {
        self.recompute_pool_ref_counts();
        self.take_pool.soft_delete_unused()
    }

    pub fn restore_pool_asset(
        &mut self,
        asset_id: AudioAssetId,
    ) -> Result<(), RecordingTakeBridgeError> {
        self.take_pool.restore_from_trash(asset_id)?;
        Ok(())
    }

    pub fn purge_trashed_assets(&mut self) -> Vec<TakePoolEntry> {
        let purged = self.take_pool.purge_trash();
        for entry in &purged {
            let removed_take_ids: Vec<TakeLaneId> = self
                .take_records
                .values()
                .filter(|record| record.asset_id == entry.asset_id)
                .map(|record| record.take_id)
                .collect();
            for take_id in removed_take_ids {
                self.take_records.remove(&take_id.get());
                self.comping.takes.retain(|lane| lane.id != take_id);
            }
        }
        purged
    }

    fn recompute_pool_ref_counts(&mut self) {
        let mut counts: BTreeMap<AudioAssetId, u32> = BTreeMap::new();
        for playlist in self.comping.playlists.values() {
            for region in &playlist.regions {
                if let Some(meta) = self.take_records.get(&region.take_id.get()) {
                    let count = counts.entry(meta.asset_id).or_insert(0);
                    *count = count.saturating_add(1);
                }
            }
        }
        for record in self.take_records.values() {
            let target = counts.get(&record.asset_id).copied().unwrap_or(0);
            if let Some(entry) = self.take_pool.get(record.asset_id) {
                let current = entry.ref_count;
                if target > current {
                    for _ in current..target {
                        let _ = self.take_pool.increment_ref(record.asset_id);
                    }
                } else if current > target {
                    for _ in target..current {
                        let _ = self.take_pool.decrement_ref(record.asset_id);
                    }
                }
            }
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> RecordingTakeSnapshot {
        let phase = self.fsm.phase();
        let config = self.fsm.config();
        let (input_gain, playback_gain) = self.effective_monitor_gains();
        let active_playlist = self.comping.active_comp();
        let active_playlist_label = active_playlist
            .map(|p| p.label.clone())
            .unwrap_or_else(|| DEFAULT_COMP_LABEL.to_string());
        let playlist_labels = self
            .comping
            .playlists
            .values()
            .map(|p| p.label.clone())
            .collect();

        let mut selected_ticks_by_take: BTreeMap<u64, u64> = BTreeMap::new();
        let mut quick_swipe_regions = Vec::new();
        if let Some(playlist) = active_playlist {
            for (idx, region) in playlist.regions.iter().enumerate() {
                let span = region.end_tick.saturating_sub(region.start_tick);
                let entry = selected_ticks_by_take
                    .entry(region.take_id.get())
                    .or_insert(0);
                *entry = entry.saturating_add(span);
                let seam_cfg = self.comping.seam_config_for(idx);
                quick_swipe_regions.push(QuickSwipeRegionSnapshot {
                    take_id: region.take_id,
                    start_tick: region.start_tick,
                    end_tick: region.end_tick,
                    seam_duration_ms: seam_cfg.duration_ms,
                    seam_curve_label: seam_curve_label_zh(seam_cfg.curve),
                    zero_cross_snap: seam_cfg.zero_cross_snap,
                });
            }
        }

        let take_lanes: Vec<TakeLaneRowSnapshot> = self
            .comping
            .takes
            .iter()
            .map(|lane| {
                let total_ticks = lane
                    .recorded_end_tick
                    .saturating_sub(lane.recorded_start_tick);
                let selected_ticks = selected_ticks_by_take
                    .get(&lane.id.get())
                    .copied()
                    .unwrap_or(0);
                let selected_ratio = if total_ticks > 0 {
                    (selected_ticks as f64 / total_ticks as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                TakeLaneRowSnapshot {
                    take_id: lane.id,
                    take_number: lane.take_number,
                    label: lane.name.as_str().to_string(),
                    start_tick: lane.recorded_start_tick,
                    end_tick: lane.recorded_end_tick,
                    pre_handle_frames: lane.pre_handle_frames,
                    post_handle_frames: lane.post_handle_frames,
                    peak_dbfs: lane.peak_dbfs,
                    clipped: lane.clipped,
                    rating: lane.rating,
                    favorite: lane.favorite,
                    muted: lane.muted,
                    selected_ratio,
                }
            })
            .collect();

        let audit = self.audit_orphans();
        let phase_label = phase_label_zh(phase);
        let monitor_mode_label = monitor_mode_label_zh(self.monitor_mode);
        let is_armed = !matches!(phase, RecordingPhase::Idle);
        let is_recording = matches!(phase, RecordingPhase::Recording { .. });
        let auto_punch_enabled = config.enabled && (config.auto_punch_in || config.auto_punch_out);
        let summary_text = format!(
            "状态：{phase_label}｜监听：{monitor_mode_label}｜共 {} 条泳道｜已选 {} 段拼轨选区",
            take_lanes.len(),
            quick_swipe_regions.len()
        );

        RecordingTakeSnapshot {
            track_id: self.active_track_id,
            phase_label,
            is_armed,
            is_recording,
            auto_punch_enabled,
            punch_in_tick: config.punch_in_tick,
            punch_out_tick: config.punch_out_tick,
            pre_roll_bars: config.pre_roll_bars,
            post_roll_bars: config.post_roll_bars,
            count_in_bars: config.count_in_bars,
            monitor_mode: self.monitor_mode,
            monitor_mode_label,
            low_latency_bypass: self.monitor_router.low_latency_bypass_enabled(),
            effective_input_gain: input_gain,
            effective_playback_gain: playback_gain,
            effective_latency_offset_frames: self.latency.compute_effective_offset_frames(),
            active_playlist_id: self.comping.active_playlist,
            active_playlist_label,
            playlist_labels,
            take_lanes,
            quick_swipe_regions,
            total_recorded_frames: self.fsm.total_recorded_frames(),
            orphan_count: audit.unreferenced_active_assets.len(),
            trashed_count: audit.trashed_count,
            summary_text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn build_bridge(config: PunchConfig) -> Result<RecordingTakeBridge, RecordingTakeBridgeError> {
        RecordingTakeBridge::new(
            TakeLaneGroupId::new(10),
            TrackId::new(7),
            "主唱录音组",
            config,
            RecordingLatencyConfig::default(),
            4,
            120.0,
            48_000,
        )
    }

    #[test]
    fn arm_count_in_preroll_punch_lifecycle_and_chinese_labels()
    -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = build_bridge(sample_punch_config())?;
        assert_eq!(bridge.snapshot().phase_label, "空闲");
        assert!(!bridge.snapshot().is_armed);
        assert_eq!(bridge.pre_roll_frames()?, 96_000);
        assert_eq!(bridge.post_roll_frames()?, 96_000);
        assert_eq!(bridge.handle_frames()?, 2_400);

        assert_eq!(bridge.arm()?, RecordingPhase::Armed);
        assert_eq!(bridge.snapshot().phase_label, "录音待命");
        assert!(bridge.snapshot().is_armed);

        assert_eq!(
            bridge.start_transport(0)?,
            RecordingPhase::CountIn { remaining_beats: 4 }
        );
        assert_eq!(bridge.snapshot().phase_label, "预备拍倒计时");

        for _ in 0..3 {
            let next = bridge.advance_count_in_beat(0)?;
            assert!(matches!(next, RecordingPhase::CountIn { .. }));
        }
        assert_eq!(
            bridge.advance_count_in_beat(0)?,
            RecordingPhase::PreRoll {
                remaining_frames: 96_000
            }
        );
        assert_eq!(bridge.snapshot().phase_label, "预滚动缓冲");

        assert_eq!(
            bridge.advance_frames(96_000, 480)?,
            RecordingPhase::PunchWait
        );
        assert_eq!(bridge.snapshot().phase_label, "等待自动打入");
        assert_eq!(bridge.effective_monitor_gains(), (0.0, 1.0));

        assert_eq!(
            bridge.advance_frames(256, 960)?,
            RecordingPhase::Recording {
                pass_index: 0,
                active_frames: 0
            }
        );
        assert!(bridge.snapshot().is_recording);
        assert_eq!(bridge.snapshot().phase_label, "正在录音");
        assert_eq!(bridge.effective_monitor_gains(), (1.0, 0.0));

        assert_eq!(
            bridge.advance_frames(1_024, 2_880)?,
            RecordingPhase::PostRoll {
                remaining_frames: 96_000
            }
        );
        assert_eq!(bridge.snapshot().phase_label, "后滚动收尾");

        assert_eq!(
            bridge.advance_frames(96_000, 3_600)?,
            RecordingPhase::Finalizing
        );
        assert_eq!(bridge.snapshot().phase_label, "正在提交录音");
        assert_eq!(bridge.complete_finalizing()?, RecordingPhase::Idle);
        Ok(())
    }

    #[test]
    fn quick_punch_in_and_out_without_preroll() -> Result<(), RecordingTakeBridgeError> {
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
    fn monitor_mode_cycle_and_chinese_labels() -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(2), 48_000)?;
        assert_eq!(bridge.monitor_mode(), InputMonitorMode::Auto);
        assert_eq!(bridge.snapshot().monitor_mode_label, "自动监听切换");
        assert_eq!(bridge.effective_monitor_gains(), (1.0, 0.0));

        bridge.set_transport_playing(true);
        assert_eq!(bridge.effective_monitor_gains(), (0.0, 1.0));

        assert_eq!(
            bridge.cycle_monitor_mode(),
            InputMonitorMode::HardwareDirectBypass
        );
        assert_eq!(bridge.snapshot().monitor_mode_label, "硬件直通旁路");
        assert_eq!(bridge.effective_monitor_gains(), (0.0, 0.0));

        assert_eq!(bridge.cycle_monitor_mode(), InputMonitorMode::Off);
        assert_eq!(bridge.snapshot().monitor_mode_label, "关闭监听");
        assert_eq!(bridge.effective_monitor_gains(), (0.0, 1.0));

        assert_eq!(bridge.cycle_monitor_mode(), InputMonitorMode::In);
        assert_eq!(bridge.snapshot().monitor_mode_label, "始终直通监听");
        assert_eq!(bridge.effective_monitor_gains(), (1.0, 0.0));
        Ok(())
    }

    #[test]
    fn low_latency_bypass_and_hardware_direct_mute_software_monitor()
    -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(3), 48_000)?;
        assert!(!bridge.low_latency_bypass_enabled());
        assert!(bridge.toggle_low_latency_bypass());
        assert!(bridge.snapshot().low_latency_bypass);

        bridge.set_monitor_mode(InputMonitorMode::HardwareDirectBypass);
        let input = [0.8_f32; 16];
        let playback = [0.4_f32; 16];
        let mut out_l = [1.0_f32; 16];
        let mut out_r = [1.0_f32; 16];
        bridge.process_monitor_block(&input, &input, &playback, &playback, &mut out_l, &mut out_r);
        assert!(out_l.iter().all(|&sample| sample == 0.0));
        assert!(out_r.iter().all(|&sample| sample == 0.0));
        Ok(())
    }

    #[test]
    fn cycle_take_registration_applies_handles_and_latency_compensation()
    -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = build_bridge(sample_punch_config())?;
        bridge.set_latency_config(RecordingLatencyConfig {
            driver_round_trip_frames: 256,
            measured_round_trip_frames: Some(512),
            manual_offset_frames: -12,
            auto_compensate: true,
        })?;
        bridge.arm()?;
        let mut config = sample_punch_config();
        config.count_in_bars = 0;
        config.pre_roll_bars = 0;
        config.auto_punch_in = false;
        bridge.configure_punch(config)?;
        bridge.start_transport(960)?;

        let (phase1, take1) = bridge.commit_cycle_take(960, 2_880, 4_800, -3.0, false, 1_000, 2)?;
        assert_eq!(take1.take_number, 1);
        assert_eq!(take1.pass_index, 0);
        assert_eq!(take1.label, "第 1 遍录音");
        assert_eq!(take1.compensation.trim_leading_frames, 500);
        assert_eq!(
            phase1,
            RecordingPhase::Recording {
                pass_index: 1,
                active_frames: 0
            }
        );

        let (_, take2) = bridge.commit_cycle_take(960, 2_880, 4_800, -1.0, true, 2_000, 2)?;
        assert_eq!(take2.take_number, 2);
        assert_eq!(take2.pass_index, 1);
        assert_eq!(bridge.take_count(), 2);
        assert_eq!(bridge.snapshot().effective_latency_offset_frames, 500);
        assert_eq!(bridge.snapshot().take_lanes[0].pre_handle_frames, 2_400);
        assert!(bridge.snapshot().take_lanes[1].clipped);
        Ok(())
    }

    #[test]
    fn quick_swipe_selection_updates_snapshot_and_merges_adjacent()
    -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(4), 48_000)?;
        let take1 = bridge.register_recorded_take(0, 1_920, 4_000, -4.5, false, 1_000, 2)?;
        let take2 = bridge.register_recorded_take(0, 1_920, 4_000, -3.2, false, 2_000, 2)?;

        bridge.quick_swipe_select(take1.take_id, 0, 960)?;
        bridge.quick_swipe_select(take2.take_id, 960, 1_920)?;
        let snap = bridge.snapshot();
        assert_eq!(snap.quick_swipe_regions.len(), 2);
        assert!((snap.take_lanes[0].selected_ratio - 0.5).abs() <= 1e-6);
        assert!((snap.take_lanes[1].selected_ratio - 0.5).abs() <= 1e-6);
        assert_eq!(snap.orphan_count, 0);

        bridge.quick_swipe_select(take1.take_id, 960, 1_920)?;
        let merged = bridge.snapshot();
        assert_eq!(merged.quick_swipe_regions.len(), 1);
        assert!((merged.take_lanes[0].selected_ratio - 1.0).abs() <= 1e-6);
        assert_eq!(merged.orphan_count, 1);
        Ok(())
    }

    #[test]
    fn seam_slide_and_curve_configuration_reflect_in_snapshot()
    -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(5), 48_000)?;
        let take1 = bridge.register_recorded_take(0, 2_000, 4_000, -5.0, false, 1_000, 2)?;
        let take2 = bridge.register_recorded_take(0, 2_000, 4_000, -4.0, false, 2_000, 2)?;
        bridge.quick_swipe_select(take1.take_id, 0, 1_000)?;
        bridge.quick_swipe_select(take2.take_id, 1_000, 2_000)?;

        bridge.slide_seam(0, 1_250)?;
        bridge.set_seam_config(
            0,
            CompSeamConfig {
                duration_ms: 24.0,
                offset_ratio: 0.2,
                curve: CompCrossfadeCurve::SCurve,
                zero_cross_snap: true,
            },
        )?;

        let snap = bridge.snapshot();
        assert_eq!(snap.quick_swipe_regions[0].end_tick, 1_250);
        assert_eq!(snap.quick_swipe_regions[1].start_tick, 1_250);
        assert!((snap.quick_swipe_regions[0].seam_duration_ms - 24.0).abs() <= 1e-6);
        assert_eq!(snap.quick_swipe_regions[0].seam_curve_label, "平滑曲线淡化");
        assert!(snap.quick_swipe_regions[0].zero_cross_snap);
        Ok(())
    }

    #[test]
    fn comp_alternatives_and_undo_redo_sync_correctly() -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(6), 48_000)?;
        let take1 = bridge.register_recorded_take(0, 1_920, 4_000, -5.0, false, 1_000, 2)?;
        let take2 = bridge.register_recorded_take(0, 1_920, 4_000, -4.0, false, 2_000, 2)?;
        bridge.quick_swipe_select(take1.take_id, 0, 1_920)?;

        let alt_id = bridge.create_comp_alternative(Some("拼轨备选方案".to_string()), true)?;
        assert_eq!(bridge.snapshot().active_playlist_id, alt_id);
        assert_eq!(bridge.snapshot().active_playlist_label, "拼轨备选方案");
        assert_eq!(bridge.snapshot().playlist_labels.len(), 2);

        bridge.quick_swipe_select(take2.take_id, 0, 1_920)?;
        assert_eq!(
            bridge.snapshot().quick_swipe_regions[0].take_id,
            take2.take_id
        );

        assert!(bridge.undo_comp());
        assert_eq!(
            bridge.snapshot().quick_swipe_regions[0].take_id,
            take1.take_id
        );

        assert!(bridge.redo_comp());
        assert_eq!(
            bridge.snapshot().quick_swipe_regions[0].take_id,
            take2.take_id
        );

        bridge.switch_comp_alternative(CompPlaylistId::new(1))?;
        assert_eq!(bridge.snapshot().active_playlist_label, "拼轨方案一");
        Ok(())
    }

    #[test]
    fn take_rating_favorite_and_mute_metadata_updates() -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(8), 48_000)?;
        let take = bridge.register_recorded_take(0, 960, 2_048, -6.5, false, 1_000, 2)?;

        bridge.set_take_rating(take.take_id, 5)?;
        assert!(bridge.toggle_take_favorite(take.take_id)?);
        assert!(bridge.toggle_take_muted(take.take_id)?);

        let lane = &bridge.snapshot().take_lanes[0];
        assert_eq!(lane.rating, 5);
        assert!(lane.favorite);
        assert!(lane.muted);

        assert!(matches!(
            bridge.set_take_rating(take.take_id, 6),
            Err(RecordingTakeBridgeError::InvalidParameter {
                name: "星级评分",
                ..
            })
        ));
        Ok(())
    }

    #[test]
    fn unused_take_soft_delete_restore_and_purge() -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(9), 48_000)?;
        let take1 = bridge.register_recorded_take(0, 1_920, 4_000, -4.0, false, 1_000, 2)?;
        let take2 = bridge.register_recorded_take(0, 1_920, 4_000, -3.5, false, 2_000, 2)?;
        bridge.quick_swipe_select(take1.take_id, 0, 1_920)?;

        let trashed = bridge.soft_delete_unused_takes();
        assert_eq!(trashed, vec![take2.asset_id]);
        assert_eq!(bridge.snapshot().trashed_count, 1);

        bridge.restore_pool_asset(take2.asset_id)?;
        assert_eq!(bridge.snapshot().trashed_count, 0);

        let trashed_again = bridge.soft_delete_unused_takes();
        assert_eq!(trashed_again, vec![take2.asset_id]);
        let purged = bridge.purge_trashed_assets();
        assert_eq!(purged.len(), 1);
        assert_eq!(purged[0].asset_id, take2.asset_id);
        assert_eq!(bridge.take_count(), 1);
        Ok(())
    }

    #[test]
    fn invalid_inputs_return_chinese_errors() -> Result<(), RecordingTakeBridgeError> {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(10), 48_000)?;
        assert!(matches!(
            bridge.register_recorded_take(1_000, 500, 2_048, -3.0, false, 1_000, 2),
            Err(RecordingTakeBridgeError::InvalidParameter {
                name: "录音区间",
                ..
            })
        ));
        assert!(matches!(
            bridge.register_recorded_take(0, 500, 2_048, -3.0, false, 1_000, 0),
            Err(RecordingTakeBridgeError::InvalidParameter {
                name: "声道数", ..
            })
        ));
        assert!(matches!(
            bridge.register_recorded_take(0, 500, 2_048, f64::NAN, false, 1_000, 2),
            Err(RecordingTakeBridgeError::InvalidParameter {
                name: "峰值电平",
                ..
            })
        ));
        assert!(matches!(
            bridge.toggle_take_favorite(TakeLaneId::new(999)),
            Err(RecordingTakeBridgeError::TakeNotFound { take_id: 999 })
        ));
        Ok(())
    }

    #[test]
    fn snapshot_summary_contains_phase_monitor_and_counts() -> Result<(), RecordingTakeBridgeError>
    {
        let mut bridge = RecordingTakeBridge::default_for_track(TrackId::new(11), 48_000)?;
        let take = bridge.register_recorded_take(0, 1_920, 4_000, -4.0, false, 1_000, 2)?;
        bridge.quick_swipe_select(take.take_id, 0, 960)?;
        let snap = bridge.snapshot();
        assert!(snap.summary_text.contains("空闲"));
        assert!(snap.summary_text.contains("自动监听切换"));
        assert!(snap.summary_text.contains("共 1 条泳道"));
        assert!(snap.summary_text.contains("已选 1 段拼轨选区"));
        assert!(!snap.summary_text.is_ascii());
        Ok(())
    }
}
