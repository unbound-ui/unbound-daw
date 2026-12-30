use unbound_ui::math::{Rect, Vec2};

use crate::views::midi_learn_matrix_ui::copy::{
    COPY_CURVE_EXP, COPY_CURVE_LINEAR, COPY_CURVE_LOG, COPY_CURVE_SCURVE, COPY_CURVE_STEPPED,
    COPY_PHASE_CAPTURED, COPY_PHASE_CONFLICT, COPY_PHASE_HINT_CAPTURED, COPY_PHASE_HINT_CONFLICT,
    COPY_PHASE_HINT_IDLE, COPY_PHASE_HINT_LISTENING, COPY_PHASE_IDLE, COPY_PHASE_LISTENING,
    COPY_PROTOCOL_MIDI_CC, COPY_PROTOCOL_MIDI_NRPN, COPY_PROTOCOL_OSC, COPY_TAKEOVER_DESC_JUMP,
    COPY_TAKEOVER_DESC_PICKUP, COPY_TAKEOVER_DESC_RELATIVE, COPY_TAKEOVER_DESC_SCALING,
    COPY_TAKEOVER_JUMP, COPY_TAKEOVER_PICKUP, COPY_TAKEOVER_RELATIVE, COPY_TAKEOVER_SCALING,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MIDI_LEARN_MATRIX_MAX_PRIMITIVES: usize = 1000;
pub const MAX_VISIBLE_MAPPING_ROWS: usize = 7;
pub const MAX_VISIBLE_OSC_ROWS: usize = 6;
pub const RESPONSE_CURVE_COUNT: usize = 5;
pub const TAKEOVER_MODE_COUNT: usize = 4;
pub const LEARN_PHASE_COUNT: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiLearnPhase {
    Idle,
    Listening,
    Captured,
    Conflict,
}

impl MidiLearnPhase {
    pub const ALL: [Self; LEARN_PHASE_COUNT] =
        [Self::Idle, Self::Listening, Self::Captured, Self::Conflict];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => COPY_PHASE_IDLE,
            Self::Listening => COPY_PHASE_LISTENING,
            Self::Captured => COPY_PHASE_CAPTURED,
            Self::Conflict => COPY_PHASE_CONFLICT,
        }
    }

    #[must_use]
    pub const fn hint_zh(self) -> &'static str {
        match self {
            Self::Idle => COPY_PHASE_HINT_IDLE,
            Self::Listening => COPY_PHASE_HINT_LISTENING,
            Self::Captured => COPY_PHASE_HINT_CAPTURED,
            Self::Conflict => COPY_PHASE_HINT_CONFLICT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceProtocol {
    MidiCc,
    MidiNrpn,
    Osc,
}

impl SourceProtocol {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::MidiCc => COPY_PROTOCOL_MIDI_CC,
            Self::MidiNrpn => COPY_PROTOCOL_MIDI_NRPN,
            Self::Osc => COPY_PROTOCOL_OSC,
        }
    }

    #[must_use]
    pub const fn is_network(self) -> bool {
        matches!(self, Self::Osc)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseCurveKind {
    Linear,
    Log,
    Exp,
    SCurve,
    Stepped,
}

impl ResponseCurveKind {
    pub const ALL: [Self; RESPONSE_CURVE_COUNT] = [
        Self::Linear,
        Self::Log,
        Self::Exp,
        Self::SCurve,
        Self::Stepped,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => COPY_CURVE_LINEAR,
            Self::Log => COPY_CURVE_LOG,
            Self::Exp => COPY_CURVE_EXP,
            Self::SCurve => COPY_CURVE_SCURVE,
            Self::Stepped => COPY_CURVE_STEPPED,
        }
    }
}

#[must_use]
pub fn evaluate_response_curve(kind: ResponseCurveKind, x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    match kind {
        ResponseCurveKind::Linear => t,
        ResponseCurveKind::Log => (1.0 + 9.0 * t).log10().clamp(0.0, 1.0),
        ResponseCurveKind::Exp => (t * t).clamp(0.0, 1.0),
        ResponseCurveKind::SCurve => (t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0),
        ResponseCurveKind::Stepped => {
            let steps = 8.0_f32;
            ((t * steps).floor() / steps).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverMode {
    Jump,
    PickUp,
    ValueScaling,
    Relative,
}

impl TakeoverMode {
    pub const ALL: [Self; TAKEOVER_MODE_COUNT] =
        [Self::Jump, Self::PickUp, Self::ValueScaling, Self::Relative];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Jump => COPY_TAKEOVER_JUMP,
            Self::PickUp => COPY_TAKEOVER_PICKUP,
            Self::ValueScaling => COPY_TAKEOVER_SCALING,
            Self::Relative => COPY_TAKEOVER_RELATIVE,
        }
    }

    #[must_use]
    pub const fn description_zh(self) -> &'static str {
        match self {
            Self::Jump => COPY_TAKEOVER_DESC_JUMP,
            Self::PickUp => COPY_TAKEOVER_DESC_PICKUP,
            Self::ValueScaling => COPY_TAKEOVER_DESC_SCALING,
            Self::Relative => COPY_TAKEOVER_DESC_RELATIVE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    ReplaceExisting,
    KeepExisting,
    SwitchToRelative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscDirection {
    Inbound,
    Outbound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscFilterMode {
    All,
    InboundOnly,
    OutboundOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappingEntry {
    pub id: u32,
    pub protocol: SourceProtocol,
    pub channel: u8,
    pub address: String,
    pub target_param: String,
    pub curve: ResponseCurveKind,
    pub takeover: TakeoverMode,
    pub normalized_value: f32,
    pub has_conflict: bool,
    pub conflict_detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscMessageEntry {
    pub id: u32,
    pub direction: OscDirection,
    pub address: String,
    pub value_summary: String,
    pub timestamp_label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnMatrixState {
    pub theme_id: DawThemeId,
    pub learn_phase: MidiLearnPhase,
    pub pending_target_param: String,
    pub captured_source_label: String,
    pub captured_channel: u8,
    pub captured_value: f32,
    pub conflict_existing_target: Option<String>,
    pub mappings: Vec<MappingEntry>,
    pub selected_mapping_idx: usize,
    pub preview_input: f32,
    pub osc_inbound_count: u64,
    pub osc_outbound_count: u64,
    pub osc_filter_mode: OscFilterMode,
    pub osc_search_query: String,
    pub osc_messages: Vec<OscMessageEntry>,
    pub pulse_phase: f32,
}

impl MidiLearnMatrixState {
    #[must_use]
    pub fn default_idle(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            learn_phase: MidiLearnPhase::Idle,
            pending_target_param: "主合成器 · 滤波器截止频率".to_string(),
            captured_source_label: String::new(),
            captured_channel: 1,
            captured_value: 0.0,
            conflict_existing_target: None,
            mappings: vec![
                MappingEntry {
                    id: 1,
                    protocol: SourceProtocol::MidiCc,
                    channel: 1,
                    address: "控制号 74".to_string(),
                    target_param: "主合成器 · 截止频率".to_string(),
                    curve: ResponseCurveKind::Log,
                    takeover: TakeoverMode::PickUp,
                    normalized_value: 0.64,
                    has_conflict: false,
                    conflict_detail: None,
                },
                MappingEntry {
                    id: 2,
                    protocol: SourceProtocol::MidiCc,
                    channel: 1,
                    address: "控制号 07".to_string(),
                    target_param: "鼓组总线 · 推子音量".to_string(),
                    curve: ResponseCurveKind::Linear,
                    takeover: TakeoverMode::ValueScaling,
                    normalized_value: 0.78,
                    has_conflict: false,
                    conflict_detail: None,
                },
            ],
            selected_mapping_idx: 0,
            preview_input: 0.62,
            osc_inbound_count: 128,
            osc_outbound_count: 96,
            osc_filter_mode: OscFilterMode::All,
            osc_search_query: String::new(),
            osc_messages: vec![OscMessageEntry {
                id: 1,
                direction: OscDirection::Inbound,
                address: "/mixer/ch1/fader".to_string(),
                value_summary: "0.78".to_string(),
                timestamp_label: "14:20:01".to_string(),
            }],
            pulse_phase: 0.0,
        }
    }

    #[must_use]
    pub fn listening_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::conflict_workbench_showcase(theme_id);
        state.learn_phase = MidiLearnPhase::Listening;
        state.captured_source_label = String::new();
        state.conflict_existing_target = None;
        for row in &mut state.mappings {
            row.has_conflict = false;
            row.conflict_detail = None;
        }
        state.pulse_phase = 0.45;
        state
    }

    #[must_use]
    pub fn captured_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::conflict_workbench_showcase(theme_id);
        state.learn_phase = MidiLearnPhase::Captured;
        state.captured_source_label = "控制号 71（谐振旋钮）".to_string();
        state.captured_channel = 2;
        state.captured_value = 0.72;
        state.conflict_existing_target = None;
        for row in &mut state.mappings {
            row.has_conflict = false;
            row.conflict_detail = None;
        }
        state
    }

    #[must_use]
    pub fn conflict_workbench_showcase(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            learn_phase: MidiLearnPhase::Conflict,
            pending_target_param: "人声主轨 · 混响发送量".to_string(),
            captured_source_label: "控制号 74（主控旋钮 1）".to_string(),
            captured_channel: 1,
            captured_value: 0.68,
            conflict_existing_target: Some("主合成器 · 滤波器截止频率".to_string()),
            mappings: vec![
                MappingEntry {
                    id: 1,
                    protocol: SourceProtocol::MidiCc,
                    channel: 1,
                    address: "控制号 74".to_string(),
                    target_param: "主合成器 · 截止频率".to_string(),
                    curve: ResponseCurveKind::SCurve,
                    takeover: TakeoverMode::PickUp,
                    normalized_value: 0.68,
                    has_conflict: true,
                    conflict_detail: Some("与待绑定目标共享通道 01 控制号 74".to_string()),
                },
                MappingEntry {
                    id: 2,
                    protocol: SourceProtocol::MidiNrpn,
                    channel: 1,
                    address: "高精 1024".to_string(),
                    target_param: "贝斯总线 · 低频均衡增益".to_string(),
                    curve: ResponseCurveKind::Log,
                    takeover: TakeoverMode::ValueScaling,
                    normalized_value: 0.54,
                    has_conflict: false,
                    conflict_detail: None,
                },
                MappingEntry {
                    id: 3,
                    protocol: SourceProtocol::Osc,
                    channel: 9,
                    address: "/mixer/ch3/fader".to_string(),
                    target_param: "人声主轨 · 通道推子".to_string(),
                    curve: ResponseCurveKind::Linear,
                    takeover: TakeoverMode::Jump,
                    normalized_value: 0.81,
                    has_conflict: false,
                    conflict_detail: None,
                },
                MappingEntry {
                    id: 4,
                    protocol: SourceProtocol::MidiCc,
                    channel: 2,
                    address: "控制号 10".to_string(),
                    target_param: "合成铺底 · 立体声像".to_string(),
                    curve: ResponseCurveKind::Exp,
                    takeover: TakeoverMode::Relative,
                    normalized_value: 0.42,
                    has_conflict: false,
                    conflict_detail: None,
                },
                MappingEntry {
                    id: 5,
                    protocol: SourceProtocol::Osc,
                    channel: 9,
                    address: "/fx/reverb/decay".to_string(),
                    target_param: "大厅混响 · 衰减时长".to_string(),
                    curve: ResponseCurveKind::Log,
                    takeover: TakeoverMode::PickUp,
                    normalized_value: 0.61,
                    has_conflict: false,
                    conflict_detail: None,
                },
                MappingEntry {
                    id: 6,
                    protocol: SourceProtocol::MidiCc,
                    channel: 3,
                    address: "控制号 21".to_string(),
                    target_param: "步进琶音 · 门限步数".to_string(),
                    curve: ResponseCurveKind::Stepped,
                    takeover: TakeoverMode::Relative,
                    normalized_value: 0.50,
                    has_conflict: false,
                    conflict_detail: None,
                },
                MappingEntry {
                    id: 7,
                    protocol: SourceProtocol::MidiNrpn,
                    channel: 4,
                    address: "高精 2048".to_string(),
                    target_param: "母带压限 · 阈值精调".to_string(),
                    curve: ResponseCurveKind::SCurve,
                    takeover: TakeoverMode::ValueScaling,
                    normalized_value: 0.73,
                    has_conflict: false,
                    conflict_detail: None,
                },
            ],
            selected_mapping_idx: 0,
            preview_input: 0.64,
            osc_inbound_count: 1428,
            osc_outbound_count: 892,
            osc_filter_mode: OscFilterMode::All,
            osc_search_query: "/mixer".to_string(),
            osc_messages: vec![
                OscMessageEntry {
                    id: 101,
                    direction: OscDirection::Inbound,
                    address: "/mixer/ch3/fader".to_string(),
                    value_summary: "0.81".to_string(),
                    timestamp_label: "14:32:18".to_string(),
                },
                OscMessageEntry {
                    id: 102,
                    direction: OscDirection::Outbound,
                    address: "/mixer/ch3/meter".to_string(),
                    value_summary: "-6.4 分贝".to_string(),
                    timestamp_label: "14:32:18".to_string(),
                },
                OscMessageEntry {
                    id: 103,
                    direction: OscDirection::Inbound,
                    address: "/mixer/ch1/send/reverb".to_string(),
                    value_summary: "0.68".to_string(),
                    timestamp_label: "14:32:17".to_string(),
                },
                OscMessageEntry {
                    id: 104,
                    direction: OscDirection::Outbound,
                    address: "/mixer/master/peak".to_string(),
                    value_summary: "-1.2 分贝".to_string(),
                    timestamp_label: "14:32:17".to_string(),
                },
                OscMessageEntry {
                    id: 105,
                    direction: OscDirection::Inbound,
                    address: "/mixer/ch2/pan".to_string(),
                    value_summary: "-0.16".to_string(),
                    timestamp_label: "14:32:16".to_string(),
                },
                OscMessageEntry {
                    id: 106,
                    direction: OscDirection::Outbound,
                    address: "/mixer/transport/bpm".to_string(),
                    value_summary: "124.0".to_string(),
                    timestamp_label: "14:32:15".to_string(),
                },
            ],
            pulse_phase: 0.35,
        }
    }

    #[must_use]
    pub fn full_load_stress_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::conflict_workbench_showcase(theme_id);
        state.osc_search_query = String::new();
        for idx in 0..3 {
            if let Some(row) = state.mappings.get_mut(idx) {
                row.has_conflict = true;
            }
        }
        state
    }

    #[must_use]
    pub fn conflict_count(&self) -> usize {
        self.mappings.iter().filter(|m| m.has_conflict).count()
    }

    #[must_use]
    pub fn has_any_conflict(&self) -> bool {
        self.learn_phase == MidiLearnPhase::Conflict || self.conflict_count() > 0
    }

    #[must_use]
    pub fn selected_mapping(&self) -> Option<&MappingEntry> {
        self.mappings
            .get(self.selected_mapping_idx)
            .or_else(|| self.mappings.first())
    }

    #[must_use]
    pub fn active_curve(&self) -> ResponseCurveKind {
        self.selected_mapping()
            .map_or(ResponseCurveKind::Linear, |m| m.curve)
    }

    #[must_use]
    pub fn active_takeover(&self) -> TakeoverMode {
        self.selected_mapping()
            .map_or(TakeoverMode::PickUp, |m| m.takeover)
    }

    #[must_use]
    pub fn filtered_osc_messages(&self) -> Vec<&OscMessageEntry> {
        let needle = self.osc_search_query.trim().to_ascii_lowercase();
        self.osc_messages
            .iter()
            .filter(|msg| match self.osc_filter_mode {
                OscFilterMode::All => true,
                OscFilterMode::InboundOnly => msg.direction == OscDirection::Inbound,
                OscFilterMode::OutboundOnly => msg.direction == OscDirection::Outbound,
            })
            .filter(|msg| {
                needle.is_empty()
                    || msg.address.to_ascii_lowercase().contains(&needle)
                    || msg.value_summary.to_ascii_lowercase().contains(&needle)
            })
            .take(MAX_VISIBLE_OSC_ROWS)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidiLearnMatrixAction {
    ToggleListening,
    CancelLearn,
    ConfirmCapture,
    SelectMapping(usize),
    ResolveConflict(ConflictResolution),
    SetResponseCurve(ResponseCurveKind),
    SetTakeoverMode(TakeoverMode),
    SetPreviewInput(f32),
    SetOscFilterMode(OscFilterMode),
    SetOscSearchQuery(String),
    ClearOscLog,
    AdvancePulse { dt_sec: f32 },
}

pub fn apply_matrix_action(state: &mut MidiLearnMatrixState, action: &MidiLearnMatrixAction) {
    match action {
        MidiLearnMatrixAction::ToggleListening => {
            if state.learn_phase == MidiLearnPhase::Listening {
                state.learn_phase = MidiLearnPhase::Idle;
            } else {
                state.learn_phase = MidiLearnPhase::Listening;
                state.conflict_existing_target = None;
            }
        }
        MidiLearnMatrixAction::CancelLearn => {
            state.learn_phase = MidiLearnPhase::Idle;
            state.conflict_existing_target = None;
        }
        MidiLearnMatrixAction::ConfirmCapture => {
            if state.learn_phase == MidiLearnPhase::Captured
                || state.learn_phase == MidiLearnPhase::Conflict
            {
                let next_id = state.mappings.iter().map(|m| m.id).max().unwrap_or(0) + 1;
                let address = if state.captured_source_label.is_empty() {
                    "控制号 01".to_string()
                } else {
                    state.captured_source_label.clone()
                };
                state.mappings.push(MappingEntry {
                    id: next_id,
                    protocol: SourceProtocol::MidiCc,
                    channel: state.captured_channel.max(1),
                    address,
                    target_param: state.pending_target_param.clone(),
                    curve: state.active_curve(),
                    takeover: state.active_takeover(),
                    normalized_value: state.captured_value.clamp(0.0, 1.0),
                    has_conflict: false,
                    conflict_detail: None,
                });
                state.selected_mapping_idx = state.mappings.len().saturating_sub(1);
                state.learn_phase = MidiLearnPhase::Idle;
                state.conflict_existing_target = None;
            }
        }
        MidiLearnMatrixAction::SelectMapping(idx) => {
            if *idx < state.mappings.len() {
                state.selected_mapping_idx = *idx;
                if let Some(entry) = state.mappings.get(*idx) {
                    state.preview_input = entry.normalized_value.clamp(0.0, 1.0);
                }
            }
        }
        MidiLearnMatrixAction::ResolveConflict(resolution) => match resolution {
            ConflictResolution::ReplaceExisting => {
                if let Some(conflict_row) = state.mappings.iter_mut().find(|m| m.has_conflict) {
                    conflict_row.target_param = state.pending_target_param.clone();
                    conflict_row.has_conflict = false;
                    conflict_row.conflict_detail = None;
                }
                state.learn_phase = MidiLearnPhase::Idle;
                state.conflict_existing_target = None;
            }
            ConflictResolution::KeepExisting => {
                for row in &mut state.mappings {
                    row.has_conflict = false;
                    row.conflict_detail = None;
                }
                state.learn_phase = MidiLearnPhase::Idle;
                state.conflict_existing_target = None;
            }
            ConflictResolution::SwitchToRelative => {
                for row in &mut state.mappings {
                    if row.has_conflict {
                        row.takeover = TakeoverMode::Relative;
                        row.has_conflict = false;
                        row.conflict_detail = None;
                    }
                }
                state.learn_phase = MidiLearnPhase::Captured;
                state.conflict_existing_target = None;
            }
        },
        MidiLearnMatrixAction::SetResponseCurve(curve) => {
            if let Some(entry) = state.mappings.get_mut(state.selected_mapping_idx) {
                entry.curve = *curve;
            }
        }
        MidiLearnMatrixAction::SetTakeoverMode(mode) => {
            if let Some(entry) = state.mappings.get_mut(state.selected_mapping_idx) {
                entry.takeover = *mode;
            }
        }
        MidiLearnMatrixAction::SetPreviewInput(val) => {
            state.preview_input = val.clamp(0.0, 1.0);
        }
        MidiLearnMatrixAction::SetOscFilterMode(mode) => {
            state.osc_filter_mode = *mode;
        }
        MidiLearnMatrixAction::SetOscSearchQuery(query) => {
            state.osc_search_query = query.clone();
        }
        MidiLearnMatrixAction::ClearOscLog => {
            state.osc_messages.clear();
        }
        MidiLearnMatrixAction::AdvancePulse { dt_sec } => {
            if dt_sec.is_finite() && *dt_sec > 0.0 {
                state.pulse_phase = (state.pulse_phase + dt_sec * 1.4).fract();
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MidiLearnMatrixRenderStats {
    pub header_primitives: usize,
    pub learn_panel_primitives: usize,
    pub matrix_table_primitives: usize,
    pub curve_editor_primitives: usize,
    pub osc_monitor_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiLearnMatrixLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub learn_panel_rect: Rect,
    pub learn_phase_rects: [Rect; LEARN_PHASE_COUNT],
    pub learn_toggle_btn_rect: Rect,
    pub learn_confirm_btn_rect: Rect,
    pub learn_cancel_btn_rect: Rect,
    pub matrix_panel_rect: Rect,
    pub matrix_header_rect: Rect,
    pub matrix_row_rects: [Rect; MAX_VISIBLE_MAPPING_ROWS],
    pub conflict_bar_rect: Rect,
    pub conflict_replace_btn_rect: Rect,
    pub conflict_keep_btn_rect: Rect,
    pub conflict_relative_btn_rect: Rect,
    pub curve_panel_rect: Rect,
    pub curve_tab_rects: [Rect; RESPONSE_CURVE_COUNT],
    pub curve_plot_rect: Rect,
    pub takeover_btn_rects: [Rect; TAKEOVER_MODE_COUNT],
    pub takeover_desc_rect: Rect,
    pub osc_panel_rect: Rect,
    pub osc_filter_all_rect: Rect,
    pub osc_filter_in_rect: Rect,
    pub osc_filter_out_rect: Rect,
    pub osc_clear_btn_rect: Rect,
    pub osc_search_rect: Rect,
    pub osc_row_rects: [Rect; MAX_VISIBLE_OSC_ROWS],
}

impl MidiLearnMatrixLayout {
    #[must_use]
    pub fn compute(viewport: Vec2) -> Self {
        let width = viewport.x.max(960.0);
        let height = viewport.y.max(660.0);
        let pad = 14.0_f32;
        let gap = 12.0_f32;
        let header_h = 46.0_f32;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (height - body_y - pad).max(480.0);
        let body_w = width - pad * 2.0;

        let left_w = ((body_w - gap) * 0.61).floor();
        let right_w = (body_w - gap - left_w).max(320.0);
        let left_x = pad;
        let right_x = left_x + left_w + gap;

        let learn_h = 148.0_f32;
        let learn_panel_rect = Rect::new(left_x, body_y, left_w, learn_h);

        let inner_x = learn_panel_rect.origin.x + 12.0;
        let inner_w = learn_panel_rect.size.x - 24.0;
        let phase_y = learn_panel_rect.origin.y + 36.0;
        let phase_gap = 8.0_f32;
        let phase_w = ((inner_w - phase_gap * 3.0) / 4.0).floor();
        let mut learn_phase_rects = [Rect::ZERO; LEARN_PHASE_COUNT];
        for (i, slot) in learn_phase_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                inner_x + (phase_w + phase_gap) * (i as f32),
                phase_y,
                phase_w,
                28.0,
            );
        }

        let btn_y = learn_panel_rect.origin.y + learn_h - 36.0;
        let btn_h = 26.0_f32;
        let btn_w = 96.0_f32;
        let learn_toggle_btn_rect = Rect::new(inner_x, btn_y, btn_w, btn_h);
        let learn_confirm_btn_rect = Rect::new(inner_x + btn_w + 8.0, btn_y, btn_w, btn_h);
        let learn_cancel_btn_rect = Rect::new(inner_x + (btn_w + 8.0) * 2.0, btn_y, btn_w, btn_h);

        let matrix_y = learn_panel_rect.origin.y + learn_panel_rect.size.y + gap;
        let matrix_h = (body_y + body_h - matrix_y).max(280.0);
        let matrix_panel_rect = Rect::new(left_x, matrix_y, left_w, matrix_h);

        let m_inner_x = matrix_panel_rect.origin.x + 12.0;
        let m_inner_w = matrix_panel_rect.size.x - 24.0;
        let matrix_header_rect = Rect::new(
            m_inner_x,
            matrix_panel_rect.origin.y + 36.0,
            m_inner_w,
            26.0,
        );

        let conflict_h = 54.0_f32;
        let conflict_bar_rect = Rect::new(
            m_inner_x,
            matrix_panel_rect.origin.y + matrix_panel_rect.size.y - conflict_h - 10.0,
            m_inner_w,
            conflict_h,
        );

        let c_btn_y = conflict_bar_rect.origin.y + 22.0;
        let c_btn_h = 24.0_f32;
        let c_btn_w = 96.0_f32;
        let c_btn_right = conflict_bar_rect.origin.x + conflict_bar_rect.size.x - 10.0;
        let conflict_relative_btn_rect =
            Rect::new(c_btn_right - c_btn_w - 8.0, c_btn_y, c_btn_w + 8.0, c_btn_h);
        let conflict_keep_btn_rect = Rect::new(
            conflict_relative_btn_rect.origin.x - c_btn_w - 8.0,
            c_btn_y,
            c_btn_w,
            c_btn_h,
        );
        let conflict_replace_btn_rect = Rect::new(
            conflict_keep_btn_rect.origin.x - c_btn_w - 8.0,
            c_btn_y,
            c_btn_w,
            c_btn_h,
        );

        let rows_top = matrix_header_rect.origin.y + matrix_header_rect.size.y + 6.0;
        let rows_bottom = conflict_bar_rect.origin.y - 8.0;
        let avail_rows_h = (rows_bottom - rows_top).max(168.0);
        let row_gap = 4.0_f32;
        let row_h = ((avail_rows_h - row_gap * ((MAX_VISIBLE_MAPPING_ROWS - 1) as f32))
            / (MAX_VISIBLE_MAPPING_ROWS as f32))
            .clamp(24.0, 44.0);

        let mut matrix_row_rects = [Rect::ZERO; MAX_VISIBLE_MAPPING_ROWS];
        for (i, slot) in matrix_row_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                m_inner_x,
                rows_top + (row_h + row_gap) * (i as f32),
                m_inner_w,
                row_h,
            );
        }

        let curve_h = (body_h * 0.54).clamp(320.0, 410.0);
        let curve_panel_rect = Rect::new(right_x, body_y, right_w, curve_h);

        let r_inner_x = curve_panel_rect.origin.x + 12.0;
        let r_inner_w = curve_panel_rect.size.x - 24.0;
        let tab_y = curve_panel_rect.origin.y + 36.0;
        let tab_gap = 6.0_f32;
        let tab_w = ((r_inner_w - tab_gap * 4.0) / 5.0).floor();
        let mut curve_tab_rects = [Rect::ZERO; RESPONSE_CURVE_COUNT];
        for (i, slot) in curve_tab_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                r_inner_x + (tab_w + tab_gap) * (i as f32),
                tab_y,
                tab_w,
                26.0,
            );
        }

        let plot_y = tab_y + 34.0;
        let plot_h = (curve_h - 178.0).clamp(112.0, 188.0);
        let curve_plot_rect = Rect::new(r_inner_x, plot_y, r_inner_w, plot_h);

        let takeover_y = plot_y + plot_h + 30.0;
        let takeover_gap = 6.0_f32;
        let takeover_w = ((r_inner_w - takeover_gap * 3.0) / 4.0).floor();
        let mut takeover_btn_rects = [Rect::ZERO; TAKEOVER_MODE_COUNT];
        for (i, slot) in takeover_btn_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                r_inner_x + (takeover_w + takeover_gap) * (i as f32),
                takeover_y,
                takeover_w,
                26.0,
            );
        }

        let takeover_desc_rect = Rect::new(
            r_inner_x,
            takeover_y + 32.0,
            r_inner_w,
            (curve_panel_rect.origin.y + curve_panel_rect.size.y - (takeover_y + 42.0)).max(28.0),
        );

        let osc_y = curve_panel_rect.origin.y + curve_panel_rect.size.y + gap;
        let osc_h = (body_y + body_h - osc_y).max(200.0);
        let osc_panel_rect = Rect::new(right_x, osc_y, right_w, osc_h);

        let o_inner_x = osc_panel_rect.origin.x + 12.0;
        let o_inner_w = osc_panel_rect.size.x - 24.0;
        let filter_y = osc_panel_rect.origin.y + 36.0;
        let f_w = 56.0_f32;
        let f_gap = 6.0_f32;
        let osc_filter_all_rect = Rect::new(o_inner_x, filter_y, f_w, 24.0);
        let osc_filter_in_rect = Rect::new(o_inner_x + f_w + f_gap, filter_y, f_w + 8.0, 24.0);
        let osc_filter_out_rect = Rect::new(
            osc_filter_in_rect.origin.x + f_w + 8.0 + f_gap,
            filter_y,
            f_w + 8.0,
            24.0,
        );
        let osc_clear_btn_rect = Rect::new(o_inner_x + o_inner_w - 72.0, filter_y, 72.0, 24.0);

        let search_y = filter_y + 30.0;
        let osc_search_rect = Rect::new(o_inner_x, search_y, o_inner_w, 24.0);

        let osc_list_top = search_y + 30.0;
        let osc_list_h =
            (osc_panel_rect.origin.y + osc_panel_rect.size.y - osc_list_top - 10.0).max(120.0);
        let osc_row_gap = 4.0_f32;
        let osc_row_h = ((osc_list_h - osc_row_gap * ((MAX_VISIBLE_OSC_ROWS - 1) as f32))
            / (MAX_VISIBLE_OSC_ROWS as f32))
            .clamp(20.0, 32.0);
        let mut osc_row_rects = [Rect::ZERO; MAX_VISIBLE_OSC_ROWS];
        for (i, slot) in osc_row_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                o_inner_x,
                osc_list_top + (osc_row_h + osc_row_gap) * (i as f32),
                o_inner_w,
                osc_row_h,
            );
        }

        Self {
            root_rect,
            header_rect,
            learn_panel_rect,
            learn_phase_rects,
            learn_toggle_btn_rect,
            learn_confirm_btn_rect,
            learn_cancel_btn_rect,
            matrix_panel_rect,
            matrix_header_rect,
            matrix_row_rects,
            conflict_bar_rect,
            conflict_replace_btn_rect,
            conflict_keep_btn_rect,
            conflict_relative_btn_rect,
            curve_panel_rect,
            curve_tab_rects,
            curve_plot_rect,
            takeover_btn_rects,
            takeover_desc_rect,
            osc_panel_rect,
            osc_filter_all_rect,
            osc_filter_in_rect,
            osc_filter_out_rect,
            osc_clear_btn_rect,
            osc_search_rect,
            osc_row_rects,
        }
    }
}
