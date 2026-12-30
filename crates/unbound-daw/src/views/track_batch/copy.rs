pub const COPY_PANEL_TITLE: &str = "多轨批量编排中心";
pub const COPY_PANEL_SUBTITLE: &str = "批量规范命名、规则配色、声像展开、可见性筛选与通道条模板";
pub const COPY_ACC_PANEL_ROOT: &str = "多轨批量编排管理中心主面板";
pub const COPY_ACC_GRADIENT_CANVAS: &str = "十六色调色板与渐变预览色带";
pub const COPY_ACC_PAN_CANVAS: &str = "多轨声像扇形对称分布预览图";

pub const COPY_TAB_RENAME: &str = "批量重命名";
pub const COPY_TAB_COLOR_MIX: &str = "配色与混音";
pub const COPY_TAB_VISIBILITY: &str = "可见性筛选";
pub const COPY_TAB_PRESETS: &str = "通道条模板";

pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_SELECT_ALL: &str = "全选轨道";
pub const COPY_BTN_CLEAR_SELECTION: &str = "清空选择";

pub const COPY_SECTION_RENAME_RULES: &str = "命名规则";
pub const COPY_SECTION_RENAME_PREVIEW: &str = "变更前后预览";
pub const COPY_BTN_SEQ_OFF: &str = "无序号";
pub const COPY_BTN_SEQ_ZERO_PAD: &str = "两位序号";
pub const COPY_BTN_SEQ_PLAIN: &str = "自然序号";
pub const COPY_BTN_SEQ_ALPHA: &str = "字母序号";
pub const COPY_BTN_BY_CATEGORY_ON: &str = "按乐器类别命名：开";
pub const COPY_BTN_BY_CATEGORY_OFF: &str = "按乐器类别命名：关";
pub const COPY_BTN_APPLY_RENAME: &str = "应用批量重命名";
pub const COPY_RENAME_NO_CHANGE: &str = "保持不变";
pub const COPY_RENAME_CONFLICT_EMPTY: &str = "名称不能为空";
pub const COPY_RENAME_CONFLICT_DUP: &str = "存在重名冲突";
pub const COPY_RENAME_CONFLICT_LEN: &str = "超出长度上限";

pub const COPY_SECTION_COLOR_ENGINE: &str = "规则与渐变配色";
pub const COPY_BTN_COLOR_BY_CATEGORY: &str = "按类别一键配色";
pub const COPY_BTN_COLOR_GRADIENT: &str = "应用同色系渐变";
pub const COPY_BTN_COLOR_FOLDER: &str = "子轨继承文件夹色阶";
pub const COPY_BTN_GRADIENT_START_NEXT: &str = "切换起始色";
pub const COPY_BTN_GRADIENT_END_NEXT: &str = "切换结束色";

pub const COPY_SECTION_MIX_BATCH: &str = "批量增益与声像展开";
pub const COPY_BTN_GAIN_DOWN: &str = "增益 -1.0 分贝";
pub const COPY_BTN_GAIN_UP: &str = "增益 +1.0 分贝";
pub const COPY_BTN_PAN_NARROW: &str = "扇形收窄";
pub const COPY_BTN_PAN_WIDE: &str = "扇形加宽";
pub const COPY_BTN_PAN_ALTERNATE_ON: &str = "左右交替：开";
pub const COPY_BTN_PAN_ALTERNATE_OFF: &str = "左右交替：关";
pub const COPY_BTN_APPLY_PAN_SPREAD: &str = "应用声像扇形展开";

pub const COPY_SECTION_VISIBILITY_FLAGS: &str = "快速隐藏条件";
pub const COPY_SECTION_VISIBILITY_CATEGORIES: &str = "按乐器类别筛选";
pub const COPY_SECTION_VISIBILITY_RESULT: &str = "筛选结果总览";
pub const COPY_BTN_HIDE_EMPTY_ON: &str = "隐藏空轨：开";
pub const COPY_BTN_HIDE_EMPTY_OFF: &str = "隐藏空轨：关";
pub const COPY_BTN_HIDE_MUTED_ON: &str = "隐藏静音轨：开";
pub const COPY_BTN_HIDE_MUTED_OFF: &str = "隐藏静音轨：关";
pub const COPY_BTN_HIDE_FROZEN_ON: &str = "隐藏冻结轨：开";
pub const COPY_BTN_HIDE_FROZEN_OFF: &str = "隐藏冻结轨：关";
pub const COPY_BTN_RESET_FILTER: &str = "重置全部筛选";
pub const COPY_BTN_APPLY_VISIBILITY: &str = "应用轨道可见性";

pub const COPY_SECTION_PRESET_ACTIONS: &str = "通道条模板管理";
pub const COPY_SECTION_PRESET_LIST: &str = "本地通道条模板库";
pub const COPY_BTN_SAVE_PRESET: &str = "保存首轨为通道条模板";
pub const COPY_BTN_LOAD_PRESET: &str = "加载到选中轨道";
pub const COPY_PRESET_EMPTY_HINT: &str = "暂无匹配模板，可将常用轨道保存为通道条模板以便跨工程复用";

pub const COPY_STATUS_READY: &str = "已就绪，请选择轨道并执行批量编排操作";
pub const COPY_STATUS_SELECTION_UPDATED: &str = "已更新当前选中轨道范围";
pub const COPY_STATUS_FILTER_RESET: &str = "已重置全部可见性筛选条件";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_GRADIENT_CANVAS,
    COPY_ACC_PAN_CANVAS,
    COPY_TAB_RENAME,
    COPY_TAB_COLOR_MIX,
    COPY_TAB_VISIBILITY,
    COPY_TAB_PRESETS,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_BTN_SELECT_ALL,
    COPY_BTN_CLEAR_SELECTION,
    COPY_SECTION_RENAME_RULES,
    COPY_SECTION_RENAME_PREVIEW,
    COPY_BTN_SEQ_OFF,
    COPY_BTN_SEQ_ZERO_PAD,
    COPY_BTN_SEQ_PLAIN,
    COPY_BTN_SEQ_ALPHA,
    COPY_BTN_BY_CATEGORY_ON,
    COPY_BTN_BY_CATEGORY_OFF,
    COPY_BTN_APPLY_RENAME,
    COPY_RENAME_NO_CHANGE,
    COPY_RENAME_CONFLICT_EMPTY,
    COPY_RENAME_CONFLICT_DUP,
    COPY_RENAME_CONFLICT_LEN,
    COPY_SECTION_COLOR_ENGINE,
    COPY_BTN_COLOR_BY_CATEGORY,
    COPY_BTN_COLOR_GRADIENT,
    COPY_BTN_COLOR_FOLDER,
    COPY_BTN_GRADIENT_START_NEXT,
    COPY_BTN_GRADIENT_END_NEXT,
    COPY_SECTION_MIX_BATCH,
    COPY_BTN_GAIN_DOWN,
    COPY_BTN_GAIN_UP,
    COPY_BTN_PAN_NARROW,
    COPY_BTN_PAN_WIDE,
    COPY_BTN_PAN_ALTERNATE_ON,
    COPY_BTN_PAN_ALTERNATE_OFF,
    COPY_BTN_APPLY_PAN_SPREAD,
    COPY_SECTION_VISIBILITY_FLAGS,
    COPY_SECTION_VISIBILITY_CATEGORIES,
    COPY_SECTION_VISIBILITY_RESULT,
    COPY_BTN_HIDE_EMPTY_ON,
    COPY_BTN_HIDE_EMPTY_OFF,
    COPY_BTN_HIDE_MUTED_ON,
    COPY_BTN_HIDE_MUTED_OFF,
    COPY_BTN_HIDE_FROZEN_ON,
    COPY_BTN_HIDE_FROZEN_OFF,
    COPY_BTN_RESET_FILTER,
    COPY_BTN_APPLY_VISIBILITY,
    COPY_SECTION_PRESET_ACTIONS,
    COPY_SECTION_PRESET_LIST,
    COPY_BTN_SAVE_PRESET,
    COPY_BTN_LOAD_PRESET,
    COPY_PRESET_EMPTY_HINT,
    COPY_STATUS_READY,
    COPY_STATUS_SELECTION_UPDATED,
    COPY_STATUS_FILTER_RESET,
];

pub fn format_selected_badge(selected: usize, total: usize) -> String {
    format!("已选 {selected} / {total} 轨")
}

pub fn format_gradient_caption(start_name: &str, end_name: &str) -> String {
    format!("渐变色带：{start_name} → {end_name}")
}

pub fn format_pan_width_caption(width_percent: f64) -> String {
    format!("扇形展开宽度：{width_percent:.0}%")
}

pub fn format_visibility_summary(visible: usize, hidden: usize, total: usize) -> String {
    format!("显示 {visible} 轨 · 隐藏 {hidden} 轨 · 总计 {total} 轨")
}

pub fn format_preset_meta(category_label: &str, node_count: usize, send_count: usize) -> String {
    format!("{category_label} · {node_count} 个效果节点 · {send_count} 路发送")
}

pub fn format_rename_preview_row(original: &str, candidate: &str, changed: bool) -> String {
    if changed {
        format!("{original} → {candidate}")
    } else {
        format!("{original}（{COPY_RENAME_NO_CHANGE}）")
    }
}

pub fn format_applied_status(label: &str) -> String {
    format!("已完成：{label}")
}

pub fn format_undone_status(label: &str) -> String {
    format!("已撤销：{label}")
}

pub fn format_redone_status(label: &str) -> String {
    format!("已重做：{label}")
}
