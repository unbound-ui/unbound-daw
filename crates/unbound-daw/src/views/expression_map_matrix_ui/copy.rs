pub const COPY_PANEL_TITLE: &str = "演奏法映射工作台";
pub const COPY_PANEL_SUBTITLE: &str = "管弦乐触发输出矩阵、互斥组规则与实时键切换遥控面板";
pub const COPY_FOOTER_HINT: &str =
    "点击左侧切换声部预设，点击矩阵行调整触发与提前量，点击底部遥控垫即时试奏";

pub const COPY_SECTION_PRESET_BROWSER: &str = "声部预设库";
pub const COPY_SECTION_MATRIX_TABLE: &str = "触发输出矩阵";
pub const COPY_SECTION_MUTEX_INSPECTOR: &str = "互斥组与细调";
pub const COPY_SECTION_REMOTE_PADS: &str = "实时技法遥控垫";

pub const COPY_FILTER_ALL: &str = "全部";
pub const COPY_SECTION_STRINGS: &str = "弦乐";
pub const COPY_SECTION_WOODWINDS: &str = "木管";
pub const COPY_SECTION_BRASS: &str = "铜管";
pub const COPY_SECTION_PERCUSSION: &str = "打击乐";
pub const COPY_SECTION_CHOIR_HARP: &str = "合唱竖琴";

pub const COPY_SEARCH_PLACEHOLDER: &str = "筛选预设或技法名称";
pub const COPY_BTN_NEW_PRESET: &str = "新建";
pub const COPY_BTN_DUPLICATE_PRESET: &str = "复制";
pub const COPY_BTN_IMPORT_MAP: &str = "导入映射";
pub const COPY_BTN_EXPORT_MAP: &str = "导出映射";

pub const COPY_BTN_ADD_SLOT: &str = "新增槽位";
pub const COPY_BTN_REMOVE_SLOT: &str = "删除槽位";
pub const COPY_BTN_MOVE_UP: &str = "上移";
pub const COPY_BTN_MOVE_DOWN: &str = "下移";

pub const COPY_COL_SLOT_NAME: &str = "演奏法槽位";
pub const COPY_COL_SYMBOL: &str = "记号";
pub const COPY_COL_MODE: &str = "模式";
pub const COPY_COL_GROUP: &str = "互斥组";
pub const COPY_COL_TRIGGERS: &str = "输出动作";
pub const COPY_COL_LOOKAHEAD: &str = "提前量";
pub const COPY_COL_DYNAMIC: &str = "动态分层";

pub const COPY_MODE_DIRECTION: &str = "持续";
pub const COPY_MODE_ATTRIBUTE: &str = "单音";

pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_SAMPLES: &str = "采样";
pub const COPY_UNIT_TICKS: &str = "刻度";

pub const COPY_INSPECTOR_SELECTED_SLOT: &str = "当前槽位参数";
pub const COPY_INSPECTOR_LOOKAHEAD: &str = "负延迟提前量";
pub const COPY_INSPECTOR_KS_LEAD: &str = "触发先行量";
pub const COPY_INSPECTOR_LEGATO: &str = "连奏重叠资格";
pub const COPY_INSPECTOR_SMOOTH: &str = "表情平滑时间";
pub const COPY_INSPECTOR_SET_DEFAULT: &str = "设为组默认";
pub const COPY_STATE_ENABLED: &str = "已开启";
pub const COPY_STATE_DISABLED: &str = "已关闭";

pub const COPY_REMOTE_ACTIVE_LABEL: &str = "当前激活";
pub const COPY_REMOTE_OUTPUT_LABEL: &str = "实时输出";
pub const COPY_METER_CC1: &str = "动态层 CC1";
pub const COPY_METER_CC11: &str = "表情 CC11";
pub const COPY_METER_CC21: &str = "颤音 CC21";

pub const COPY_BADGE_VERIFIED: &str = "校验一致";
pub const COPY_BADGE_BUILTIN: &str = "内置";
pub const COPY_BADGE_CUSTOM: &str = "自定义";
pub const COPY_EMPTY_SLOTS: &str = "当前映射暂无演奏法槽位，请点击新增槽位";
pub const COPY_EMPTY_PRESETS: &str = "未匹配到符合条件的声部预设";

pub const COPY_ACC_PANEL_ROOT: &str = "演奏法映射工作台主面板";
pub const COPY_ACC_MAIN_CANVAS: &str = "演奏法映射矩阵与实时键切换遥控画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_SECTION_PRESET_BROWSER,
    COPY_SECTION_MATRIX_TABLE,
    COPY_SECTION_MUTEX_INSPECTOR,
    COPY_SECTION_REMOTE_PADS,
    COPY_FILTER_ALL,
    COPY_SECTION_STRINGS,
    COPY_SECTION_WOODWINDS,
    COPY_SECTION_BRASS,
    COPY_SECTION_PERCUSSION,
    COPY_SECTION_CHOIR_HARP,
    COPY_SEARCH_PLACEHOLDER,
    COPY_BTN_NEW_PRESET,
    COPY_BTN_DUPLICATE_PRESET,
    COPY_BTN_IMPORT_MAP,
    COPY_BTN_EXPORT_MAP,
    COPY_BTN_ADD_SLOT,
    COPY_BTN_REMOVE_SLOT,
    COPY_BTN_MOVE_UP,
    COPY_BTN_MOVE_DOWN,
    COPY_COL_SLOT_NAME,
    COPY_COL_SYMBOL,
    COPY_COL_MODE,
    COPY_COL_GROUP,
    COPY_COL_TRIGGERS,
    COPY_COL_LOOKAHEAD,
    COPY_COL_DYNAMIC,
    COPY_MODE_DIRECTION,
    COPY_MODE_ATTRIBUTE,
    COPY_UNIT_MS,
    COPY_UNIT_SAMPLES,
    COPY_UNIT_TICKS,
    COPY_INSPECTOR_SELECTED_SLOT,
    COPY_INSPECTOR_LOOKAHEAD,
    COPY_INSPECTOR_KS_LEAD,
    COPY_INSPECTOR_LEGATO,
    COPY_INSPECTOR_SMOOTH,
    COPY_INSPECTOR_SET_DEFAULT,
    COPY_STATE_ENABLED,
    COPY_STATE_DISABLED,
    COPY_REMOTE_ACTIVE_LABEL,
    COPY_REMOTE_OUTPUT_LABEL,
    COPY_METER_CC1,
    COPY_METER_CC11,
    COPY_METER_CC21,
    COPY_BADGE_VERIFIED,
    COPY_BADGE_BUILTIN,
    COPY_BADGE_CUSTOM,
    COPY_EMPTY_SLOTS,
    COPY_EMPTY_PRESETS,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_MAIN_CANVAS,
];

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[must_use]
pub fn format_midi_note_name(pitch: u8) -> String {
    let clamped = pitch.min(127);
    let note = NOTE_NAMES[usize::from(clamped % 12)];
    let octave = i32::from(clamped / 12) - 2;
    format!("{note}{octave}")
}

#[must_use]
pub fn format_lookahead_readout(value: f64, unit_code: u8) -> String {
    if !value.is_finite() {
        return "--".to_owned();
    }
    let clamped = value.clamp(0.0, 2000.0);
    match unit_code {
        0 => format!("-{clamped:.0} 毫秒"),
        1 => format!("-{:.0} 采样", clamped.round()),
        _ => format!("-{:.0} 刻度", clamped.round()),
    }
}

#[must_use]
pub fn format_cc_percent(value: u8) -> String {
    let clamped = u32::from(value.min(127));
    let pct = (clamped * 100 + 63) / 127;
    format!("{clamped} ({pct}%)")
}

#[must_use]
pub fn format_smooth_ms(smooth_ms: f32) -> String {
    if !smooth_ms.is_finite() {
        return "-- 毫秒".to_owned();
    }
    let clamped = smooth_ms.clamp(2.0, 50.0);
    format!("{clamped:.1} 毫秒")
}
