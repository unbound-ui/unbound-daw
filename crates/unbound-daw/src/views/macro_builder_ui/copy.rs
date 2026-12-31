pub const COPY_PANEL_TITLE: &str = "宏命令编排器";
pub const COPY_PANEL_SUBTITLE: &str = "确定性工作流步骤编排与前置守卫审计";

pub const COPY_SECTION_MACRO_LIST: &str = "宏命令库";
pub const COPY_SECTION_STEPS: &str = "步骤编排序列";
pub const COPY_SECTION_INSPECTOR: &str = "守卫与校验详情";
pub const COPY_SECTION_GUARDS: &str = "前置守卫";
pub const COPY_SECTION_ISSUES: &str = "校验告警";
pub const COPY_SECTION_DIGEST: &str = "确定性摘要";

pub const COPY_BTN_ADD_MACRO: &str = "新建宏";
pub const COPY_BTN_DELETE_MACRO: &str = "删除宏";
pub const COPY_BTN_ADD_STEP: &str = "新增步骤";
pub const COPY_BTN_MOVE_UP: &str = "上移";
pub const COPY_BTN_MOVE_DOWN: &str = "下移";
pub const COPY_BTN_DELETE_STEP: &str = "删除";
pub const COPY_BTN_VALIDATE: &str = "执行校验";
pub const COPY_BTN_DRY_RUN: &str = "零副作用预演";

pub const COPY_BADGE_ENABLED: &str = "已启用";
pub const COPY_BADGE_DISABLED: &str = "已禁用";
pub const COPY_BADGE_CONTINUE_ON_ERROR: &str = "出错继续";
pub const COPY_BADGE_STOP_ON_ERROR: &str = "出错中止";
pub const COPY_BADGE_STEP_ERROR: &str = "存在告警";
pub const COPY_BADGE_ALL_CLEAR: &str = "校验通过";

pub const COPY_EMPTY_LIBRARY_TITLE: &str = "当前宏命令库为空";
pub const COPY_EMPTY_LIBRARY_HINT: &str = "点击“新建宏”开始编排确定性工作流。";
pub const COPY_EMPTY_SELECTION_TITLE: &str = "未选择宏命令";
pub const COPY_EMPTY_SELECTION_HINT: &str = "请在左侧列表中选择一条宏以查看步骤与守卫。";
pub const COPY_EMPTY_STEPS_TITLE: &str = "暂无编排步骤";
pub const COPY_EMPTY_STEPS_HINT: &str = "点击“新增步骤”向当前宏添加原子命令。";
pub const COPY_EMPTY_GUARDS: &str = "无前置守卫（始终允许触发）";
pub const COPY_EMPTY_ISSUES: &str = "未发现校验告警或环引用";
pub const COPY_DIGEST_MISSING: &str = "未计算摘要";
pub const COPY_NO_PARAMS: &str = "无参数";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";

pub const COPY_SCOPE_GLOBAL: &str = "全局";
pub const COPY_SCOPE_ARRANGE: &str = "编排视图";
pub const COPY_SCOPE_MIXER: &str = "调音台";
pub const COPY_SCOPE_PIANO_ROLL: &str = "钢琴卷帘";
pub const COPY_SCOPE_TRANSPORT: &str = "传输控制";
pub const COPY_SCOPE_STUDIO: &str = "工作台";

pub const COPY_GUARD_REQUIRES_SELECTION: &str = "需要非空选区";
pub const COPY_GUARD_REQUIRES_STOPPED: &str = "需停止传输";

pub const COPY_SEVERITY_OK: &str = "正常";
pub const COPY_SEVERITY_WARNING: &str = "警告";
pub const COPY_SEVERITY_ERROR: &str = "错误";

pub const COPY_FOOTER_BUDGET_PREFIX: &str = "图元预算";
pub const COPY_FOOTER_TRUNCATED: &str = "已按预算安全截断";

#[must_use]
pub fn format_macro_count(count: usize) -> String {
    format!("共 {count} 条宏")
}

#[must_use]
pub fn format_step_count(count: usize) -> String {
    format!("共 {count} 步")
}

#[must_use]
pub fn format_step_badge(index: usize) -> String {
    format!("#{:02}", index + 1)
}

#[must_use]
pub fn format_guard_track_count(min_tracks: u32) -> String {
    format!("轨道数至少 {min_tracks}")
}

#[must_use]
pub fn format_guard_scope(scope_label: &str) -> String {
    format!("作用域：{scope_label}")
}

#[must_use]
pub fn format_issue_count(count: usize) -> String {
    if count == 0 {
        COPY_BADGE_ALL_CLEAR.to_string()
    } else {
        format!("{count} 项告警")
    }
}

#[must_use]
pub fn format_issue_location(step_index: Option<usize>, message: &str) -> String {
    match step_index {
        Some(idx) => format!("步骤 #{}：{message}", idx + 1),
        None => format!("全局：{message}"),
    }
}

#[must_use]
pub fn format_param_entry(key: &str, value: &str) -> String {
    format!("{key}={value}")
}

#[must_use]
pub fn format_footer_stats(
    primitives: usize,
    budget: usize,
    macros_drawn: usize,
    steps_drawn: usize,
    truncated: bool,
) -> String {
    if truncated {
        format!(
            "{COPY_FOOTER_BUDGET_PREFIX}：{primitives}/{budget} · 宏 {macros_drawn} · 步骤 {steps_drawn} · {COPY_FOOTER_TRUNCATED}"
        )
    } else {
        format!(
            "{COPY_FOOTER_BUDGET_PREFIX}：{primitives}/{budget} · 宏 {macros_drawn} · 步骤 {steps_drawn}"
        )
    }
}

#[must_use]
pub fn format_accessible_macro_row(name: &str, step_count: usize, enabled: bool) -> String {
    let state = if enabled {
        COPY_BADGE_ENABLED
    } else {
        COPY_BADGE_DISABLED
    };
    format!("选择宏 {name}（{step_count} 步，{state}）")
}

#[must_use]
pub fn format_accessible_step_action(action: &str, index: usize) -> String {
    format!("{action}步骤 #{}", index + 1)
}
