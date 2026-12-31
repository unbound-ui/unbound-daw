pub const COPY_EDITOR_TITLE: &str = "波表编辑器";
pub const COPY_EDITOR_SUBTITLE: &str = "波形帧条 · 变形滑块 · 预设切换";

pub const COPY_SECTION_PREVIEW: &str = "实时合成波形预览";
pub const COPY_SECTION_FRAME_STRIP: &str = "波形帧条";
pub const COPY_SECTION_MORPH: &str = "波形变形";
pub const COPY_SECTION_PRESETS: &str = "波表预设";

pub const COPY_PRESET_BASIC_ANALOG: &str = "基础模拟";
pub const COPY_PRESET_PWM_SYNC: &str = "脉宽同步";
pub const COPY_PRESET_FORMANT: &str = "共振峰";
pub const COPY_PRESET_DIGITAL_BELL: &str = "数字钟声";
pub const COPY_PRESET_HARMONIC_SERIES: &str = "谐波泛音";

pub const COPY_BTN_PRESET_PREV: &str = "上一预设";
pub const COPY_BTN_PRESET_NEXT: &str = "下一预设";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";

pub const COPY_FOOTER_HINT: &str = "点击帧条切换波形 · 拖动滑块平滑变形 · 点击胶囊切换预设";
pub const COPY_ACC_ROOT: &str = "波表编辑器根视图";
pub const COPY_ACC_FRAME_STRIP: &str = "波表波形帧条";
pub const COPY_ACC_MORPH_SLIDER: &str = "波表变形位置滑块";
pub const COPY_ACC_PRESET_SWITCHER: &str = "波表预设切换栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_EDITOR_TITLE,
    COPY_EDITOR_SUBTITLE,
    COPY_SECTION_PREVIEW,
    COPY_SECTION_FRAME_STRIP,
    COPY_SECTION_MORPH,
    COPY_SECTION_PRESETS,
    COPY_PRESET_BASIC_ANALOG,
    COPY_PRESET_PWM_SYNC,
    COPY_PRESET_FORMANT,
    COPY_PRESET_DIGITAL_BELL,
    COPY_PRESET_HARMONIC_SERIES,
    COPY_BTN_PRESET_PREV,
    COPY_BTN_PRESET_NEXT,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HIGH_CONTRAST,
    COPY_FOOTER_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_FRAME_STRIP,
    COPY_ACC_MORPH_SLIDER,
    COPY_ACC_PRESET_SWITCHER,
];

#[must_use]
pub fn format_frame_badge_zh(frame_index: usize, total_frames: usize) -> String {
    let safe_total = total_frames.max(1);
    let one_based = frame_index.saturating_add(1).min(safe_total);
    format!("第 {one_based}/{safe_total} 帧")
}

#[must_use]
pub fn format_frame_slot_label_zh(frame_index: usize) -> String {
    let one_based = frame_index.saturating_add(1);
    format!("帧 {one_based}")
}

#[must_use]
pub fn format_morph_percent_zh(morph: f32) -> String {
    let clamped = if morph.is_finite() {
        morph.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let percent = (clamped * 100.0).round() as u32;
    format!("变形进度 {percent}%")
}

#[must_use]
pub fn format_morph_blend_zh(morph: f32, total_frames: usize) -> String {
    let max_idx = total_frames.saturating_sub(1);
    if max_idx == 0 {
        return String::from("单帧锁定");
    }
    let clamped = if morph.is_finite() {
        morph.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let scaled = clamped * (max_idx as f32);
    let left = scaled.floor() as usize;
    let right = (left + 1).min(max_idx);
    let frac = (scaled - left as f32).clamp(0.0, 1.0);
    let left_pct = ((1.0 - frac) * 100.0).round() as u32;
    let right_pct = 100_u32.saturating_sub(left_pct);
    let left_one = left + 1;
    let right_one = right + 1;
    if left == right || right_pct == 0 {
        format!("锁定第 {left_one} 帧")
    } else {
        format!("帧 {left_one} ({left_pct}%) ↔ 帧 {right_one} ({right_pct}%)")
    }
}
