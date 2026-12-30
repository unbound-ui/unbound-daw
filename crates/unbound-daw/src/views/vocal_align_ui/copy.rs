pub const COPY_VIEW_TITLE: &str = "多轨人声对齐工作台";
pub const COPY_VIEW_SUBTITLE: &str = "参考轨与目标轨双轨波形预览 · 瞬态锚点微调 · 偏移热力条";

pub const COPY_GUIDE_BADGE: &str = "参考轨";
pub const COPY_DUB_BADGE: &str = "目标轨";
pub const COPY_EMPTY_STATE: &str = "暂未加载对齐音轨，请先选择参考轨与目标轨";
pub const COPY_READ_ONLY_BADGE: &str = "只读锁定";

pub const COPY_BTN_AUTO_ALIGN: &str = "自动对齐";
pub const COPY_BTN_APPLY: &str = "一键应用";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";

pub const COPY_AB_ALIGNED: &str = "对比：对齐后";
pub const COPY_AB_ORIGINAL: &str = "对比：对齐前";
pub const COPY_TOGGLE_RAW_OVERLAY: &str = "原轨叠加";
pub const COPY_TOGGLE_STRETCH_CURVE: &str = "拉伸曲线";
pub const COPY_TOGGLE_PITCH_CURVE: &str = "音高曲线";

pub const COPY_SLIDER_TIME_TIGHTNESS: &str = "时间紧贴度";
pub const COPY_SLIDER_PITCH_TIGHTNESS: &str = "音高跟随";
pub const COPY_SLIDER_FORMANT_PRESERVE: &str = "共振峰保护";
pub const COPY_SLIDER_MAX_OFFSET: &str = "最大偏移限幅";

pub const COPY_LEGEND_GUIDE: &str = "参考波形";
pub const COPY_LEGEND_ALIGNED: &str = "对齐波形";
pub const COPY_LEGEND_RAW: &str = "原始叠层";
pub const COPY_LEGEND_ANCHOR: &str = "瞬态锚点";
pub const COPY_LEGEND_STRETCH: &str = "时间拉伸";
pub const COPY_LEGEND_PITCH: &str = "音高偏移";
pub const COPY_LEGEND_HEATMAP: &str = "偏移热力条";

pub const COPY_FOOTER_HINT: &str =
    "拖拽瞬态锚点微调对齐位置 · 切换对齐前后实时对比 · 滑块调节紧贴度与偏移限幅";
pub const COPY_ACC_ROOT: &str = "多轨人声对齐视图根容器";
pub const COPY_ACC_CANVAS: &str = "多轨人声对齐波形、瞬态锚点与偏移热力条画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_GUIDE_BADGE,
    COPY_DUB_BADGE,
    COPY_EMPTY_STATE,
    COPY_READ_ONLY_BADGE,
    COPY_BTN_AUTO_ALIGN,
    COPY_BTN_APPLY,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_AB_ALIGNED,
    COPY_AB_ORIGINAL,
    COPY_TOGGLE_RAW_OVERLAY,
    COPY_TOGGLE_STRETCH_CURVE,
    COPY_TOGGLE_PITCH_CURVE,
    COPY_SLIDER_TIME_TIGHTNESS,
    COPY_SLIDER_PITCH_TIGHTNESS,
    COPY_SLIDER_FORMANT_PRESERVE,
    COPY_SLIDER_MAX_OFFSET,
    COPY_LEGEND_GUIDE,
    COPY_LEGEND_ALIGNED,
    COPY_LEGEND_RAW,
    COPY_LEGEND_ANCHOR,
    COPY_LEGEND_STRETCH,
    COPY_LEGEND_PITCH,
    COPY_LEGEND_HEATMAP,
    COPY_FOOTER_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub fn format_percent_zh(value_01: f32) -> String {
    let clamped = if value_01.is_finite() {
        value_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as u32;
    format!("{pct}%")
}

#[must_use]
pub fn format_ms_zh(ms: f32) -> String {
    let safe = if ms.is_finite() { ms } else { 0.0 };
    format!("{safe:.1} 毫秒")
}

#[must_use]
pub fn format_residual_badge_zh(residual_ms: f32) -> String {
    let safe = if residual_ms.is_finite() {
        residual_ms.abs()
    } else {
        0.0
    };
    format!("残差 {safe:.1} 毫秒")
}

#[must_use]
pub fn format_anchor_count_zh(count: usize) -> String {
    format!("锚点 {count} 个")
}

#[must_use]
pub fn format_viewport_span_zh(start_frame: u64, end_frame: u64, sample_rate: u32) -> String {
    let sr = sample_rate.max(1) as f64;
    let start_s = start_frame as f64 / sr;
    let end_s = end_frame.max(start_frame) as f64 / sr;
    format!("可视区间 {start_s:.2} 秒 - {end_s:.2} 秒")
}
