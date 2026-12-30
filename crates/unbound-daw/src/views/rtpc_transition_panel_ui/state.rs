use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::rtpc_transition_panel_ui::copy::{
    COPY_NO_BRIDGE, COPY_SYNC_CUSTOM, COPY_SYNC_ENTRY_CUE, COPY_SYNC_EXIT_CUE, COPY_SYNC_IMMEDIATE,
    COPY_SYNC_NEXT_BAR, COPY_SYNC_NEXT_BEAT, format_percent_norm, next_sync_label,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const RTPC_PANEL_UI_MAX_PRIMITIVES: usize = 1000;
pub const ADAPTIVE_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const REGION_A_MAX_PRIMITIVES: usize = 320;
pub const REGION_B_MAX_PRIMITIVES: usize = 300;
pub const REGION_C_MAX_PRIMITIVES: usize = 300;

pub const MAX_VISIBLE_FADER_SLOTS: usize = 8;
pub const MAX_VISIBLE_STATE_CHIPS: usize = 12;
pub const MAX_VISIBLE_STINGERS: usize = 6;
pub const MAX_VISIBLE_RULE_ROWS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct RtpcFaderVm {
    pub rtpc_id: u32,
    pub name_zh: String,
    pub value_norm: f32,
    pub smoothed_norm: f32,
    pub formatted_value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateSwitchButtonVm {
    pub group_id: u32,
    pub value_id: u32,
    pub group_name_zh: String,
    pub value_name_zh: String,
    pub is_switch: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StingerTriggerVm {
    pub stinger_id: u32,
    pub name_zh: String,
    pub sync_label_zh: String,
    pub is_queued: bool,
    pub is_playing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionRuleRowVm {
    pub rule_id: u32,
    pub source_label_zh: String,
    pub dest_label_zh: String,
    pub sync_label_zh: String,
    pub fade_summary_zh: String,
    pub bridge_label_zh: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RtpcTransitionPanelState {
    pub theme_id: DawThemeId,
    pub faders: Vec<RtpcFaderVm>,
    pub state_switch_buttons: Vec<StateSwitchButtonVm>,
    pub stingers: Vec<StingerTriggerVm>,
    pub rule_rows: Vec<TransitionRuleRowVm>,
    pub scenario_replaying: bool,
    pub diagnostic_warning_count: usize,
    pub status_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RtpcTransitionPanelAction {
    SetRtpcNorm { rtpc_id: u32, value_norm: f32 },
    SelectState { group_id: u32, value_id: u32 },
    SelectSwitch { group_id: u32, value_id: u32 },
    TriggerStinger(u32),
    SelectRuleRow(u32),
    CycleRuleSyncPolicy(u32),
    ToggleScenarioReplay,
    ExportScenarioJson,
    ExportScenarioCsv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RtpcPanelRenderStats {
    pub header_primitives: usize,
    pub region_a_primitives: usize,
    pub region_b_primitives: usize,
    pub region_c_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtpcPanelLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub region_a_rect: Rect,
    pub region_b_rect: Rect,
    pub states_box_rect: Rect,
    pub stingers_box_rect: Rect,
    pub region_c_rect: Rect,
    pub replay_btn_rect: Rect,
    pub export_data_btn_rect: Rect,
    pub export_table_btn_rect: Rect,
    pub rules_header_rect: Rect,
    pub rules_body_rect: Rect,
    pub footer_rect: Rect,
}

impl RtpcPanelLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(400.0);
        let header_h = 44.0;
        let header_rect = Rect::new(inner_x, rect.origin.y + pad, inner_w, header_h);

        let body_y = header_rect.origin.y + header_h + gap;
        let body_h = (rect.origin.y + rect.size.y - pad - body_y).max(320.0);

        let region_a_h = (body_h * 0.36).clamp(160.0, 270.0);
        let region_b_h = (body_h * 0.25).clamp(124.0, 190.0);
        let region_c_h = (body_h - region_a_h - region_b_h - gap * 2.0).max(160.0);

        let region_a_rect = Rect::new(inner_x, body_y, inner_w, region_a_h);
        let region_b_rect = Rect::new(inner_x, body_y + region_a_h + gap, inner_w, region_b_h);

        let states_w = ((inner_w - gap) * 0.62).max(240.0);
        let stingers_w = (inner_w - gap - states_w).max(180.0);
        let states_box_rect = Rect::new(
            region_b_rect.origin.x,
            region_b_rect.origin.y,
            states_w,
            region_b_h,
        );
        let stingers_box_rect = Rect::new(
            states_box_rect.origin.x + states_w + gap,
            region_b_rect.origin.y,
            stingers_w,
            region_b_h,
        );

        let region_c_y = region_b_rect.origin.y + region_b_h + gap;
        let region_c_rect = Rect::new(inner_x, region_c_y, inner_w, region_c_h);

        let btn_w = 78.0;
        let btn_h = 24.0;
        let btn_gap = 6.0;
        let toolbar_y = region_c_rect.origin.y + 8.0;
        let export_table_btn_rect = Rect::new(
            region_c_rect.origin.x + region_c_rect.size.x - 10.0 - btn_w,
            toolbar_y,
            btn_w,
            btn_h,
        );
        let export_data_btn_rect = Rect::new(
            export_table_btn_rect.origin.x - btn_gap - btn_w,
            toolbar_y,
            btn_w,
            btn_h,
        );
        let replay_btn_rect = Rect::new(
            export_data_btn_rect.origin.x - btn_gap - btn_w,
            toolbar_y,
            btn_w,
            btn_h,
        );

        let rules_header_y = region_c_rect.origin.y + 38.0;
        let rules_header_rect = Rect::new(
            region_c_rect.origin.x + 10.0,
            rules_header_y,
            inner_w - 20.0,
            22.0,
        );
        let footer_h = 24.0;
        let footer_rect = Rect::new(
            region_c_rect.origin.x + 10.0,
            region_c_rect.origin.y + region_c_rect.size.y - footer_h - 6.0,
            inner_w - 20.0,
            footer_h,
        );
        let rules_body_y = rules_header_y + 24.0;
        let rules_body_h = (footer_rect.origin.y - rules_body_y - 4.0).max(60.0);
        let rules_body_rect = Rect::new(
            region_c_rect.origin.x + 10.0,
            rules_body_y,
            inner_w - 20.0,
            rules_body_h,
        );

        Self {
            root_rect: rect,
            header_rect,
            region_a_rect,
            region_b_rect,
            states_box_rect,
            stingers_box_rect,
            region_c_rect,
            replay_btn_rect,
            export_data_btn_rect,
            export_table_btn_rect,
            rules_header_rect,
            rules_body_rect,
            footer_rect,
        }
    }
}

impl RtpcTransitionPanelState {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            faders: vec![
                RtpcFaderVm {
                    rtpc_id: 1,
                    name_zh: "战斗烈度".to_string(),
                    value_norm: 0.78,
                    smoothed_norm: 0.69,
                    formatted_value: format_percent_norm(0.78),
                },
                RtpcFaderVm {
                    rtpc_id: 2,
                    name_zh: "环境危险".to_string(),
                    value_norm: 0.62,
                    smoothed_norm: 0.58,
                    formatted_value: format_percent_norm(0.62),
                },
                RtpcFaderVm {
                    rtpc_id: 3,
                    name_zh: "角色生命".to_string(),
                    value_norm: 0.41,
                    smoothed_norm: 0.46,
                    formatted_value: format_percent_norm(0.41),
                },
                RtpcFaderVm {
                    rtpc_id: 4,
                    name_zh: "天气强度".to_string(),
                    value_norm: 0.85,
                    smoothed_norm: 0.80,
                    formatted_value: format_percent_norm(0.85),
                },
                RtpcFaderVm {
                    rtpc_id: 5,
                    name_zh: "隐蔽程度".to_string(),
                    value_norm: 0.24,
                    smoothed_norm: 0.30,
                    formatted_value: format_percent_norm(0.24),
                },
                RtpcFaderVm {
                    rtpc_id: 6,
                    name_zh: "移动速度".to_string(),
                    value_norm: 0.66,
                    smoothed_norm: 0.61,
                    formatted_value: format_percent_norm(0.66),
                },
                RtpcFaderVm {
                    rtpc_id: 7,
                    name_zh: "首领距离".to_string(),
                    value_norm: 0.90,
                    smoothed_norm: 0.84,
                    formatted_value: format_percent_norm(0.90),
                },
                RtpcFaderVm {
                    rtpc_id: 8,
                    name_zh: "低通开度".to_string(),
                    value_norm: 0.52,
                    smoothed_norm: 0.49,
                    formatted_value: format_percent_norm(0.52),
                },
            ],
            state_switch_buttons: vec![
                StateSwitchButtonVm {
                    group_id: 1,
                    value_id: 1,
                    group_name_zh: "音乐状态".to_string(),
                    value_name_zh: "探索".to_string(),
                    is_switch: false,
                    is_active: false,
                },
                StateSwitchButtonVm {
                    group_id: 1,
                    value_id: 2,
                    group_name_zh: "音乐状态".to_string(),
                    value_name_zh: "潜行".to_string(),
                    is_switch: false,
                    is_active: false,
                },
                StateSwitchButtonVm {
                    group_id: 1,
                    value_id: 3,
                    group_name_zh: "音乐状态".to_string(),
                    value_name_zh: "遭遇战".to_string(),
                    is_switch: false,
                    is_active: true,
                },
                StateSwitchButtonVm {
                    group_id: 1,
                    value_id: 4,
                    group_name_zh: "音乐状态".to_string(),
                    value_name_zh: "首领战".to_string(),
                    is_switch: false,
                    is_active: false,
                },
                StateSwitchButtonVm {
                    group_id: 1,
                    value_id: 5,
                    group_name_zh: "音乐状态".to_string(),
                    value_name_zh: "胜利".to_string(),
                    is_switch: false,
                    is_active: false,
                },
                StateSwitchButtonVm {
                    group_id: 2,
                    value_id: 1,
                    group_name_zh: "场景声场".to_string(),
                    value_name_zh: "荒野".to_string(),
                    is_switch: true,
                    is_active: false,
                },
                StateSwitchButtonVm {
                    group_id: 2,
                    value_id: 2,
                    group_name_zh: "场景声场".to_string(),
                    value_name_zh: "地牢".to_string(),
                    is_switch: true,
                    is_active: true,
                },
                StateSwitchButtonVm {
                    group_id: 2,
                    value_id: 3,
                    group_name_zh: "场景声场".to_string(),
                    value_name_zh: "大厅".to_string(),
                    is_switch: true,
                    is_active: false,
                },
                StateSwitchButtonVm {
                    group_id: 2,
                    value_id: 4,
                    group_name_zh: "场景声场".to_string(),
                    value_name_zh: "水下".to_string(),
                    is_switch: true,
                    is_active: false,
                },
                StateSwitchButtonVm {
                    group_id: 2,
                    value_id: 5,
                    group_name_zh: "场景声场".to_string(),
                    value_name_zh: "雪山".to_string(),
                    is_switch: true,
                    is_active: false,
                },
            ],
            stingers: vec![
                StingerTriggerVm {
                    stinger_id: 1,
                    name_zh: "破门重击".to_string(),
                    sync_label_zh: COPY_SYNC_NEXT_BEAT.to_string(),
                    is_queued: false,
                    is_playing: true,
                },
                StingerTriggerVm {
                    stinger_id: 2,
                    name_zh: "首领登场".to_string(),
                    sync_label_zh: COPY_SYNC_NEXT_BAR.to_string(),
                    is_queued: true,
                    is_playing: false,
                },
                StingerTriggerVm {
                    stinger_id: 3,
                    name_zh: "暴击反馈".to_string(),
                    sync_label_zh: COPY_SYNC_IMMEDIATE.to_string(),
                    is_queued: false,
                    is_playing: false,
                },
                StingerTriggerVm {
                    stinger_id: 4,
                    name_zh: "阶段达成".to_string(),
                    sync_label_zh: COPY_SYNC_EXIT_CUE.to_string(),
                    is_queued: false,
                    is_playing: false,
                },
            ],
            rule_rows: vec![
                TransitionRuleRowVm {
                    rule_id: 101,
                    source_label_zh: "探索主段".to_string(),
                    dest_label_zh: "潜行主段".to_string(),
                    sync_label_zh: COPY_SYNC_NEXT_BAR.to_string(),
                    fade_summary_zh: "淡出 650 ms / 淡入 480 ms".to_string(),
                    bridge_label_zh: "悬疑过渡段".to_string(),
                    selected: false,
                },
                TransitionRuleRowVm {
                    rule_id: 102,
                    source_label_zh: "潜行主段".to_string(),
                    dest_label_zh: "遭遇战段".to_string(),
                    sync_label_zh: COPY_SYNC_NEXT_BEAT.to_string(),
                    fade_summary_zh: "淡出 240 ms / 淡入 180 ms".to_string(),
                    bridge_label_zh: "战鼓短桥段".to_string(),
                    selected: true,
                },
                TransitionRuleRowVm {
                    rule_id: 103,
                    source_label_zh: "遭遇战段".to_string(),
                    dest_label_zh: "首领战段".to_string(),
                    sync_label_zh: COPY_SYNC_EXIT_CUE.to_string(),
                    fade_summary_zh: "淡出 400 ms / 淡入 320 ms".to_string(),
                    bridge_label_zh: "号角拉升段".to_string(),
                    selected: false,
                },
                TransitionRuleRowVm {
                    rule_id: 104,
                    source_label_zh: "首领战段".to_string(),
                    dest_label_zh: "胜利尾声".to_string(),
                    sync_label_zh: COPY_SYNC_NEXT_BAR.to_string(),
                    fade_summary_zh: "淡出 800 ms / 淡入 220 ms".to_string(),
                    bridge_label_zh: COPY_NO_BRIDGE.to_string(),
                    selected: false,
                },
                TransitionRuleRowVm {
                    rule_id: 105,
                    source_label_zh: "任意段落".to_string(),
                    dest_label_zh: "探索主段".to_string(),
                    sync_label_zh: COPY_SYNC_ENTRY_CUE.to_string(),
                    fade_summary_zh: "淡出 900 ms / 淡入 600 ms".to_string(),
                    bridge_label_zh: COPY_NO_BRIDGE.to_string(),
                    selected: false,
                },
                TransitionRuleRowVm {
                    rule_id: 106,
                    source_label_zh: "遭遇战段".to_string(),
                    dest_label_zh: "潜行主段".to_string(),
                    sync_label_zh: COPY_SYNC_CUSTOM.to_string(),
                    fade_summary_zh: "淡出 520 ms / 淡入 440 ms".to_string(),
                    bridge_label_zh: "退潮缓冲段".to_string(),
                    selected: false,
                },
            ],
            scenario_replaying: true,
            diagnostic_warning_count: 0,
            status_summary_zh: "当前状态：遭遇战 · 地牢声场 · 主轨闪避 -3.5 dB · 剧本已执行 4 步"
                .to_string(),
        }
    }

    #[must_use]
    pub fn demo_with_warnings(theme_id: DawThemeId) -> Self {
        let mut state = Self::demo_full_load(theme_id);
        state.scenario_replaying = false;
        state.diagnostic_warning_count = 2;
        state.status_summary_zh =
            "检测到 2 项过渡图诊断告警：存在孤立段落与重叠规则优先级".to_string();
        if let Some(first) = state.stingers.first_mut() {
            first.is_playing = false;
            first.is_queued = true;
        }
        state
    }
}

pub fn apply_rtpc_panel_action(
    state: &mut RtpcTransitionPanelState,
    action: &RtpcTransitionPanelAction,
) {
    match action {
        RtpcTransitionPanelAction::SetRtpcNorm {
            rtpc_id,
            value_norm,
        } => {
            let clamped = if value_norm.is_finite() {
                value_norm.clamp(0.0, 1.0)
            } else {
                0.0
            };
            if let Some(fader) = state.faders.iter_mut().find(|f| f.rtpc_id == *rtpc_id) {
                fader.value_norm = clamped;
                fader.smoothed_norm = fader.smoothed_norm + (clamped - fader.smoothed_norm) * 0.35;
                fader.formatted_value = format_percent_norm(clamped);
                state.status_summary_zh = format!(
                    "已更新参数「{}」至 {}",
                    fader.name_zh, fader.formatted_value
                );
            }
        }
        RtpcTransitionPanelAction::SelectState { group_id, value_id } => {
            let mut picked = String::new();
            for btn in &mut state.state_switch_buttons {
                if !btn.is_switch && btn.group_id == *group_id {
                    btn.is_active = btn.value_id == *value_id;
                    if btn.is_active {
                        picked = btn.value_name_zh.clone();
                    }
                }
            }
            if !picked.is_empty() {
                state.status_summary_zh = format!("已切换状态至「{picked}」");
            }
        }
        RtpcTransitionPanelAction::SelectSwitch { group_id, value_id } => {
            let mut picked = String::new();
            for btn in &mut state.state_switch_buttons {
                if btn.is_switch && btn.group_id == *group_id {
                    btn.is_active = btn.value_id == *value_id;
                    if btn.is_active {
                        picked = btn.value_name_zh.clone();
                    }
                }
            }
            if !picked.is_empty() {
                state.status_summary_zh = format!("已切换场景声场至「{picked}」");
            }
        }
        RtpcTransitionPanelAction::TriggerStinger(stinger_id) => {
            let mut picked = String::new();
            for stinger in &mut state.stingers {
                if stinger.stinger_id == *stinger_id {
                    stinger.is_queued = true;
                    picked = stinger.name_zh.clone();
                }
            }
            if !picked.is_empty() {
                state.status_summary_zh = format!("已将提示音「{picked}」加入量化同步队列");
            }
        }
        RtpcTransitionPanelAction::SelectRuleRow(rule_id) => {
            for row in &mut state.rule_rows {
                row.selected = row.rule_id == *rule_id;
            }
            state.status_summary_zh = format!("已选中过渡规则编号 {rule_id}");
        }
        RtpcTransitionPanelAction::CycleRuleSyncPolicy(rule_id) => {
            if let Some(row) = state.rule_rows.iter_mut().find(|r| r.rule_id == *rule_id) {
                let next = next_sync_label(&row.sync_label_zh);
                row.sync_label_zh = next.to_string();
                state.status_summary_zh = format!("已将规则同步点切换为「{next}」");
            }
        }
        RtpcTransitionPanelAction::ToggleScenarioReplay => {
            state.scenario_replaying = !state.scenario_replaying;
            state.status_summary_zh = if state.scenario_replaying {
                "已启动确定性交互剧本回放".to_string()
            } else {
                "已暂停交互剧本回放".to_string()
            };
        }
        RtpcTransitionPanelAction::ExportScenarioJson => {
            state.status_summary_zh = "已生成确定性剧本数据导出任务".to_string();
        }
        RtpcTransitionPanelAction::ExportScenarioCsv => {
            state.status_summary_zh = "已生成确定性剧本表格导出任务".to_string();
        }
    }
}
