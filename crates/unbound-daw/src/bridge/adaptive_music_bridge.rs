use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::adaptive_music_model::{
    AdaptiveMusicDocument, SegmentMatcher, SyncPointPolicy,
};
use unbound_daw_core::adaptive_music_studio_bridge::audit_adaptive_music_document;
use unbound_daw_dsp::adaptive_music_rt_dsp::{
    ADAPTIVE_MAX_VERTICAL_LAYERS, ADAPTIVE_NO_SEGMENT_ID, RtAdaptiveCommand,
    RtAdaptiveMusicTelemetry,
};

use crate::views::adaptive_music_graph_ui::{
    AdaptiveMusicGraphUiState, MAX_VISIBLE_VERTICAL_LAYERS, SegmentNodeVm, TransitionEdgeVm,
    VerticalLayerMeterVm,
};
use crate::views::rtpc_transition_panel_ui::{
    MAX_VISIBLE_FADER_SLOTS, MAX_VISIBLE_RULE_ROWS, MAX_VISIBLE_STATE_CHIPS, MAX_VISIBLE_STINGERS,
    RtpcFaderVm, RtpcTransitionPanelState, StateSwitchButtonVm, StingerTriggerVm,
    TransitionRuleRowVm,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveMusicTelemetrySnapshot {
    pub active_segment_id: u32,
    pub pending_dest_segment_id: u32,
    pub is_crossfading: bool,
    pub crossfade_progress_norm: f32,
    pub playhead_in_segment_samples: u64,
    pub active_stinger_count: u8,
    pub stinger_duck_gain_db: f32,
    pub layer_rms_linear: [f32; ADAPTIVE_MAX_VERTICAL_LAYERS],
    pub master_peak_l: f32,
    pub master_peak_r: f32,
}

impl Default for AdaptiveMusicTelemetrySnapshot {
    fn default() -> Self {
        Self {
            active_segment_id: 1,
            pending_dest_segment_id: ADAPTIVE_NO_SEGMENT_ID,
            is_crossfading: false,
            crossfade_progress_norm: 0.0,
            playhead_in_segment_samples: 0,
            active_stinger_count: 0,
            stinger_duck_gain_db: 0.0,
            layer_rms_linear: [0.0; ADAPTIVE_MAX_VERTICAL_LAYERS],
            master_peak_l: 0.0,
            master_peak_r: 0.0,
        }
    }
}

impl From<RtAdaptiveMusicTelemetry> for AdaptiveMusicTelemetrySnapshot {
    fn from(value: RtAdaptiveMusicTelemetry) -> Self {
        Self {
            active_segment_id: value.active_segment_id,
            pending_dest_segment_id: value.pending_dest_segment_id,
            is_crossfading: value.is_crossfading,
            crossfade_progress_norm: value.crossfade_progress_norm,
            playhead_in_segment_samples: value.playhead_in_segment_samples,
            active_stinger_count: value.active_stinger_count,
            stinger_duck_gain_db: value.stinger_duck_gain_db,
            layer_rms_linear: value.layer_rms_linear,
            master_peak_l: value.master_peak_l,
            master_peak_r: value.master_peak_r,
        }
    }
}

pub struct AdaptiveMusicLockFreeBridge {
    active_segment_id: AtomicU32,
    pending_dest_segment_id: AtomicU32,
    is_crossfading: AtomicBool,
    crossfade_progress_bits: AtomicU32,
    playhead_samples: AtomicU64,
    active_stinger_count: AtomicU32,
    stinger_duck_db_bits: AtomicU32,
    master_peak_l_bits: AtomicU32,
    master_peak_r_bits: AtomicU32,
    layer_rms_bits: [AtomicU32; ADAPTIVE_MAX_VERTICAL_LAYERS],
    pending_transition_target: AtomicU32,
    pending_transition_fade: AtomicU32,
    pending_stinger_id: AtomicU32,
    rtpc_targets_bits: [AtomicU32; 8],
    rtpc_dirty_mask: AtomicU32,
}

impl Default for AdaptiveMusicLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl AdaptiveMusicLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            active_segment_id: AtomicU32::new(1),
            pending_dest_segment_id: AtomicU32::new(ADAPTIVE_NO_SEGMENT_ID),
            is_crossfading: AtomicBool::new(false),
            crossfade_progress_bits: AtomicU32::new(0.0_f32.to_bits()),
            playhead_samples: AtomicU64::new(0),
            active_stinger_count: AtomicU32::new(0),
            stinger_duck_db_bits: AtomicU32::new(0.0_f32.to_bits()),
            master_peak_l_bits: AtomicU32::new(0.0_f32.to_bits()),
            master_peak_r_bits: AtomicU32::new(0.0_f32.to_bits()),
            layer_rms_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            pending_transition_target: AtomicU32::new(ADAPTIVE_NO_SEGMENT_ID),
            pending_transition_fade: AtomicU32::new(128),
            pending_stinger_id: AtomicU32::new(ADAPTIVE_NO_SEGMENT_ID),
            rtpc_targets_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            rtpc_dirty_mask: AtomicU32::new(0),
        }
    }

    pub fn publish_telemetry(&self, tel: RtAdaptiveMusicTelemetry) {
        self.active_segment_id
            .store(tel.active_segment_id, Ordering::Release);
        self.pending_dest_segment_id
            .store(tel.pending_dest_segment_id, Ordering::Release);
        self.is_crossfading
            .store(tel.is_crossfading, Ordering::Release);
        self.crossfade_progress_bits
            .store(tel.crossfade_progress_norm.to_bits(), Ordering::Release);
        self.playhead_samples
            .store(tel.playhead_in_segment_samples, Ordering::Release);
        self.active_stinger_count
            .store(u32::from(tel.active_stinger_count), Ordering::Release);
        self.stinger_duck_db_bits
            .store(tel.stinger_duck_gain_db.to_bits(), Ordering::Release);
        self.master_peak_l_bits
            .store(tel.master_peak_l.to_bits(), Ordering::Release);
        self.master_peak_r_bits
            .store(tel.master_peak_r.to_bits(), Ordering::Release);
        for (slot, &rms) in self.layer_rms_bits.iter().zip(tel.layer_rms_linear.iter()) {
            slot.store(rms.to_bits(), Ordering::Release);
        }
    }

    #[must_use]
    pub fn read_telemetry(&self) -> AdaptiveMusicTelemetrySnapshot {
        let mut layer_rms_linear = [0.0_f32; ADAPTIVE_MAX_VERTICAL_LAYERS];
        for (dst, src) in layer_rms_linear.iter_mut().zip(self.layer_rms_bits.iter()) {
            *dst = f32::from_bits(src.load(Ordering::Acquire));
        }
        AdaptiveMusicTelemetrySnapshot {
            active_segment_id: self.active_segment_id.load(Ordering::Acquire),
            pending_dest_segment_id: self.pending_dest_segment_id.load(Ordering::Acquire),
            is_crossfading: self.is_crossfading.load(Ordering::Acquire),
            crossfade_progress_norm: f32::from_bits(
                self.crossfade_progress_bits.load(Ordering::Acquire),
            ),
            playhead_in_segment_samples: self.playhead_samples.load(Ordering::Acquire),
            active_stinger_count: self
                .active_stinger_count
                .load(Ordering::Acquire)
                .min(u32::from(u8::MAX)) as u8,
            stinger_duck_gain_db: f32::from_bits(self.stinger_duck_db_bits.load(Ordering::Acquire)),
            layer_rms_linear,
            master_peak_l: f32::from_bits(self.master_peak_l_bits.load(Ordering::Acquire)),
            master_peak_r: f32::from_bits(self.master_peak_r_bits.load(Ordering::Acquire)),
        }
    }

    pub fn request_segment_transition(&self, dest_segment_id: u32, fade_samples: u32) {
        self.pending_transition_fade
            .store(fade_samples, Ordering::Release);
        self.pending_transition_target
            .store(dest_segment_id, Ordering::Release);
    }

    pub fn request_stinger_trigger(&self, stinger_slot: u32) {
        self.pending_stinger_id
            .store(stinger_slot, Ordering::Release);
    }

    pub fn set_rtpc_target_norm(&self, rtpc_slot: usize, value_norm: f32) {
        if rtpc_slot < self.rtpc_targets_bits.len() && value_norm.is_finite() {
            let clamped = value_norm.clamp(0.0, 1.0);
            self.rtpc_targets_bits[rtpc_slot].store(clamped.to_bits(), Ordering::Release);
            let bit = 1_u32 << (rtpc_slot as u32);
            self.rtpc_dirty_mask.fetch_or(bit, Ordering::AcqRel);
        }
    }

    pub fn drain_rt_commands(&self, execute_at_sample: u64, out: &mut Vec<RtAdaptiveCommand>) {
        let mask = self.rtpc_dirty_mask.swap(0, Ordering::AcqRel);
        if mask != 0 {
            for (slot, target_bits) in self.rtpc_targets_bits.iter().enumerate() {
                if (mask & (1_u32 << (slot as u32))) != 0 {
                    let val = f32::from_bits(target_bits.load(Ordering::Acquire));
                    out.push(RtAdaptiveCommand::set_rtpc(
                        slot as u32,
                        val,
                        execute_at_sample,
                    ));
                }
            }
        }
        let target = self
            .pending_transition_target
            .swap(ADAPTIVE_NO_SEGMENT_ID, Ordering::AcqRel);
        if target != ADAPTIVE_NO_SEGMENT_ID {
            let fade = self.pending_transition_fade.load(Ordering::Acquire);
            out.push(RtAdaptiveCommand::schedule_transition(
                target,
                execute_at_sample,
                fade,
            ));
        }
        let stinger = self
            .pending_stinger_id
            .swap(ADAPTIVE_NO_SEGMENT_ID, Ordering::AcqRel);
        if stinger != ADAPTIVE_NO_SEGMENT_ID {
            out.push(RtAdaptiveCommand::trigger_stinger(
                stinger,
                1.0,
                execute_at_sample,
            ));
        }
    }
}

fn sync_policy_label_zh(policy: SyncPointPolicy) -> String {
    match policy {
        SyncPointPolicy::Immediate => "立即切换".to_string(),
        SyncPointPolicy::NextBeat => "下一拍".to_string(),
        SyncPointPolicy::NextBar => "下一小节".to_string(),
        SyncPointPolicy::EntryCue => "入口标记".to_string(),
        SyncPointPolicy::ExitCue => "出口标记".to_string(),
        SyncPointPolicy::GridTicks(_) => "网格对齐".to_string(),
        SyncPointPolicy::CustomCue(_) => "自定义标记".to_string(),
    }
}

pub fn sync_adaptive_views_from_document(
    doc: &AdaptiveMusicDocument,
    graph: &mut AdaptiveMusicGraphUiState,
    panel: &mut RtpcTransitionPanelState,
) {
    let diagnostics = audit_adaptive_music_document(doc);
    let initial_id = doc.initial_segment_id.map(|id| id.0).unwrap_or(1);

    let positions: [[f32; 2]; 5] = [
        [0.18, 0.28],
        [0.50, 0.22],
        [0.80, 0.34],
        [0.64, 0.74],
        [0.26, 0.74],
    ];
    graph.nodes.clear();
    for (idx, (&seg_id, seg)) in doc.segments.iter().take(5).enumerate() {
        let bpm_int = seg.bpm_milli / 1_000;
        let has_warn = diagnostics
            .iter()
            .any(|diag| diag.segment_ids.contains(&seg_id.0));
        graph.nodes.push(SegmentNodeVm {
            segment_id: seg_id.0,
            name_zh: seg.name_zh.clone(),
            bpm_label: format!(
                "{bpm_int} 拍/分 · {}/{}",
                seg.time_sig_numerator, seg.time_sig_denominator
            ),
            pos_norm: positions[idx],
            is_active: seg_id.0 == initial_id,
            is_pending_dest: false,
            is_selected: seg_id.0 == initial_id,
            has_diagnostic_warning: has_warn,
            play_progress_norm: if seg_id.0 == initial_id { 0.32 } else { 0.0 },
        });
    }

    graph.edges.clear();
    for rule in doc.transition_rules.iter().take(8) {
        let (from_id, to_id) = match (rule.source, rule.destination) {
            (SegmentMatcher::Specific(s), SegmentMatcher::Specific(d)) => (s.0, d.0),
            (SegmentMatcher::Any, SegmentMatcher::Specific(d)) => (initial_id, d.0),
            _ => continue,
        };
        graph.edges.push(TransitionEdgeVm {
            rule_id: rule.rule_id,
            from_segment_id: from_id,
            to_segment_id: to_id,
            sync_label_zh: sync_policy_label_zh(rule.sync_policy),
            has_bridge_segment: rule.transition_segment_id.is_some(),
            is_active_transition: rule.rule_id == 1,
        });
    }

    graph.layers.clear();
    if let Some(active_seg) = doc
        .initial_segment_id
        .and_then(|id| doc.segments.get(&id))
        .or_else(|| doc.segments.values().next())
    {
        for layer in active_seg
            .vertical_layers
            .iter()
            .take(MAX_VISIBLE_VERTICAL_LAYERS)
        {
            let norm_rms = ((layer.base_gain_db + 24.0) / 30.0).clamp(0.08, 0.92) as f32;
            graph.layers.push(VerticalLayerMeterVm {
                layer_id: layer.id.0,
                name_zh: layer.name_zh.clone(),
                rms_norm: norm_rms,
                effective_gain_db: layer.base_gain_db as f32,
                muted: layer.muted,
                soloed: layer.soloed,
            });
        }
        let total = active_seg.total_length_ticks.max(1) as f32;
        graph.preview_entry_cue_norm = (active_seg.entry_cue_tick as f32 / total).clamp(0.02, 0.45);
        graph.preview_exit_cue_norm = (active_seg.exit_cue_tick as f32 / total).clamp(0.55, 0.98);
        graph.selected_segment_id = Some(active_seg.id.0);
    }

    panel.faders.clear();
    for (&rtpc_id, spec) in doc.rtpc_params.iter().take(MAX_VISIBLE_FADER_SLOTS) {
        let span = (spec.max_value - spec.min_value).max(1e-6);
        let norm = ((spec.default_value - spec.min_value) / span).clamp(0.0, 1.0) as f32;
        panel.faders.push(RtpcFaderVm {
            rtpc_id: rtpc_id.0,
            name_zh: spec.name_zh.clone(),
            value_norm: norm,
            smoothed_norm: norm,
            formatted_value: format!("{:.0}%", norm * 100.0),
        });
    }

    panel.state_switch_buttons.clear();
    for (&group_id, values) in &doc.state_groups {
        for (&value_id, label) in values {
            if panel.state_switch_buttons.len() >= MAX_VISIBLE_STATE_CHIPS {
                break;
            }
            panel.state_switch_buttons.push(StateSwitchButtonVm {
                group_id: group_id.0,
                value_id: value_id.0,
                group_name_zh: "战斗状态".to_string(),
                value_name_zh: label.clone(),
                is_switch: false,
                is_active: value_id.0 == 1,
            });
        }
    }
    for (&group_id, values) in &doc.switch_groups {
        for (&value_id, label) in values {
            if panel.state_switch_buttons.len() >= MAX_VISIBLE_STATE_CHIPS {
                break;
            }
            panel.state_switch_buttons.push(StateSwitchButtonVm {
                group_id: group_id.0,
                value_id: value_id.0,
                group_name_zh: "环境切换".to_string(),
                value_name_zh: label.clone(),
                is_switch: true,
                is_active: value_id.0 == 1,
            });
        }
    }

    panel.stingers.clear();
    for (&stinger_id, stinger) in doc.stingers.iter().take(MAX_VISIBLE_STINGERS) {
        panel.stingers.push(StingerTriggerVm {
            stinger_id: stinger_id.0,
            name_zh: stinger.name_zh.clone(),
            sync_label_zh: sync_policy_label_zh(stinger.sync_policy),
            is_queued: false,
            is_playing: false,
        });
    }

    panel.rule_rows.clear();
    for (idx, rule) in doc
        .transition_rules
        .iter()
        .take(MAX_VISIBLE_RULE_ROWS)
        .enumerate()
    {
        let src_label = match rule.source {
            SegmentMatcher::Any => "任意乐段".to_string(),
            SegmentMatcher::Specific(id) => doc
                .segments
                .get(&id)
                .map(|s| s.name_zh.clone())
                .unwrap_or_else(|| format!("乐段 {}", id.0)),
        };
        let dst_label = match rule.destination {
            SegmentMatcher::Any => "任意乐段".to_string(),
            SegmentMatcher::Specific(id) => doc
                .segments
                .get(&id)
                .map(|s| s.name_zh.clone())
                .unwrap_or_else(|| format!("乐段 {}", id.0)),
        };
        let bridge_label = rule
            .transition_segment_id
            .and_then(|id| doc.segments.get(&id))
            .map(|s| s.name_zh.clone())
            .unwrap_or_else(|| "无桥段".to_string());
        panel.rule_rows.push(TransitionRuleRowVm {
            rule_id: rule.rule_id,
            source_label_zh: src_label,
            dest_label_zh: dst_label,
            sync_label_zh: sync_policy_label_zh(rule.sync_policy),
            fade_summary_zh: format!(
                "{:.0}/{:.0} 毫秒",
                rule.fade.source_fade_out_ms, rule.fade.dest_fade_in_ms
            ),
            bridge_label_zh: bridge_label,
            selected: idx == 0,
        });
    }

    panel.diagnostic_warning_count = diagnostics.len();
    panel.status_summary_zh = if diagnostics.is_empty() {
        format!(
            "拓扑检测通过 · {} 段乐曲 · {} 条过渡规则",
            doc.segments.len(),
            doc.transition_rules.len()
        )
    } else {
        format!("检测到 {} 项拓扑告警，请复核过渡矩阵", diagnostics.len())
    };
}

pub fn feed_adaptive_telemetry_to_views(
    snap: &AdaptiveMusicTelemetrySnapshot,
    graph: &mut AdaptiveMusicGraphUiState,
    panel: &mut RtpcTransitionPanelState,
) {
    let active_display_id = snap.active_segment_id.saturating_add(1);
    let pending_display_id = if snap.pending_dest_segment_id == ADAPTIVE_NO_SEGMENT_ID {
        None
    } else {
        Some(snap.pending_dest_segment_id.saturating_add(1))
    };

    for node in &mut graph.nodes {
        node.is_active = node.segment_id == active_display_id;
        node.is_pending_dest = pending_display_id == Some(node.segment_id);
        if node.is_active {
            node.play_progress_norm =
                ((snap.playhead_in_segment_samples % 4096) as f32 / 4096.0).clamp(0.0, 1.0);
        }
    }

    for (idx, layer) in graph.layers.iter_mut().enumerate() {
        if idx < snap.layer_rms_linear.len() {
            let rms = snap.layer_rms_linear[idx];
            if rms.is_finite() {
                layer.rms_norm = rms.clamp(0.0, 1.0);
            }
        }
    }

    graph.preview_crossfade_norm = if snap.is_crossfading {
        Some(snap.crossfade_progress_norm.clamp(0.0, 1.0))
    } else {
        None
    };

    if let Some(first_stinger) = panel.stingers.first_mut() {
        first_stinger.is_playing = snap.active_stinger_count > 0;
    }
    panel.status_summary_zh = format!(
        "实时同步正常 · 活跃乐段 #{} · 活跃提示音 {} 路 · 闪避 {:.1} 分贝",
        active_display_id, snap.active_stinger_count, snap.stinger_duck_gain_db
    );
}
