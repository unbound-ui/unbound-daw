use crate::views::loudness_compliance_hud_ui::state::{
    ComplianceFilter, ComplianceVerdict, HudDensityMode, StreamingPlatformTarget,
};

pub const COPY_ACC_ROOT: &str = "响度合规监测浮层根容器";
pub const COPY_ACC_CANVAS: &str = "响度合规监测浮层画布";

pub const COPY_VIEW_TITLE: &str = "响度合规监测";
pub const COPY_VIEW_SUBTITLE: &str = "流媒体与广播母带预检、归一化增益与峰值告警实时监测";

pub const COPY_SECTION_METRICS: &str = "核心响度与母带体检";
pub const COPY_SECTION_PLATFORMS: &str = "八大发行平台合规矩阵";
pub const COPY_SECTION_DIAGNOSTICS: &str = "异常检测与头尾静音";
pub const COPY_SECTION_NORMALIZATION: &str = "目标平台归一化增益对比";

pub const COPY_METRIC_INTEGRATED: &str = "综合响度";
pub const COPY_METRIC_SHORT_TERM: &str = "短时最大响度";
pub const COPY_METRIC_MOMENTARY: &str = "瞬时最大响度";
pub const COPY_METRIC_TRUE_PEAK: &str = "真峰值上限";
pub const COPY_METRIC_LRA: &str = "响度动态范围";
pub const COPY_METRIC_DC_OFFSET: &str = "直流偏移峰值";
pub const COPY_METRIC_CLIPPED: &str = "削波采样数";
pub const COPY_METRIC_ISP: &str = "采样间峰值事件";
pub const COPY_METRIC_HEAD_SILENCE: &str = "片头静音时长";
pub const COPY_METRIC_TAIL_SILENCE: &str = "片尾静音时长";
pub const COPY_METRIC_SANITIZED: &str = "异常浮点清理";

pub const COPY_BTN_DENSITY_COMPACT: &str = "紧凑模式";
pub const COPY_BTN_DENSITY_EXPANDED: &str = "展开模式";
pub const COPY_BTN_RESET: &str = "重置预检";

pub const COPY_FILTER_ALL: &str = "全部平台";
pub const COPY_FILTER_PASSED: &str = "仅看合规";
pub const COPY_FILTER_WARNING: &str = "仅看预警";
pub const COPY_FILTER_FAILED: &str = "仅看不合规";

pub const COPY_VERDICT_PASSED: &str = "合规";
pub const COPY_VERDICT_WARNING: &str = "预警";
pub const COPY_VERDICT_FAILED: &str = "不合规";

pub const COPY_COL_PLATFORM: &str = "目标平台";
pub const COPY_COL_TARGET: &str = "目标响度";
pub const COPY_COL_GAIN: &str = "归一化增益";
pub const COPY_COL_PROJECTED: &str = "预估真峰值";
pub const COPY_COL_STATUS: &str = "判定";

pub const COPY_BADGE_PENALTY: &str = "动态惩罚";
pub const COPY_BADGE_NO_PENALTY: &str = "无惩罚";
pub const COPY_BADGE_EMPTY_FILTER: &str = "当前筛选条件下无匹配平台";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_SECTION_METRICS,
    COPY_SECTION_PLATFORMS,
    COPY_SECTION_DIAGNOSTICS,
    COPY_SECTION_NORMALIZATION,
    COPY_METRIC_INTEGRATED,
    COPY_METRIC_SHORT_TERM,
    COPY_METRIC_MOMENTARY,
    COPY_METRIC_TRUE_PEAK,
    COPY_METRIC_LRA,
    COPY_METRIC_DC_OFFSET,
    COPY_METRIC_CLIPPED,
    COPY_METRIC_ISP,
    COPY_METRIC_HEAD_SILENCE,
    COPY_METRIC_TAIL_SILENCE,
    COPY_METRIC_SANITIZED,
    COPY_BTN_DENSITY_COMPACT,
    COPY_BTN_DENSITY_EXPANDED,
    COPY_BTN_RESET,
    COPY_FILTER_ALL,
    COPY_FILTER_PASSED,
    COPY_FILTER_WARNING,
    COPY_FILTER_FAILED,
    COPY_VERDICT_PASSED,
    COPY_VERDICT_WARNING,
    COPY_VERDICT_FAILED,
    COPY_COL_PLATFORM,
    COPY_COL_TARGET,
    COPY_COL_GAIN,
    COPY_COL_PROJECTED,
    COPY_COL_STATUS,
    COPY_BADGE_PENALTY,
    COPY_BADGE_NO_PENALTY,
    COPY_BADGE_EMPTY_FILTER,
];

#[must_use]
pub const fn platform_label(target: StreamingPlatformTarget) -> &'static str {
    match target {
        StreamingPlatformTarget::SpotifyStandard => "声田标准档",
        StreamingPlatformTarget::SpotifyLoud => "声田高响度档",
        StreamingPlatformTarget::AppleMusicSoundCheck => "苹果音乐响度校准",
        StreamingPlatformTarget::YouTubeMusic => "油管音乐平台",
        StreamingPlatformTarget::TidalHifi => "泰德无损音乐",
        StreamingPlatformTarget::AmazonMusic => "亚马逊音乐",
        StreamingPlatformTarget::EbuR128Broadcast => "欧洲广播响度规范",
        StreamingPlatformTarget::AtscA85Broadcast => "北美广播响度规范",
    }
}

#[must_use]
pub const fn filter_label(filter: ComplianceFilter) -> &'static str {
    match filter {
        ComplianceFilter::All => COPY_FILTER_ALL,
        ComplianceFilter::Passed => COPY_FILTER_PASSED,
        ComplianceFilter::Warning => COPY_FILTER_WARNING,
        ComplianceFilter::Failed => COPY_FILTER_FAILED,
    }
}

#[must_use]
pub const fn verdict_label(verdict: ComplianceVerdict) -> &'static str {
    match verdict {
        ComplianceVerdict::Passed => COPY_VERDICT_PASSED,
        ComplianceVerdict::Warning => COPY_VERDICT_WARNING,
        ComplianceVerdict::Failed => COPY_VERDICT_FAILED,
    }
}

#[must_use]
pub const fn density_label(mode: HudDensityMode) -> &'static str {
    match mode {
        HudDensityMode::Compact => COPY_BTN_DENSITY_COMPACT,
        HudDensityMode::Expanded => COPY_BTN_DENSITY_EXPANDED,
    }
}

#[must_use]
pub fn format_lufs(value: f32) -> String {
    if value.is_finite() {
        format!("{value:+.1} 响度单位")
    } else {
        String::from("无效数值")
    }
}

#[must_use]
pub fn format_dbtp(value: f32) -> String {
    if value.is_finite() {
        format!("{value:+.2} 分贝真峰值")
    } else {
        String::from("无效数值")
    }
}

#[must_use]
pub fn format_db_delta(value: f32) -> String {
    if value.is_finite() {
        format!("{value:+.1} 分贝")
    } else {
        String::from("无效数值")
    }
}

#[must_use]
pub fn format_lra(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.1} 动态单位")
    } else {
        String::from("无效数值")
    }
}

#[must_use]
pub fn format_silence_ms(ms: u32) -> String {
    format!("{ms} 毫秒")
}

#[must_use]
pub fn format_count_label(count: u32) -> String {
    format!("{count} 次")
}

#[must_use]
pub fn format_dc_offset(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.5}")
    } else {
        String::from("无效数值")
    }
}

#[must_use]
pub fn format_summary_badge(passed: usize, warning: usize, failed: usize) -> String {
    format!("合规 {passed} · 预警 {warning} · 不合规 {failed}")
}
