pub const COPY_STUDIO_TITLE: &str = "快捷键与宏映射中心";
pub const COPY_STUDIO_SUBTITLE: &str =
    "自定义多作用域快捷键、切换旗舰风格键位预设、编排多步动作宏与全局实体速查";

pub const COPY_TAB_BINDINGS: &str = "快捷键映射";
pub const COPY_TAB_MACROS: &str = "动作宏编排";
pub const COPY_TAB_ENTITY_SEARCH: &str = "全局实体检索";

pub const COPY_SECTION_PRESETS: &str = "键位预设方案";
pub const COPY_SECTION_SCOPES: &str = "作用域筛选";
pub const COPY_SECTION_BINDINGS: &str = "命令键位列表";
pub const COPY_SECTION_MACROS: &str = "已编排动作宏";
pub const COPY_SECTION_ENTITY_INDEX: &str = "工程全局实体深度索引";

pub const COPY_SCOPE_ALL: &str = "全部作用域";
pub const COPY_ENTITY_ALL: &str = "全部实体";

pub const COPY_BTN_RECORD_KEY: &str = "录键";
pub const COPY_BTN_RESET_DEFAULT: &str = "恢复默认";
pub const COPY_BTN_CANCEL_CAPTURE: &str = "取消录键";
pub const COPY_BTN_CONFLICT_SWAP: &str = "一键互换";
pub const COPY_BTN_CONFLICT_REPLACE: &str = "替换原绑定";
pub const COPY_BTN_CONFLICT_COEXIST: &str = "不同作用域共存";
pub const COPY_BTN_RUN_MACRO: &str = "试运行校验";
pub const COPY_BTN_BIND_MACRO: &str = "绑定快捷键";
pub const COPY_BTN_LOCATE_ENTITY: &str = "定位";

pub const COPY_UNBOUND_LABEL: &str = "未绑定";
pub const COPY_STATUS_READY: &str = "快捷键映射中心已就绪";
pub const COPY_CAPTURE_HINT: &str = "请按下新的快捷键组合（按 Esc 取消，按 Backspace 清除绑定）";
pub const COPY_CAPTURE_CANCELLED: &str = "已取消本次快捷键录制";
pub const COPY_CAPTURE_CLEARED: &str = "已清除当前命令的快捷键绑定";
pub const COPY_CAPTURE_BOUND: &str = "快捷键绑定已更新";
pub const COPY_CAPTURE_SWAPPED: &str = "已完成冲突键位互换";
pub const COPY_CAPTURE_REPLACED: &str = "已替换原有快捷键绑定";
pub const COPY_CAPTURE_COEXISTED: &str = "已按不同作用域共存规则保存绑定";
pub const COPY_EMPTY_ENTITIES: &str = "当前筛选条件下未找到匹配实体";
pub const COPY_HINT_DOUBLE_CLICK_RESET_BINDING: &str = "双击复位至默认快捷键";
pub const COPY_STATUS_BINDING_RESET: &str = "已恢复单条默认快捷键";

pub const COPY_ACC_STUDIO_ROOT: &str = "快捷键与宏映射中心主面板";
pub const COPY_ACC_PRESET_BAR: &str = "快捷键预设切换栏";
pub const COPY_ACC_CAPTURE_BANNER: &str = "交互式快捷键录制状态提示";

pub fn format_preset_switched(label: &str) -> String {
    format!("已切换至「{label}」键位预设")
}

pub fn format_conflict_summary(chord: &str, existing_title: &str, existing_scope: &str) -> String {
    format!("快捷键 {chord} 已被「{existing_title}」（{existing_scope}）占用，请选择处理方式")
}

pub fn format_macro_plan_notice(macro_name: &str, step_count: usize) -> String {
    format!("动作宏「{macro_name}」校验通过，共展开 {step_count} 个执行步骤")
}

pub fn format_entity_count_badge(matched: usize, total: usize) -> String {
    format!("命中 {matched} / 共 {total} 项")
}

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE,
    COPY_STUDIO_SUBTITLE,
    COPY_TAB_BINDINGS,
    COPY_TAB_MACROS,
    COPY_TAB_ENTITY_SEARCH,
    COPY_SECTION_PRESETS,
    COPY_SECTION_SCOPES,
    COPY_SECTION_BINDINGS,
    COPY_SECTION_MACROS,
    COPY_SECTION_ENTITY_INDEX,
    COPY_SCOPE_ALL,
    COPY_ENTITY_ALL,
    COPY_BTN_RECORD_KEY,
    COPY_BTN_RESET_DEFAULT,
    COPY_BTN_CANCEL_CAPTURE,
    COPY_BTN_CONFLICT_SWAP,
    COPY_BTN_CONFLICT_REPLACE,
    COPY_BTN_CONFLICT_COEXIST,
    COPY_BTN_RUN_MACRO,
    COPY_BTN_BIND_MACRO,
    COPY_BTN_LOCATE_ENTITY,
    COPY_UNBOUND_LABEL,
    COPY_STATUS_READY,
    COPY_CAPTURE_HINT,
    COPY_CAPTURE_CANCELLED,
    COPY_CAPTURE_CLEARED,
    COPY_CAPTURE_BOUND,
    COPY_CAPTURE_SWAPPED,
    COPY_CAPTURE_REPLACED,
    COPY_CAPTURE_COEXISTED,
    COPY_EMPTY_ENTITIES,
    COPY_HINT_DOUBLE_CLICK_RESET_BINDING,
    COPY_STATUS_BINDING_RESET,
    COPY_ACC_STUDIO_ROOT,
    COPY_ACC_PRESET_BAR,
    COPY_ACC_CAPTURE_BANNER,
];
