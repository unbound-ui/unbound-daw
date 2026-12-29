use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::timebase::PPQ;

pub const COPY_OVERLAY_TITLE: &str = "时间轴片段交互操作";
pub const COPY_ACC_OVERLAY_CANVAS: &str = "时间轴片段框选与快捷手柄交互画布";
pub const COPY_ACC_CONTEXT_MENU: &str = "片段右键操作菜单";

pub const COPY_FADE_IN_LABEL: &str = "淡入";
pub const COPY_FADE_OUT_LABEL: &str = "淡出";
pub const COPY_GAIN_LABEL: &str = "增益";
pub const COPY_LOOP_LABEL: &str = "循环";

pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_EQUAL_POWER: &str = "等功率";
pub const COPY_CURVE_EXPONENTIAL: &str = "指数";

pub const COPY_MENU_SPLIT_AT_PLAYHEAD: &str = "在播放头处分割";
pub const COPY_MENU_DUPLICATE: &str = "复制片段";
pub const COPY_MENU_MUTE: &str = "静音片段";
pub const COPY_MENU_UNMUTE: &str = "取消静音";
pub const COPY_MENU_FADE_LINEAR: &str = "淡化曲线：线性";
pub const COPY_MENU_FADE_EQUAL_POWER: &str = "淡化曲线：等功率";
pub const COPY_MENU_FADE_EXPONENTIAL: &str = "淡化曲线：指数";
pub const COPY_MENU_RESET_GAIN: &str = "复位增益至 0.0 dB";
pub const COPY_MENU_SET_COLOR: &str = "设置轨道颜色";
pub const COPY_MENU_RENAME: &str = "重命名片段";
pub const COPY_MENU_DELETE: &str = "删除片段";

pub const COPY_ACC_MENU_SPLIT: &str = "在当前播放头位置将片段一分为二";
pub const COPY_ACC_MENU_DUPLICATE: &str = "在片段末尾紧接复制一份相同片段";
pub const COPY_ACC_MENU_MUTE: &str = "切换当前音频片段静音状态";
pub const COPY_ACC_MENU_FADE_LINEAR: &str = "将音频片段淡入淡出曲线切换为线性";
pub const COPY_ACC_MENU_FADE_EQUAL_POWER: &str = "将音频片段淡入淡出曲线切换为等功率";
pub const COPY_ACC_MENU_FADE_EXPONENTIAL: &str = "将音频片段淡入淡出曲线切换为指数";
pub const COPY_ACC_MENU_RESET_GAIN: &str = "将音频片段增益复位到零分贝";
pub const COPY_ACC_MENU_SET_COLOR: &str = "打开轨道配色选择器";
pub const COPY_ACC_MENU_RENAME: &str = "重命名当前选中片段";
pub const COPY_ACC_MENU_DELETE: &str = "删除当前选中片段";

pub const COPY_TX_BATCH_MOVE: &str = "批量移动时间轴片段";
pub const COPY_TX_BATCH_DELETE: &str = "批量删除时间轴片段";
pub const COPY_TX_UPDATE_FADE: &str = "调节片段淡入淡出";
pub const COPY_TX_UPDATE_GAIN: &str = "调节片段增益";
pub const COPY_TX_RESET_GAIN: &str = "复位片段增益";
pub const COPY_TX_LOOP_EXTEND: &str = "延展片段循环";
pub const COPY_TX_SPLIT_CLIP: &str = "在播放头处分割片段";
pub const COPY_TX_DUPLICATE_CLIP: &str = "复制时间轴片段";
pub const COPY_TX_TOGGLE_MUTE: &str = "切换片段静音";
pub const COPY_TX_SET_FADE_CURVE: &str = "切换片段淡化曲线";
pub const COPY_TX_DELETE_CLIP: &str = "删除时间轴片段";

pub const COPY_STATUS_READY: &str = "框选可跨轨多选片段，拖拽手柄可调节淡入淡出、增益与循环";
pub const COPY_STATUS_GAIN_RESET: &str = "已复位片段增益至 0.0 dB";
pub const COPY_STATUS_RENAME_OPENED: &str = "已触发片段重命名";
pub const COPY_STATUS_COLOR_OPENED: &str = "已触发轨道配色选择";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_OVERLAY_TITLE,
    COPY_ACC_OVERLAY_CANVAS,
    COPY_ACC_CONTEXT_MENU,
    COPY_FADE_IN_LABEL,
    COPY_FADE_OUT_LABEL,
    COPY_GAIN_LABEL,
    COPY_LOOP_LABEL,
    COPY_CURVE_LINEAR,
    COPY_CURVE_EQUAL_POWER,
    COPY_CURVE_EXPONENTIAL,
    COPY_MENU_SPLIT_AT_PLAYHEAD,
    COPY_MENU_DUPLICATE,
    COPY_MENU_MUTE,
    COPY_MENU_UNMUTE,
    COPY_MENU_FADE_LINEAR,
    COPY_MENU_FADE_EQUAL_POWER,
    COPY_MENU_FADE_EXPONENTIAL,
    COPY_MENU_RESET_GAIN,
    COPY_MENU_SET_COLOR,
    COPY_MENU_RENAME,
    COPY_MENU_DELETE,
    COPY_ACC_MENU_SPLIT,
    COPY_ACC_MENU_DUPLICATE,
    COPY_ACC_MENU_MUTE,
    COPY_ACC_MENU_FADE_LINEAR,
    COPY_ACC_MENU_FADE_EQUAL_POWER,
    COPY_ACC_MENU_FADE_EXPONENTIAL,
    COPY_ACC_MENU_RESET_GAIN,
    COPY_ACC_MENU_SET_COLOR,
    COPY_ACC_MENU_RENAME,
    COPY_ACC_MENU_DELETE,
    COPY_TX_BATCH_MOVE,
    COPY_TX_BATCH_DELETE,
    COPY_TX_UPDATE_FADE,
    COPY_TX_UPDATE_GAIN,
    COPY_TX_RESET_GAIN,
    COPY_TX_LOOP_EXTEND,
    COPY_TX_SPLIT_CLIP,
    COPY_TX_DUPLICATE_CLIP,
    COPY_TX_TOGGLE_MUTE,
    COPY_TX_SET_FADE_CURVE,
    COPY_TX_DELETE_CLIP,
    COPY_STATUS_READY,
    COPY_STATUS_GAIN_RESET,
    COPY_STATUS_RENAME_OPENED,
    COPY_STATUS_COLOR_OPENED,
];

pub const fn fade_curve_label(curve: AudioFadeCurve) -> &'static str {
    match curve {
        AudioFadeCurve::Linear => COPY_CURVE_LINEAR,
        AudioFadeCurve::EqualPower => COPY_CURVE_EQUAL_POWER,
        AudioFadeCurve::Exponential => COPY_CURVE_EXPONENTIAL,
    }
}

pub fn ticks_to_ms(ticks: u64, bpm_milli: u32) -> f64 {
    let bpm = (f64::from(bpm_milli.max(1_000)) / 1_000.0).max(1.0);
    let beats = ticks as f64 / PPQ as f64;
    beats * (60_000.0 / bpm)
}

pub fn format_fade_capsule(is_fade_in: bool, ticks: u64, bpm_milli: u32) -> String {
    let prefix = if is_fade_in {
        COPY_FADE_IN_LABEL
    } else {
        COPY_FADE_OUT_LABEL
    };
    let ms = ticks_to_ms(ticks, bpm_milli).round() as u64;
    let beats = ticks as f64 / PPQ as f64;
    format!("{prefix} {ms} 毫秒 · {beats:.2} 拍")
}

pub fn format_gain_capsule(gain_db: f64) -> String {
    let normalized = if gain_db.abs() < 0.05 { 0.0 } else { gain_db };
    if normalized > 0.0 {
        format!("{COPY_GAIN_LABEL} +{normalized:.1} dB")
    } else {
        format!("{COPY_GAIN_LABEL} {normalized:.1} dB")
    }
}

pub fn format_loop_capsule(repetitions: u32, duration_ticks: u64) -> String {
    let bars = duration_ticks as f64 / (PPQ as f64 * 4.0);
    format!("{COPY_LOOP_LABEL} ×{repetitions} · {bars:.2} 小节")
}

pub fn format_selection_badge(count: usize) -> String {
    format!("已选 {count} 个片段")
}
