use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};

use crate::views::ctrl_mapping_hud_ui::copy::{
    COPY_CURVE_BIPOLAR, COPY_CURVE_EXP, COPY_CURVE_LINEAR, COPY_CURVE_LOG, COPY_CURVE_SCURVE,
    COPY_CURVE_STEPPED, COPY_FB_DISCONNECTED, COPY_FB_ECHO_SUPPRESSED, COPY_FB_SYNCED,
    COPY_FB_TOUCH_SUPPRESSED, COPY_LEARN_CAPTURED, COPY_LEARN_CONFLICT, COPY_LEARN_IDLE,
    COPY_LEARN_LISTENING, COPY_MODE_LATCH, COPY_MODE_READ, COPY_MODE_TOUCH, COPY_MODE_TRIM,
    COPY_MODE_WRITE, COPY_SRC_MIDI_CC7, COPY_SRC_MIDI_CC14, COPY_SRC_MIDI_NRPN14, COPY_SRC_NOTE_ON,
    COPY_SRC_OSC, COPY_SRC_PITCH_BEND14, COPY_TAKEOVER_JUMP, COPY_TAKEOVER_PICKUP,
    COPY_TAKEOVER_SCALING, CtrlMappingHudError,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const CTRL_MAPPING_HUD_MAX_PRIMITIVES: usize = 950;
pub const CTRL_MAPPING_BANK_SIZE: usize = 8;
pub const CTRL_MAPPING_MACRO_SLOTS: usize = 8;
pub const CTRL_MAPPING_MAX_CHANNELS: usize = 16;
const SUBNORMAL_FLUSH_THRESHOLD: f32 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutomationMode {
    #[default]
    Read,
    Write,
    Touch,
    Latch,
    Trim,
}

impl AutomationMode {
    pub const ALL: [Self; 5] = [
        Self::Read,
        Self::Write,
        Self::Touch,
        Self::Latch,
        Self::Trim,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Read => COPY_MODE_READ,
            Self::Write => COPY_MODE_WRITE,
            Self::Touch => COPY_MODE_TOUCH,
            Self::Latch => COPY_MODE_LATCH,
            Self::Trim => COPY_MODE_TRIM,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MappingSourceKind {
    #[default]
    MidiCc7,
    MidiCc14,
    MidiNrpn14,
    PitchBend14,
    NoteOn,
    OscAddress,
}

impl MappingSourceKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::MidiCc7 => COPY_SRC_MIDI_CC7,
            Self::MidiCc14 => COPY_SRC_MIDI_CC14,
            Self::MidiNrpn14 => COPY_SRC_MIDI_NRPN14,
            Self::PitchBend14 => COPY_SRC_PITCH_BEND14,
            Self::NoteOn => COPY_SRC_NOTE_ON,
            Self::OscAddress => COPY_SRC_OSC,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CurveShapeKind {
    #[default]
    Linear,
    Logarithmic,
    Exponential,
    SCurve,
    Bipolar,
    Stepped,
}

impl CurveShapeKind {
    pub const ALL: [Self; 6] = [
        Self::Linear,
        Self::Logarithmic,
        Self::Exponential,
        Self::SCurve,
        Self::Bipolar,
        Self::Stepped,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => COPY_CURVE_LINEAR,
            Self::Logarithmic => COPY_CURVE_LOG,
            Self::Exponential => COPY_CURVE_EXP,
            Self::SCurve => COPY_CURVE_SCURVE,
            Self::Bipolar => COPY_CURVE_BIPOLAR,
            Self::Stepped => COPY_CURVE_STEPPED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TakeoverMode {
    #[default]
    ImmediateJump,
    PickupLatch,
    ValueScaling,
}

impl TakeoverMode {
    pub const ALL: [Self; 3] = [Self::ImmediateJump, Self::PickupLatch, Self::ValueScaling];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ImmediateJump => COPY_TAKEOVER_JUMP,
            Self::PickupLatch => COPY_TAKEOVER_PICKUP,
            Self::ValueScaling => COPY_TAKEOVER_SCALING,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LearnPhase {
    #[default]
    Idle,
    Listening,
    Captured,
    Conflict,
}

impl LearnPhase {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => COPY_LEARN_IDLE,
            Self::Listening => COPY_LEARN_LISTENING,
            Self::Captured => COPY_LEARN_CAPTURED,
            Self::Conflict => COPY_LEARN_CONFLICT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FeedbackStatus {
    #[default]
    Synced,
    TouchSuppressed,
    EchoSuppressed,
    Disconnected,
}

impl FeedbackStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Synced => COPY_FB_SYNCED,
            Self::TouchSuppressed => COPY_FB_TOUCH_SUPPRESSED,
            Self::EchoSuppressed => COPY_FB_ECHO_SUPPRESSED,
            Self::Disconnected => COPY_FB_DISCONNECTED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone)]
pub struct ChannelMappingEntry {
    pub channel_index: usize,
    pub source_kind: MappingSourceKind,
    pub midi_channel: u8,
    pub address: String,
    pub target_param: String,
    pub curve: CurveShapeKind,
    pub takeover: TakeoverMode,
    pub value_norm: f32,
    pub is_touched: bool,
    pub echo_remaining_ms: u32,
    pub feedback_status: FeedbackStatus,
    pub has_conflict: bool,
}

#[derive(Debug, Clone)]
pub struct MacroSlotEntry {
    pub slot_index: usize,
    pub label: String,
    pub value_norm: f32,
    pub range_start: f32,
    pub range_end: f32,
    pub binding_count: u8,
    pub curve: CurveShapeKind,
    pub midi_cc: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CtrlMappingTelemetry {
    pub inbound_events: u64,
    pub outbound_feedback_events: u64,
    pub dropped_auto_events: u64,
    pub fader_feedback_hz: u16,
    pub scribble_refresh_hz: u16,
    pub echo_suppression_ms: u32,
    pub touch_return_ms: u32,
    pub mcu_roundtrip_lsb_err: u8,
}

impl Default for CtrlMappingTelemetry {
    fn default() -> Self {
        Self {
            inbound_events: 0,
            outbound_feedback_events: 0,
            dropped_auto_events: 0,
            fader_feedback_hz: 125,
            scribble_refresh_hz: 30,
            echo_suppression_ms: 120,
            touch_return_ms: 150,
            mcu_roundtrip_lsb_err: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CtrlMappingHudAction {
    SetAutomationMode(AutomationMode),
    SelectChannel(usize),
    SetChannelValue {
        channel_index: usize,
        value_norm: f32,
    },
    SetChannelTouch {
        channel_index: usize,
        touched: bool,
    },
    SetTakeoverMode {
        channel_index: usize,
        mode: TakeoverMode,
    },
    SetCurveShape {
        channel_index: usize,
        curve: CurveShapeKind,
    },
    SelectMacroSlot(usize),
    SetMacroValue {
        slot_index: usize,
        value_norm: f32,
    },
    InvertMacroRange(usize),
    ToggleLearn,
    ConfirmLearn,
    CancelLearn,
    BankPrev,
    BankNext,
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone)]
pub struct CtrlMappingHudState {
    pub theme_id: DawThemeId,
    pub automation_mode: AutomationMode,
    pub learn_phase: LearnPhase,
    pub bank_offset: usize,
    pub selected_channel: usize,
    pub selected_macro: usize,
    pub channels: Vec<ChannelMappingEntry>,
    pub macros: [MacroSlotEntry; CTRL_MAPPING_MACRO_SLOTS],
    pub telemetry: CtrlMappingTelemetry,
}

impl Default for CtrlMappingHudState {
    fn default() -> Self {
        let channels = vec![
            ChannelMappingEntry {
                channel_index: 0,
                source_kind: MappingSourceKind::PitchBend14,
                midi_channel: 1,
                address: "推子 01".to_string(),
                target_param: "主唱轨 音量".to_string(),
                curve: CurveShapeKind::Logarithmic,
                takeover: TakeoverMode::ImmediateJump,
                value_norm: 0.72,
                is_touched: true,
                echo_remaining_ms: 120,
                feedback_status: FeedbackStatus::TouchSuppressed,
                has_conflict: false,
            },
            ChannelMappingEntry {
                channel_index: 1,
                source_kind: MappingSourceKind::PitchBend14,
                midi_channel: 2,
                address: "推子 02".to_string(),
                target_param: "鼓组总线 音量".to_string(),
                curve: CurveShapeKind::Logarithmic,
                takeover: TakeoverMode::ImmediateJump,
                value_norm: 0.65,
                is_touched: false,
                echo_remaining_ms: 0,
                feedback_status: FeedbackStatus::Synced,
                has_conflict: false,
            },
            ChannelMappingEntry {
                channel_index: 2,
                source_kind: MappingSourceKind::MidiCc14,
                midi_channel: 1,
                address: "控制 01/33".to_string(),
                target_param: "合成器 滤波截止".to_string(),
                curve: CurveShapeKind::Exponential,
                takeover: TakeoverMode::PickupLatch,
                value_norm: 0.48,
                is_touched: false,
                echo_remaining_ms: 60,
                feedback_status: FeedbackStatus::EchoSuppressed,
                has_conflict: false,
            },
            ChannelMappingEntry {
                channel_index: 3,
                source_kind: MappingSourceKind::MidiCc7,
                midi_channel: 1,
                address: "控制 07".to_string(),
                target_param: "贝斯轨 音量".to_string(),
                curve: CurveShapeKind::Linear,
                takeover: TakeoverMode::ValueScaling,
                value_norm: 0.58,
                is_touched: false,
                echo_remaining_ms: 0,
                feedback_status: FeedbackStatus::Synced,
                has_conflict: false,
            },
            ChannelMappingEntry {
                channel_index: 4,
                source_kind: MappingSourceKind::MidiNrpn14,
                midi_channel: 1,
                address: "高精 0128".to_string(),
                target_param: "混响总线 干湿比".to_string(),
                curve: CurveShapeKind::SCurve,
                takeover: TakeoverMode::PickupLatch,
                value_norm: 0.34,
                is_touched: false,
                echo_remaining_ms: 0,
                feedback_status: FeedbackStatus::Synced,
                has_conflict: false,
            },
            ChannelMappingEntry {
                channel_index: 5,
                source_kind: MappingSourceKind::OscAddress,
                midi_channel: 0,
                address: "/mixer/ch6/pan".to_string(),
                target_param: "吉他轨 声像".to_string(),
                curve: CurveShapeKind::Bipolar,
                takeover: TakeoverMode::ImmediateJump,
                value_norm: 0.50,
                is_touched: false,
                echo_remaining_ms: 0,
                feedback_status: FeedbackStatus::Synced,
                has_conflict: false,
            },
            ChannelMappingEntry {
                channel_index: 6,
                source_kind: MappingSourceKind::MidiCc7,
                midi_channel: 1,
                address: "控制 74".to_string(),
                target_param: "钢琴轨 共振峰".to_string(),
                curve: CurveShapeKind::Stepped,
                takeover: TakeoverMode::ValueScaling,
                value_norm: 0.40,
                is_touched: false,
                echo_remaining_ms: 0,
                feedback_status: FeedbackStatus::Synced,
                has_conflict: false,
            },
            ChannelMappingEntry {
                channel_index: 7,
                source_kind: MappingSourceKind::NoteOn,
                midi_channel: 1,
                address: "音符 0x60".to_string(),
                target_param: "母带轨 静音切换".to_string(),
                curve: CurveShapeKind::Stepped,
                takeover: TakeoverMode::ImmediateJump,
                value_norm: 0.0,
                is_touched: false,
                echo_remaining_ms: 0,
                feedback_status: FeedbackStatus::Synced,
                has_conflict: false,
            },
        ];

        let macros = [
            MacroSlotEntry {
                slot_index: 0,
                label: "宏一 亮度".to_string(),
                value_norm: 0.62,
                range_start: 0.10,
                range_end: 0.90,
                binding_count: 3,
                curve: CurveShapeKind::Linear,
                midi_cc: Some(20),
            },
            MacroSlotEntry {
                slot_index: 1,
                label: "宏二 空间".to_string(),
                value_norm: 0.44,
                range_start: 0.0,
                range_end: 0.75,
                binding_count: 4,
                curve: CurveShapeKind::Logarithmic,
                midi_cc: Some(21),
            },
            MacroSlotEntry {
                slot_index: 2,
                label: "宏三 饱和".to_string(),
                value_norm: 0.30,
                range_start: 0.85,
                range_end: 0.15,
                binding_count: 2,
                curve: CurveShapeKind::Exponential,
                midi_cc: Some(22),
            },
            MacroSlotEntry {
                slot_index: 3,
                label: "宏四 门限".to_string(),
                value_norm: 0.55,
                range_start: 0.20,
                range_end: 0.80,
                binding_count: 1,
                curve: CurveShapeKind::SCurve,
                midi_cc: Some(23),
            },
            MacroSlotEntry {
                slot_index: 4,
                label: "宏五 声场".to_string(),
                value_norm: 0.50,
                range_start: 0.0,
                range_end: 1.0,
                binding_count: 2,
                curve: CurveShapeKind::Bipolar,
                midi_cc: Some(24),
            },
            MacroSlotEntry {
                slot_index: 5,
                label: "宏六 反馈".to_string(),
                value_norm: 0.25,
                range_start: 0.0,
                range_end: 0.60,
                binding_count: 1,
                curve: CurveShapeKind::Linear,
                midi_cc: None,
            },
            MacroSlotEntry {
                slot_index: 6,
                label: "宏七 切分".to_string(),
                value_norm: 0.75,
                range_start: 0.0,
                range_end: 1.0,
                binding_count: 2,
                curve: CurveShapeKind::Stepped,
                midi_cc: None,
            },
            MacroSlotEntry {
                slot_index: 7,
                label: "宏八 总控".to_string(),
                value_norm: 0.80,
                range_start: 0.15,
                range_end: 0.95,
                binding_count: 5,
                curve: CurveShapeKind::Logarithmic,
                midi_cc: Some(27),
            },
        ];

        Self {
            theme_id: DawThemeId::Dark,
            automation_mode: AutomationMode::Touch,
            learn_phase: LearnPhase::Idle,
            bank_offset: 0,
            selected_channel: 0,
            selected_macro: 0,
            channels,
            macros,
            telemetry: CtrlMappingTelemetry::default(),
        }
    }
}

impl CtrlMappingHudState {
    #[must_use]
    pub fn visible_channels(&self) -> &[ChannelMappingEntry] {
        let start = self.bank_offset.min(self.channels.len());
        let end = start
            .saturating_add(CTRL_MAPPING_BANK_SIZE)
            .min(self.channels.len());
        &self.channels[start..end]
    }

    #[must_use]
    pub fn conflict_pair_count(&self) -> usize {
        detect_mapping_conflicts(&self.channels).len()
    }

    pub fn refresh_conflict_flags(&mut self) {
        let conflicts = detect_mapping_conflicts(&self.channels);
        for entry in &mut self.channels {
            entry.has_conflict = false;
        }
        for indices in conflicts.values() {
            for idx in indices {
                if let Some(entry) = self.channels.get_mut(*idx) {
                    entry.has_conflict = true;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CtrlMappingHudRenderStats {
    pub header_primitives: usize,
    pub mode_bar_primitives: usize,
    pub telemetry_primitives: usize,
    pub channel_table_primitives: usize,
    pub macro_panel_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct CtrlMappingHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub learn_toggle_btn_rect: Rect,
    pub learn_confirm_btn_rect: Rect,
    pub learn_cancel_btn_rect: Rect,
    pub mode_bar_rect: Rect,
    pub mode_btn_rects: [Rect; 5],
    pub bank_prev_rect: Rect,
    pub bank_next_rect: Rect,
    pub telemetry_rect: Rect,
    pub channel_panel_rect: Rect,
    pub channel_header_rect: Rect,
    pub channel_row_rects: [Rect; CTRL_MAPPING_BANK_SIZE],
    pub macro_panel_rect: Rect,
    pub macro_slot_rects: [Rect; CTRL_MAPPING_MACRO_SLOTS],
    pub macro_invert_btn_rect: Rect,
    pub footer_rect: Rect,
}

impl CtrlMappingHudLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = viewport_size.x.max(760.0);
        let h = viewport_size.y.max(520.0);
        let pad = 12.0_f32;
        let inner_w = (w - pad * 2.0).max(600.0);

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, inner_w, 48.0);

        let btn_h = 26.0_f32;
        let btn_y = header_rect.origin.y + 11.0;
        let learn_cancel_btn_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - 84.0,
            btn_y,
            72.0,
            btn_h,
        );
        let learn_confirm_btn_rect =
            Rect::new(learn_cancel_btn_rect.origin.x - 80.0, btn_y, 72.0, btn_h);
        let learn_toggle_btn_rect =
            Rect::new(learn_confirm_btn_rect.origin.x - 84.0, btn_y, 76.0, btn_h);

        let mode_bar_rect = Rect::new(
            pad,
            header_rect.origin.y + header_rect.size.y + 8.0,
            inner_w,
            38.0,
        );
        let mode_gap = 6.0_f32;
        let mode_btn_w = 64.0_f32;
        let mode_start_x = mode_bar_rect.origin.x + 96.0;
        let mode_btn_y = mode_bar_rect.origin.y + 6.0;
        let mode_btn_rects = [
            Rect::new(mode_start_x, mode_btn_y, mode_btn_w, 26.0),
            Rect::new(
                mode_start_x + (mode_btn_w + mode_gap),
                mode_btn_y,
                mode_btn_w,
                26.0,
            ),
            Rect::new(
                mode_start_x + (mode_btn_w + mode_gap) * 2.0,
                mode_btn_y,
                mode_btn_w,
                26.0,
            ),
            Rect::new(
                mode_start_x + (mode_btn_w + mode_gap) * 3.0,
                mode_btn_y,
                mode_btn_w,
                26.0,
            ),
            Rect::new(
                mode_start_x + (mode_btn_w + mode_gap) * 4.0,
                mode_btn_y,
                mode_btn_w,
                26.0,
            ),
        ];

        let bank_next_rect = Rect::new(
            mode_bar_rect.origin.x + mode_bar_rect.size.x - 74.0,
            mode_btn_y,
            64.0,
            26.0,
        );
        let bank_prev_rect = Rect::new(bank_next_rect.origin.x - 72.0, mode_btn_y, 64.0, 26.0);

        let telemetry_rect = Rect::new(
            pad,
            mode_bar_rect.origin.y + mode_bar_rect.size.y + 8.0,
            inner_w,
            30.0,
        );

        let footer_h = 30.0_f32;
        let macro_h = 104.0_f32;
        let footer_rect = Rect::new(pad, h - pad - footer_h, inner_w, footer_h);
        let macro_panel_rect =
            Rect::new(pad, footer_rect.origin.y - 8.0 - macro_h, inner_w, macro_h);

        let channel_y = telemetry_rect.origin.y + telemetry_rect.size.y + 8.0;
        let channel_h = (macro_panel_rect.origin.y - 8.0 - channel_y).max(200.0);
        let channel_panel_rect = Rect::new(pad, channel_y, inner_w, channel_h);
        let channel_header_rect = Rect::new(
            channel_panel_rect.origin.x + 10.0,
            channel_panel_rect.origin.y + 30.0,
            channel_panel_rect.size.x - 20.0,
            24.0,
        );

        let rows_top = channel_header_rect.origin.y + channel_header_rect.size.y + 4.0;
        let rows_avail_h =
            (channel_panel_rect.origin.y + channel_panel_rect.size.y - 8.0 - rows_top).max(160.0);
        let row_gap = 3.0_f32;
        let row_h = ((rows_avail_h - row_gap * ((CTRL_MAPPING_BANK_SIZE - 1) as f32))
            / (CTRL_MAPPING_BANK_SIZE as f32))
            .max(18.0);
        let channel_row_rects = std::array::from_fn(|idx| {
            Rect::new(
                channel_header_rect.origin.x,
                rows_top + (idx as f32) * (row_h + row_gap),
                channel_header_rect.size.x,
                row_h,
            )
        });

        let macro_gap = 6.0_f32;
        let macro_inner_w = macro_panel_rect.size.x - 20.0;
        let slot_w = (macro_inner_w - macro_gap * ((CTRL_MAPPING_MACRO_SLOTS - 1) as f32))
            / (CTRL_MAPPING_MACRO_SLOTS as f32);
        let slot_y = macro_panel_rect.origin.y + 32.0;
        let slot_h = (macro_panel_rect.size.y - 40.0).max(48.0);
        let macro_slot_rects = std::array::from_fn(|idx| {
            Rect::new(
                macro_panel_rect.origin.x + 10.0 + (idx as f32) * (slot_w + macro_gap),
                slot_y,
                slot_w,
                slot_h,
            )
        });

        let macro_invert_btn_rect = Rect::new(
            macro_panel_rect.origin.x + macro_panel_rect.size.x - 86.0,
            macro_panel_rect.origin.y + 5.0,
            76.0,
            22.0,
        );

        Self {
            root_rect,
            header_rect,
            learn_toggle_btn_rect,
            learn_confirm_btn_rect,
            learn_cancel_btn_rect,
            mode_bar_rect,
            mode_btn_rects,
            bank_prev_rect,
            bank_next_rect,
            telemetry_rect,
            channel_panel_rect,
            channel_header_rect,
            channel_row_rects,
            macro_panel_rect,
            macro_slot_rects,
            macro_invert_btn_rect,
            footer_rect,
        }
    }
}

#[must_use]
pub fn sanitize_norm(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let flushed = if value.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    };
    flushed.clamp(0.0, 1.0)
}

#[must_use]
pub fn evaluate_curve(kind: CurveShapeKind, input: f32) -> f32 {
    let x = sanitize_norm(input);
    let raw = match kind {
        CurveShapeKind::Linear => x,
        CurveShapeKind::Logarithmic => (1.0 + 9.0 * x).ln() / 10.0_f32.ln(),
        CurveShapeKind::Exponential => x * x,
        CurveShapeKind::SCurve => x * x * (3.0 - 2.0 * x),
        CurveShapeKind::Bipolar => ((x - 0.5) * 2.0).clamp(-1.0, 1.0) * 0.5 + 0.5,
        CurveShapeKind::Stepped => (x * 4.0).floor() / 4.0,
    };
    sanitize_norm(raw)
}

#[must_use]
pub fn evaluate_macro_range(slot: &MacroSlotEntry) -> f32 {
    let curved = evaluate_curve(slot.curve, slot.value_norm);
    let start = sanitize_norm(slot.range_start);
    let end = sanitize_norm(slot.range_end);
    sanitize_norm(start + (end - start) * curved)
}

#[must_use]
pub fn detect_mapping_conflicts(
    channels: &[ChannelMappingEntry],
) -> BTreeMap<(u8, String), Vec<usize>> {
    let mut grouped: BTreeMap<(u8, String), Vec<usize>> = BTreeMap::new();
    for (idx, entry) in channels.iter().enumerate() {
        let key = (entry.midi_channel, entry.address.clone());
        grouped.entry(key).or_default().push(idx);
    }
    let mut conflicts = BTreeMap::new();
    for (key, indices) in grouped {
        if indices.len() > 1 {
            conflicts.insert(key, indices);
        }
    }
    conflicts
}

pub fn apply_hud_action(
    state: &mut CtrlMappingHudState,
    action: CtrlMappingHudAction,
) -> Result<bool, CtrlMappingHudError> {
    match action {
        CtrlMappingHudAction::SetAutomationMode(mode) => {
            if state.automation_mode == mode {
                return Ok(false);
            }
            state.automation_mode = mode;
            Ok(true)
        }
        CtrlMappingHudAction::SelectChannel(idx) => {
            if idx >= state.channels.len() {
                return Err(CtrlMappingHudError::InvalidChannel);
            }
            state.selected_channel = idx;
            Ok(true)
        }
        CtrlMappingHudAction::SetChannelValue {
            channel_index,
            value_norm,
        } => {
            let Some(entry) = state.channels.get_mut(channel_index) else {
                return Err(CtrlMappingHudError::InvalidChannel);
            };
            entry.value_norm = sanitize_norm(value_norm);
            state.telemetry.inbound_events = state.telemetry.inbound_events.saturating_add(1);
            if entry.is_touched {
                entry.echo_remaining_ms = state.telemetry.echo_suppression_ms;
                entry.feedback_status = FeedbackStatus::TouchSuppressed;
            }
            Ok(true)
        }
        CtrlMappingHudAction::SetChannelTouch {
            channel_index,
            touched,
        } => {
            let Some(entry) = state.channels.get_mut(channel_index) else {
                return Err(CtrlMappingHudError::InvalidChannel);
            };
            entry.is_touched = touched;
            if touched {
                entry.echo_remaining_ms = state.telemetry.echo_suppression_ms;
                entry.feedback_status = FeedbackStatus::TouchSuppressed;
            } else if entry.echo_remaining_ms > 0 {
                entry.feedback_status = FeedbackStatus::EchoSuppressed;
            } else {
                entry.feedback_status = FeedbackStatus::Synced;
            }
            Ok(true)
        }
        CtrlMappingHudAction::SetTakeoverMode {
            channel_index,
            mode,
        } => {
            let Some(entry) = state.channels.get_mut(channel_index) else {
                return Err(CtrlMappingHudError::InvalidChannel);
            };
            entry.takeover = mode;
            Ok(true)
        }
        CtrlMappingHudAction::SetCurveShape {
            channel_index,
            curve,
        } => {
            let Some(entry) = state.channels.get_mut(channel_index) else {
                return Err(CtrlMappingHudError::InvalidChannel);
            };
            entry.curve = curve;
            Ok(true)
        }
        CtrlMappingHudAction::SelectMacroSlot(slot_index) => {
            if slot_index >= CTRL_MAPPING_MACRO_SLOTS {
                return Err(CtrlMappingHudError::InvalidMacroSlot);
            }
            state.selected_macro = slot_index;
            Ok(true)
        }
        CtrlMappingHudAction::SetMacroValue {
            slot_index,
            value_norm,
        } => {
            let Some(slot) = state.macros.get_mut(slot_index) else {
                return Err(CtrlMappingHudError::InvalidMacroSlot);
            };
            slot.value_norm = sanitize_norm(value_norm);
            Ok(true)
        }
        CtrlMappingHudAction::InvertMacroRange(slot_index) => {
            let Some(slot) = state.macros.get_mut(slot_index) else {
                return Err(CtrlMappingHudError::InvalidMacroSlot);
            };
            std::mem::swap(&mut slot.range_start, &mut slot.range_end);
            Ok(true)
        }
        CtrlMappingHudAction::ToggleLearn => {
            state.learn_phase = match state.learn_phase {
                LearnPhase::Idle => LearnPhase::Listening,
                LearnPhase::Listening => LearnPhase::Idle,
                LearnPhase::Captured | LearnPhase::Conflict => LearnPhase::Listening,
            };
            Ok(true)
        }
        CtrlMappingHudAction::ConfirmLearn => {
            if !matches!(
                state.learn_phase,
                LearnPhase::Captured | LearnPhase::Conflict
            ) {
                return Err(CtrlMappingHudError::EmptyBinding);
            }
            state.learn_phase = LearnPhase::Idle;
            state.refresh_conflict_flags();
            Ok(true)
        }
        CtrlMappingHudAction::CancelLearn => {
            state.learn_phase = LearnPhase::Idle;
            Ok(true)
        }
        CtrlMappingHudAction::BankPrev => {
            if state.bank_offset == 0 {
                return Err(CtrlMappingHudError::BankBoundary);
            }
            state.bank_offset = state.bank_offset.saturating_sub(CTRL_MAPPING_BANK_SIZE);
            Ok(true)
        }
        CtrlMappingHudAction::BankNext => {
            let next_offset = state.bank_offset.saturating_add(CTRL_MAPPING_BANK_SIZE);
            if next_offset >= state.channels.len() {
                return Err(CtrlMappingHudError::BankBoundary);
            }
            state.bank_offset = next_offset;
            Ok(true)
        }
        CtrlMappingHudAction::SetTheme(theme_id) => {
            if state.theme_id == theme_id {
                return Ok(false);
            }
            state.theme_id = theme_id;
            Ok(true)
        }
    }
}
