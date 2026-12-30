use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_VIEW_TITLE: &str = "宏命令编排器";
pub const COPY_VIEW_SUBTITLE: &str = "步骤卡片序列 · 启停开关 · 顺序调整 · 校验告警";
pub const COPY_SIDEBAR_TITLE: &str = "宏命令列表";
pub const COPY_STEPS_TITLE: &str = "步骤序列";
pub const COPY_GUARDS_TITLE: &str = "前置守卫";
pub const COPY_VALIDATION_TITLE: &str = "校验状态";
pub const COPY_ADD_STEP: &str = "新增步骤";
pub const COPY_MOVE_UP: &str = "上移";
pub const COPY_MOVE_DOWN: &str = "下移";
pub const COPY_DELETE_STEP: &str = "删除";
pub const COPY_STEP_ENABLED: &str = "启用";
pub const COPY_STEP_DISABLED: &str = "停用";
pub const COPY_EMPTY_MACROS: &str = "暂无工作流宏";
pub const COPY_EMPTY_STEPS: &str = "当前宏尚未添加步骤";
pub const COPY_CONTINUE_ON_ERROR: &str = "容错继续";
pub const COPY_WARNING_BADGE: &str = "告警";
pub const COPY_VALIDATION_OK: &str = "校验通过";
pub const COPY_SCOPE_GLOBAL: &str = "全局";
pub const COPY_SCOPE_ARRANGE: &str = "编曲";
pub const COPY_SCOPE_MIXER: &str = "混音台";
pub const COPY_SCOPE_PIANO_ROLL: &str = "钢琴卷帘";
pub const COPY_SCOPE_TRANSPORT: &str = "走带";
pub const COPY_SCOPE_STUDIO: &str = "工作室";
pub const COPY_GUARD_SELECTION: &str = "需要选区";
pub const COPY_GUARD_STOPPED: &str = "需要停止播放";
pub const COPY_GUARD_TRACK_COUNT: &str = "最少轨道数";
pub const COPY_GUARD_SCOPE: &str = "限定作用域";
pub const COPY_ACC_ROOT: &str = "宏命令编排器根节点";
pub const COPY_ACC_CANVAS: &str = "宏命令编排画布";
pub const COPY_THEME_DARK: &str = "深色工作室";
pub const COPY_THEME_LIGHT: &str = "明亮日间";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HC: &str = "高对比度";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_SIDEBAR_TITLE,
    COPY_STEPS_TITLE,
    COPY_GUARDS_TITLE,
    COPY_VALIDATION_TITLE,
    COPY_ADD_STEP,
    COPY_MOVE_UP,
    COPY_MOVE_DOWN,
    COPY_DELETE_STEP,
    COPY_STEP_ENABLED,
    COPY_STEP_DISABLED,
    COPY_EMPTY_MACROS,
    COPY_EMPTY_STEPS,
    COPY_CONTINUE_ON_ERROR,
    COPY_WARNING_BADGE,
    COPY_VALIDATION_OK,
    COPY_SCOPE_GLOBAL,
    COPY_SCOPE_ARRANGE,
    COPY_SCOPE_MIXER,
    COPY_SCOPE_PIANO_ROLL,
    COPY_SCOPE_TRANSPORT,
    COPY_SCOPE_STUDIO,
    COPY_GUARD_SELECTION,
    COPY_GUARD_STOPPED,
    COPY_GUARD_TRACK_COUNT,
    COPY_GUARD_SCOPE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HC,
];

#[must_use]
pub const fn theme_name_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HC,
    }
}

#[must_use]
pub fn format_step_index_zh(index: usize) -> String {
    format!("第 {} 步", index.saturating_add(1))
}

#[must_use]
pub fn format_step_count_zh(count: usize) -> String {
    format!("共 {count} 步")
}

#[must_use]
pub fn format_validation_count_zh(count: usize) -> String {
    if count == 0 {
        COPY_VALIDATION_OK.to_string()
    } else {
        format!("{count} 项告警")
    }
}

#[must_use]
pub fn format_guard_count_zh(count: usize) -> String {
    format!("{count} 项守卫")
}
