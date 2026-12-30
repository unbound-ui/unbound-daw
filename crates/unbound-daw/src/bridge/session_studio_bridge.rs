use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::session_arrangement_bridge::{
    ArrangementBakeOptions, ArrangementBakePlan, ArrangementBakeReceipt, CapturedEventKind,
    CapturedPerformanceEvent, LiveCaptureStream, SessionBridgeError, apply_arrangement_bake_plan,
    build_arrangement_bake_plan, rollback_arrangement_bake,
};
use unbound_daw_core::session_launcher_model::{
    ClipLaunchMode, FollowActionTarget, LaunchQuantizeGrid, SessionLauncherModelError,
    SessionMatrixModel, SlotPlaybackState,
};
use unbound_daw_core::session_studio_bridge::{
    build_slot_catalog_from_matrix, save_project_live_session_model,
};
use unbound_daw_core::timebase::{BpmMilli, SampleFrame, SampleRate, Tick, TimeSignature};
use unbound_daw_dsp::session_launch_engine_dsp::{
    RtSessionEngineTelemetry, RtSlotPlayState, SessionQuantizeGrid,
};

use crate::views::session_clip_matrix_ui::{
    CLIP_MATRIX_COLS, CLIP_MATRIX_ROWS, ClipLaunchModeBadge,
    ClipPlaybackStatus as MatrixPlayStatus, MatrixQuantizeLabel, SessionClipMatrixAction,
    SessionClipMatrixState, apply_matrix_action,
};
use crate::views::session_launch_inspector_ui::{
    ClipLaunchModeOption, ClipPlaybackStatus as InspectorPlayStatus, FollowActionKind,
    LaunchQuantizeOption, PhaseLockStatus, SessionLaunchInspectorAction,
    SessionLaunchInspectorState, apply_session_launch_inspector_action,
};

#[must_use]
pub const fn map_quantize_core_to_inspector(grid: LaunchQuantizeGrid) -> LaunchQuantizeOption {
    match grid {
        LaunchQuantizeGrid::Global => LaunchQuantizeOption::Global,
        LaunchQuantizeGrid::None => LaunchQuantizeOption::None,
        LaunchQuantizeGrid::Sixteenth => LaunchQuantizeOption::Sixteenth,
        LaunchQuantizeGrid::Eighth => LaunchQuantizeOption::Eighth,
        LaunchQuantizeGrid::Quarter => LaunchQuantizeOption::Quarter,
        LaunchQuantizeGrid::Half => LaunchQuantizeOption::Half,
        LaunchQuantizeGrid::Bar1 => LaunchQuantizeOption::Bar1,
        LaunchQuantizeGrid::Bar2 => LaunchQuantizeOption::Bar2,
        LaunchQuantizeGrid::Bar4 => LaunchQuantizeOption::Bar4,
        LaunchQuantizeGrid::Bar8 => LaunchQuantizeOption::Bar8,
    }
}

#[must_use]
pub const fn map_quantize_inspector_to_core(opt: LaunchQuantizeOption) -> LaunchQuantizeGrid {
    match opt {
        LaunchQuantizeOption::Global => LaunchQuantizeGrid::Global,
        LaunchQuantizeOption::None => LaunchQuantizeGrid::None,
        LaunchQuantizeOption::Sixteenth => LaunchQuantizeGrid::Sixteenth,
        LaunchQuantizeOption::Eighth => LaunchQuantizeGrid::Eighth,
        LaunchQuantizeOption::Quarter => LaunchQuantizeGrid::Quarter,
        LaunchQuantizeOption::Half => LaunchQuantizeGrid::Half,
        LaunchQuantizeOption::Bar1 => LaunchQuantizeGrid::Bar1,
        LaunchQuantizeOption::Bar2 => LaunchQuantizeGrid::Bar2,
        LaunchQuantizeOption::Bar4 => LaunchQuantizeGrid::Bar4,
        LaunchQuantizeOption::Bar8 => LaunchQuantizeGrid::Bar8,
    }
}

#[must_use]
pub const fn map_quantize_core_to_matrix(grid: LaunchQuantizeGrid) -> MatrixQuantizeLabel {
    match grid {
        LaunchQuantizeGrid::None => MatrixQuantizeLabel::None,
        LaunchQuantizeGrid::Sixteenth
        | LaunchQuantizeGrid::Eighth
        | LaunchQuantizeGrid::Quarter
        | LaunchQuantizeGrid::Half => MatrixQuantizeLabel::Quarter,
        LaunchQuantizeGrid::Bar1 | LaunchQuantizeGrid::Global => MatrixQuantizeLabel::Bar1,
        LaunchQuantizeGrid::Bar2 => MatrixQuantizeLabel::Bar2,
        LaunchQuantizeGrid::Bar4 | LaunchQuantizeGrid::Bar8 => MatrixQuantizeLabel::Bar4,
    }
}

#[must_use]
pub const fn map_launch_mode_core_to_matrix(mode: ClipLaunchMode) -> ClipLaunchModeBadge {
    match mode {
        ClipLaunchMode::Trigger => ClipLaunchModeBadge::Trigger,
        ClipLaunchMode::Gate => ClipLaunchModeBadge::Gate,
        ClipLaunchMode::Toggle => ClipLaunchModeBadge::Toggle,
        ClipLaunchMode::Repeat => ClipLaunchModeBadge::Repeat,
    }
}

#[must_use]
pub const fn map_launch_mode_core_to_inspector(mode: ClipLaunchMode) -> ClipLaunchModeOption {
    match mode {
        ClipLaunchMode::Trigger => ClipLaunchModeOption::Trigger,
        ClipLaunchMode::Gate => ClipLaunchModeOption::Gate,
        ClipLaunchMode::Toggle => ClipLaunchModeOption::Toggle,
        ClipLaunchMode::Repeat => ClipLaunchModeOption::Repeat,
    }
}

#[must_use]
pub const fn map_launch_mode_inspector_to_core(mode: ClipLaunchModeOption) -> ClipLaunchMode {
    match mode {
        ClipLaunchModeOption::Trigger => ClipLaunchMode::Trigger,
        ClipLaunchModeOption::Gate => ClipLaunchMode::Gate,
        ClipLaunchModeOption::Toggle => ClipLaunchMode::Toggle,
        ClipLaunchModeOption::Repeat => ClipLaunchMode::Repeat,
    }
}

#[must_use]
pub const fn map_follow_target_core_to_inspector(target: FollowActionTarget) -> FollowActionKind {
    match target {
        FollowActionTarget::None => FollowActionKind::None,
        FollowActionTarget::Stop => FollowActionKind::Stop,
        FollowActionTarget::PlayAgain => FollowActionKind::PlayAgain,
        FollowActionTarget::Prev => FollowActionKind::Previous,
        FollowActionTarget::Next => FollowActionKind::Next,
        FollowActionTarget::First => FollowActionKind::First,
        FollowActionTarget::Last => FollowActionKind::Last,
        FollowActionTarget::Any => FollowActionKind::Any,
        FollowActionTarget::Other => FollowActionKind::Other,
        FollowActionTarget::JumpScene(_) => FollowActionKind::JumpScene,
    }
}

#[must_use]
pub const fn map_follow_target_inspector_to_core(
    kind: FollowActionKind,
    target_scene: u8,
) -> FollowActionTarget {
    match kind {
        FollowActionKind::None => FollowActionTarget::None,
        FollowActionKind::Stop => FollowActionTarget::Stop,
        FollowActionKind::PlayAgain => FollowActionTarget::PlayAgain,
        FollowActionKind::Previous => FollowActionTarget::Prev,
        FollowActionKind::Next => FollowActionTarget::Next,
        FollowActionKind::First => FollowActionTarget::First,
        FollowActionKind::Last => FollowActionTarget::Last,
        FollowActionKind::Any => FollowActionTarget::Any,
        FollowActionKind::Other => FollowActionTarget::Other,
        FollowActionKind::JumpScene => FollowActionTarget::JumpScene(target_scene as u16),
    }
}

#[must_use]
pub const fn map_slot_state_core_to_matrix(state: SlotPlaybackState) -> MatrixPlayStatus {
    match state {
        SlotPlaybackState::Empty => MatrixPlayStatus::Empty,
        SlotPlaybackState::Stopped => MatrixPlayStatus::Stopped,
        SlotPlaybackState::QueuedToPlay => MatrixPlayStatus::Queued,
        SlotPlaybackState::Playing => MatrixPlayStatus::Playing,
        SlotPlaybackState::QueuedToStop => MatrixPlayStatus::StoppingQueued,
    }
}

#[must_use]
pub const fn map_slot_state_core_to_inspector(state: SlotPlaybackState) -> InspectorPlayStatus {
    match state {
        SlotPlaybackState::Playing => InspectorPlayStatus::Playing,
        SlotPlaybackState::QueuedToPlay => InspectorPlayStatus::Queued,
        SlotPlaybackState::Empty | SlotPlaybackState::Stopped | SlotPlaybackState::QueuedToStop => {
            InspectorPlayStatus::Stopped
        }
    }
}

#[must_use]
pub const fn map_dsp_quantize_to_inspector(grid: SessionQuantizeGrid) -> LaunchQuantizeOption {
    match grid {
        SessionQuantizeGrid::None => LaunchQuantizeOption::None,
        SessionQuantizeGrid::Sixteenth => LaunchQuantizeOption::Sixteenth,
        SessionQuantizeGrid::Eighth => LaunchQuantizeOption::Eighth,
        SessionQuantizeGrid::Quarter => LaunchQuantizeOption::Quarter,
        SessionQuantizeGrid::Half => LaunchQuantizeOption::Half,
        SessionQuantizeGrid::Bar1 => LaunchQuantizeOption::Bar1,
        SessionQuantizeGrid::Bar2 => LaunchQuantizeOption::Bar2,
        SessionQuantizeGrid::Bar4 => LaunchQuantizeOption::Bar4,
        SessionQuantizeGrid::Bar8 => LaunchQuantizeOption::Bar8,
        SessionQuantizeGrid::Global => LaunchQuantizeOption::Global,
    }
}

pub struct SessionStudioLockFreeBridge {
    param_revision: AtomicU64,
    telemetry_sequence: AtomicU64,
    current_bpm_milli: AtomicU32,
    phase_error_bits: AtomicU32,
    tap_confidence_bits: AtomicU32,
    phase_locked: AtomicBool,
    active_slot_count: AtomicU8,
    queued_slot_count: AtomicU8,
    slot_peaks_bits: [AtomicU32; CLIP_MATRIX_COLS],
    slot_progress_bits: [AtomicU32; CLIP_MATRIX_COLS],
    slot_states: [AtomicU8; CLIP_MATRIX_COLS],
}

impl Default for SessionStudioLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionStudioLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            param_revision: AtomicU64::new(0),
            telemetry_sequence: AtomicU64::new(0),
            current_bpm_milli: AtomicU32::new(120_000),
            phase_error_bits: AtomicU32::new(0.0_f32.to_bits()),
            tap_confidence_bits: AtomicU32::new(0.0_f32.to_bits()),
            phase_locked: AtomicBool::new(true),
            active_slot_count: AtomicU8::new(0),
            queued_slot_count: AtomicU8::new(0),
            slot_peaks_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            slot_progress_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            slot_states: std::array::from_fn(|_| AtomicU8::new(0)),
        }
    }

    pub fn record_param_revision(&self) -> u64 {
        self.param_revision.fetch_add(1, Ordering::AcqRel) + 1
    }

    #[must_use]
    pub fn param_revision(&self) -> u64 {
        self.param_revision.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn telemetry_sequence(&self) -> u64 {
        self.telemetry_sequence.load(Ordering::Acquire)
    }

    pub fn publish_telemetry(&self, telemetry: &RtSessionEngineTelemetry) {
        self.current_bpm_milli
            .store(telemetry.current_bpm_milli, Ordering::Relaxed);
        self.phase_error_bits
            .store(telemetry.phase_error_beats.to_bits(), Ordering::Relaxed);
        self.tap_confidence_bits
            .store(telemetry.tap_confidence.to_bits(), Ordering::Relaxed);
        self.phase_locked
            .store(telemetry.phase_locked, Ordering::Relaxed);
        self.active_slot_count
            .store(telemetry.active_slot_count, Ordering::Relaxed);
        self.queued_slot_count
            .store(telemetry.queued_slot_count, Ordering::Relaxed);

        let mut i = 0;
        while i < CLIP_MATRIX_COLS {
            let slot = telemetry.slots[i];
            let peak = slot.peak_left.max(slot.peak_right).clamp(0.0, 1.0);
            self.slot_peaks_bits[i].store(peak.to_bits(), Ordering::Relaxed);
            self.slot_progress_bits[i].store(
                slot.play_progress.clamp(0.0, 1.0).to_bits(),
                Ordering::Relaxed,
            );
            let encoded_state = match slot.state {
                RtSlotPlayState::Stopped => 0,
                RtSlotPlayState::QueuedLaunch => 1,
                RtSlotPlayState::Playing | RtSlotPlayState::Crossfading => 2,
                RtSlotPlayState::QueuedStop => 3,
            };
            self.slot_states[i].store(encoded_state, Ordering::Relaxed);
            i += 1;
        }
        self.telemetry_sequence.fetch_add(1, Ordering::Release);
    }

    pub fn apply_telemetry_to_views(
        &self,
        matrix: &mut SessionClipMatrixState,
        inspector: &mut SessionLaunchInspectorState,
    ) {
        let _seq = self.telemetry_sequence.load(Ordering::Acquire);
        let bpm_milli = self.current_bpm_milli.load(Ordering::Relaxed);
        let phase_err = f32::from_bits(self.phase_error_bits.load(Ordering::Relaxed));
        let confidence = f32::from_bits(self.tap_confidence_bits.load(Ordering::Relaxed));
        let locked = self.phase_locked.load(Ordering::Relaxed);

        if bpm_milli >= 20_000 {
            matrix.global_bpm_milli = bpm_milli;
            inspector.global_bar.bpm = (bpm_milli as f32) / 1000.0;
        }
        if phase_err.is_finite() {
            inspector.global_bar.phase_error_beats = phase_err.clamp(-0.5, 0.5);
        }
        if confidence.is_finite() {
            inspector.global_bar.phase_confidence_pct =
                (confidence.clamp(0.0, 1.0) * 100.0).round() as u8;
        }
        inspector.global_bar.phase_lock = if locked {
            PhaseLockStatus::Locked
        } else if confidence > 0.25 {
            PhaseLockStatus::Tracking
        } else {
            PhaseLockStatus::Unlocked
        };

        let mut col = 0;
        while col < CLIP_MATRIX_COLS {
            let peak = f32::from_bits(self.slot_peaks_bits[col].load(Ordering::Relaxed));
            if peak.is_finite() {
                matrix.tracks[col].meter_level = peak.clamp(0.0, 1.0);
            }
            let progress = f32::from_bits(self.slot_progress_bits[col].load(Ordering::Relaxed));
            let state_code = self.slot_states[col].load(Ordering::Relaxed);
            if state_code == 2 && progress.is_finite() {
                let mut row = 0;
                while row < CLIP_MATRIX_ROWS {
                    if matches!(matrix.slots[row][col].status, MatrixPlayStatus::Playing) {
                        matrix.slots[row][col].progress_ratio = progress.clamp(0.0, 1.0);
                    }
                    row += 1;
                }
            }
            col += 1;
        }
    }

    #[must_use]
    pub fn active_slot_count(&self) -> u8 {
        self.active_slot_count.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn queued_slot_count(&self) -> u8 {
        self.queued_slot_count.load(Ordering::Acquire)
    }
}

pub fn sync_views_from_core_model(
    model: &SessionMatrixModel,
    matrix: &mut SessionClipMatrixState,
    inspector: &mut SessionLaunchInspectorState,
) {
    matrix.global_quantize = map_quantize_core_to_matrix(model.global_quantize);
    inspector.global_bar.global_quantize = map_quantize_core_to_inspector(model.global_quantize);
    matrix.total_tracks = model.tracks.len().max(CLIP_MATRIX_COLS);
    matrix.total_scenes = model.scenes.len().max(CLIP_MATRIX_ROWS);

    let track_ids: Vec<TrackId> = model.tracks.iter().copied().collect();
    for (row, scene_row) in matrix.scenes.iter_mut().enumerate() {
        let scene_idx = (matrix.scene_offset + row) as u16;
        if let Some(spec) = model.scenes.get(&scene_idx) {
            scene_row.name = spec.name.clone();
            scene_row.bpm_override_milli = spec.bpm_override.map(|b| b.get());
            scene_row.time_sig_override = spec
                .time_signature_override
                .map(|ts| (ts.numerator(), ts.beat_unit().denominator()));
        }
    }

    for row in 0..CLIP_MATRIX_ROWS {
        let scene_idx = (matrix.scene_offset + row) as u16;
        for col in 0..CLIP_MATRIX_COLS {
            let Some(&track_id) = track_ids.get(matrix.track_offset + col) else {
                continue;
            };
            if let Some(core_slot) = model.slot(track_id, scene_idx) {
                let ui_slot = &mut matrix.slots[row][col];
                ui_slot.status = map_slot_state_core_to_matrix(core_slot.playback_state);
                ui_slot.launch_mode = map_launch_mode_core_to_matrix(core_slot.launch_mode);
                ui_slot.legato = core_slot.legato.enabled;
                ui_slot.looped = core_slot.loop_length_ticks > 0;
            }
        }
    }

    let (sel_col, sel_row) = matrix.selected_slot;
    if let Some(&track_id) = track_ids.get(matrix.track_offset + sel_col) {
        let scene_idx = (matrix.scene_offset + sel_row) as u16;
        if let Some(core_slot) = model.slot(track_id, scene_idx) {
            inspector.selected_clip.track_index = (matrix.track_offset + sel_col) as u8;
            inspector.selected_clip.scene_index = scene_idx.min(u16::from(u8::MAX)) as u8;
            inspector.selected_clip.playback_status =
                map_slot_state_core_to_inspector(core_slot.playback_state);
            inspector.selected_clip.quantize_override =
                map_quantize_core_to_inspector(core_slot.quantize_override);
            inspector.selected_clip.launch_mode =
                map_launch_mode_core_to_inspector(core_slot.launch_mode);
            inspector.selected_clip.legato_enabled = core_slot.legato.enabled;
            inspector.selected_clip.follow_action.enabled = core_slot.follow_action.enabled;
            inspector.selected_clip.follow_action.after_bars =
                core_slot.follow_action.after_bars.min(u16::from(u8::MAX)) as u8;
            inspector.selected_clip.follow_action.after_beats = core_slot.follow_action.after_beats;
            inspector.selected_clip.follow_action.action_a =
                map_follow_target_core_to_inspector(core_slot.follow_action.action_a);
            inspector.selected_clip.follow_action.action_b =
                map_follow_target_core_to_inspector(core_slot.follow_action.action_b);
            inspector.selected_clip.follow_action.chance_a_pct =
                core_slot.follow_action.chance_a_pct;
            inspector.selected_clip.follow_action.chance_b_pct =
                core_slot.follow_action.chance_b_pct;
        }
    }
}

pub fn apply_matrix_action_and_sync_core(
    action: SessionClipMatrixAction,
    model: &mut SessionMatrixModel,
    matrix: &mut SessionClipMatrixState,
    inspector: &mut SessionLaunchInspectorState,
    bridge: &SessionStudioLockFreeBridge,
) {
    apply_matrix_action(matrix, &action);
    let track_ids: Vec<TrackId> = model.tracks.iter().copied().collect();
    match action {
        SessionClipMatrixAction::TriggerClip {
            track_index,
            scene_index,
        } => {
            if let Some(&track_id) = track_ids.get(matrix.track_offset + track_index) {
                let abs_scene = (matrix.scene_offset + scene_index) as u16;
                if let Some(slot) = model.slot_mut(track_id, abs_scene) {
                    slot.playback_state = SlotPlaybackState::Playing;
                }
            }
            bridge.record_param_revision();
        }
        SessionClipMatrixAction::LaunchScene(scene_index) => {
            let abs_scene = (matrix.scene_offset + scene_index) as u16;
            for &track_id in &track_ids {
                if let Some(slot) = model.slot_mut(track_id, abs_scene)
                    && slot.is_populated()
                {
                    slot.playback_state = SlotPlaybackState::Playing;
                }
            }
            bridge.record_param_revision();
        }
        SessionClipMatrixAction::StopTrack(track_index) => {
            if let Some(&track_id) = track_ids.get(matrix.track_offset + track_index)
                && let Some(scene_map) = model.slots.get_mut(&track_id)
            {
                for slot in scene_map.values_mut() {
                    if slot.is_populated() {
                        slot.playback_state = SlotPlaybackState::Stopped;
                    }
                }
            }
            bridge.record_param_revision();
        }
        SessionClipMatrixAction::StopAll => {
            for scene_map in model.slots.values_mut() {
                for slot in scene_map.values_mut() {
                    if slot.is_populated() {
                        slot.playback_state = SlotPlaybackState::Stopped;
                    }
                }
            }
            bridge.record_param_revision();
        }
        _ => {}
    }
    let _ = model.refresh_checksum();
    sync_views_from_core_model(model, matrix, inspector);
}

pub fn apply_inspector_action_and_sync_core(
    action: SessionLaunchInspectorAction,
    model: &mut SessionMatrixModel,
    matrix: &mut SessionClipMatrixState,
    inspector: &mut SessionLaunchInspectorState,
    bridge: &SessionStudioLockFreeBridge,
) {
    apply_session_launch_inspector_action(inspector, &action);
    let track_ids: Vec<TrackId> = model.tracks.iter().copied().collect();
    let (sel_col, sel_row) = matrix.selected_slot;
    let abs_scene = (matrix.scene_offset + sel_row) as u16;

    match action {
        SessionLaunchInspectorAction::SetGlobalQuantize(opt) => {
            let mapped = map_quantize_inspector_to_core(opt);
            if mapped != LaunchQuantizeGrid::Global {
                model.global_quantize = mapped;
            }
            bridge.record_param_revision();
        }
        SessionLaunchInspectorAction::SetClipQuantizeOverride(opt) => {
            if let Some(&track_id) = track_ids.get(matrix.track_offset + sel_col)
                && let Some(slot) = model.slot_mut(track_id, abs_scene)
            {
                slot.quantize_override = map_quantize_inspector_to_core(opt);
            }
            bridge.record_param_revision();
        }
        SessionLaunchInspectorAction::SetClipLaunchMode(mode) => {
            if let Some(&track_id) = track_ids.get(matrix.track_offset + sel_col)
                && let Some(slot) = model.slot_mut(track_id, abs_scene)
            {
                slot.launch_mode = map_launch_mode_inspector_to_core(mode);
            }
            bridge.record_param_revision();
        }
        SessionLaunchInspectorAction::ToggleClipLegato => {
            if let Some(&track_id) = track_ids.get(matrix.track_offset + sel_col)
                && let Some(slot) = model.slot_mut(track_id, abs_scene)
            {
                slot.legato.enabled = inspector.selected_clip.legato_enabled;
            }
            bridge.record_param_revision();
        }
        SessionLaunchInspectorAction::ToggleFollowActionEnabled
        | SessionLaunchInspectorAction::StepFollowActionBars(_)
        | SessionLaunchInspectorAction::StepFollowActionBeats(_)
        | SessionLaunchInspectorAction::SetFollowActionA(_)
        | SessionLaunchInspectorAction::SetFollowActionB(_)
        | SessionLaunchInspectorAction::CycleFollowActionA
        | SessionLaunchInspectorAction::CycleFollowActionB => {
            if let Some(&track_id) = track_ids.get(matrix.track_offset + sel_col)
                && let Some(slot) = model.slot_mut(track_id, abs_scene)
            {
                let fa = inspector.selected_clip.follow_action;
                slot.follow_action.enabled = fa.enabled;
                slot.follow_action.after_bars = u16::from(fa.after_bars.max(1));
                slot.follow_action.after_beats = fa.after_beats;
                slot.follow_action.action_a =
                    map_follow_target_inspector_to_core(fa.action_a, fa.target_scene_a);
                slot.follow_action.action_b =
                    map_follow_target_inspector_to_core(fa.action_b, fa.target_scene_b);
                slot.follow_action.chance_a_pct = fa.chance_a_pct;
                slot.follow_action.chance_b_pct = fa.chance_b_pct;
            }
            bridge.record_param_revision();
        }
        _ => {}
    }

    let _ = model.refresh_checksum();
    sync_views_from_core_model(model, matrix, inspector);
}

pub fn persist_session_model_to_project(
    project: &mut Project,
    model: &SessionMatrixModel,
) -> Result<(), SessionLauncherModelError> {
    save_project_live_session_model(project, model)
}

#[derive(Debug, Clone)]
pub struct SessionArrangementBakeController {
    capture: LiveCaptureStream,
    next_seq: u64,
    last_receipt: Option<ArrangementBakeReceipt>,
}

impl SessionArrangementBakeController {
    #[must_use]
    pub fn new(
        sample_rate: SampleRate,
        bpm_milli: BpmMilli,
        time_signature: TimeSignature,
    ) -> Self {
        Self {
            capture: LiveCaptureStream::new(sample_rate, bpm_milli, time_signature),
            next_seq: 1,
            last_receipt: None,
        }
    }

    pub fn push_event(&mut self, tick: Tick, sample_frame: SampleFrame, kind: CapturedEventKind) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.capture.events.push(CapturedPerformanceEvent {
            sequence: seq,
            tick,
            sample_frame,
            kind,
        });
    }

    pub fn set_capture_end_tick(&mut self, end_tick: Tick) {
        self.capture.capture_end_tick = Some(end_tick);
    }

    pub fn build_plan(
        &self,
        model: &SessionMatrixModel,
        options: ArrangementBakeOptions,
    ) -> Result<ArrangementBakePlan, SessionBridgeError> {
        let catalog = build_slot_catalog_from_matrix(model);
        build_arrangement_bake_plan(&self.capture, &catalog, &options)
    }

    pub fn bake_into_project(
        &mut self,
        project: &mut Project,
        model: &SessionMatrixModel,
        options: ArrangementBakeOptions,
    ) -> Result<ArrangementBakeReceipt, SessionBridgeError> {
        let plan = self.build_plan(model, options)?;
        let receipt = apply_arrangement_bake_plan(project, &plan)?;
        self.last_receipt = Some(receipt.clone());
        Ok(receipt)
    }

    pub fn rollback_last_bake(
        &mut self,
        project: &mut Project,
    ) -> Result<bool, SessionBridgeError> {
        let Some(receipt) = self.last_receipt.take() else {
            return Ok(false);
        };
        rollback_arrangement_bake(project, &receipt)?;
        Ok(true)
    }

    #[must_use]
    pub const fn has_rollback_receipt(&self) -> bool {
        self.last_receipt.is_some()
    }
}
