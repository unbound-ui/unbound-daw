pub const COPY_TITLE: &str = "时间伸缩与锚点编辑器";
pub const COPY_SUBTITLE: &str = "比例调节、瞬态锚点编辑与波形前后对比";
pub const COPY_BADGE_ACTIVE: &str = "实时预览";
pub const COPY_BADGE_BYPASS: &str = "原始直通";

pub const COPY_SECTION_RATIO: &str = "伸缩比例";
pub const COPY_SECTION_PRESETS: &str = "常用比例预设";
pub const COPY_SECTION_ANCHORS: &str = "瞬态锚点标记轨";
pub const COPY_SECTION_WAVEFORM: &str = "波形对比示意";
pub const COPY_WAVEFORM_ORIGINAL: &str = "原始波形";
pub const COPY_WAVEFORM_STRETCHED: &str = "伸缩后波形";

pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_RESET: &str = "重置";
pub const COPY_TOGGLE_FORMANT_ON: &str = "共振峰保持：开";
pub const COPY_TOGGLE_FORMANT_OFF: &str = "共振峰保持：关";
pub const COPY_TOGGLE_GUARD_ON: &str = "瞬态保护：开";
pub const COPY_TOGGLE_GUARD_OFF: &str = "瞬态保护：关";

pub const COPY_PRESET_HALF: &str = "半速";
pub const COPY_PRESET_THREE_QUARTER: &str = "七五";
pub const COPY_PRESET_UNITY: &str = "原速";
pub const COPY_PRESET_QUARTER_FAST: &str = "一点二五";
pub const COPY_PRESET_ONE_HALF: &str = "一点五";
pub const COPY_PRESET_DOUBLE: &str = "倍速";

pub const COPY_EMPTY_ANCHORS: &str = "暂无瞬态锚点标记";
pub const COPY_EMPTY_WAVEFORM: &str = "暂无波形预览数据";
pub const COPY_ANCHOR_LOCKED: &str = "已锁定";
pub const COPY_ANCHOR_SELECTED: &str = "已选中";
pub const COPY_STATUS_READY: &str = "就绪";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("subtitle", COPY_SUBTITLE),
    ("badge_active", COPY_BADGE_ACTIVE),
    ("badge_bypass", COPY_BADGE_BYPASS),
    ("section_ratio", COPY_SECTION_RATIO),
    ("section_presets", COPY_SECTION_PRESETS),
    ("section_anchors", COPY_SECTION_ANCHORS),
    ("section_waveform", COPY_SECTION_WAVEFORM),
    ("waveform_original", COPY_WAVEFORM_ORIGINAL),
    ("waveform_stretched", COPY_WAVEFORM_STRETCHED),
    ("btn_undo", COPY_BTN_UNDO),
    ("btn_redo", COPY_BTN_REDO),
    ("btn_reset", COPY_BTN_RESET),
    ("toggle_formant_on", COPY_TOGGLE_FORMANT_ON),
    ("toggle_formant_off", COPY_TOGGLE_FORMANT_OFF),
    ("toggle_guard_on", COPY_TOGGLE_GUARD_ON),
    ("toggle_guard_off", COPY_TOGGLE_GUARD_OFF),
    ("preset_half", COPY_PRESET_HALF),
    ("preset_three_quarter", COPY_PRESET_THREE_QUARTER),
    ("preset_unity", COPY_PRESET_UNITY),
    ("preset_quarter_fast", COPY_PRESET_QUARTER_FAST),
    ("preset_one_half", COPY_PRESET_ONE_HALF),
    ("preset_double", COPY_PRESET_DOUBLE),
    ("empty_anchors", COPY_EMPTY_ANCHORS),
    ("empty_waveform", COPY_EMPTY_WAVEFORM),
    ("anchor_locked", COPY_ANCHOR_LOCKED),
    ("anchor_selected", COPY_ANCHOR_SELECTED),
    ("status_ready", COPY_STATUS_READY),
];

#[must_use]
pub fn format_ratio_label(ratio: f64) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.25, 4.0)
    } else {
        1.0
    };
    format!("{clamped:.2} 倍")
}

#[must_use]
pub fn format_anchor_summary(visible: usize, total: usize) -> String {
    if total > visible {
        format!("显示 {visible} / 共 {total} 个锚点")
    } else {
        format!("共 {total} 个锚点")
    }
}

#[must_use]
pub fn format_latency_label(latency_ms: f32) -> String {
    let clamped = if latency_ms.is_finite() {
        latency_ms.clamp(0.0, 500.0)
    } else {
        0.0
    };
    format!("延迟 {clamped:.1} 毫秒")
}
