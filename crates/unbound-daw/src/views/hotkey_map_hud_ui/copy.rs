use crate::views::hotkey_map_hud_ui::{ConflictSeverity, HotkeyContext};

pub const COPY_ACC_ROOT: &str = "快捷键映射速查浮窗面板";
pub const COPY_ACC_CONTEXT_BADGES: &str = "上下文分组徽章栏";
pub const COPY_ACC_KEYMAP_ROWS: &str = "快捷键映射与键帽列表";
pub const COPY_ACC_CONFLICT_LAMP: &str = "快捷键冲突告警指示灯";

pub const COPY_HUD_TITLE: &str = "快捷键映射速查";
pub const COPY_HUD_SUBTITLE: &str = "上下文分组徽章、组合键帽展示与实时冲突告警监测";

pub const COPY_SECTION_CONTEXTS: &str = "上下文分组";
pub const COPY_SECTION_BINDINGS: &str = "快捷键映射列表";
pub const COPY_SECTION_CONFLICTS: &str = "冲突告警";

pub const COPY_CONTEXT_ALL: &str = "全部上下文";
pub const COPY_CONTEXT_GLOBAL: &str = "全局";
pub const COPY_CONTEXT_ARRANGEMENT: &str = "编曲视图";
pub const COPY_CONTEXT_PIANO_ROLL: &str = "钢琴卷帘";
pub const COPY_CONTEXT_MIXER: &str = "混音台";
pub const COPY_CONTEXT_MACRO_SCRIPT: &str = "宏脚本";

pub const COPY_CONFLICT_NONE: &str = "无冲突";
pub const COPY_CONFLICT_WARNING: &str = "潜在重叠";
pub const COPY_CONFLICT_CRITICAL: &str = "键位冲突";

pub const COPY_STATUS_SELECTED: &str = "已选中";
pub const COPY_STATUS_CONFLICT_ONLY: &str = "仅看冲突";
pub const COPY_STATUS_CLEAN: &str = "映射正常";
pub const COPY_STATUS_ACTIVE_FILTER: &str = "当前筛选";

pub const COPY_ACTION_PLAY_PAUSE: &str = "播放或暂停走带";
pub const COPY_ACTION_SAVE_PROJECT: &str = "保存当前工程";
pub const COPY_ACTION_SPLIT_CLIP: &str = "分割选中片段";
pub const COPY_ACTION_TOGGLE_LOOP: &str = "切换循环区间";
pub const COPY_ACTION_QUANTIZE_NOTES: &str = "量化选中音符";
pub const COPY_ACTION_DUPLICATE_NOTES: &str = "复制选中音符";
pub const COPY_ACTION_TOGGLE_MUTE: &str = "切换轨道静音";
pub const COPY_ACTION_TOGGLE_SOLO: &str = "切换轨道独奏";
pub const COPY_ACTION_RUN_MACRO: &str = "运行当前宏脚本";
pub const COPY_ACTION_OPEN_HUD: &str = "呼出快捷键速查";

pub const COPY_CONFLICT_NOTE_CRITICAL: &str = "与同上下文导出命令按键冲突";
pub const COPY_CONFLICT_NOTE_WARNING: &str = "与编曲视图快捷操作键位重叠";

pub const COPY_CONFLICT_SUMMARY_OK: &str = "全部映射均无冲突";
pub const COPY_CONFLICT_SUMMARY_ALERT: &str = "检测到键位冲突，请及时调整";
pub const COPY_EMPTY_BINDINGS: &str = "当前筛选条件下暂无快捷键映射";
pub const COPY_FOOTER_HINT: &str = "点击分组徽章筛选，按方向键浏览键帽与冲突详情";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CONTEXT_BADGES,
    COPY_ACC_KEYMAP_ROWS,
    COPY_ACC_CONFLICT_LAMP,
    COPY_HUD_TITLE,
    COPY_HUD_SUBTITLE,
    COPY_SECTION_CONTEXTS,
    COPY_SECTION_BINDINGS,
    COPY_SECTION_CONFLICTS,
    COPY_CONTEXT_ALL,
    COPY_CONTEXT_GLOBAL,
    COPY_CONTEXT_ARRANGEMENT,
    COPY_CONTEXT_PIANO_ROLL,
    COPY_CONTEXT_MIXER,
    COPY_CONTEXT_MACRO_SCRIPT,
    COPY_CONFLICT_NONE,
    COPY_CONFLICT_WARNING,
    COPY_CONFLICT_CRITICAL,
    COPY_STATUS_SELECTED,
    COPY_STATUS_CONFLICT_ONLY,
    COPY_STATUS_CLEAN,
    COPY_STATUS_ACTIVE_FILTER,
    COPY_ACTION_PLAY_PAUSE,
    COPY_ACTION_SAVE_PROJECT,
    COPY_ACTION_SPLIT_CLIP,
    COPY_ACTION_TOGGLE_LOOP,
    COPY_ACTION_QUANTIZE_NOTES,
    COPY_ACTION_DUPLICATE_NOTES,
    COPY_ACTION_TOGGLE_MUTE,
    COPY_ACTION_TOGGLE_SOLO,
    COPY_ACTION_RUN_MACRO,
    COPY_ACTION_OPEN_HUD,
    COPY_CONFLICT_NOTE_CRITICAL,
    COPY_CONFLICT_NOTE_WARNING,
    COPY_CONFLICT_SUMMARY_OK,
    COPY_CONFLICT_SUMMARY_ALERT,
    COPY_EMPTY_BINDINGS,
    COPY_FOOTER_HINT,
];

#[must_use]
pub const fn hotkey_context_label(context: HotkeyContext) -> &'static str {
    match context {
        HotkeyContext::Global => COPY_CONTEXT_GLOBAL,
        HotkeyContext::Arrangement => COPY_CONTEXT_ARRANGEMENT,
        HotkeyContext::PianoRoll => COPY_CONTEXT_PIANO_ROLL,
        HotkeyContext::Mixer => COPY_CONTEXT_MIXER,
        HotkeyContext::MacroScript => COPY_CONTEXT_MACRO_SCRIPT,
    }
}

#[must_use]
pub const fn conflict_severity_label(severity: ConflictSeverity) -> &'static str {
    match severity {
        ConflictSeverity::None => COPY_CONFLICT_NONE,
        ConflictSeverity::Warning => COPY_CONFLICT_WARNING,
        ConflictSeverity::Critical => COPY_CONFLICT_CRITICAL,
    }
}

#[must_use]
pub fn format_badge_with_count(label: &str, count: usize) -> String {
    format!("{label} ({count})")
}

#[must_use]
pub fn format_conflict_lamp_text(severity: ConflictSeverity, conflict_count: usize) -> String {
    let label = conflict_severity_label(severity);
    if conflict_count == 0 {
        format!("{label} · {COPY_CONFLICT_SUMMARY_OK}")
    } else {
        format!("{label} · {conflict_count} 项告警")
    }
}

#[must_use]
pub fn format_footer_summary(visible_count: usize, total_count: usize, conflict_count: usize) -> String {
    format!("显示 {visible_count}/{total_count} 项 · 冲突 {conflict_count} 项")
}
