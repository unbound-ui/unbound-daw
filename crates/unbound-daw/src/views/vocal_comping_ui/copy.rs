pub const COPY_PANEL_TITLE: &str = "人声极速拼接";
pub const COPY_PANEL_SUBTITLE: &str = "多轨泳道划选拼接、等功率交叉淡化与呼吸齿音控制";
pub const COPY_COMP_TRACK_LABEL: &str = "拼接结果轨";
pub const COPY_SWIPE_LANES_TITLE: &str = "并行录音泳道";
pub const COPY_CLEAN_LANE_TITLE: &str = "呼吸与齿音控制";

pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";

pub const COPY_AUDITION_COMP: &str = "拼接结果";
pub const COPY_AUDITION_RAW: &str = "原轨试听";
pub const COPY_AUDITION_GUIDE: &str = "领唱独奏";
pub const COPY_AUDITION_TAKE: &str = "当前泳道";
pub const COPY_AUDITION_BYPASS: &str = "旁路清理";

pub const COPY_BREATH_LABEL: &str = "呼吸抑制";
pub const COPY_SIBILANCE_LABEL: &str = "齿音控制";
pub const COPY_BYPASSED_TAG: &str = "已旁路";
pub const COPY_CROSSFADE_TAG: &str = "等功率淡化";

pub const COPY_FOOTER_HINT: &str =
    "在泳道内拖选切换拼接片段，拖动边界调节交叉淡化，上下拖动标记调整独立衰减";
pub const COPY_EMPTY_LANES: &str = "当前编组暂无可用录音泳道";
pub const COPY_EMPTY_MARKERS: &str = "未检测到呼吸或齿音标记";
pub const COPY_BUDGET_BADGE: &str = "渲染预算受控";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_COMP_TRACK_LABEL,
    COPY_SWIPE_LANES_TITLE,
    COPY_CLEAN_LANE_TITLE,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_AUDITION_COMP,
    COPY_AUDITION_RAW,
    COPY_AUDITION_GUIDE,
    COPY_AUDITION_TAKE,
    COPY_AUDITION_BYPASS,
    COPY_BREATH_LABEL,
    COPY_SIBILANCE_LABEL,
    COPY_BYPASSED_TAG,
    COPY_CROSSFADE_TAG,
    COPY_FOOTER_HINT,
    COPY_EMPTY_LANES,
    COPY_EMPTY_MARKERS,
    COPY_BUDGET_BADGE,
];

#[must_use]
pub const fn audition_mode_label(mode_index: usize) -> &'static str {
    match mode_index {
        0 => COPY_AUDITION_COMP,
        1 => COPY_AUDITION_RAW,
        2 => COPY_AUDITION_GUIDE,
        3 => COPY_AUDITION_TAKE,
        _ => COPY_AUDITION_BYPASS,
    }
}

#[must_use]
pub fn format_linked_tracks_badge(count: usize) -> String {
    format!("联动 {} 轨", count.max(1))
}

#[must_use]
pub fn format_lane_label(index: usize) -> String {
    format!("录音 {}", index.saturating_add(1))
}

#[must_use]
pub fn format_gain_db(gain_db: f32) -> String {
    let clamped = if gain_db.is_finite() {
        gain_db.clamp(-48.0, 6.0)
    } else {
        0.0
    };
    if clamped > 0.05 {
        format!("+{clamped:.1} 分贝")
    } else if clamped < -0.05 {
        format!("{clamped:.1} 分贝")
    } else {
        "0.0 分贝".to_owned()
    }
}

#[must_use]
pub fn format_fade_ms(fade_ms: f32) -> String {
    let clamped = if fade_ms.is_finite() {
        fade_ms.clamp(2.0, 100.0)
    } else {
        10.0
    };
    format!("{clamped:.0} 毫秒")
}
