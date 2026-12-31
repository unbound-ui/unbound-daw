use crate::views::delivery_summary_hud_ui::{
    ArchiveBudgetTier, CheckStatus, DeliveryFormatKind, DeliveryVerdict, VerificationCheckKind,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "交付摘要浮窗面板";
pub const COPY_ACC_FORMAT_CARDS: &str = "输出格式清单卡片区域";
pub const COPY_ACC_CHECK_LIGHTS: &str = "交付校验状态灯区域";
pub const COPY_ACC_ARCHIVE_BAR: &str = "归档总体积进度条区域";

pub const COPY_HUD_TITLE: &str = "交付摘要";
pub const COPY_HUD_SUBTITLE: &str = "批量渲染格式清单、交付校验状态与归档体积总览";

pub const COPY_SECTION_FORMATS: &str = "输出格式清单";
pub const COPY_SECTION_CHECKS: &str = "校验状态灯";
pub const COPY_SECTION_ARCHIVE: &str = "归档总体积";

pub const COPY_FORMAT_WAV: &str = "无损母带波形";
pub const COPY_FORMAT_FLAC: &str = "无损压缩音频";
pub const COPY_FORMAT_MP3: &str = "有损流媒体音频";
pub const COPY_FORMAT_AAC: &str = "高效编码音频";
pub const COPY_FORMAT_DDP: &str = "光盘母带镜像";
pub const COPY_FORMAT_STEMS: &str = "分轨归档包";

pub const COPY_CHECK_FILE_INTEGRITY: &str = "文件完整性";
pub const COPY_CHECK_LOUDNESS_PEAK: &str = "响度与真峰值";
pub const COPY_CHECK_SAMPLE_SPEC: &str = "采样率与位深";
pub const COPY_CHECK_NAMING_RULE: &str = "命名与目录规范";
pub const COPY_CHECK_CHECKSUM_HASH: &str = "校验和比对";
pub const COPY_CHECK_ARCHIVE_PACK: &str = "归档封装检查";

pub const COPY_STATUS_PASSED: &str = "通过";
pub const COPY_STATUS_WARNING: &str = "警告";
pub const COPY_STATUS_FAILED: &str = "异常";
pub const COPY_STATUS_PENDING: &str = "待检";

pub const COPY_VERDICT_READY: &str = "可交付";
pub const COPY_VERDICT_CAUTION: &str = "需复核";
pub const COPY_VERDICT_BLOCKED: &str = "已拦截";
pub const COPY_VERDICT_IN_PROGRESS: &str = "校验中";

pub const COPY_TIER_COMFORTABLE: &str = "容量充足";
pub const COPY_TIER_ELEVATED: &str = "接近上限";
pub const COPY_TIER_CRITICAL: &str = "即将超限";
pub const COPY_TIER_EXCEEDED: &str = "已超预算";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const COPY_EMPTY_FORMATS: &str = "暂无输出格式条目";
pub const COPY_EMPTY_CHECKS: &str = "暂无校验项目";
pub const COPY_SELECTED_BADGE: &str = "当前选中";
pub const COPY_HOVER_BADGE: &str = "指针聚焦";
pub const COPY_FOOTER_HINT: &str = "点击格式卡片查看明细，点击主题标签切换四套工作室配色";

pub const COPY_LABEL_TOTAL_FILES: &str = "文件总数";
pub const COPY_LABEL_TOTAL_SIZE: &str = "当前体积";
pub const COPY_LABEL_BUDGET_CAP: &str = "归档预算";
pub const COPY_LABEL_COMPRESSION: &str = "压缩比例";
pub const COPY_LABEL_REMAINING: &str = "剩余容量";
pub const COPY_LABEL_OVERFLOW: &str = "超出容量";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_FORMAT_CARDS,
    COPY_ACC_CHECK_LIGHTS,
    COPY_ACC_ARCHIVE_BAR,
    COPY_HUD_TITLE,
    COPY_HUD_SUBTITLE,
    COPY_SECTION_FORMATS,
    COPY_SECTION_CHECKS,
    COPY_SECTION_ARCHIVE,
    COPY_FORMAT_WAV,
    COPY_FORMAT_FLAC,
    COPY_FORMAT_MP3,
    COPY_FORMAT_AAC,
    COPY_FORMAT_DDP,
    COPY_FORMAT_STEMS,
    COPY_CHECK_FILE_INTEGRITY,
    COPY_CHECK_LOUDNESS_PEAK,
    COPY_CHECK_SAMPLE_SPEC,
    COPY_CHECK_NAMING_RULE,
    COPY_CHECK_CHECKSUM_HASH,
    COPY_CHECK_ARCHIVE_PACK,
    COPY_STATUS_PASSED,
    COPY_STATUS_WARNING,
    COPY_STATUS_FAILED,
    COPY_STATUS_PENDING,
    COPY_VERDICT_READY,
    COPY_VERDICT_CAUTION,
    COPY_VERDICT_BLOCKED,
    COPY_VERDICT_IN_PROGRESS,
    COPY_TIER_COMFORTABLE,
    COPY_TIER_ELEVATED,
    COPY_TIER_CRITICAL,
    COPY_TIER_EXCEEDED,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HIGH_CONTRAST,
    COPY_EMPTY_FORMATS,
    COPY_EMPTY_CHECKS,
    COPY_SELECTED_BADGE,
    COPY_HOVER_BADGE,
    COPY_FOOTER_HINT,
    COPY_LABEL_TOTAL_FILES,
    COPY_LABEL_TOTAL_SIZE,
    COPY_LABEL_BUDGET_CAP,
    COPY_LABEL_COMPRESSION,
    COPY_LABEL_REMAINING,
    COPY_LABEL_OVERFLOW,
];

#[must_use]
pub const fn format_category_label(kind: DeliveryFormatKind) -> &'static str {
    match kind {
        DeliveryFormatKind::LosslessWav => COPY_FORMAT_WAV,
        DeliveryFormatKind::CompressedFlac => COPY_FORMAT_FLAC,
        DeliveryFormatKind::StreamingMp3 => COPY_FORMAT_MP3,
        DeliveryFormatKind::StreamingAac => COPY_FORMAT_AAC,
        DeliveryFormatKind::MasterDdp => COPY_FORMAT_DDP,
        DeliveryFormatKind::StemBundle => COPY_FORMAT_STEMS,
    }
}

#[must_use]
pub const fn check_kind_label(kind: VerificationCheckKind) -> &'static str {
    match kind {
        VerificationCheckKind::FileIntegrity => COPY_CHECK_FILE_INTEGRITY,
        VerificationCheckKind::LoudnessPeak => COPY_CHECK_LOUDNESS_PEAK,
        VerificationCheckKind::SampleRateSpec => COPY_CHECK_SAMPLE_SPEC,
        VerificationCheckKind::NamingConvention => COPY_CHECK_NAMING_RULE,
        VerificationCheckKind::ChecksumHash => COPY_CHECK_CHECKSUM_HASH,
        VerificationCheckKind::ArchivePackage => COPY_CHECK_ARCHIVE_PACK,
    }
}

#[must_use]
pub const fn check_status_label(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Passed => COPY_STATUS_PASSED,
        CheckStatus::Warning => COPY_STATUS_WARNING,
        CheckStatus::Failed => COPY_STATUS_FAILED,
        CheckStatus::Pending => COPY_STATUS_PENDING,
    }
}

#[must_use]
pub const fn delivery_verdict_label(verdict: DeliveryVerdict) -> &'static str {
    match verdict {
        DeliveryVerdict::Ready => COPY_VERDICT_READY,
        DeliveryVerdict::Caution => COPY_VERDICT_CAUTION,
        DeliveryVerdict::Blocked => COPY_VERDICT_BLOCKED,
        DeliveryVerdict::InProgress => COPY_VERDICT_IN_PROGRESS,
    }
}

#[must_use]
pub const fn archive_tier_label(tier: ArchiveBudgetTier) -> &'static str {
    match tier {
        ArchiveBudgetTier::Comfortable => COPY_TIER_COMFORTABLE,
        ArchiveBudgetTier::Elevated => COPY_TIER_ELEVATED,
        ArchiveBudgetTier::Critical => COPY_TIER_CRITICAL,
        ArchiveBudgetTier::Exceeded => COPY_TIER_EXCEEDED,
    }
}

#[must_use]
pub const fn hud_theme_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[must_use]
pub fn format_size_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} 吉字节", value / GB)
    } else if value >= MB {
        format!("{:.1} 兆字节", value / MB)
    } else if value >= KB {
        format!("{:.0} 千字节", value / KB)
    } else {
        format!("{bytes} 字节")
    }
}

#[must_use]
pub fn format_ratio_percent(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 9.99)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as u32;
    format!("{pct}%")
}

#[must_use]
pub fn format_file_count(count: u32) -> String {
    format!("{count} 个文件")
}

#[must_use]
pub fn format_check_counter(passed: u16, total: u16) -> String {
    format!("{passed}/{total}")
}

#[must_use]
pub fn format_budget_headline(total_bytes: u64, budget_bytes: u64, tier: ArchiveBudgetTier) -> String {
    format!(
        "{}：{} / {}（{}）",
        COPY_LABEL_TOTAL_SIZE,
        format_size_bytes(total_bytes),
        format_size_bytes(budget_bytes),
        archive_tier_label(tier)
    )
}

#[must_use]
pub fn format_budget_detail(
    total_bytes: u64,
    budget_bytes: u64,
    compression_ratio: f32,
    file_count: u32,
) -> String {
    let delta = if budget_bytes >= total_bytes {
        format!("{} {}", COPY_LABEL_REMAINING, format_size_bytes(budget_bytes - total_bytes))
    } else {
        format!("{} {}", COPY_LABEL_OVERFLOW, format_size_bytes(total_bytes - budget_bytes))
    };
    format!(
        "{} {} · {} {} · {}",
        COPY_LABEL_TOTAL_FILES,
        format_file_count(file_count),
        COPY_LABEL_COMPRESSION,
        format_ratio_percent(compression_ratio),
        delta
    )
}

#[must_use]
pub fn format_check_summary(passed: usize, warnings: usize, failed: usize, pending: usize) -> String {
    format!(
        "{} {passed} · {} {warnings} · {} {failed} · {} {pending}",
        COPY_STATUS_PASSED, COPY_STATUS_WARNING, COPY_STATUS_FAILED, COPY_STATUS_PENDING
    )
}
