use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::orchestral_conductor_ui::copy::{PRESET_NAMES_ZH, next_preset_name_zh};

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES: usize = 1000;
pub const ORCHESTRAL_STAGE_MAX_PRIMITIVES: usize = 1350;
pub const ORCHESTRAL_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const MAX_VISIBLE_DIVISI_ROWS: usize = 16;
pub const MAX_VISIBLE_CONFLICT_CARDS: usize = 8;
pub const MIC_FADER_CHANNEL_COUNT: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct DivisiMonitorRowVm {
    pub section_id: String,
    pub label_zh: String,
    pub strategy_label_zh: String,
    pub players_total: u8,
    pub active_sub_parts: u8,
    pub lowest_pitch: Option<u8>,
    pub highest_pitch: Option<u8>,
    pub safe_min: u8,
    pub safe_max: u8,
    pub zone_status: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConflictCardVm {
    pub severity: u8,
    pub bar_beat_label_zh: String,
    pub summary_zh: String,
    pub suggestion_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConductorMicFadersVm {
    pub close_norm: f32,
    pub decca_tree_norm: f32,
    pub outrigger_norm: f32,
    pub ambient_norm: f32,
    pub hall_decay_norm: f32,
}

impl Default for ConductorMicFadersVm {
    fn default() -> Self {
        Self {
            close_norm: 0.45,
            decca_tree_norm: 0.82,
            outrigger_norm: 0.64,
            ambient_norm: 0.52,
            hall_decay_norm: 0.55,
        }
    }
}

impl ConductorMicFadersVm {
    #[must_use]
    pub fn channel_value(&self, channel: u8) -> f32 {
        match channel {
            0 => sanitize_unit(self.close_norm),
            1 => sanitize_unit(self.decca_tree_norm),
            2 => sanitize_unit(self.outrigger_norm),
            3 => sanitize_unit(self.ambient_norm),
            _ => sanitize_unit(self.hall_decay_norm),
        }
    }

    pub fn set_channel_value(&mut self, channel: u8, value_norm: f32) {
        let clamped = sanitize_unit(value_norm);
        match channel {
            0 => self.close_norm = clamped,
            1 => self.decca_tree_norm = clamped,
            2 => self.outrigger_norm = clamped,
            3 => self.ambient_norm = clamped,
            4 => self.hall_decay_norm = clamped,
            _ => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrchestralConductorUiState {
    pub active_preset_name_zh: String,
    pub cc1_dynamics: f32,
    pub cc11_expression: f32,
    pub vibrato_depth: f32,
    pub cc1_history: [f32; 32],
    pub cc11_history: [f32; 32],
    pub divisi_rows: Vec<DivisiMonitorRowVm>,
    pub conflicts: Vec<ConflictCardVm>,
    pub mic_faders: ConductorMicFadersVm,
    pub selected_conflict_index: Option<usize>,
}

impl Default for OrchestralConductorUiState {
    fn default() -> Self {
        Self::demo_full_load()
    }
}

impl OrchestralConductorUiState {
    #[must_use]
    pub fn demo_full_load() -> Self {
        let mut cc1_history = [0.0f32; 32];
        let mut cc11_history = [0.0f32; 32];
        for (i, (c1, c11)) in cc1_history
            .iter_mut()
            .zip(cc11_history.iter_mut())
            .enumerate()
        {
            let t = i as f32 / 31.0;
            *c1 = (0.42 + 0.44 * (t * std::f32::consts::PI).sin()).clamp(0.0, 1.0);
            *c11 = (0.55 + 0.32 * (t * std::f32::consts::PI * 1.4).sin()).clamp(0.0, 1.0);
        }

        let divisi_rows = vec![
            DivisiMonitorRowVm {
                section_id: "vln1".to_string(),
                label_zh: "第一小提琴".to_string(),
                strategy_label_zh: "二分声部".to_string(),
                players_total: 16,
                active_sub_parts: 2,
                lowest_pitch: Some(62),
                highest_pitch: Some(88),
                safe_min: 55,
                safe_max: 93,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "vln2".to_string(),
                label_zh: "第二小提琴".to_string(),
                strategy_label_zh: "二分声部".to_string(),
                players_total: 14,
                active_sub_parts: 2,
                lowest_pitch: Some(58),
                highest_pitch: Some(81),
                safe_min: 55,
                safe_max: 88,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "vla".to_string(),
                label_zh: "中提琴".to_string(),
                strategy_label_zh: "按谱台分配".to_string(),
                players_total: 12,
                active_sub_parts: 2,
                lowest_pitch: Some(50),
                highest_pitch: Some(74),
                safe_min: 48,
                safe_max: 79,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "vc".to_string(),
                label_zh: "大提琴".to_string(),
                strategy_label_zh: "二分声部".to_string(),
                players_total: 10,
                active_sub_parts: 2,
                lowest_pitch: Some(38),
                highest_pitch: Some(67),
                safe_min: 36,
                safe_max: 69,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "cb".to_string(),
                label_zh: "低音提琴".to_string(),
                strategy_label_zh: "全员齐奏".to_string(),
                players_total: 8,
                active_sub_parts: 1,
                lowest_pitch: Some(28),
                highest_pitch: Some(48),
                safe_min: 28,
                safe_max: 55,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "fl".to_string(),
                label_zh: "长笛".to_string(),
                strategy_label_zh: "二分声部".to_string(),
                players_total: 3,
                active_sub_parts: 2,
                lowest_pitch: Some(64),
                highest_pitch: Some(96),
                safe_min: 60,
                safe_max: 93,
                zone_status: 1,
            },
            DivisiMonitorRowVm {
                section_id: "ob".to_string(),
                label_zh: "双簧管".to_string(),
                strategy_label_zh: "二分声部".to_string(),
                players_total: 3,
                active_sub_parts: 2,
                lowest_pitch: Some(60),
                highest_pitch: Some(84),
                safe_min: 58,
                safe_max: 86,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "cl".to_string(),
                label_zh: "降B单簧管".to_string(),
                strategy_label_zh: "二分声部".to_string(),
                players_total: 3,
                active_sub_parts: 2,
                lowest_pitch: Some(52),
                highest_pitch: Some(79),
                safe_min: 50,
                safe_max: 84,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "bsn".to_string(),
                label_zh: "巴松".to_string(),
                strategy_label_zh: "全员齐奏".to_string(),
                players_total: 3,
                active_sub_parts: 1,
                lowest_pitch: Some(36),
                highest_pitch: Some(62),
                safe_min: 34,
                safe_max: 67,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "hn".to_string(),
                label_zh: "F调圆号".to_string(),
                strategy_label_zh: "三分声部".to_string(),
                players_total: 6,
                active_sub_parts: 3,
                lowest_pitch: Some(45),
                highest_pitch: Some(77),
                safe_min: 41,
                safe_max: 74,
                zone_status: 1,
            },
            DivisiMonitorRowVm {
                section_id: "tpt".to_string(),
                label_zh: "降B小号".to_string(),
                strategy_label_zh: "二分声部".to_string(),
                players_total: 4,
                active_sub_parts: 2,
                lowest_pitch: Some(58),
                highest_pitch: Some(84),
                safe_min: 55,
                safe_max: 82,
                zone_status: 1,
            },
            DivisiMonitorRowVm {
                section_id: "tbn".to_string(),
                label_zh: "次中音长号".to_string(),
                strategy_label_zh: "三分声部".to_string(),
                players_total: 3,
                active_sub_parts: 3,
                lowest_pitch: Some(40),
                highest_pitch: Some(65),
                safe_min: 40,
                safe_max: 69,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "btbn".to_string(),
                label_zh: "低音长号".to_string(),
                strategy_label_zh: "全员齐奏".to_string(),
                players_total: 1,
                active_sub_parts: 1,
                lowest_pitch: Some(31),
                highest_pitch: Some(55),
                safe_min: 34,
                safe_max: 62,
                zone_status: 2,
            },
            DivisiMonitorRowVm {
                section_id: "tba".to_string(),
                label_zh: "大号".to_string(),
                strategy_label_zh: "全员齐奏".to_string(),
                players_total: 2,
                active_sub_parts: 1,
                lowest_pitch: Some(29),
                highest_pitch: Some(50),
                safe_min: 29,
                safe_max: 55,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "timp".to_string(),
                label_zh: "定音鼓".to_string(),
                strategy_label_zh: "全员齐奏".to_string(),
                players_total: 1,
                active_sub_parts: 1,
                lowest_pitch: Some(40),
                highest_pitch: Some(52),
                safe_min: 38,
                safe_max: 55,
                zone_status: 0,
            },
            DivisiMonitorRowVm {
                section_id: "hp".to_string(),
                label_zh: "竖琴".to_string(),
                strategy_label_zh: "自动配器".to_string(),
                players_total: 2,
                active_sub_parts: 2,
                lowest_pitch: Some(36),
                highest_pitch: Some(88),
                safe_min: 24,
                safe_max: 103,
                zone_status: 0,
            },
        ];

        let conflicts = vec![
            ConflictCardVm {
                severity: 2,
                bar_beat_label_zh: "第 12 小节 · 第 3 拍".to_string(),
                summary_zh: "低音长号落入极低越界区".to_string(),
                suggestion_zh: "建议移交大号或上移八度".to_string(),
            },
            ConflictCardVm {
                severity: 1,
                bar_beat_label_zh: "第 14 小节 · 第 1 拍".to_string(),
                summary_zh: "第一与第二小提琴持续交叉".to_string(),
                suggestion_zh: "建议交换两声部旋律线条".to_string(),
            },
            ConflictCardVm {
                severity: 1,
                bar_beat_label_zh: "第 18 小节 · 第 2 拍".to_string(),
                summary_zh: "大提琴与巴松低音区小三度浑浊".to_string(),
                suggestion_zh: "建议拉宽至五度或八度排列".to_string(),
            },
            ConflictCardVm {
                severity: 1,
                bar_beat_label_zh: "第 21 小节 · 第 4 拍".to_string(),
                summary_zh: "长笛高音区进入极限警示带".to_string(),
                suggestion_zh: "建议交由短笛承接高音".to_string(),
            },
            ConflictCardVm {
                severity: 1,
                bar_beat_label_zh: "第 24 小节 · 第 1 拍".to_string(),
                summary_zh: "F调圆号高音吹奏张力偏紧".to_string(),
                suggestion_zh: "建议减弱力度或由小号叠加".to_string(),
            },
            ConflictCardVm {
                severity: 0,
                bar_beat_label_zh: "第 27 小节 · 第 2 拍".to_string(),
                summary_zh: "铜管中音区并发声部偏密集".to_string(),
                suggestion_zh: "建议采用开放和声稀疏排列".to_string(),
            },
            ConflictCardVm {
                severity: 1,
                bar_beat_label_zh: "第 31 小节 · 第 3 拍".to_string(),
                summary_zh: "降B小号持续高音超出舒适区".to_string(),
                suggestion_zh: "建议拆分呼吸点或下移三度".to_string(),
            },
            ConflictCardVm {
                severity: 0,
                bar_beat_label_zh: "第 35 小节 · 第 1 拍".to_string(),
                summary_zh: "中提琴与单簧管同度叠置较厚".to_string(),
                suggestion_zh: "建议按谱台减半以保持透明".to_string(),
            },
        ];

        Self {
            active_preset_name_zh: PRESET_NAMES_ZH[2].to_string(),
            cc1_dynamics: 0.74,
            cc11_expression: 0.81,
            vibrato_depth: 0.42,
            cc1_history,
            cc11_history,
            divisi_rows,
            conflicts,
            mic_faders: ConductorMicFadersVm::default(),
            selected_conflict_index: Some(0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrchestralConductorAction {
    SelectPreset(String),
    SetMacroExpression { cc1: f32, cc11: f32, vibrato: f32 },
    SetMicFader { channel: u8, value_norm: f32 },
    FocusConflict(usize),
    TriggerAutoDivisi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OrchestralConductorRenderStats {
    pub header_primitives: usize,
    pub expression_primitives: usize,
    pub mic_faders_primitives: usize,
    pub divisi_primitives: usize,
    pub conflicts_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrchestralConductorLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub preset_button_rect: Rect,
    pub auto_divisi_button_rect: Rect,
    pub conflict_badge_rect: Rect,
    pub expression_rect: Rect,
    pub expression_plot_rect: Rect,
    pub macro_slider_rects: [Rect; 3],
    pub mic_faders_rect: Rect,
    pub mic_track_rects: [Rect; MIC_FADER_CHANNEL_COUNT],
    pub divisi_rect: Rect,
    pub divisi_list_rect: Rect,
    pub conflicts_rect: Rect,
    pub conflict_list_rect: Rect,
}

impl OrchestralConductorLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let width = rect.size.x.max(640.0);
        let height = rect.size.y.max(480.0);
        let root_rect = Rect::new(rect.origin.x, rect.origin.y, width, height);

        let pad = 10.0;
        let gap = 8.0;
        let header_h = 40.0;
        let header_rect = Rect::new(
            root_rect.origin.x + pad,
            root_rect.origin.y + pad,
            width - pad * 2.0,
            header_h,
        );

        let auto_btn_w = 102.0;
        let auto_divisi_button_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - auto_btn_w - 10.0,
            header_rect.origin.y + 8.0,
            auto_btn_w,
            24.0,
        );
        let conflict_badge_w = 92.0;
        let conflict_badge_rect = Rect::new(
            auto_divisi_button_rect.origin.x - conflict_badge_w - 8.0,
            header_rect.origin.y + 8.0,
            conflict_badge_w,
            24.0,
        );
        let preset_btn_w =
            196.0f32.min((conflict_badge_rect.origin.x - header_rect.origin.x - 220.0).max(120.0));
        let preset_button_rect = Rect::new(
            conflict_badge_rect.origin.x - preset_btn_w - 8.0,
            header_rect.origin.y + 8.0,
            preset_btn_w,
            24.0,
        );

        let body_y = header_rect.origin.y + header_h + gap;
        let body_h = (root_rect.origin.y + height - pad - body_y).max(320.0);
        let top_h = (body_h * 0.34).clamp(150.0, 220.0);
        let bottom_y = body_y + top_h + gap;
        let bottom_h = (body_h - top_h - gap).max(180.0);

        let inner_w = width - pad * 2.0;
        let top_left_w = (inner_w * 0.56).max(300.0);
        let top_right_w = (inner_w - top_left_w - gap).max(240.0);

        let expression_rect = Rect::new(root_rect.origin.x + pad, body_y, top_left_w, top_h);
        let mic_faders_rect = Rect::new(
            expression_rect.origin.x + top_left_w + gap,
            body_y,
            top_right_w,
            top_h,
        );

        let expr_inner_y = expression_rect.origin.y + 28.0;
        let expr_inner_h = (top_h - 36.0).max(80.0);
        let plot_w = (top_left_w * 0.56).max(150.0);
        let expression_plot_rect = Rect::new(
            expression_rect.origin.x + 10.0,
            expr_inner_y,
            plot_w,
            expr_inner_h,
        );

        let slider_x = expression_plot_rect.origin.x + plot_w + 12.0;
        let slider_w = (expression_rect.origin.x + top_left_w - 12.0 - slider_x).max(90.0);
        let slider_slot_h = expr_inner_h / 3.0;
        let macro_slider_rects = [
            Rect::new(
                slider_x,
                expr_inner_y + slider_slot_h * 0.0 + 14.0,
                slider_w,
                12.0,
            ),
            Rect::new(
                slider_x,
                expr_inner_y + slider_slot_h * 1.0 + 14.0,
                slider_w,
                12.0,
            ),
            Rect::new(
                slider_x,
                expr_inner_y + slider_slot_h * 2.0 + 14.0,
                slider_w,
                12.0,
            ),
        ];

        let mic_pad_x = 10.0;
        let mic_gap = 6.0;
        let mic_avail_w =
            (top_right_w - mic_pad_x * 2.0 - mic_gap * ((MIC_FADER_CHANNEL_COUNT - 1) as f32))
                .max(120.0);
        let mic_strip_w = mic_avail_w / (MIC_FADER_CHANNEL_COUNT as f32);
        let mic_track_top = mic_faders_rect.origin.y + 46.0;
        let mic_track_h = (top_h - 74.0).max(48.0);
        let mut mic_track_rects = [Rect::ZERO; MIC_FADER_CHANNEL_COUNT];
        for (idx, slot) in mic_track_rects.iter_mut().enumerate() {
            let sx = mic_faders_rect.origin.x + mic_pad_x + (idx as f32) * (mic_strip_w + mic_gap);
            *slot = Rect::new(
                sx + mic_strip_w * 0.5 - 6.0,
                mic_track_top,
                12.0,
                mic_track_h,
            );
        }

        let bottom_left_w = (inner_w * 0.62).max(340.0);
        let bottom_right_w = (inner_w - bottom_left_w - gap).max(220.0);
        let divisi_rect = Rect::new(root_rect.origin.x + pad, bottom_y, bottom_left_w, bottom_h);
        let conflicts_rect = Rect::new(
            divisi_rect.origin.x + bottom_left_w + gap,
            bottom_y,
            bottom_right_w,
            bottom_h,
        );

        let divisi_list_rect = Rect::new(
            divisi_rect.origin.x + 8.0,
            divisi_rect.origin.y + 46.0,
            (bottom_left_w - 16.0).max(160.0),
            (bottom_h - 54.0).max(80.0),
        );
        let conflict_list_rect = Rect::new(
            conflicts_rect.origin.x + 8.0,
            conflicts_rect.origin.y + 30.0,
            (bottom_right_w - 16.0).max(140.0),
            (bottom_h - 38.0).max(80.0),
        );

        Self {
            root_rect,
            header_rect,
            preset_button_rect,
            auto_divisi_button_rect,
            conflict_badge_rect,
            expression_rect,
            expression_plot_rect,
            macro_slider_rects,
            mic_faders_rect,
            mic_track_rects,
            divisi_rect,
            divisi_list_rect,
            conflicts_rect,
            conflict_list_rect,
        }
    }
}

#[must_use]
pub fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
fn rect_contains(rect: Rect, point: Vec2, pad: f32) -> bool {
    point.x >= rect.origin.x - pad
        && point.x <= rect.origin.x + rect.size.x + pad
        && point.y >= rect.origin.y - pad
        && point.y <= rect.origin.y + rect.size.y + pad
}

#[must_use]
pub fn hit_test_conductor_panel(
    state: &OrchestralConductorUiState,
    canvas_x: f32,
    canvas_y: f32,
    viewport_width: f32,
    viewport_height: f32,
) -> Option<OrchestralConductorAction> {
    if !canvas_x.is_finite() || !canvas_y.is_finite() {
        return None;
    }
    let point = Vec2::new(canvas_x, canvas_y);
    let layout = OrchestralConductorLayoutMetrics::compute(Rect::new(
        0.0,
        0.0,
        viewport_width.max(640.0),
        viewport_height.max(480.0),
    ));

    if rect_contains(layout.auto_divisi_button_rect, point, 2.0) {
        return Some(OrchestralConductorAction::TriggerAutoDivisi);
    }

    if rect_contains(layout.preset_button_rect, point, 2.0) {
        let next = next_preset_name_zh(&state.active_preset_name_zh);
        return Some(OrchestralConductorAction::SelectPreset(next.to_string()));
    }

    for (idx, slider_rect) in layout.macro_slider_rects.iter().enumerate() {
        if rect_contains(*slider_rect, point, 6.0) {
            let norm =
                sanitize_unit((point.x - slider_rect.origin.x) / slider_rect.size.x.max(1.0));
            let mut cc1 = sanitize_unit(state.cc1_dynamics);
            let mut cc11 = sanitize_unit(state.cc11_expression);
            let mut vibrato = sanitize_unit(state.vibrato_depth);
            match idx {
                0 => cc1 = norm,
                1 => cc11 = norm,
                _ => vibrato = norm,
            }
            return Some(OrchestralConductorAction::SetMacroExpression { cc1, cc11, vibrato });
        }
    }

    for (channel, track_rect) in layout.mic_track_rects.iter().enumerate() {
        if rect_contains(*track_rect, point, 10.0) {
            let rel = 1.0 - (point.y - track_rect.origin.y) / track_rect.size.y.max(1.0);
            return Some(OrchestralConductorAction::SetMicFader {
                channel: channel as u8,
                value_norm: sanitize_unit(rel),
            });
        }
    }

    let visible_conflicts = state.conflicts.len().min(MAX_VISIBLE_CONFLICT_CARDS);
    if visible_conflicts > 0 && rect_contains(layout.conflict_list_rect, point, 0.0) {
        let gap = 4.0;
        let card_h = ((layout.conflict_list_rect.size.y
            - gap * (visible_conflicts.saturating_sub(1) as f32))
            / (visible_conflicts as f32))
            .max(24.0);
        let rel_y = point.y - layout.conflict_list_rect.origin.y;
        let slot = (rel_y / (card_h + gap)).floor();
        if slot >= 0.0 {
            let index = slot as usize;
            if index < visible_conflicts {
                return Some(OrchestralConductorAction::FocusConflict(index));
            }
        }
    }

    None
}

pub fn apply_conductor_action(
    state: &mut OrchestralConductorUiState,
    action: &OrchestralConductorAction,
) {
    match action {
        OrchestralConductorAction::SelectPreset(preset_name) => {
            if !preset_name.trim().is_empty() {
                state.active_preset_name_zh = preset_name.clone();
            }
        }
        OrchestralConductorAction::SetMacroExpression { cc1, cc11, vibrato } => {
            let c1 = sanitize_unit(*cc1);
            let c11 = sanitize_unit(*cc11);
            let vib = sanitize_unit(*vibrato);
            state.cc1_dynamics = c1;
            state.cc11_expression = c11;
            state.vibrato_depth = vib;
            state.cc1_history.rotate_left(1);
            state.cc11_history.rotate_left(1);
            state.cc1_history[31] = c1;
            state.cc11_history[31] = c11;
        }
        OrchestralConductorAction::SetMicFader {
            channel,
            value_norm,
        } => {
            state.mic_faders.set_channel_value(*channel, *value_norm);
        }
        OrchestralConductorAction::FocusConflict(idx) => {
            if *idx < state.conflicts.len() {
                state.selected_conflict_index = Some(*idx);
            }
        }
        OrchestralConductorAction::TriggerAutoDivisi => {
            for row in &mut state.divisi_rows {
                if row.players_total >= 4 && row.active_sub_parts < 2 {
                    row.active_sub_parts = 2;
                    row.strategy_label_zh = "二分声部".to_string();
                }
            }
        }
    }
}
