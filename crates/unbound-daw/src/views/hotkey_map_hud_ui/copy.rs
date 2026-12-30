pub const COPY_PANEL_TITLE: &str = "快捷键与和弦映射速查";
pub const COPY_PANEL_SUBTITLE: &str = "实时展示当前作用域键位、领导键缓冲与冲突告警";

pub const COPY_ACC_ROOT: &str = "快捷键与和弦映射浮层根容器";
pub const COPY_ACC_CANVAS: &str = "快捷键与和弦映射绘制画布";

pub const COPY_SCOPE_LABEL: &str = "当前作用域";
pub const COPY_SCOPE_GLOBAL: &str = "全局";
pub const COPY_SCOPE_ARRANGE: &str = "编排视图";
pub const COPY_SCOPE_MIXER: &str = "混音台";
pub const COPY_SCOPE_PIANO_ROLL: &str = "钢琴卷帘";
pub const COPY_SCOPE_TRANSPORT: &str = "走带控制";
pub const COPY_SCOPE_STUDIO: &str = "工作台";

pub const COPY_STATUS_IDLE: &str = "状态：空闲就绪";
pub const COPY_STATUS_WAITING_CHORD: &str = "状态：等待后续和弦按键";
pub const COPY_STATUS_CONFLICT: &str = "状态：存在键位冲突";
pub const COPY_STATUS_COMPACT: &str = "紧凑模式";
pub const COPY_STATUS_EXPANDED: &str = "完整模式";

pub const COPY_BTN_RESET_BUFFER: &str = "复位缓冲";
pub const COPY_BTN_CLOSE: &str = "关闭";

pub const COPY_SECTION_CHORD_BUFFER: &str = "活跃和弦缓冲";
pub const COPY_SECTION_CANDIDATES: &str = "后续候选匹配";
pub const COPY_SECTION_CONFLICTS: &str = "键位冲突告警";
pub const COPY_SECTION_GROUPS: &str = "分组速查表";

pub const COPY_EMPTY_BUFFER: &str = "当前无活跃前缀，按下任意领导键开始组合";
pub const COPY_EMPTY_CANDIDATES: &str = "暂无等待后续按键的候选绑定";
pub const COPY_EMPTY_CONFLICTS: &str = "当前作用域未检测到精确冲突或前缀遮蔽";
pub const COPY_EMPTY_GROUPS: &str = "暂无可显示的快捷键分组";

pub const COPY_CONFLICT_EXACT: &str = "精确冲突";
pub const COPY_CONFLICT_PREFIX: &str = "前缀遮蔽";

pub const COPY_TARGET_COMMAND: &str = "命令";
pub const COPY_TARGET_MACRO: &str = "宏";
pub const COPY_BINDING_DISABLED: &str = "已停用";
pub const COPY_BINDING_CONFLICT: &str = "冲突";

pub const COPY_GROUP_TRANSPORT: &str = "走带与播放";
pub const COPY_GROUP_EDITING: &str = "编辑与剪切";
pub const COPY_GROUP_MACRO: &str = "工作流宏";
pub const COPY_GROUP_NAVIGATION: &str = "视图导航";

pub const COPY_SAMPLE_PLAY_STOP: &str = "播放或暂停";
pub const COPY_SAMPLE_RECORD: &str = "切换录音";
pub const COPY_SAMPLE_SPLIT: &str = "在播放头分割片段";
pub const COPY_SAMPLE_DUPLICATE: &str = "复制选中片段";
pub const COPY_SAMPLE_MACRO_BOUNCE: &str = "一键并轨导出预设";
pub const COPY_SAMPLE_MACRO_CLEANUP: &str = "清理静音轨道";
pub const COPY_SAMPLE_GOTO_MIXER: &str = "切换到混音台";
pub const COPY_SAMPLE_GOTO_ARRANGE: &str = "切换到编排视图";
pub const COPY_SAMPLE_SAVE_PROJECT: &str = "保存当前工程";
pub const COPY_SAMPLE_UNDO: &str = "撤销上一步";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_SCOPE_LABEL,
    COPY_SCOPE_GLOBAL,
    COPY_SCOPE_ARRANGE,
    COPY_SCOPE_MIXER,
    COPY_SCOPE_PIANO_ROLL,
    COPY_SCOPE_TRANSPORT,
    COPY_SCOPE_STUDIO,
    COPY_STATUS_IDLE,
    COPY_STATUS_WAITING_CHORD,
    COPY_STATUS_CONFLICT,
    COPY_STATUS_COMPACT,
    COPY_STATUS_EXPANDED,
    COPY_BTN_RESET_BUFFER,
    COPY_BTN_CLOSE,
    COPY_SECTION_CHORD_BUFFER,
    COPY_SECTION_CANDIDATES,
    COPY_SECTION_CONFLICTS,
    COPY_SECTION_GROUPS,
    COPY_EMPTY_BUFFER,
    COPY_EMPTY_CANDIDATES,
    COPY_EMPTY_CONFLICTS,
    COPY_EMPTY_GROUPS,
    COPY_CONFLICT_EXACT,
    COPY_CONFLICT_PREFIX,
    COPY_TARGET_COMMAND,
    COPY_TARGET_MACRO,
    COPY_BINDING_DISABLED,
    COPY_BINDING_CONFLICT,
    COPY_GROUP_TRANSPORT,
    COPY_GROUP_EDITING,
    COPY_GROUP_MACRO,
    COPY_GROUP_NAVIGATION,
];

#[must_use]
pub fn format_scope_badge(scope: &str) -> String {
    format!("{}：{}", COPY_SCOPE_LABEL, scope)
}

#[must_use]
pub fn format_timeout_ms(remaining_ms: u32, budget_ms: u32) -> String {
    let safe_budget = budget_ms.max(1);
    let clamped = remaining_ms.min(safe_budget);
    format!("剩余超时 {} 毫秒", clamped)
}

#[must_use]
pub fn format_conflict_count(count: usize) -> String {
    if count == 0 {
        "无冲突".to_string()
    } else {
        format!("冲突 {} 项", count)
    }
}

#[must_use]
pub fn format_candidate_count(count: usize) -> String {
    format!("候选 {} 项", count)
}

#[must_use]
pub fn format_group_entry_count(count: usize) -> String {
    format!("共 {} 条", count)
}

#[must_use]
pub fn format_step_waiting_hint(step_index: usize) -> String {
    format!("等待第 {} 键", step_index)
}
