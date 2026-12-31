use unbound_daw_core::mastering_album::{
    CompliancePlatformKind, ComplianceVerdict, CrossfadeCurveKind, DeliveryMedium, MsfTimecode,
};

use crate::views::i18n::formatters::{format_db, format_ms};
use crate::views::mastering_delivery_ui::state::{DeliveryFormat, DeliveryJobStatus};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "母带交付与专辑编排工作台";
pub const COPY_ACC_CANVAS: &str = "母带交付与专辑编排画布";
pub const COPY_TITLE: &str = "母带交付工作台";
pub const COPY_SUBTITLE: &str = "专辑曲序编排与多格式批量交付队列";

pub const COPY_TAB_TRACKLIST: &str = "专辑曲序";
pub const COPY_TAB_QUEUE: &str = "交付队列";
pub const COPY_TAB_COMPLIANCE: &str = "平台合规";

pub const COPY_SECTION_TRACKLIST: &str = "专辑曲序与光盘编码";
pub const COPY_SECTION_QUEUE: &str = "批量交付队列";
pub const COPY_SECTION_CAPACITY: &str = "红皮书光盘容量";
pub const COPY_SECTION_METADATA: &str = "发行元数据";

pub const COPY_KPI_TRACKS: &str = "曲目总数";
pub const COPY_KPI_DURATION: &str = "专辑总时长";
pub const COPY_KPI_CODES: &str = "编码校验";
pub const COPY_KPI_QUEUE: &str = "队列进度";

pub const COPY_COL_NO: &str = "序号";
pub const COPY_COL_TITLE: &str = "曲目名称";
pub const COPY_COL_PREGAP: &str = "前静音";
pub const COPY_COL_XFADE: &str = "交叉淡化";
pub const COPY_COL_ISRC: &str = "录音编码";
pub const COPY_COL_DURATION: &str = "时长";
pub const COPY_COL_FORMAT: &str = "输出格式";
pub const COPY_COL_STATUS: &str = "任务状态";
pub const COPY_COL_PROGRESS: &str = "渲染进度";

pub const COPY_LABEL_RED_BOOK: &str = "红皮书光盘";
pub const COPY_LABEL_DIGITAL: &str = "数字专辑";
pub const COPY_LABEL_BARCODE: &str = "目录条码";
pub const COPY_LABEL_CODES_OK: &str = "全部通过";
pub const COPY_LABEL_CODES_WARN: &str = "存在异常";
pub const COPY_LABEL_MISSING: &str = "未填写";
pub const COPY_LABEL_OVER_LIMIT: &str = "超出上限";
pub const COPY_LABEL_WITHIN_LIMIT: &str = "容量合规";
pub const COPY_LABEL_NO_TRACKS: &str = "尚未添加专辑曲目";
pub const COPY_LABEL_NO_JOBS: &str = "交付队列为空";
pub const COPY_LABEL_CHECKSUM: &str = "状态校验值";
pub const COPY_LABEL_PRIMITIVES: &str = "图元预算";
pub const COPY_LABEL_STATUS_READY: &str = "就绪，等待提交交付任务";
pub const COPY_LABEL_STATUS_MOVED: &str = "已更新曲序并重算光盘时间码";
pub const COPY_LABEL_STATUS_MEDIUM: &str = "已切换交付介质并重新校验容量";
pub const COPY_LABEL_STATUS_ENQUEUED: &str = "已将交付任务加入批量队列";
pub const COPY_LABEL_STATUS_RETRIED: &str = "已重新排队失败的交付任务";
pub const COPY_LABEL_STATUS_CANCELLED: &str = "已取消指定的交付任务";
pub const COPY_LABEL_STATUS_COMPLETED: &str = "交付任务已完成校验";
pub const COPY_LABEL_STATUS_PREGAP: &str = "已调整曲目前静音间隔";
pub const COPY_LABEL_STATUS_XFADE: &str = "已切换交叉淡化曲线";
pub const COPY_LABEL_STATUS_THEME: &str = "已切换工作台配色主题";

pub const COPY_ERR_EMPTY_ALBUM: &str = "专辑至少需要一首曲目";
pub const COPY_ERR_MOVE_BOUND: &str = "当前曲目已位于边界位置";
pub const COPY_ERR_JOB_NOT_FOUND: &str = "未找到指定的交付任务";
pub const COPY_ERR_JOB_STATE: &str = "当前任务状态不支持此操作";
pub const COPY_ERR_CODE_INVALID: &str = "发行编码格式未通过校验";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_TITLE,
    COPY_SUBTITLE,
    COPY_TAB_TRACKLIST,
    COPY_TAB_QUEUE,
    COPY_TAB_COMPLIANCE,
    COPY_SECTION_TRACKLIST,
    COPY_SECTION_QUEUE,
    COPY_SECTION_CAPACITY,
    COPY_SECTION_METADATA,
    COPY_KPI_TRACKS,
    COPY_KPI_DURATION,
    COPY_KPI_CODES,
    COPY_KPI_QUEUE,
    COPY_COL_NO,
    COPY_COL_TITLE,
    COPY_COL_PREGAP,
    COPY_COL_XFADE,
    COPY_COL_ISRC,
    COPY_COL_DURATION,
    COPY_COL_FORMAT,
    COPY_COL_STATUS,
    COPY_COL_PROGRESS,
    COPY_LABEL_RED_BOOK,
    COPY_LABEL_DIGITAL,
    COPY_LABEL_BARCODE,
    COPY_LABEL_CODES_OK,
    COPY_LABEL_CODES_WARN,
    COPY_LABEL_MISSING,
    COPY_LABEL_OVER_LIMIT,
    COPY_LABEL_WITHIN_LIMIT,
    COPY_LABEL_NO_TRACKS,
    COPY_LABEL_NO_JOBS,
    COPY_LABEL_CHECKSUM,
    COPY_LABEL_PRIMITIVES,
    COPY_LABEL_STATUS_READY,
    COPY_LABEL_STATUS_MOVED,
    COPY_LABEL_STATUS_MEDIUM,
    COPY_LABEL_STATUS_ENQUEUED,
    COPY_LABEL_STATUS_RETRIED,
    COPY_LABEL_STATUS_CANCELLED,
    COPY_LABEL_STATUS_COMPLETED,
    COPY_LABEL_STATUS_PREGAP,
    COPY_LABEL_STATUS_XFADE,
    COPY_LABEL_STATUS_THEME,
    COPY_ERR_EMPTY_ALBUM,
    COPY_ERR_MOVE_BOUND,
    COPY_ERR_JOB_NOT_FOUND,
    COPY_ERR_JOB_STATE,
    COPY_ERR_CODE_INVALID,
];

#[must_use]
pub const fn medium_label_zh(medium: DeliveryMedium) -> &'static str {
    match medium {
        DeliveryMedium::RedBookCd => COPY_LABEL_RED_BOOK,
        DeliveryMedium::DigitalAlbum => COPY_LABEL_DIGITAL,
    }
}

#[must_use]
pub const fn crossfade_label_zh(curve: CrossfadeCurveKind) -> &'static str {
    match curve {
        CrossfadeCurveKind::EqualPowerCosine => "等功率余弦",
        CrossfadeCurveKind::Linear => "线性淡化",
        CrossfadeCurveKind::SCurve => "平滑曲线",
        CrossfadeCurveKind::Logarithmic => "对数淡化",
    }
}

#[must_use]
pub const fn format_label_zh(fmt: DeliveryFormat) -> &'static str {
    match fmt {
        DeliveryFormat::Wav24 => "无损音频二十四位",
        DeliveryFormat::Flac => "无损压缩音频",
        DeliveryFormat::Mp3 => "通用压缩音频",
        DeliveryFormat::Aac => "高效率流媒体音频",
        DeliveryFormat::Opus => "低延迟网络音频",
        DeliveryFormat::DdpImage => "光盘母带镜像包",
    }
}

#[must_use]
pub const fn job_status_label_zh(status: DeliveryJobStatus) -> &'static str {
    match status {
        DeliveryJobStatus::Queued => "排队中",
        DeliveryJobStatus::Running => "渲染中",
        DeliveryJobStatus::Completed => "已完成",
        DeliveryJobStatus::Failed => "失败",
        DeliveryJobStatus::Cancelled => "已取消",
        DeliveryJobStatus::Blocked => "门禁阻断",
    }
}

#[must_use]
pub const fn verdict_label_zh(verdict: ComplianceVerdict) -> &'static str {
    match verdict {
        ComplianceVerdict::Pass => "合规通过",
        ComplianceVerdict::Warning => "建议复核",
        ComplianceVerdict::Fail => "阻断未过",
    }
}

#[must_use]
pub const fn platform_label_zh(platform: CompliancePlatformKind) -> &'static str {
    match platform {
        CompliancePlatformKind::AppleMusic => "苹果音乐",
        CompliancePlatformKind::Spotify => "声田流媒体",
        CompliancePlatformKind::YouTubeMusic => "优兔音乐",
        CompliancePlatformKind::Tidal => "高保真流媒体",
        CompliancePlatformKind::AmazonMusic => "亚马逊音乐",
        CompliancePlatformKind::RedBookCd => "红皮书光盘",
    }
}

#[must_use]
pub const fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色录音室",
        DawThemeId::Light => "浅色日间",
        DawThemeId::WarmAnalog => "暖色模拟台",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub fn format_msf(msf: MsfTimecode) -> String {
    msf.format_mm_ss_ff()
}

#[must_use]
pub fn format_pregap_ms(frames: u64, sample_rate_hz: u32) -> String {
    if sample_rate_hz == 0 {
        return "-- ms".to_string();
    }
    let ms = (frames as f64 * 1000.0) / f64::from(sample_rate_hz);
    format_ms(ms)
}

#[must_use]
pub fn format_trim_gain(gain_db: f64) -> String {
    format_db(gain_db)
}

#[must_use]
pub fn format_percent(progress: f32) -> String {
    let clamped = progress.clamp(0.0, 1.0);
    format!("{:.0}%", clamped * 100.0)
}

#[must_use]
pub fn format_checksum(checksum: u64) -> String {
    format!("{checksum:016X}")
}
