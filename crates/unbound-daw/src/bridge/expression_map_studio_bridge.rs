use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::expression_map_model::{ExpressionMapsStudioState, OrchestralSectionPreset};
use unbound_daw_dsp::expression_map_rt_dsp::{
    BlockProcessTelemetry, CC_EXPRESSION, CC_MODULATION, CC_VIBRATO, ChannelBlockControlEnvelope,
    RemoteKeyswitchPad,
};
use unbound_daw_dsp::nodes::ExpressionMapStudioNode;

use crate::views::articulation_lane_canvas_ui::{
    ArticulationLaneCanvasState, DynamicCurveLayer, DynamicCurvePointVm,
};
use crate::views::expression_map_matrix_ui::{ExpressionMapMatrixState, OrchestralSectionKind};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressionMapTelemetrySnapshot {
    pub active_slot_id: u32,
    pub active_channel: u8,
    pub last_keyswitch_pitch: u8,
    pub cc1_norm: f32,
    pub cc11_norm: f32,
    pub cc21_norm: f32,
    pub emitted_events_total: u64,
    pub denormal_guard_hits: u64,
    pub lookahead_enabled: bool,
    pub frame_counter: u64,
}

impl Default for ExpressionMapTelemetrySnapshot {
    fn default() -> Self {
        Self {
            active_slot_id: 1,
            active_channel: 0,
            last_keyswitch_pitch: 24,
            cc1_norm: 0.72,
            cc11_norm: 0.85,
            cc21_norm: 0.50,
            emitted_events_total: 0,
            denormal_guard_hits: 0,
            lookahead_enabled: true,
            frame_counter: 0,
        }
    }
}

#[derive(Debug)]
pub struct ExpressionMapLockFreeBridge {
    active_slot_id: AtomicU32,
    active_channel: AtomicU8,
    last_keyswitch_pitch: AtomicU8,
    cc1_norm_bits: AtomicU32,
    cc11_norm_bits: AtomicU32,
    cc21_norm_bits: AtomicU32,
    emitted_events_total: AtomicU64,
    denormal_guard_hits: AtomicU64,
    lookahead_enabled: AtomicBool,
    frame_counter: AtomicU64,
    pending_pad_slot_id: AtomicU32,
    pending_pad_pitch: AtomicU8,
    pending_pad_channel: AtomicU8,
    pending_pad_velocity: AtomicU8,
    pending_pad_seq: AtomicU64,
    consumed_pad_seq: AtomicU64,
    cc1_target_bits: AtomicU32,
    cc11_target_bits: AtomicU32,
    cc21_target_bits: AtomicU32,
    cc_targets_dirty: AtomicBool,
}

impl Default for ExpressionMapLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ExpressionMapLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            active_slot_id: AtomicU32::new(1),
            active_channel: AtomicU8::new(0),
            last_keyswitch_pitch: AtomicU8::new(24),
            cc1_norm_bits: AtomicU32::new(0.72_f32.to_bits()),
            cc11_norm_bits: AtomicU32::new(0.85_f32.to_bits()),
            cc21_norm_bits: AtomicU32::new(0.50_f32.to_bits()),
            emitted_events_total: AtomicU64::new(0),
            denormal_guard_hits: AtomicU64::new(0),
            lookahead_enabled: AtomicBool::new(true),
            frame_counter: AtomicU64::new(0),
            pending_pad_slot_id: AtomicU32::new(0),
            pending_pad_pitch: AtomicU8::new(24),
            pending_pad_channel: AtomicU8::new(0),
            pending_pad_velocity: AtomicU8::new(100),
            pending_pad_seq: AtomicU64::new(0),
            consumed_pad_seq: AtomicU64::new(0),
            cc1_target_bits: AtomicU32::new(0.72_f32.to_bits()),
            cc11_target_bits: AtomicU32::new(0.85_f32.to_bits()),
            cc21_target_bits: AtomicU32::new(0.50_f32.to_bits()),
            cc_targets_dirty: AtomicBool::new(false),
        }
    }

    pub fn request_remote_pad(&self, slot_id: u32, pitch: u8, channel: u8, velocity: u8) {
        self.pending_pad_slot_id.store(slot_id, Ordering::Relaxed);
        self.pending_pad_pitch
            .store(pitch.min(127), Ordering::Relaxed);
        self.pending_pad_channel
            .store(channel.min(15), Ordering::Relaxed);
        self.pending_pad_velocity
            .store(velocity.clamp(1, 127), Ordering::Relaxed);
        self.pending_pad_seq.fetch_add(1, Ordering::Release);
    }

    pub fn set_cc_targets(&self, cc1_norm: f32, cc11_norm: f32, cc21_norm: f32) {
        let c1 = if cc1_norm.is_finite() {
            cc1_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let c11 = if cc11_norm.is_finite() {
            cc11_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let c21 = if cc21_norm.is_finite() {
            cc21_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.cc1_target_bits.store(c1.to_bits(), Ordering::Relaxed);
        self.cc11_target_bits
            .store(c11.to_bits(), Ordering::Relaxed);
        self.cc21_target_bits
            .store(c21.to_bits(), Ordering::Relaxed);
        self.cc_targets_dirty.store(true, Ordering::Release);
    }

    pub fn apply_pending_ui_commands_to_dsp(&self, node: &mut ExpressionMapStudioNode) -> bool {
        let mut applied = false;
        let pending_seq = self.pending_pad_seq.load(Ordering::Acquire);
        let consumed_seq = self.consumed_pad_seq.load(Ordering::Relaxed);
        if pending_seq != consumed_seq {
            let pad = RemoteKeyswitchPad {
                slot_id: self.pending_pad_slot_id.load(Ordering::Relaxed),
                channel: self.pending_pad_channel.load(Ordering::Relaxed),
                keyswitch_pitch: self.pending_pad_pitch.load(Ordering::Relaxed),
                keyswitch_velocity: self.pending_pad_velocity.load(Ordering::Relaxed),
                program_change: None,
                cc1_override: None,
                cc11_override: None,
                cc21_override: None,
            };
            let _ = node.trigger_remote_pad(pad);
            self.consumed_pad_seq.store(pending_seq, Ordering::Release);
            applied = true;
        }
        if self.cc_targets_dirty.swap(false, Ordering::AcqRel) {
            let ch = node.active_channel();
            let c1 = f64::from(f32::from_bits(self.cc1_target_bits.load(Ordering::Relaxed)));
            let c11 = f64::from(f32::from_bits(
                self.cc11_target_bits.load(Ordering::Relaxed),
            ));
            let c21 = f64::from(f32::from_bits(
                self.cc21_target_bits.load(Ordering::Relaxed),
            ));
            node.set_channel_cc_target_norm(ch, CC_MODULATION, c1);
            node.set_channel_cc_target_norm(ch, CC_EXPRESSION, c11);
            node.set_channel_cc_target_norm(ch, CC_VIBRATO, c21);
            applied = true;
        }
        applied
    }

    pub fn publish_from_dsp_node(&self, node: &ExpressionMapStudioNode) {
        let telemetry = node.last_telemetry();
        let envelope = node.active_channel_envelope();
        self.publish_telemetry(
            &telemetry,
            &envelope,
            node.active_channel(),
            node.last_keyswitch_pitch(),
            node.denormal_guard_hits(),
            node.lookahead_enabled(),
        );
    }

    pub fn publish_telemetry(
        &self,
        telemetry: &BlockProcessTelemetry,
        envelope: &ChannelBlockControlEnvelope,
        active_channel: u8,
        last_keyswitch_pitch: u8,
        denormal_guard_hits: u64,
        lookahead_enabled: bool,
    ) {
        let ch = active_channel.min(15);
        let slot_id = telemetry.active_slots[usize::from(ch)];
        let last_idx = telemetry.frames_processed.saturating_sub(1).min(127);
        let cc1 = envelope.cc1[last_idx].clamp(0.0, 1.0);
        let cc11 = envelope.cc11[last_idx].clamp(0.0, 1.0);
        let cc21 = envelope.cc21[last_idx].clamp(0.0, 1.0);

        self.active_slot_id.store(slot_id, Ordering::Relaxed);
        self.active_channel.store(ch, Ordering::Relaxed);
        self.last_keyswitch_pitch
            .store(last_keyswitch_pitch.min(127), Ordering::Relaxed);
        self.cc1_norm_bits.store(cc1.to_bits(), Ordering::Relaxed);
        self.cc11_norm_bits.store(cc11.to_bits(), Ordering::Relaxed);
        self.cc21_norm_bits.store(cc21.to_bits(), Ordering::Relaxed);
        self.emitted_events_total
            .fetch_add(telemetry.emitted_events as u64, Ordering::Relaxed);
        self.denormal_guard_hits
            .store(denormal_guard_hits, Ordering::Relaxed);
        self.lookahead_enabled
            .store(lookahead_enabled, Ordering::Relaxed);
        self.frame_counter.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn snapshot(&self) -> ExpressionMapTelemetrySnapshot {
        let frame_counter = self.frame_counter.load(Ordering::Acquire);
        ExpressionMapTelemetrySnapshot {
            active_slot_id: self.active_slot_id.load(Ordering::Relaxed),
            active_channel: self.active_channel.load(Ordering::Relaxed),
            last_keyswitch_pitch: self.last_keyswitch_pitch.load(Ordering::Relaxed),
            cc1_norm: f32::from_bits(self.cc1_norm_bits.load(Ordering::Relaxed)),
            cc11_norm: f32::from_bits(self.cc11_norm_bits.load(Ordering::Relaxed)),
            cc21_norm: f32::from_bits(self.cc21_norm_bits.load(Ordering::Relaxed)),
            emitted_events_total: self.emitted_events_total.load(Ordering::Relaxed),
            denormal_guard_hits: self.denormal_guard_hits.load(Ordering::Relaxed),
            lookahead_enabled: self.lookahead_enabled.load(Ordering::Relaxed),
            frame_counter,
        }
    }
}

#[must_use]
pub fn model_section_to_ui_section(section: OrchestralSectionPreset) -> OrchestralSectionKind {
    match section {
        OrchestralSectionPreset::StringsSoloAndEnsemble => OrchestralSectionKind::Strings,
        OrchestralSectionPreset::Woodwinds => OrchestralSectionKind::Woodwinds,
        OrchestralSectionPreset::Brass => OrchestralSectionKind::Brass,
        OrchestralSectionPreset::PercussionAndTimpani => OrchestralSectionKind::Percussion,
        OrchestralSectionPreset::ChoirAndHarp => OrchestralSectionKind::ChoirAndHarp,
    }
}

pub fn sync_views_from_studio_state(
    studio_state: &ExpressionMapsStudioState,
    lane_state: &mut ArticulationLaneCanvasState,
    matrix_state: &mut ExpressionMapMatrixState,
) {
    lane_state.show_lookahead_markers = studio_state.global_lookahead_enabled;
    if let Some(current_preset) = matrix_state.current_preset() {
        lane_state.map_name = current_preset.name.clone();
    } else if let Some(first_preset) = studio_state.presets.values().next() {
        lane_state.map_name = first_preset.name.clone();
    }
    matrix_state.status_notice = format!(
        "已同步 {} 套管弦乐声部映射（预读取：{}）",
        studio_state.presets.len(),
        if studio_state.global_lookahead_enabled {
            "开启"
        } else {
            "关闭"
        }
    );
}

pub fn feed_telemetry_to_views(
    snap: &ExpressionMapTelemetrySnapshot,
    lane_state: &mut ArticulationLaneCanvasState,
    matrix_state: &mut ExpressionMapMatrixState,
) {
    matrix_state.telemetry.active_slot_id = snap.active_slot_id;
    matrix_state.telemetry.active_channel = snap.active_channel.min(15);
    matrix_state.telemetry.last_keyswitch_pitch = snap.last_keyswitch_pitch.min(127);
    matrix_state.telemetry.cc1_value = (snap.cc1_norm.clamp(0.0, 1.0) * 127.0).round() as u8;
    matrix_state.telemetry.cc11_value = (snap.cc11_norm.clamp(0.0, 1.0) * 127.0).round() as u8;
    matrix_state.telemetry.cc21_value = (snap.cc21_norm.clamp(0.0, 1.0) * 127.0).round() as u8;

    if let Some(slot) = matrix_state
        .current_preset()
        .and_then(|p| p.slots.iter().find(|s| s.id == snap.active_slot_id))
    {
        matrix_state.telemetry.active_slot_name = slot.name.clone();
    }

    lane_state.show_lookahead_markers = snap.lookahead_enabled;
    let cc1_val = matrix_state.telemetry.cc1_value;
    let cc11_val = matrix_state.telemetry.cc11_value;
    if let Some(last_cc1) = lane_state.cc1_points.last_mut() {
        last_cc1.value = cc1_val;
    } else {
        lane_state.cc1_points.push(DynamicCurvePointVm {
            tick: lane_state.playhead_tick,
            value: cc1_val,
            slope: 0.0,
        });
    }
    if let Some(last_cc11) = lane_state.cc11_points.last_mut() {
        last_cc11.value = cc11_val;
    } else {
        lane_state.cc11_points.push(DynamicCurvePointVm {
            tick: lane_state.playhead_tick,
            value: cc11_val,
            slope: 0.0,
        });
    }
    lane_state.active_dynamic_layer = DynamicCurveLayer::Cc1Modulation;
}
