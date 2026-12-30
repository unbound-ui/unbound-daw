pub const COPY_PANEL_TITLE: &str = "无障碍视觉与热区诊断";
pub const COPY_PANEL_SUBTITLE: &str = "四套主题对比度校验、色觉模拟安全色板与最小点击热区审计";
pub const COPY_PANEL_ACC_ROOT: &str = "无障碍视觉与热区诊断面板";
pub const COPY_PANEL_ACC_CANVAS: &str = "无障碍色板与热区实时诊断画布";

pub const COPY_CVD_NORMAL: &str = "正常视觉";
pub const COPY_CVD_DEUTERANOPIA: &str = "绿色盲模拟";
pub const COPY_CVD_PROTANOPIA: &str = "红色盲模拟";
pub const COPY_CVD_TRITANOPIA: &str = "蓝黄色盲模拟";

pub const COPY_CVD_SHORT_NORMAL: &str = "正常";
pub const COPY_CVD_SHORT_DEUTERANOPIA: &str = "绿色盲";
pub const COPY_CVD_SHORT_PROTANOPIA: &str = "红色盲";
pub const COPY_CVD_SHORT_TRITANOPIA: &str = "蓝黄色盲";

pub const COPY_TOGGLE_SAFE_PALETTE_ON: &str = "色盲安全色板：已开启";
pub const COPY_TOGGLE_SAFE_PALETTE_OFF: &str = "色盲安全色板：已关闭";
pub const COPY_TOGGLE_CONTRAST_OVERRIDE_ON: &str = "对比度增强：已开启";
pub const COPY_TOGGLE_CONTRAST_OVERRIDE_OFF: &str = "对比度增强：已关闭";
pub const COPY_TOGGLE_HIT_OVERLAY_ON: &str = "热区外扩叠加：显示";
pub const COPY_TOGGLE_HIT_OVERLAY_OFF: &str = "热区外扩叠加：隐藏";

pub const COPY_SECTION_CONTRAST: &str = "对比度矩阵";
pub const COPY_SECTION_METER: &str = "电平表安全色段";
pub const COPY_SECTION_STATUS: &str = "状态语义色";
pub const COPY_SECTION_TRACKS: &str = "十二轨辨识色板";
pub const COPY_SECTION_HIT_TARGET: &str = "最小热区审计";

pub const COPY_BADGE_ALL_PASS: &str = "全部达标";
pub const COPY_BADGE_NEEDS_FIX: &str = "存在待修项";

pub const COPY_METER_GREEN_LABEL: &str = "正常电平";
pub const COPY_METER_GREEN_SHORT: &str = "正";
pub const COPY_METER_YELLOW_LABEL: &str = "偏高电平";
pub const COPY_METER_YELLOW_SHORT: &str = "高";
pub const COPY_METER_RED_LABEL: &str = "临界告警";
pub const COPY_METER_RED_SHORT: &str = "警";
pub const COPY_METER_CLIP_LABEL: &str = "过载削波";
pub const COPY_METER_CLIP_SHORT: &str = "削";

pub const COPY_TRACK_MUTE_LABEL: &str = "轨道静音";
pub const COPY_TRACK_MUTE_SHORT: &str = "静";
pub const COPY_TRACK_SOLO_LABEL: &str = "轨道独奏";
pub const COPY_TRACK_SOLO_SHORT: &str = "独";
pub const COPY_TRACK_ARM_LABEL: &str = "录制备战";
pub const COPY_TRACK_ARM_SHORT: &str = "录";
pub const COPY_TRACK_CLIP_LABEL: &str = "削波告警";
pub const COPY_TRACK_CLIP_SHORT: &str = "削";

pub const COPY_STATUS_SUCCESS: &str = "正常就绪";
pub const COPY_STATUS_WARNING: &str = "注意提示";
pub const COPY_STATUS_ERROR: &str = "严重告警";

pub const COPY_HIT_KIND_BUTTON: &str = "工具按钮";
pub const COPY_HIT_KIND_SPLITTER: &str = "区域分隔条";
pub const COPY_HIT_KIND_RESIZE_HANDLE: &str = "抽屉调节握把";
pub const COPY_HIT_KIND_TRACK_CONTROL: &str = "轨道控制项";
pub const COPY_HIT_KIND_FADER_THUMB: &str = "推子滑块";
pub const COPY_HIT_KIND_TAB_ITEM: &str = "页签按钮";
pub const COPY_HIT_KIND_CUSTOM: &str = "自定义控件";

pub const COPY_SAMPLE_SPLITTER_LEFT: &str = "左侧浏览区分隔条";
pub const COPY_SAMPLE_SPLITTER_RIGHT: &str = "右侧检查器分隔条";
pub const COPY_SAMPLE_BOTTOM_HANDLE: &str = "底部抽屉高度握把";
pub const COPY_SAMPLE_COMPACT_MUTE: &str = "紧凑静音按钮";
pub const COPY_SAMPLE_TRANSPORT_PLAY: &str = "走带播放按钮";
pub const COPY_SAMPLE_MIXER_FADER: &str = "混音台推子滑块";

pub const COPY_TRACK_SHORT_TAGS: [&str; 12] = [
    "轨1", "轨2", "轨3", "轨4", "轨5", "轨6", "轨7", "轨8", "轨9", "轨10", "轨11", "轨12",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_PANEL_ACC_ROOT,
    COPY_PANEL_ACC_CANVAS,
    COPY_CVD_NORMAL,
    COPY_CVD_DEUTERANOPIA,
    COPY_CVD_PROTANOPIA,
    COPY_CVD_TRITANOPIA,
    COPY_CVD_SHORT_NORMAL,
    COPY_CVD_SHORT_DEUTERANOPIA,
    COPY_CVD_SHORT_PROTANOPIA,
    COPY_CVD_SHORT_TRITANOPIA,
    COPY_TOGGLE_SAFE_PALETTE_ON,
    COPY_TOGGLE_SAFE_PALETTE_OFF,
    COPY_TOGGLE_CONTRAST_OVERRIDE_ON,
    COPY_TOGGLE_CONTRAST_OVERRIDE_OFF,
    COPY_TOGGLE_HIT_OVERLAY_ON,
    COPY_TOGGLE_HIT_OVERLAY_OFF,
    COPY_SECTION_CONTRAST,
    COPY_SECTION_METER,
    COPY_SECTION_STATUS,
    COPY_SECTION_TRACKS,
    COPY_SECTION_HIT_TARGET,
    COPY_BADGE_ALL_PASS,
    COPY_BADGE_NEEDS_FIX,
    COPY_METER_GREEN_LABEL,
    COPY_METER_GREEN_SHORT,
    COPY_METER_YELLOW_LABEL,
    COPY_METER_YELLOW_SHORT,
    COPY_METER_RED_LABEL,
    COPY_METER_RED_SHORT,
    COPY_METER_CLIP_LABEL,
    COPY_METER_CLIP_SHORT,
    COPY_TRACK_MUTE_LABEL,
    COPY_TRACK_MUTE_SHORT,
    COPY_TRACK_SOLO_LABEL,
    COPY_TRACK_SOLO_SHORT,
    COPY_TRACK_ARM_LABEL,
    COPY_TRACK_ARM_SHORT,
    COPY_TRACK_CLIP_LABEL,
    COPY_TRACK_CLIP_SHORT,
    COPY_STATUS_SUCCESS,
    COPY_STATUS_WARNING,
    COPY_STATUS_ERROR,
    COPY_HIT_KIND_BUTTON,
    COPY_HIT_KIND_SPLITTER,
    COPY_HIT_KIND_RESIZE_HANDLE,
    COPY_HIT_KIND_TRACK_CONTROL,
    COPY_HIT_KIND_FADER_THUMB,
    COPY_HIT_KIND_TAB_ITEM,
    COPY_HIT_KIND_CUSTOM,
    COPY_SAMPLE_SPLITTER_LEFT,
    COPY_SAMPLE_SPLITTER_RIGHT,
    COPY_SAMPLE_BOTTOM_HANDLE,
    COPY_SAMPLE_COMPACT_MUTE,
    COPY_SAMPLE_TRANSPORT_PLAY,
    COPY_SAMPLE_MIXER_FADER,
];

#[must_use]
pub fn format_contrast_pass_summary(passed: usize, total: usize) -> String {
    let pct = (passed * 100).checked_div(total).unwrap_or(100);
    format!("对比度达标 {passed}/{total}（{pct}%）")
}

#[must_use]
pub fn format_cvd_pass_summary(min_meter_de: f64, min_status_de: f64, all_passed: bool) -> String {
    let verdict = if all_passed {
        COPY_BADGE_ALL_PASS
    } else {
        COPY_BADGE_NEEDS_FIX
    };
    format!("色差区分度 电平最小 {min_meter_de:.1} · 状态最小 {min_status_de:.1}（{verdict}）")
}

#[must_use]
pub fn format_hit_target_summary(passed: usize, total: usize, expanded: usize) -> String {
    format!("点击热区达标 {passed}/{total} · 自动外扩 {expanded} 项")
}
