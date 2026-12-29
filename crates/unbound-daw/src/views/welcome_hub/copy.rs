use std::path::Path;

pub const COPY_BRAND_TITLE: &str = "无界音乐工作站";
pub const COPY_BRAND_SUBTITLE: &str = "专业纯原生音频创作工作台";
pub const COPY_BRAND_TAGLINE: &str = "三秒开启灵感：续接最近工程、套用风格模板或一键试听内置演示曲";

pub const COPY_NAV_QUICK_START: &str = "快速开始";
pub const COPY_NAV_RECENT_PROJECTS: &str = "最近工程";
pub const COPY_NAV_TEMPLATES: &str = "风格模板";
pub const COPY_NAV_DEMO_SONGS: &str = "内置演示曲";

pub const COPY_ACTION_NEW_BLANK: &str = "新建空白工程";
pub const COPY_ACTION_OPEN_LOCAL: &str = "打开本地工程";
pub const COPY_ACTION_DISMISS: &str = "直接进入工作区";
pub const COPY_STARTUP_TOGGLE_ON: &str = "下次启动显示欢迎页：已开启";
pub const COPY_STARTUP_TOGGLE_OFF: &str = "下次启动显示欢迎页：已关闭";

pub const COPY_SECTION_QUICK_TITLE: &str = "快速开始";
pub const COPY_SECTION_QUICK_SUBTITLE: &str = "集中呈现最近工程、精选编曲模板与即听演示曲";
pub const COPY_SECTION_RECENT_TITLE: &str = "最近工程";
pub const COPY_SECTION_RECENT_SUBTITLE: &str = "支持置顶常用工程、识别失效路径与一键续接上次进度";
pub const COPY_SECTION_TEMPLATES_TITLE: &str = "风格工程模板中心";
pub const COPY_SECTION_TEMPLATES_SUBTITLE: &str =
    "六套即开即用的专业轨道架构，建项后即可直接编曲与出声";
pub const COPY_SECTION_DEMOS_TITLE: &str = "内置演示曲直达区";
pub const COPY_SECTION_DEMOS_SUBTITLE: &str =
    "离线完整编曲示范工程，含多轨乐器配置与可立即回放的音符片段";

pub const COPY_RECENT_EMPTY_TITLE: &str = "还没有最近打开的工程";
pub const COPY_RECENT_EMPTY_DESC: &str =
    "你可以立即新建空白工程、挑选下方风格模板，或直接打开内置演示曲体验完整混音链路";
pub const COPY_RECENT_PINNED_BADGE: &str = "已置顶";
pub const COPY_RECENT_MISSING_BADGE: &str = "路径缺失";
pub const COPY_RECENT_BTN_OPEN: &str = "打开";
pub const COPY_RECENT_BTN_PIN: &str = "置顶";
pub const COPY_RECENT_BTN_UNPIN: &str = "取消置顶";
pub const COPY_RECENT_BTN_REMOVE: &str = "移除";
pub const COPY_RECENT_BTN_PRUNE_MISSING: &str = "清理失效条目";

pub const COPY_CATEGORY_ALL: &str = "全部风格";
pub const COPY_CATEGORY_ELECTRONIC: &str = "电子舞曲";
pub const COPY_CATEGORY_POP: &str = "流行编曲";
pub const COPY_CATEGORY_CHILL: &str = "舒缓节拍";
pub const COPY_CATEGORY_CINEMATIC: &str = "电影配乐";
pub const COPY_CATEGORY_MINIMAL: &str = "极简空白";

pub const COPY_FILTER_SEARCH_LABEL: &str = "快速筛选标签";
pub const COPY_FILTER_CLEAR_BTN: &str = "清除筛选";
pub const COPY_FILTER_EMPTY_TITLE: &str = "没有匹配当前条件的风格模板";
pub const COPY_FILTER_EMPTY_DESC: &str = "请切换风格分类或清除筛选关键词以查看全部六套模板";
pub const COPY_TEMPLATE_BTN_CREATE: &str = "以此模板新建";

pub const COPY_DEMO_BTN_OPEN: &str = "打开演示曲";
pub const COPY_DEMO_BTN_OPEN_AND_PLAY: &str = "打开并立即试听";
pub const COPY_DEMO_OFFLINE_BADGE: &str = "离线即开即听";

pub const COPY_QUICK_RECENT_HEADER: &str = "继续最近工程";
pub const COPY_QUICK_TEMPLATES_HEADER: &str = "热门风格模板";
pub const COPY_QUICK_DEMOS_HEADER: &str = "一键试听演示曲";

pub const COPY_THEME_DARK: &str = "深色工作台";
pub const COPY_THEME_LIGHT: &str = "浅色工作台";

pub const COPY_STATUS_READY: &str = "欢迎回来，请选择工程或模板开始创作";
pub const COPY_STATUS_TAB_SWITCHED: &str = "已切换欢迎页分区";
pub const COPY_STATUS_FILTER_UPDATED: &str = "已更新模板筛选条件";
pub const COPY_STATUS_BLANK_REQUESTED: &str = "正在创建空白工程";
pub const COPY_STATUS_TEMPLATE_REQUESTED: &str = "正在按选定风格模板构建工程";
pub const COPY_STATUS_RECENT_OPEN_REQUESTED: &str = "正在打开所选最近工程";
pub const COPY_STATUS_RECENT_MISSING: &str = "该工程文件已移动或删除，无法直接打开";
pub const COPY_STATUS_RECENT_PIN_TOGGLED: &str = "已更新最近工程置顶状态";
pub const COPY_STATUS_RECENT_REMOVED: &str = "已从最近工程列表移除该条目";
pub const COPY_STATUS_RECENT_PRUNED: &str = "已清理失效的最近工程条目";
pub const COPY_STATUS_OPEN_DIALOG_REQUESTED: &str = "正在打开系统工程文件选择器";
pub const COPY_STATUS_DEMO_OPEN_REQUESTED: &str = "正在载入内置演示曲工程";
pub const COPY_STATUS_DEMO_PLAY_REQUESTED: &str = "正在载入内置演示曲并准备立即试听";
pub const COPY_STATUS_STARTUP_PREF_ON: &str = "已设置为下次启动时显示欢迎页";
pub const COPY_STATUS_STARTUP_PREF_OFF: &str = "已设置为下次启动直接进入工作区";
pub const COPY_STATUS_DISMISSED: &str = "已关闭欢迎页并记住启动偏好";

pub const COPY_ACC_ROOT: &str = "无界音乐工作站启动欢迎页与工程模板中心";
pub const COPY_ACC_NAV_RAIL: &str = "欢迎页左侧导航栏";
pub const COPY_ACC_CONTENT: &str = "欢迎页主内容区域";
pub const COPY_ACC_HERO_BANNER: &str = "欢迎页品牌视觉横幅";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_BRAND_TITLE,
    COPY_BRAND_SUBTITLE,
    COPY_BRAND_TAGLINE,
    COPY_NAV_QUICK_START,
    COPY_NAV_RECENT_PROJECTS,
    COPY_NAV_TEMPLATES,
    COPY_NAV_DEMO_SONGS,
    COPY_ACTION_NEW_BLANK,
    COPY_ACTION_OPEN_LOCAL,
    COPY_ACTION_DISMISS,
    COPY_STARTUP_TOGGLE_ON,
    COPY_STARTUP_TOGGLE_OFF,
    COPY_SECTION_QUICK_TITLE,
    COPY_SECTION_QUICK_SUBTITLE,
    COPY_SECTION_RECENT_TITLE,
    COPY_SECTION_RECENT_SUBTITLE,
    COPY_SECTION_TEMPLATES_TITLE,
    COPY_SECTION_TEMPLATES_SUBTITLE,
    COPY_SECTION_DEMOS_TITLE,
    COPY_SECTION_DEMOS_SUBTITLE,
    COPY_RECENT_EMPTY_TITLE,
    COPY_RECENT_EMPTY_DESC,
    COPY_RECENT_PINNED_BADGE,
    COPY_RECENT_MISSING_BADGE,
    COPY_RECENT_BTN_OPEN,
    COPY_RECENT_BTN_PIN,
    COPY_RECENT_BTN_UNPIN,
    COPY_RECENT_BTN_REMOVE,
    COPY_RECENT_BTN_PRUNE_MISSING,
    COPY_CATEGORY_ALL,
    COPY_CATEGORY_ELECTRONIC,
    COPY_CATEGORY_POP,
    COPY_CATEGORY_CHILL,
    COPY_CATEGORY_CINEMATIC,
    COPY_CATEGORY_MINIMAL,
    COPY_FILTER_SEARCH_LABEL,
    COPY_FILTER_CLEAR_BTN,
    COPY_FILTER_EMPTY_TITLE,
    COPY_FILTER_EMPTY_DESC,
    COPY_TEMPLATE_BTN_CREATE,
    COPY_DEMO_BTN_OPEN,
    COPY_DEMO_BTN_OPEN_AND_PLAY,
    COPY_DEMO_OFFLINE_BADGE,
    COPY_QUICK_RECENT_HEADER,
    COPY_QUICK_TEMPLATES_HEADER,
    COPY_QUICK_DEMOS_HEADER,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_STATUS_TAB_SWITCHED,
    COPY_STATUS_FILTER_UPDATED,
    COPY_STATUS_BLANK_REQUESTED,
    COPY_STATUS_TEMPLATE_REQUESTED,
    COPY_STATUS_RECENT_OPEN_REQUESTED,
    COPY_STATUS_RECENT_MISSING,
    COPY_STATUS_RECENT_PIN_TOGGLED,
    COPY_STATUS_RECENT_REMOVED,
    COPY_STATUS_RECENT_PRUNED,
    COPY_STATUS_OPEN_DIALOG_REQUESTED,
    COPY_STATUS_DEMO_OPEN_REQUESTED,
    COPY_STATUS_DEMO_PLAY_REQUESTED,
    COPY_STATUS_STARTUP_PREF_ON,
    COPY_STATUS_STARTUP_PREF_OFF,
    COPY_STATUS_DISMISSED,
    COPY_ACC_ROOT,
    COPY_ACC_NAV_RAIL,
    COPY_ACC_CONTENT,
    COPY_ACC_HERO_BANNER,
];

pub fn format_bpm_and_signature(bpm_milli: u32, numerator: u8, denominator: u8) -> String {
    let whole = bpm_milli / 1000;
    let frac = (bpm_milli % 1000) / 100;
    if frac == 0 {
        format!("{whole} BPM · {numerator}/{denominator} 拍")
    } else {
        format!("{whole}.{frac} BPM · {numerator}/{denominator} 拍")
    }
}

pub fn format_track_count(count: usize) -> String {
    format!("{count} 条轨道")
}

pub fn format_bar_count(bars: u64) -> String {
    format!("{bars} 小节循环")
}

pub fn format_nav_with_count(label: &str, count: usize) -> String {
    format!("{label}（{count}）")
}

pub fn format_relative_timestamp(last_opened_unix_secs: u64, now_unix_secs: u64) -> String {
    let diff = now_unix_secs.saturating_sub(last_opened_unix_secs);
    if diff < 60 {
        "刚刚打开".to_string()
    } else if diff < 3600 {
        format!("{} 分钟前", diff / 60)
    } else if diff < 86_400 {
        format!("{} 小时前", diff / 3600)
    } else {
        format!("{} 天前", diff / 86_400)
    }
}

pub fn abbreviate_project_path(path: &Path, max_chars: usize) -> String {
    let raw = path.to_string_lossy();
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= max_chars || max_chars < 12 {
        return raw.into_owned();
    }

    let file_name = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file_chars: Vec<char> = file_name.chars().collect();

    if !file_chars.is_empty() && file_chars.len() + 5 < max_chars {
        let head_budget = max_chars.saturating_sub(file_chars.len() + 4).max(3);
        let head: String = chars.iter().take(head_budget).collect();
        let trimmed_head = head.trim_end_matches(['/', '\\']);
        let sep = if raw.contains('\\') && !raw.contains('/') {
            '\\'
        } else {
            '/'
        };
        return format!("{trimmed_head}{sep}...{sep}{file_name}");
    }

    let tail_len = (max_chars.saturating_sub(3)) / 2;
    let head_len = max_chars.saturating_sub(3 + tail_len);
    let head: String = chars.iter().take(head_len).collect();
    let tail: String = chars
        .iter()
        .skip(chars.len().saturating_sub(tail_len))
        .collect();
    format!("{head}...{tail}")
}
