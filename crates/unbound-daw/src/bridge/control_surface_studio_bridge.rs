use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use unbound_daw_audio::ControlSurfaceRtSnapshot;
use unbound_daw_core::control_surface_model::{
    BindingTarget, ControlSurfaceState, MappingSource, ResponseCurve as CoreResponseCurve,
    TakeoverMode as CoreTakeoverMode,
};
use unbound_daw_core::control_surface_studio_bridge::{
    decode_inbound_mcu_bytes, decode_inbound_osc_datagram, route_osc_message_to_bindings,
};
use unbound_daw_core::mcu_osc_protocol::{
    McuFaderTarget, McuMessage, OscPacket, fader_14bit_to_normalized_f32,
};
use unbound_daw_dsp::surface_takeover_dsp::TakeoverStatus;

use crate::views::control_surface_deck_ui::{
    CONTROL_SURFACE_BANK_SIZE, ControlSurfaceDeckAction, ControlSurfaceDeckState, TakeoverHint,
    apply_deck_action,
};
use crate::views::midi_learn_matrix_ui::{
    MappingEntry, MidiLearnMatrixAction, MidiLearnMatrixState, MidiLearnPhase, OscDirection,
    OscMessageEntry, ResponseCurveKind, SourceProtocol, TakeoverMode as UiTakeoverMode,
    apply_matrix_action,
};

pub const BRIDGE_STRIP_SLOTS: usize = CONTROL_SURFACE_BANK_SIZE;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlSurfaceBridgeSnapshot {
    pub generation: u64,
    pub strip_faders: [f32; BRIDGE_STRIP_SLOTS],
    pub master_fader: f32,
    pub touch_mask: u32,
    pub takeover_status_packed: u32,
    pub midi_learn_armed: bool,
    pub osc_inbound_count: u64,
    pub osc_outbound_count: u64,
    pub feedback_sent_count: u64,
    pub jitter_suppressed_count: u64,
}

#[derive(Debug)]
pub struct ControlSurfaceLockFreeBridge {
    generation: AtomicU64,
    strip_faders: [AtomicU32; BRIDGE_STRIP_SLOTS],
    master_fader: AtomicU32,
    touch_mask: AtomicU32,
    takeover_status_packed: AtomicU32,
    midi_learn_armed: AtomicBool,
    osc_inbound_count: AtomicU64,
    osc_outbound_count: AtomicU64,
    feedback_sent_count: AtomicU64,
    jitter_suppressed_count: AtomicU64,
}

impl Default for ControlSurfaceLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlSurfaceLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            generation: AtomicU64::new(0),
            strip_faders: core::array::from_fn(|_| AtomicU32::new(0.75_f32.to_bits())),
            master_fader: AtomicU32::new(0.78_f32.to_bits()),
            touch_mask: AtomicU32::new(0),
            takeover_status_packed: AtomicU32::new(0),
            midi_learn_armed: AtomicBool::new(false),
            osc_inbound_count: AtomicU64::new(0),
            osc_outbound_count: AtomicU64::new(0),
            feedback_sent_count: AtomicU64::new(0),
            jitter_suppressed_count: AtomicU64::new(0),
        }
    }

    pub fn publish_from_views(
        &self,
        deck: &ControlSurfaceDeckState,
        matrix: &MidiLearnMatrixState,
    ) -> u64 {
        let mut touch_bits = 0_u32;
        for (slot, fader_slot) in self
            .strip_faders
            .iter()
            .enumerate()
            .take(BRIDGE_STRIP_SLOTS)
        {
            if let Some(strip) = deck.visible_strip(slot) {
                let norm = if strip.fader_norm.is_finite() {
                    strip.fader_norm.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                fader_slot.store(norm.to_bits(), Ordering::Relaxed);
                if strip.fader_touched {
                    touch_bits |= 1_u32 << slot;
                }
            }
        }
        let master = if deck.master.fader_norm.is_finite() {
            deck.master.fader_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.master_fader.store(master.to_bits(), Ordering::Relaxed);
        if deck.master.fader_touched {
            touch_bits |= 1_u32 << BRIDGE_STRIP_SLOTS;
        }
        self.touch_mask.store(touch_bits, Ordering::Relaxed);
        self.midi_learn_armed.store(
            matrix.learn_phase == MidiLearnPhase::Listening,
            Ordering::Relaxed,
        );
        self.osc_inbound_count
            .store(matrix.osc_inbound_count, Ordering::Relaxed);
        self.osc_outbound_count
            .store(matrix.osc_outbound_count, Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::Release) + 1
    }

    pub fn publish_rt_telemetry(&self, snapshot: &ControlSurfaceRtSnapshot) -> u64 {
        let mut touch_bits = 0_u32;
        let mut packed_status = 0_u32;
        let mut total_jitter = 0_u64;
        for slot in 0..BRIDGE_STRIP_SLOTS {
            let tel = snapshot.channels[slot];
            let norm = if tel.smoothed_output.is_finite() {
                (tel.smoothed_output as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            self.strip_faders[slot].store(norm.to_bits(), Ordering::Relaxed);
            if tel.is_touched {
                touch_bits |= 1_u32 << slot;
            }
            let code = match tel.status {
                TakeoverStatus::Locked => 0_u32,
                TakeoverStatus::AwaitingMoveUp => 1_u32,
                TakeoverStatus::AwaitingMoveDown => 2_u32,
                TakeoverStatus::Scaling => 3_u32,
            };
            packed_status |= (code & 0x3) << (slot * 2);
            total_jitter = total_jitter.saturating_add(tel.jitter_suppressed_count);
        }
        let master_tel = snapshot.channels[BRIDGE_STRIP_SLOTS];
        let master_norm = if master_tel.smoothed_output.is_finite() {
            (master_tel.smoothed_output as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.master_fader
            .store(master_norm.to_bits(), Ordering::Relaxed);
        if master_tel.is_touched {
            touch_bits |= 1_u32 << BRIDGE_STRIP_SLOTS;
        }
        self.touch_mask.store(touch_bits, Ordering::Relaxed);
        self.takeover_status_packed
            .store(packed_status, Ordering::Relaxed);
        self.feedback_sent_count
            .store(snapshot.total_feedback_emitted, Ordering::Relaxed);
        self.jitter_suppressed_count
            .store(total_jitter, Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::Release) + 1
    }

    #[must_use]
    pub fn snapshot(&self) -> ControlSurfaceBridgeSnapshot {
        let generation = self.generation.load(Ordering::Acquire);
        let strip_faders = core::array::from_fn(|slot| {
            let v = f32::from_bits(self.strip_faders[slot].load(Ordering::Relaxed));
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        let raw_master = f32::from_bits(self.master_fader.load(Ordering::Relaxed));
        let master_fader = if raw_master.is_finite() {
            raw_master.clamp(0.0, 1.0)
        } else {
            0.0
        };
        ControlSurfaceBridgeSnapshot {
            generation,
            strip_faders,
            master_fader,
            touch_mask: self.touch_mask.load(Ordering::Relaxed),
            takeover_status_packed: self.takeover_status_packed.load(Ordering::Relaxed),
            midi_learn_armed: self.midi_learn_armed.load(Ordering::Relaxed),
            osc_inbound_count: self.osc_inbound_count.load(Ordering::Relaxed),
            osc_outbound_count: self.osc_outbound_count.load(Ordering::Relaxed),
            feedback_sent_count: self.feedback_sent_count.load(Ordering::Relaxed),
            jitter_suppressed_count: self.jitter_suppressed_count.load(Ordering::Relaxed),
        }
    }
}

#[must_use]
pub const fn core_curve_to_ui(curve: CoreResponseCurve) -> ResponseCurveKind {
    match curve {
        CoreResponseCurve::Linear => ResponseCurveKind::Linear,
        CoreResponseCurve::Log => ResponseCurveKind::Log,
        CoreResponseCurve::Exp => ResponseCurveKind::Exp,
        CoreResponseCurve::SCurve => ResponseCurveKind::SCurve,
        CoreResponseCurve::Stepped { .. } => ResponseCurveKind::Stepped,
    }
}

#[must_use]
pub const fn ui_curve_to_core(curve: ResponseCurveKind) -> CoreResponseCurve {
    match curve {
        ResponseCurveKind::Linear => CoreResponseCurve::Linear,
        ResponseCurveKind::Log => CoreResponseCurve::Log,
        ResponseCurveKind::Exp => CoreResponseCurve::Exp,
        ResponseCurveKind::SCurve => CoreResponseCurve::SCurve,
        ResponseCurveKind::Stepped => CoreResponseCurve::Stepped { steps: 8 },
    }
}

#[must_use]
pub const fn core_takeover_to_ui(mode: CoreTakeoverMode) -> UiTakeoverMode {
    match mode {
        CoreTakeoverMode::Jump => UiTakeoverMode::Jump,
        CoreTakeoverMode::PickUp => UiTakeoverMode::PickUp,
        CoreTakeoverMode::ValueScaling => UiTakeoverMode::ValueScaling,
        CoreTakeoverMode::RelativeTwosComp
        | CoreTakeoverMode::RelativeBinaryOffset
        | CoreTakeoverMode::RelativeSignMag => UiTakeoverMode::Relative,
    }
}

#[must_use]
pub const fn ui_takeover_to_core(mode: UiTakeoverMode) -> CoreTakeoverMode {
    match mode {
        UiTakeoverMode::Jump => CoreTakeoverMode::Jump,
        UiTakeoverMode::PickUp => CoreTakeoverMode::PickUp,
        UiTakeoverMode::ValueScaling => CoreTakeoverMode::ValueScaling,
        UiTakeoverMode::Relative => CoreTakeoverMode::RelativeTwosComp,
    }
}

#[must_use]
pub const fn dsp_takeover_status_to_hint(status: TakeoverStatus, target_norm: f32) -> TakeoverHint {
    match status {
        TakeoverStatus::Locked | TakeoverStatus::Scaling => TakeoverHint::Synced,
        TakeoverStatus::AwaitingMoveUp => TakeoverHint::MoveUp { target_norm },
        TakeoverStatus::AwaitingMoveDown => TakeoverHint::MoveDown { target_norm },
    }
}

fn format_binding_source(source: &MappingSource) -> (SourceProtocol, u8, String) {
    match source {
        MappingSource::MidiCc7 { channel, cc } => (
            SourceProtocol::MidiCc,
            channel.saturating_add(1),
            format!("控制器 {cc}"),
        ),
        MappingSource::MidiCc14 {
            channel,
            msb_cc,
            lsb_cc,
        } => (
            SourceProtocol::MidiCc,
            channel.saturating_add(1),
            format!("高精度 {msb_cc}/{lsb_cc}"),
        ),
        MappingSource::MidiNrpn14 { channel, parameter } => (
            SourceProtocol::MidiNrpn,
            channel.saturating_add(1),
            format!("参数编号 {parameter}"),
        ),
        MappingSource::PitchBend14 { channel } => (
            SourceProtocol::MidiCc,
            channel.saturating_add(1),
            format!("电动推子通道 {}", channel.saturating_add(1)),
        ),
        MappingSource::NoteOn { channel, note } => (
            SourceProtocol::MidiCc,
            channel.saturating_add(1),
            format!("音符触发 {note}"),
        ),
        MappingSource::OscAddress { address, .. } => (SourceProtocol::Osc, 0, address.clone()),
    }
}

fn format_binding_target(target: &BindingTarget) -> String {
    match target {
        BindingTarget::TrackVolume { track_id } => format!("轨道 {} · 音量推子", track_id.get()),
        BindingTarget::TrackPan { track_id } => format!("轨道 {} · 声像平衡", track_id.get()),
        BindingTarget::TrackMute { track_id } => format!("轨道 {} · 静音开关", track_id.get()),
        BindingTarget::TrackSolo { track_id } => format!("轨道 {} · 独奏开关", track_id.get()),
        BindingTarget::TrackRecArm { track_id } => format!("轨道 {} · 录音待命", track_id.get()),
        BindingTarget::TrackSendLevel {
            track_id,
            send_index,
        } => format!("轨道 {} · 发送通道 {}", track_id.get(), send_index + 1),
        BindingTarget::BusVolume { bus_id } => format!("编组总线 {} · 音量", bus_id.get()),
        BindingTarget::BusPan { bus_id } => format!("编组总线 {} · 声像", bus_id.get()),
        BindingTarget::BusMute { bus_id } => format!("编组总线 {} · 静音", bus_id.get()),
        BindingTarget::PluginParameter {
            track_id,
            slot_index,
            param_index,
        } => format!(
            "轨道 {} · 插件槽 {} 参数 {}",
            track_id.get(),
            slot_index + 1,
            param_index + 1
        ),
        BindingTarget::MasterVolume => "主控总线 · 总音量推子".to_owned(),
        BindingTarget::Transport { .. } => "主控走带 · 播放控制".to_owned(),
        BindingTarget::BankStripVolume { strip_index } => {
            format!("分组通道 {} · 电动推子", strip_index + 1)
        }
        BindingTarget::BankStripPan { strip_index } => {
            format!("分组通道 {} · 旋钮声像", strip_index + 1)
        }
        BindingTarget::BankStripMute { strip_index } => {
            format!("分组通道 {} · 静音切换", strip_index + 1)
        }
        BindingTarget::BankStripSolo { strip_index } => {
            format!("分组通道 {} · 独奏切换", strip_index + 1)
        }
        BindingTarget::BankStripRecArm { strip_index } => {
            format!("分组通道 {} · 录备切换", strip_index + 1)
        }
    }
}

pub fn sync_views_from_core_state(
    core: &ControlSurfaceState,
    deck: &mut ControlSurfaceDeckState,
    matrix: &mut MidiLearnMatrixState,
) {
    let max_off = deck.max_bank_offset();
    deck.bank_offset = core.bank.offset.min(max_off);
    deck.connected = true;

    let conflicts = core.detect_conflicts();
    let mut entries = Vec::with_capacity(core.bindings.len());
    for (idx, binding) in core.bindings.values().enumerate() {
        let (protocol, channel, address) = format_binding_source(&binding.source);
        let conflict_detail = conflicts
            .iter()
            .find(|c| c.primary_binding_id == binding.id || c.secondary_binding_id == binding.id)
            .map(|_| "检测到同源或同目标映射冲突，请一键消解".to_owned());
        entries.push(MappingEntry {
            id: (idx as u32).saturating_add(1),
            protocol,
            channel,
            address,
            target_param: format_binding_target(&binding.target),
            curve: core_curve_to_ui(binding.curve),
            takeover: core_takeover_to_ui(binding.takeover),
            normalized_value: 0.72,
            has_conflict: conflict_detail.is_some(),
            conflict_detail,
        });
    }
    if !entries.is_empty() {
        matrix.mappings = entries;
        if matrix.selected_mapping_idx >= matrix.mappings.len() {
            matrix.selected_mapping_idx = 0;
        }
    }
}

pub fn apply_deck_action_and_sync(
    core: &mut ControlSurfaceState,
    deck: &mut ControlSurfaceDeckState,
    action: &ControlSurfaceDeckAction,
) {
    apply_deck_action(deck, action);
    core.bank.offset = deck.bank_offset;
}

pub fn apply_matrix_action_and_sync(
    core: &mut ControlSurfaceState,
    matrix: &mut MidiLearnMatrixState,
    action: &MidiLearnMatrixAction,
) {
    apply_matrix_action(matrix, action);
    if let Some(binding) = core.bindings.values_mut().nth(matrix.selected_mapping_idx) {
        match action {
            MidiLearnMatrixAction::SetResponseCurve(curve) => {
                binding.curve = ui_curve_to_core(*curve);
            }
            MidiLearnMatrixAction::SetTakeoverMode(mode) => {
                binding.takeover = ui_takeover_to_core(*mode);
            }
            _ => {}
        }
    }
}

pub fn apply_rt_telemetry_to_deck(
    snapshot: &ControlSurfaceRtSnapshot,
    deck: &mut ControlSurfaceDeckState,
) {
    for (slot, &tel) in snapshot
        .channels
        .iter()
        .enumerate()
        .take(BRIDGE_STRIP_SLOTS)
    {
        if let Some(strip) = deck.visible_strip_mut(slot) {
            if tel.smoothed_output.is_finite() {
                strip.fader_norm = (tel.smoothed_output as f32).clamp(0.0, 1.0);
            }
            strip.fader_touched = tel.is_touched;
            strip.takeover = dsp_takeover_status_to_hint(
                tel.status,
                (tel.software_target as f32).clamp(0.0, 1.0),
            );
        }
    }
    let master_tel = snapshot.channels[BRIDGE_STRIP_SLOTS];
    if master_tel.smoothed_output.is_finite() {
        deck.master.fader_norm = (master_tel.smoothed_output as f32).clamp(0.0, 1.0);
    }
    deck.master.fader_touched = master_tel.is_touched;
    deck.master.takeover = dsp_takeover_status_to_hint(
        master_tel.status,
        (master_tel.software_target as f32).clamp(0.0, 1.0),
    );
}

pub fn ingest_mcu_bytes_to_deck(bytes: &[u8], deck: &mut ControlSurfaceDeckState) -> usize {
    let Ok(messages) = decode_inbound_mcu_bytes(bytes) else {
        return 0;
    };
    let mut applied = 0_usize;
    for msg in messages {
        if let McuMessage::Fader(fader) = msg {
            let norm = fader_14bit_to_normalized_f32(fader.value_14bit);
            match fader.target {
                McuFaderTarget::Channel(ch) => {
                    apply_deck_action(
                        deck,
                        &ControlSurfaceDeckAction::SetChannelFader {
                            slot: usize::from(ch),
                            norm,
                            touched: true,
                        },
                    );
                    applied += 1;
                }
                McuFaderTarget::Master => {
                    apply_deck_action(
                        deck,
                        &ControlSurfaceDeckAction::SetMasterFader {
                            norm,
                            touched: true,
                        },
                    );
                    applied += 1;
                }
            }
        }
    }
    applied
}

pub fn ingest_osc_datagram_to_views(
    bytes: &[u8],
    core: &ControlSurfaceState,
    deck: &mut ControlSurfaceDeckState,
    matrix: &mut MidiLearnMatrixState,
) -> usize {
    let Ok(packet) = decode_inbound_osc_datagram(bytes) else {
        return 0;
    };
    let mut handled = 0_usize;
    let mut stack = vec![packet];
    while let Some(pkt) = stack.pop() {
        match pkt {
            OscPacket::Bundle(bundle) => {
                for elem in bundle.elements.into_iter().rev() {
                    stack.push(elem);
                }
            }
            OscPacket::Message(msg) => {
                let routed = route_osc_message_to_bindings(core, &msg);
                matrix.osc_inbound_count = matrix.osc_inbound_count.saturating_add(1);
                let next_id = matrix
                    .osc_messages
                    .iter()
                    .map(|m| m.id)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1);
                let val_summary = routed
                    .first()
                    .map(|r| format!("{:.2}", r.mapped_value))
                    .unwrap_or_else(|| "已接收".to_owned());
                matrix.osc_messages.insert(
                    0,
                    OscMessageEntry {
                        id: next_id,
                        direction: OscDirection::Inbound,
                        address: msg.address.clone(),
                        value_summary: val_summary,
                        timestamp_label: "实时".to_owned(),
                    },
                );
                if matrix.osc_messages.len() > 12 {
                    matrix.osc_messages.truncate(12);
                }
                for item in routed {
                    match item.target {
                        BindingTarget::MasterVolume => {
                            deck.master.fader_norm = (item.mapped_value as f32).clamp(0.0, 1.0);
                        }
                        BindingTarget::BankStripVolume { strip_index } => {
                            if let Some(strip) = deck.visible_strip_mut(usize::from(strip_index)) {
                                strip.fader_norm = (item.mapped_value as f32).clamp(0.0, 1.0);
                            }
                        }
                        BindingTarget::BankStripPan { strip_index } => {
                            if let Some(strip) = deck.visible_strip_mut(usize::from(strip_index)) {
                                strip.vpot_norm = (item.mapped_value as f32).clamp(0.0, 1.0);
                            }
                        }
                        _ => {}
                    }
                    handled += 1;
                }
            }
        }
    }
    handled
}
