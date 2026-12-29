pub const COPY_GALLERY_TITLE: &str = "工作室主题与色板系统";
pub const COPY_GALLERY_SUBTITLE: &str =
    "三套专业混音棚视觉方案，支持单帧无闪烁热切换与本地偏好自动保存";

pub const COPY_COMPACT_SWITCHER_LABEL: &str = "工作室主题";
pub const COPY_COMPACT_CYCLE_BTN: &str = "切换下一套";

pub const COPY_THEME_MIDNIGHT_NAME: &str = "暗夜专业棚";
pub const COPY_THEME_MIDNIGHT_SHORT: &str = "暗夜棚";
pub const COPY_THEME_MIDNIGHT_TAGLINE: &str =
    "深邃炭黑低眩光表面与冷青焦点，适合长时间暗房编曲与母带混音";
pub const COPY_THEME_MIDNIGHT_ENV: &str = "暗房混音推荐";

pub const COPY_THEME_WARM_NAME: &str = "暖木模拟";
pub const COPY_THEME_WARM_SHORT: &str = "暖木棚";
pub const COPY_THEME_WARM_TAGLINE: &str = "深胡桃木机架质感与琥珀铜读数，还原经典模拟控台温润氛围";
pub const COPY_THEME_WARM_ENV: &str = "模拟控台风格";

pub const COPY_THEME_DAYLIGHT_NAME: &str = "浅色高对比日间";
pub const COPY_THEME_DAYLIGHT_SHORT: &str = "日间高对比";
pub const COPY_THEME_DAYLIGHT_TAGLINE: &str =
    "清爽冷白工作台配深墨字迹与锐利边界，强光环境下依然清晰易读";
pub const COPY_THEME_DAYLIGHT_ENV: &str = "强光日间推荐";

pub const COPY_BADGE_ACTIVE: &str = "当前生效";
pub const COPY_BADGE_AVAILABLE: &str = "可选方案";
pub const COPY_BADGE_CONTRAST_AA: &str = "标准高可读对比度";
pub const COPY_BADGE_CONTRAST_AAA: &str = "超高对比度增强";

pub const COPY_BTN_SELECTED: &str = "当前使用中";
pub const COPY_BTN_APPLY: &str = "切换至此主题";
pub const COPY_BTN_RESET_DEFAULT: &str = "恢复默认暗夜棚";

pub const COPY_SOURCE_CLI: &str = "启动参数指定";
pub const COPY_SOURCE_ENV: &str = "环境变量指定";
pub const COPY_SOURCE_PERSISTED: &str = "已读取本地偏好";
pub const COPY_SOURCE_DEFAULT: &str = "默认工作室方案";

pub const COPY_STATUS_READY: &str = "主题系统已就绪，切换即时生效且无界面闪烁";
pub const COPY_STATUS_SWITCHED_PREFIX: &str = "已无闪烁切换至";
pub const COPY_STATUS_RESET_DEFAULT: &str = "已恢复默认暗夜专业棚主题";
pub const COPY_STATUS_FALLBACK_CORRUPTED: &str = "检测到主题偏好文件损坏，已安全回退至暗夜专业棚";
pub const COPY_STATUS_FALLBACK_SCHEMA: &str =
    "检测到旧版或不兼容的主题偏好格式，已回退至暗夜专业棚";
pub const COPY_STATUS_SAVE_FAILED: &str = "主题已即时生效，但保存本地偏好文件失败";

pub const COPY_TRACK_COLOR_DRUMS: &str = "鼓组红";
pub const COPY_TRACK_COLOR_BASS: &str = "贝斯橙";
pub const COPY_TRACK_COLOR_KEYS: &str = "键盘琥珀";
pub const COPY_TRACK_COLOR_SYNTH: &str = "合成翠绿";
pub const COPY_TRACK_COLOR_GUITAR: &str = "吉他青蓝";
pub const COPY_TRACK_COLOR_VOCAL: &str = "人声天蓝";
pub const COPY_TRACK_COLOR_STRINGS: &str = "弦乐靛紫";
pub const COPY_TRACK_COLOR_FX: &str = "效果玫红";

pub const COPY_ACC_COMPACT_BAR: &str = "工作室主题紧凑切换条";
pub const COPY_ACC_GALLERY_ROOT: &str = "工作室主题色板预览面板";
pub const COPY_ACC_SWATCH_PREVIEW: &str = "工作室主题实时色卡与电平预览画布";
pub const COPY_ACC_CYCLE_BTN: &str = "循环切换下一套工作室主题";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_GALLERY_TITLE,
    COPY_GALLERY_SUBTITLE,
    COPY_COMPACT_SWITCHER_LABEL,
    COPY_COMPACT_CYCLE_BTN,
    COPY_THEME_MIDNIGHT_NAME,
    COPY_THEME_MIDNIGHT_SHORT,
    COPY_THEME_MIDNIGHT_TAGLINE,
    COPY_THEME_MIDNIGHT_ENV,
    COPY_THEME_WARM_NAME,
    COPY_THEME_WARM_SHORT,
    COPY_THEME_WARM_TAGLINE,
    COPY_THEME_WARM_ENV,
    COPY_THEME_DAYLIGHT_NAME,
    COPY_THEME_DAYLIGHT_SHORT,
    COPY_THEME_DAYLIGHT_TAGLINE,
    COPY_THEME_DAYLIGHT_ENV,
    COPY_BADGE_ACTIVE,
    COPY_BADGE_AVAILABLE,
    COPY_BADGE_CONTRAST_AA,
    COPY_BADGE_CONTRAST_AAA,
    COPY_BTN_SELECTED,
    COPY_BTN_APPLY,
    COPY_BTN_RESET_DEFAULT,
    COPY_SOURCE_CLI,
    COPY_SOURCE_ENV,
    COPY_SOURCE_PERSISTED,
    COPY_SOURCE_DEFAULT,
    COPY_STATUS_READY,
    COPY_STATUS_SWITCHED_PREFIX,
    COPY_STATUS_RESET_DEFAULT,
    COPY_STATUS_FALLBACK_CORRUPTED,
    COPY_STATUS_FALLBACK_SCHEMA,
    COPY_STATUS_SAVE_FAILED,
    COPY_TRACK_COLOR_DRUMS,
    COPY_TRACK_COLOR_BASS,
    COPY_TRACK_COLOR_KEYS,
    COPY_TRACK_COLOR_SYNTH,
    COPY_TRACK_COLOR_GUITAR,
    COPY_TRACK_COLOR_VOCAL,
    COPY_TRACK_COLOR_STRINGS,
    COPY_TRACK_COLOR_FX,
    COPY_ACC_COMPACT_BAR,
    COPY_ACC_GALLERY_ROOT,
    COPY_ACC_SWATCH_PREVIEW,
    COPY_ACC_CYCLE_BTN,
];

pub fn format_switched_status(theme_name: &str) -> String {
    let lead = COPY_STATUS_SWITCHED_PREFIX;
    format!("{lead}「{theme_name}」")
}

pub fn format_apply_theme_accessible_name(theme_name: &str) -> String {
    format!("切换工作室主题为{theme_name}")
}

pub fn format_transaction_badge(revision: u64) -> String {
    format!("热切换次数：{revision}")
}
