use crate::views::command_palette::types::{CommandCategory, SearchPrefix, ShortcutCategory};

pub const COPY_PALETTE_TITLE: &str = "全局命令面板";
pub const COPY_PALETTE_PLACEHOLDER: &str =
    "输入命令、轨道或预设关键字（前缀 > 命令 · @ 轨道 · # 预设）";
pub const COPY_PALETTE_EMPTY_TITLE: &str = "未找到匹配条目";
pub const COPY_PALETTE_EMPTY_HINT: &str = "请尝试缩短关键词、切换前缀筛选，或按 Esc 返回工作区";
pub const COPY_PALETTE_SECTION_RECENT: &str = "最近使用";
pub const COPY_PALETTE_SECTION_RECOMMENDED: &str = "推荐操作";
pub const COPY_PALETTE_SECTION_RESULTS: &str = "匹配结果";
pub const COPY_PALETTE_BADGE_MRU: &str = "最近";
pub const COPY_PALETTE_CLOSE: &str = "关闭";

pub const COPY_PREFIX_ALL: &str = "全部";
pub const COPY_PREFIX_COMMAND: &str = "命令 >";
pub const COPY_PREFIX_TRACK: &str = "轨道 @";
pub const COPY_PREFIX_PRESET: &str = "预设 #";

pub const COPY_CAT_COMMAND: &str = "命令";
pub const COPY_CAT_TRACK: &str = "轨道";
pub const COPY_CAT_PRESET: &str = "预设";
pub const COPY_CAT_SHORTCUT: &str = "速查";

pub const COPY_FOOTER_NAV: &str = "↑↓ 选择";
pub const COPY_FOOTER_PAGE: &str = "PageUp/Down 翻页";
pub const COPY_FOOTER_RUN: &str = "Enter 执行";
pub const COPY_FOOTER_CANCEL: &str = "Esc 关闭";

pub const COPY_CHEATSHEET_TITLE: &str = "快捷键速查";
pub const COPY_CHEATSHEET_SUBTITLE: &str = "按分类浏览全部编曲、混音、视图与工程快捷键";
pub const COPY_CHEATSHEET_FILTER_PLACEHOLDER: &str = "输入功能名称或键位筛选";
pub const COPY_CHEATSHEET_ALL_CATEGORIES: &str = "全部分类";
pub const COPY_CHEATSHEET_EMPTY: &str = "当前筛选条件下没有匹配的快捷键";
pub const COPY_CHEATSHEET_CLOSE: &str = "关闭速查";
pub const COPY_CHEATSHEET_FOOTER: &str = "提示：在文本输入焦点下，单键快捷键会自动暂停以避免误触";

pub const COPY_SC_CAT_TRANSPORT: &str = "走带与录音";
pub const COPY_SC_CAT_ARRANGEMENT: &str = "编曲与剪辑";
pub const COPY_SC_CAT_VIEW: &str = "视图与工作区";
pub const COPY_SC_CAT_PROJECT: &str = "工程与导出";

pub const COPY_STATUS_READY: &str = "命令面板已就绪";
pub const COPY_STATUS_OPENED: &str = "已打开全局命令面板";
pub const COPY_STATUS_CANCELLED: &str = "已取消并恢复原焦点";
pub const COPY_STATUS_CHEATSHEET_OPENED: &str = "已打开快捷键速查浮层";
pub const COPY_STATUS_CHEATSHEET_CLOSED: &str = "已关闭快捷键速查浮层";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";

pub const COPY_ACC_PALETTE_DIALOG: &str = "全局命令面板对话框";
pub const COPY_ACC_PALETTE_LIST: &str = "命令搜索结果列表";
pub const COPY_ACC_PALETTE_SEARCH: &str = "命令面板搜索输入栏";
pub const COPY_ACC_PALETTE_CLOSE: &str = "关闭全局命令面板";
pub const COPY_ACC_CHEATSHEET_DIALOG: &str = "快捷键速查对话框";
pub const COPY_ACC_CHEATSHEET_LIST: &str = "快捷键速查分类列表";
pub const COPY_ACC_CHEATSHEET_CLOSE: &str = "关闭快捷键速查浮层";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PALETTE_TITLE,
    COPY_PALETTE_PLACEHOLDER,
    COPY_PALETTE_EMPTY_TITLE,
    COPY_PALETTE_EMPTY_HINT,
    COPY_PALETTE_SECTION_RECENT,
    COPY_PALETTE_SECTION_RECOMMENDED,
    COPY_PALETTE_SECTION_RESULTS,
    COPY_PALETTE_BADGE_MRU,
    COPY_PALETTE_CLOSE,
    COPY_PREFIX_ALL,
    COPY_PREFIX_COMMAND,
    COPY_PREFIX_TRACK,
    COPY_PREFIX_PRESET,
    COPY_CAT_COMMAND,
    COPY_CAT_TRACK,
    COPY_CAT_PRESET,
    COPY_CAT_SHORTCUT,
    COPY_FOOTER_NAV,
    COPY_FOOTER_PAGE,
    COPY_FOOTER_RUN,
    COPY_FOOTER_CANCEL,
    COPY_CHEATSHEET_TITLE,
    COPY_CHEATSHEET_SUBTITLE,
    COPY_CHEATSHEET_FILTER_PLACEHOLDER,
    COPY_CHEATSHEET_ALL_CATEGORIES,
    COPY_CHEATSHEET_EMPTY,
    COPY_CHEATSHEET_CLOSE,
    COPY_CHEATSHEET_FOOTER,
    COPY_SC_CAT_TRANSPORT,
    COPY_SC_CAT_ARRANGEMENT,
    COPY_SC_CAT_VIEW,
    COPY_SC_CAT_PROJECT,
    COPY_STATUS_READY,
    COPY_STATUS_OPENED,
    COPY_STATUS_CANCELLED,
    COPY_STATUS_CHEATSHEET_OPENED,
    COPY_STATUS_CHEATSHEET_CLOSED,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_ACC_PALETTE_DIALOG,
    COPY_ACC_PALETTE_LIST,
    COPY_ACC_PALETTE_SEARCH,
    COPY_ACC_PALETTE_CLOSE,
    COPY_ACC_CHEATSHEET_DIALOG,
    COPY_ACC_CHEATSHEET_LIST,
    COPY_ACC_CHEATSHEET_CLOSE,
];

pub const fn category_label(category: CommandCategory) -> &'static str {
    match category {
        CommandCategory::Command => COPY_CAT_COMMAND,
        CommandCategory::Track => COPY_CAT_TRACK,
        CommandCategory::Preset => COPY_CAT_PRESET,
        CommandCategory::Shortcut => COPY_CAT_SHORTCUT,
    }
}

pub const fn prefix_label(prefix: SearchPrefix) -> &'static str {
    match prefix {
        SearchPrefix::All => COPY_PREFIX_ALL,
        SearchPrefix::CommandOnly => COPY_PREFIX_COMMAND,
        SearchPrefix::TrackOnly => COPY_PREFIX_TRACK,
        SearchPrefix::PresetOnly => COPY_PREFIX_PRESET,
    }
}

pub const fn shortcut_category_label(category: ShortcutCategory) -> &'static str {
    match category {
        ShortcutCategory::TransportAndRecord => COPY_SC_CAT_TRANSPORT,
        ShortcutCategory::ArrangementAndEdit => COPY_SC_CAT_ARRANGEMENT,
        ShortcutCategory::ViewAndWorkspace => COPY_SC_CAT_VIEW,
        ShortcutCategory::ProjectAndExport => COPY_SC_CAT_PROJECT,
    }
}

pub fn format_result_count(count: usize) -> String {
    format!("{count} 项")
}

pub fn format_executed_status(title: &str) -> String {
    format!("已执行：{title}")
}

pub fn format_cheatsheet_count(count: usize) -> String {
    format!("共 {count} 条")
}
