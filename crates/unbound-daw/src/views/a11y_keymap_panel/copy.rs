pub const COPY_PANEL_TITLE: &str = "快捷键冲突工作台与全键盘录键";
pub const COPY_PANEL_SUBTITLE: &str =
    "切换商业级 DAW 习惯预设、全键盘实时录键、智能消解键位冲突与按作用域速查";

pub const COPY_SECTION_PRESETS: &str = "习惯预设方案";
pub const COPY_SECTION_SCOPES: &str = "九大作用域筛选";
pub const COPY_SECTION_FILTERS: &str = "速查检索与差异筛选";
pub const COPY_SECTION_WORKBENCH: &str = "冲突矩阵与速查概览";
pub const COPY_SECTION_BINDINGS: &str = "快捷键绑定明细";

pub const COPY_PRESET_STANDARD: &str = "标准默认方案";
pub const COPY_PRESET_ABLETON: &str = "现场编曲习惯";
pub const COPY_PRESET_LOGIC: &str = "编曲录音习惯";
pub const COPY_PRESET_PRO_TOOLS: &str = "传统缩混习惯";

pub const COPY_PRESET_DESC_STANDARD: &str = "兼顾编曲、混音与全键盘无障碍导航的均衡默认键位";
pub const COPY_PRESET_DESC_ABLETON: &str = "贴合现场演出与循环编曲习惯，已避让系统焦点导航保留键";
pub const COPY_PRESET_DESC_LOGIC: &str = "贴合多轨录唱与快速循环剪辑习惯，支持小键盘走带归零";
pub const COPY_PRESET_DESC_PRO_TOOLS: &str = "贴合专业缩混工作流，支持小键盘录音与快捷自动化编辑";

pub const COPY_SCOPE_ALL: &str = "全部作用域";
pub const COPY_SCOPE_GLOBAL: &str = "全局";
pub const COPY_SCOPE_TRANSPORT: &str = "走带控制";
pub const COPY_SCOPE_BROWSER: &str = "素材浏览器";
pub const COPY_SCOPE_TIMELINE: &str = "时间轴";
pub const COPY_SCOPE_PIANO_ROLL: &str = "钢琴卷帘";
pub const COPY_SCOPE_MIXER: &str = "混音台";
pub const COPY_SCOPE_INSPECTOR: &str = "检查器";
pub const COPY_SCOPE_MODAL: &str = "弹窗对话";
pub const COPY_SCOPE_NOTATION: &str = "乐谱编辑";

pub const COPY_FILTER_CUSTOM_ONLY: &str = "仅看已自定义覆盖";
pub const COPY_FILTER_SHADOWED_ONLY: &str = "仅看全局遮蔽提示";
pub const COPY_FILTER_CLEAR_SEARCH: &str = "清空检索";

pub const COPY_BTN_RECORD: &str = "录键";
pub const COPY_BTN_RESET_SINGLE: &str = "恢复默认";
pub const COPY_BTN_RESET_ALL: &str = "全量重置";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_EXPORT: &str = "导出配置";
pub const COPY_BTN_IMPORT: &str = "导入配置";
pub const COPY_BTN_CANCEL_RECORD: &str = "取消录键";
pub const COPY_BTN_DISMISS_NOTICE: &str = "知道了";
pub const COPY_BTN_RESOLVE_SWAP: &str = "交换键位";
pub const COPY_BTN_RESOLVE_REPLACE: &str = "替换原绑定";
pub const COPY_BTN_RESOLVE_COEXIST: &str = "跨区共存";

pub const COPY_BADGE_CUSTOMIZED: &str = "已自定义覆盖";
pub const COPY_BADGE_SHADOWED: &str = "全局遮蔽提示";
pub const COPY_BADGE_UNBOUND: &str = "未绑定";
pub const COPY_BADGE_CONFLICT_FREE: &str = "零冲突";

pub const COPY_STATUS_READY: &str = "快捷键冲突工作台已就绪，可使用方向键定位并按回车开始录键";
pub const COPY_CAPTURE_PROMPT: &str = "请直接按下新的快捷键组合（按退出键取消，按退格键清除绑定）";
pub const COPY_CAPTURE_CANCELLED: &str = "已取消本次录键操作";
pub const COPY_CAPTURE_CLEARED: &str = "已清除当前命令的快捷键绑定";
pub const COPY_CAPTURE_BOUND: &str = "快捷键已保存并立即生效";
pub const COPY_CAPTURE_SWAPPED: &str = "已完成冲突命令之间的快捷键交换";
pub const COPY_CAPTURE_REPLACED: &str = "已替换原有绑定并更新当前快捷键";
pub const COPY_CAPTURE_COEXISTED: &str = "已按跨作用域共存策略保存快捷键";
pub const COPY_CAPTURE_COEXIST_BLOCKED: &str = "同作用域内无法共存相同快捷键，请选择交换或替换";
pub const COPY_RESET_ALL_DONE: &str = "已将当前预设的所有自定义快捷键全量重置为默认";
pub const COPY_UNDO_DONE: &str = "已撤销上一次快捷键修改";
pub const COPY_UNDO_EMPTY: &str = "当前没有可撤销的快捷键修改记录";
pub const COPY_REDO_DONE: &str = "已重做快捷键修改";
pub const COPY_REDO_EMPTY: &str = "当前没有可重做的快捷键修改记录";
pub const COPY_EMPTY_RESULTS: &str = "当前筛选或检索条件下没有匹配的快捷键条目";

pub const COPY_RESERVED_TAB_GUIDE: &str =
    "系统保留的焦点遍历快捷键不可被普通命令占用，请改用组合键或其他按键";
pub const COPY_RESERVED_F6_GUIDE: &str =
    "系统保留的工作区跳转快捷键不可被普通命令占用，请改用组合键或其他按键";
pub const COPY_RESERVED_ESCAPE_GUIDE: &str =
    "系统保留的取消与退出快捷键不可被重新绑定，请改用其他快捷键";

pub const COPY_TRANSFER_IDLE: &str = "配置状态：未执行导入或导出";
pub const COPY_TRANSFER_IMPORT_FALLBACK: &str = "导入配置内容异常，已安全回退至标准默认方案";

pub const COPY_ACC_PANEL_ROOT: &str = "快捷键冲突工作台与全键盘录键主面板";
pub const COPY_ACC_PRESET_BAR: &str = "商业级快捷键预设切换栏";
pub const COPY_ACC_SCOPE_BAR: &str = "九大作用域筛选栏";
pub const COPY_ACC_CAPTURE_DIALOG: &str = "全键盘录键与冲突消解操作区";
pub const COPY_ACC_WORKBENCH_CANVAS: &str = "快捷键冲突矩阵与速查概览画布";
pub const COPY_ACC_BINDINGS_LIST: &str = "快捷键绑定明细列表";

pub const COPY_KEY_SPACE: &str = "空格";
pub const COPY_KEY_ENTER: &str = "回车";
pub const COPY_KEY_ESCAPE: &str = "退出";
pub const COPY_KEY_TAB: &str = "制表";
pub const COPY_KEY_BACKSPACE: &str = "退格";
pub const COPY_KEY_DELETE: &str = "删除";
pub const COPY_KEY_UP: &str = "上";
pub const COPY_KEY_DOWN: &str = "下";
pub const COPY_KEY_LEFT: &str = "左";
pub const COPY_KEY_RIGHT: &str = "右";
pub const COPY_KEY_HOME: &str = "行首";
pub const COPY_KEY_END: &str = "行尾";
pub const COPY_KEY_PAGE_UP: &str = "上翻页";
pub const COPY_KEY_PAGE_DOWN: &str = "下翻页";
pub const COPY_KEY_NUMPAD_ENTER: &str = "小键盘回车";
pub const COPY_KEY_NUMPAD_MUL: &str = "小键盘乘";

pub fn format_preset_switched(preset_name: &str) -> String {
    format!("已切换至「{preset_name}」快捷键预设")
}

pub fn format_recording_target(command_title: &str, scope_name: &str) -> String {
    format!("正在录键：{command_title}（{scope_name}）")
}

pub fn format_conflict_headline(
    chord_label: &str,
    target_title: &str,
    target_scope: &str,
) -> String {
    format!("快捷键 {chord_label} 与「{target_title}」（{target_scope}）冲突，请选择消解方式")
}

pub fn format_reserved_blocked(chord_label: &str, guidance: &str) -> String {
    format!("已阻断保留键 {chord_label}：{guidance}")
}

pub fn format_single_reset(command_title: &str) -> String {
    format!("已将「{command_title}」恢复为预设默认快捷键")
}

pub fn format_shadowing_hint(other_title: &str, other_scope: &str) -> String {
    format!("全局遮蔽提示：与「{other_title}」（{other_scope}）共用按键")
}

pub fn format_cheatsheet_summary(
    matched: usize,
    total: usize,
    customized: usize,
    shadowed: usize,
) -> String {
    format!("显示 {matched}/{total} 项 · 已自定义 {customized} · 全局遮蔽 {shadowed}")
}

pub fn format_export_success(preset_name: &str, override_count: usize) -> String {
    format!("配置已导出：基线「{preset_name}」，含 {override_count} 项自定义覆盖")
}

pub fn format_import_success(preset_name: &str, override_count: usize) -> String {
    format!("配置已导入：基线「{preset_name}」，已应用 {override_count} 项自定义覆盖")
}

pub fn format_search_badge(query: &str) -> String {
    if query.trim().is_empty() {
        "检索：全部命令".to_string()
    } else {
        format!("检索：{query}")
    }
}

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_PRESETS,
    COPY_SECTION_SCOPES,
    COPY_SECTION_FILTERS,
    COPY_SECTION_WORKBENCH,
    COPY_SECTION_BINDINGS,
    COPY_PRESET_STANDARD,
    COPY_PRESET_ABLETON,
    COPY_PRESET_LOGIC,
    COPY_PRESET_PRO_TOOLS,
    COPY_PRESET_DESC_STANDARD,
    COPY_PRESET_DESC_ABLETON,
    COPY_PRESET_DESC_LOGIC,
    COPY_PRESET_DESC_PRO_TOOLS,
    COPY_SCOPE_ALL,
    COPY_SCOPE_GLOBAL,
    COPY_SCOPE_TRANSPORT,
    COPY_SCOPE_BROWSER,
    COPY_SCOPE_TIMELINE,
    COPY_SCOPE_PIANO_ROLL,
    COPY_SCOPE_MIXER,
    COPY_SCOPE_INSPECTOR,
    COPY_SCOPE_MODAL,
    COPY_SCOPE_NOTATION,
    COPY_FILTER_CUSTOM_ONLY,
    COPY_FILTER_SHADOWED_ONLY,
    COPY_FILTER_CLEAR_SEARCH,
    COPY_BTN_RECORD,
    COPY_BTN_RESET_SINGLE,
    COPY_BTN_RESET_ALL,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_BTN_EXPORT,
    COPY_BTN_IMPORT,
    COPY_BTN_CANCEL_RECORD,
    COPY_BTN_DISMISS_NOTICE,
    COPY_BTN_RESOLVE_SWAP,
    COPY_BTN_RESOLVE_REPLACE,
    COPY_BTN_RESOLVE_COEXIST,
    COPY_BADGE_CUSTOMIZED,
    COPY_BADGE_SHADOWED,
    COPY_BADGE_UNBOUND,
    COPY_BADGE_CONFLICT_FREE,
    COPY_STATUS_READY,
    COPY_CAPTURE_PROMPT,
    COPY_CAPTURE_CANCELLED,
    COPY_CAPTURE_CLEARED,
    COPY_CAPTURE_BOUND,
    COPY_CAPTURE_SWAPPED,
    COPY_CAPTURE_REPLACED,
    COPY_CAPTURE_COEXISTED,
    COPY_CAPTURE_COEXIST_BLOCKED,
    COPY_RESET_ALL_DONE,
    COPY_UNDO_DONE,
    COPY_UNDO_EMPTY,
    COPY_REDO_DONE,
    COPY_REDO_EMPTY,
    COPY_EMPTY_RESULTS,
    COPY_RESERVED_TAB_GUIDE,
    COPY_RESERVED_F6_GUIDE,
    COPY_RESERVED_ESCAPE_GUIDE,
    COPY_TRANSFER_IDLE,
    COPY_TRANSFER_IMPORT_FALLBACK,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_PRESET_BAR,
    COPY_ACC_SCOPE_BAR,
    COPY_ACC_CAPTURE_DIALOG,
    COPY_ACC_WORKBENCH_CANVAS,
    COPY_ACC_BINDINGS_LIST,
    COPY_KEY_SPACE,
    COPY_KEY_ENTER,
    COPY_KEY_ESCAPE,
    COPY_KEY_TAB,
    COPY_KEY_BACKSPACE,
    COPY_KEY_DELETE,
    COPY_KEY_UP,
    COPY_KEY_DOWN,
    COPY_KEY_LEFT,
    COPY_KEY_RIGHT,
    COPY_KEY_HOME,
    COPY_KEY_END,
    COPY_KEY_PAGE_UP,
    COPY_KEY_PAGE_DOWN,
    COPY_KEY_NUMPAD_ENTER,
    COPY_KEY_NUMPAD_MUL,
];
