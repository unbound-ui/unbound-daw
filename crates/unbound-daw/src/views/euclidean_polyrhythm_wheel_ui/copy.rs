#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiCopyEntry {
    pub id: &'static str,
    pub text: &'static str,
}

pub const COPY_HEADER_TITLE: &str = "欧几里得复节奏圆盘";
pub const COPY_HEADER_SUBTITLE: &str = "八轨同心极坐标脉冲分配与多拍号实时概率视图";
pub const COPY_STATUS_PLAYING: &str = "运行中";
pub const COPY_STATUS_STOPPED: &str = "已暂停";
pub const COPY_LBL_PLAYHEAD: &str = "播放指针";
pub const COPY_LBL_ACTIVE_PULSES: &str = "激活脉冲";
pub const COPY_LBL_VARIATION: &str = "变奏槽";
pub const COPY_LBL_LANE_LIST: &str = "轨道切换";
pub const COPY_LBL_LANE_PARAMS: &str = "选中轨道参数";
pub const COPY_LBL_STEPS: &str = "步数";
pub const COPY_LBL_PULSES: &str = "脉冲";
pub const COPY_LBL_ROTATION: &str = "相位旋转";
pub const COPY_LBL_RATIO: &str = "拍号比";
pub const COPY_LBL_PROBABILITY: &str = "概率";
pub const COPY_LBL_RATCHET: &str = "棘轮";
pub const COPY_LBL_MICRO_TIMING: &str = "微时差";
pub const COPY_LBL_PITCH: &str = "音高";
pub const COPY_BTN_MUTE: &str = "静音";
pub const COPY_BTN_SOLO: &str = "独奏";
pub const COPY_LBL_STEP_SHORT: &str = "步位";
pub const COPY_LBL_PROB_CURVE: &str = "单步概率与微时差预览";
pub const COPY_HINT_FOOTER: &str = "点击步点切换概率 · 拖拽圆环把手旋转相位 · 右侧微调步数与拍号比";
pub const COPY_ACC_ROOT: &str = "欧几里得复节奏圆盘主面板";
pub const COPY_ACC_CANVAS: &str = "八轨同心欧几里得复节奏矢量画布";
pub const COPY_LEGEND_ACTIVE: &str = "高亮节点：激活脉冲";
pub const COPY_LEGEND_PROB: &str = "节点半径：触发概率";
pub const COPY_LEGEND_OFFSET: &str = "外圈短刻：微时差偏移";

pub const COPY_LANE_0: &str = "底鼓环";
pub const COPY_LANE_1: &str = "军鼓环";
pub const COPY_LANE_2: &str = "闭镲环";
pub const COPY_LANE_3: &str = "拍手环";
pub const COPY_LANE_4: &str = "低音环";
pub const COPY_LANE_5: &str = "拨弦环";
pub const COPY_LANE_6: &str = "钟琴环";
pub const COPY_LANE_7: &str = "环境环";

pub const UI_COPY_CATALOG: &[UiCopyEntry] = &[
    UiCopyEntry {
        id: "header_title",
        text: COPY_HEADER_TITLE,
    },
    UiCopyEntry {
        id: "header_subtitle",
        text: COPY_HEADER_SUBTITLE,
    },
    UiCopyEntry {
        id: "status_playing",
        text: COPY_STATUS_PLAYING,
    },
    UiCopyEntry {
        id: "status_stopped",
        text: COPY_STATUS_STOPPED,
    },
    UiCopyEntry {
        id: "lbl_playhead",
        text: COPY_LBL_PLAYHEAD,
    },
    UiCopyEntry {
        id: "lbl_active_pulses",
        text: COPY_LBL_ACTIVE_PULSES,
    },
    UiCopyEntry {
        id: "lbl_variation",
        text: COPY_LBL_VARIATION,
    },
    UiCopyEntry {
        id: "lbl_lane_list",
        text: COPY_LBL_LANE_LIST,
    },
    UiCopyEntry {
        id: "lbl_lane_params",
        text: COPY_LBL_LANE_PARAMS,
    },
    UiCopyEntry {
        id: "lbl_steps",
        text: COPY_LBL_STEPS,
    },
    UiCopyEntry {
        id: "lbl_pulses",
        text: COPY_LBL_PULSES,
    },
    UiCopyEntry {
        id: "lbl_rotation",
        text: COPY_LBL_ROTATION,
    },
    UiCopyEntry {
        id: "lbl_ratio",
        text: COPY_LBL_RATIO,
    },
    UiCopyEntry {
        id: "lbl_probability",
        text: COPY_LBL_PROBABILITY,
    },
    UiCopyEntry {
        id: "lbl_ratchet",
        text: COPY_LBL_RATCHET,
    },
    UiCopyEntry {
        id: "lbl_micro_timing",
        text: COPY_LBL_MICRO_TIMING,
    },
    UiCopyEntry {
        id: "lbl_pitch",
        text: COPY_LBL_PITCH,
    },
    UiCopyEntry {
        id: "btn_mute",
        text: COPY_BTN_MUTE,
    },
    UiCopyEntry {
        id: "btn_solo",
        text: COPY_BTN_SOLO,
    },
    UiCopyEntry {
        id: "lbl_step_short",
        text: COPY_LBL_STEP_SHORT,
    },
    UiCopyEntry {
        id: "lbl_prob_curve",
        text: COPY_LBL_PROB_CURVE,
    },
    UiCopyEntry {
        id: "hint_footer",
        text: COPY_HINT_FOOTER,
    },
    UiCopyEntry {
        id: "acc_root",
        text: COPY_ACC_ROOT,
    },
    UiCopyEntry {
        id: "acc_canvas",
        text: COPY_ACC_CANVAS,
    },
    UiCopyEntry {
        id: "legend_active",
        text: COPY_LEGEND_ACTIVE,
    },
    UiCopyEntry {
        id: "legend_prob",
        text: COPY_LEGEND_PROB,
    },
    UiCopyEntry {
        id: "legend_offset",
        text: COPY_LEGEND_OFFSET,
    },
    UiCopyEntry {
        id: "lane_0",
        text: COPY_LANE_0,
    },
    UiCopyEntry {
        id: "lane_1",
        text: COPY_LANE_1,
    },
    UiCopyEntry {
        id: "lane_2",
        text: COPY_LANE_2,
    },
    UiCopyEntry {
        id: "lane_3",
        text: COPY_LANE_3,
    },
    UiCopyEntry {
        id: "lane_4",
        text: COPY_LANE_4,
    },
    UiCopyEntry {
        id: "lane_5",
        text: COPY_LANE_5,
    },
    UiCopyEntry {
        id: "lane_6",
        text: COPY_LANE_6,
    },
    UiCopyEntry {
        id: "lane_7",
        text: COPY_LANE_7,
    },
];

#[must_use]
pub const fn lane_default_name(index: usize) -> &'static str {
    match index {
        0 => COPY_LANE_0,
        1 => COPY_LANE_1,
        2 => COPY_LANE_2,
        3 => COPY_LANE_3,
        4 => COPY_LANE_4,
        5 => COPY_LANE_5,
        6 => COPY_LANE_6,
        _ => COPY_LANE_7,
    }
}

#[must_use]
pub const fn lane_default_pitch(index: usize) -> &'static str {
    match index {
        0 => "C1",
        1 => "D1",
        2 => "F#1",
        3 => "C2",
        4 => "G2",
        5 => "C3",
        6 => "E3",
        _ => "A3",
    }
}

#[must_use]
pub const fn variation_slot_label(slot: u8) -> &'static str {
    match slot % 4 {
        0 => "A",
        1 => "B",
        2 => "C",
        _ => "D",
    }
}
