pub const COPY_PANEL_TITLE: &str = "工作室外观主题";
pub const COPY_PANEL_SUBTITLE: &str = "切换三套专业录音棚配色方案，实时同步界面层次、电平表与时间轴可读性";
pub const COPY_STRIP_LABEL: &str = "主题";
pub const COPY_BADGE_ACTIVE: &str = "当前生效";
pub const COPY_BTN_SELECT_THEME: &str = "切换至此主题";
pub const COPY_BTN_ACTIVE_THEME: &str = "正在使用";
pub const COPY_BTN_CYCLE_NEXT: &str = "切换下一套主题";
pub const COPY_BTN_RESET_DEFAULT: &str = "恢复默认暗夜棚";

pub const COPY_THEME_MIDNIGHT_NAME: &str = "暗夜专业棚";
pub const COPY_THEME_MIDNIGHT_SHORT: &str = "暗夜棚";
pub const COPY_THEME_MIDNIGHT_DESC: &str = "深炭灰控台基底搭配冷蓝聚焦指示，适合长时间夜间混音与母带微调";

pub const COPY_THEME_WARM_NAME: &str = "暖木模拟";
pub const COPY_THEME_WARM_SHORT: &str = "暖木模拟";
pub const COPY_THEME_WARM_DESC: &str = "深胡桃木与琥珀暖光仪表风格，还原经典模拟硬件调音台观感";

pub const COPY_THEME_DAYLIGHT_NAME: &str = "浅色高对比日间";
pub const COPY_THEME_DAYLIGHT_SHORT: &str = "日间高对比";
pub const COPY_THEME_DAYLIGHT_DESC: &str = "高对比度明亮工作台配色，强光环境下依然保持清晰读数与边缘层次";

pub const COPY_SWATCH_SURFACE: &str = "四级界面层";
pub const COPY_SWATCH_METER: &str = "三段电平灯";
pub const COPY_SWATCH_TRACKS: &str = "八色音轨分类";
pub const COPY_CONTRAST_PASS: &str = "对比度达标";
pub const COPY_CONTRAST_HIGH_PASS: &str = "高对比度达标";

pub const COPY_STATUS_READY: &str = "工作室主题系统已就绪";
pub const COPY_STATUS_UNCHANGED: &str = "当前已处于所选工作室主题";
pub const COPY_STATUS_PERSIST_OK: &str = "主题偏好已安全保存";
pub const COPY_STATUS_PERSIST_FALLBACK: &str = "检测到异常主题配置，已安全回退至暗夜专业棚";

pub const COPY_ACC_COMPACT_STRIP: &str = "顶栏工作室主题快捷切换条";
pub const COPY_ACC_PREVIEW_PANEL: &str = "工作室主题三卡色板预览面板";
pub const COPY_ACC_SWATCH_CANVAS: &str = "主题色板与电平表实时预览画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_STRIP_LABEL,
    COPY_BADGE_ACTIVE,
    COPY_BTN_SELECT_THEME,
    COPY_BTN_ACTIVE_THEME,
    COPY_BTN_CYCLE_NEXT,
    COPY_BTN_RESET_DEFAULT,
    COPY_THEME_MIDNIGHT_NAME,
    COPY_THEME_MIDNIGHT_SHORT,
    COPY_THEME_MIDNIGHT_DESC,
    COPY_THEME_WARM_NAME,
    COPY_THEME_WARM_SHORT,
    COPY_THEME_WARM_DESC,
    COPY_THEME_DAYLIGHT_NAME,
    COPY_THEME_DAYLIGHT_SHORT,
    COPY_THEME_DAYLIGHT_DESC,
    COPY_SWATCH_SURFACE,
    COPY_SWATCH_METER,
    COPY_SWATCH_TRACKS,
    COPY_CONTRAST_PASS,
    COPY_CONTRAST_HIGH_PASS,
    COPY_STATUS_READY,
    COPY_STATUS_UNCHANGED,
    COPY_STATUS_PERSIST_OK,
    COPY_STATUS_PERSIST_FALLBACK,
    COPY_ACC_COMPACT_STRIP,
    COPY_ACC_PREVIEW_PANEL,
    COPY_ACC_SWATCH_CANVAS,
];

pub fn format_theme_switched_status(theme_name: &str) -> String {
    format!("已无缝切换至「{theme_name}」主题")
}

pub fn format_theme_card_accessible_name(theme_name: &str, selected: bool) -> String {
    if selected {
        format!("工作室主题「{theme_name}」，当前已启用")
    } else {
        format!("切换工作室主题至「{theme_name}」")
    }
}

pub fn format_theme_strip_button_accessible_name(theme_name: &str, selected: bool) -> String {
    if selected {
        format!("当前主题：{theme_name}")
    } else {
        format!("切换至{theme_name}")
    }
}

pub fn format_contrast_badge(min_body_ratio: f64, high_contrast: bool) -> String {
    let prefix = if high_contrast {
        COPY_CONTRAST_HIGH_PASS
    } else {
        COPY_CONTRAST_PASS
    };
    format!("{prefix} {min_body_ratio:.1}:1")
}
