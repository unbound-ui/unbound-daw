use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::tempo_map::AudioStretchMode;
use unbound_daw_core::timebase::PPQ;

pub const COPY_PANEL_TITLE: &str = "音频弹性与淡入淡出";
pub const COPY_FADE_IN_LABEL: &str = "淡入";
pub const COPY_FADE_OUT_LABEL: &str = "淡出";
pub const COPY_CURVATURE_LABEL: &str = "曲率";
pub const COPY_CROSSFADE_LABEL: &str = "交叉淡化";
pub const COPY_TRANSIENT_RULER_LABEL: &str = "瞬态标尺";
pub const COPY_WARP_ANCHOR_LABEL: &str = "弹性锚点";

pub const COPY_CURVE_LINEAR: &str = "线性曲线";
pub const COPY_CURVE_EQUAL_POWER: &str = "等功率曲线";
pub const COPY_CURVE_EXPONENTIAL: &str = "指数曲线";

pub const COPY_STRETCH_OFF: &str = "关闭弹性";
pub const COPY_STRETCH_WSOLA: &str = "时域平滑";
pub const COPY_STRETCH_TRANSIENT: &str = "瞬态保护";

pub const COPY_SNAP_ON: &str = "网格吸附：开";
pub const COPY_SNAP_OFF: &str = "网格吸附：关";
pub const COPY_BTN_CYCLE_CURVE: &str = "切换淡化曲线";
pub const COPY_BTN_RESET_ANCHOR: &str = "复位锚点";
pub const COPY_BTN_RESET_ALL: &str = "全部复位";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";

pub const COPY_EMPTY_CLIP_HINT: &str = "请选择音频片段以编辑淡入淡出与弹性节拍";
pub const COPY_STATUS_READY: &str = "拖拽顶角手柄调节淡入淡出，拖拽锚点对齐节拍";
pub const COPY_STATUS_FADE_COMMITTED: &str = "已更新音频淡入淡出曲线";
pub const COPY_STATUS_WARP_COMMITTED: &str = "已更新弹性锚点位置";
pub const COPY_STATUS_ANCHOR_RESET: &str = "已复位选中弹性锚点";
pub const COPY_STATUS_ALL_RESET: &str = "已复位全部弹性锚点";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步弹性编辑";
pub const COPY_STATUS_REDONE: &str = "已重做上一步弹性编辑";
pub const COPY_STATUS_RATIO_REJECTED: &str = "局部变速倍率超出安全范围，已取消本次调整";
pub const COPY_STATUS_FADE_REJECTED: &str = "淡入与淡出总时长超过片段长度，已拒绝本次调整";

pub const COPY_ACC_ELASTIC_CANVAS: &str = "音频片段淡入淡出与弹性瞬态编辑画布";
pub const COPY_ACC_CYCLE_CURVE: &str = "切换音频淡入淡出曲线类型";
pub const COPY_ACC_TOGGLE_SNAP: &str = "切换弹性锚点小节与拍子网格吸附";
pub const COPY_ACC_RESET_ANCHOR: &str = "复位当前选中的弹性锚点";
pub const COPY_ACC_RESET_ALL: &str = "复位当前音频片段的全部弹性锚点";
pub const COPY_ACC_UNDO: &str = "撤销音频弹性编辑";
pub const COPY_ACC_REDO: &str = "重做音频弹性编辑";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_FADE_IN_LABEL,
    COPY_FADE_OUT_LABEL,
    COPY_CURVATURE_LABEL,
    COPY_CROSSFADE_LABEL,
    COPY_TRANSIENT_RULER_LABEL,
    COPY_WARP_ANCHOR_LABEL,
    COPY_CURVE_LINEAR,
    COPY_CURVE_EQUAL_POWER,
    COPY_CURVE_EXPONENTIAL,
    COPY_STRETCH_OFF,
    COPY_STRETCH_WSOLA,
    COPY_STRETCH_TRANSIENT,
    COPY_SNAP_ON,
    COPY_SNAP_OFF,
    COPY_BTN_CYCLE_CURVE,
    COPY_BTN_RESET_ANCHOR,
    COPY_BTN_RESET_ALL,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_EMPTY_CLIP_HINT,
    COPY_STATUS_READY,
    COPY_STATUS_FADE_COMMITTED,
    COPY_STATUS_WARP_COMMITTED,
    COPY_STATUS_ANCHOR_RESET,
    COPY_STATUS_ALL_RESET,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_RATIO_REJECTED,
    COPY_STATUS_FADE_REJECTED,
    COPY_ACC_ELASTIC_CANVAS,
    COPY_ACC_CYCLE_CURVE,
    COPY_ACC_TOGGLE_SNAP,
    COPY_ACC_RESET_ANCHOR,
    COPY_ACC_RESET_ALL,
    COPY_ACC_UNDO,
    COPY_ACC_REDO,
];

pub const fn fade_curve_label(curve: AudioFadeCurve) -> &'static str {
    match curve {
        AudioFadeCurve::Linear => COPY_CURVE_LINEAR,
        AudioFadeCurve::EqualPower => COPY_CURVE_EQUAL_POWER,
        AudioFadeCurve::Exponential => COPY_CURVE_EXPONENTIAL,
    }
}

pub const fn stretch_mode_label(mode: AudioStretchMode) -> &'static str {
    match mode {
        AudioStretchMode::Off => COPY_STRETCH_OFF,
        AudioStretchMode::Wsola => COPY_STRETCH_WSOLA,
        AudioStretchMode::TransientPhaseVocoder => COPY_STRETCH_TRANSIENT,
    }
}

pub fn ticks_to_ms(ticks: u64, bpm_milli: u32) -> f64 {
    let bpm = (f64::from(bpm_milli.max(1_000)) / 1_000.0).max(1.0);
    let beats = ticks as f64 / PPQ as f64;
    beats * (60_000.0 / bpm)
}

pub fn format_fade_duration_capsule(is_fade_in: bool, ticks: u64, bpm_milli: u32) -> String {
    let prefix = if is_fade_in {
        COPY_FADE_IN_LABEL
    } else {
        COPY_FADE_OUT_LABEL
    };
    let ms = ticks_to_ms(ticks, bpm_milli).round() as u64;
    let beats = ticks as f64 / PPQ as f64;
    format!("{prefix} {ms} 毫秒 · {beats:.2} 拍")
}

pub fn format_curvature_capsule(curvature: f32) -> String {
    let pct = (curvature.clamp(-1.0, 1.0) * 100.0).round() as i32;
    if pct > 0 {
        format!("{COPY_CURVATURE_LABEL} +{pct}%")
    } else {
        format!("{COPY_CURVATURE_LABEL} {pct}%")
    }
}

pub fn format_crossfade_capsule(ticks: u64, bpm_milli: u32) -> String {
    let ms = ticks_to_ms(ticks, bpm_milli).round() as u64;
    let beats = ticks as f64 / PPQ as f64;
    format!("{COPY_CROSSFADE_LABEL} {ms} 毫秒 · {beats:.2} 拍")
}

pub fn format_warp_ratio_badge(ratio: f32) -> String {
    format!("{:.2}x", ratio.clamp(0.25, 4.0))
}

pub fn format_warp_summary(anchor_count: usize, transient_count: usize) -> String {
    format!("瞬态 {transient_count} · 锚点 {anchor_count}")
}
