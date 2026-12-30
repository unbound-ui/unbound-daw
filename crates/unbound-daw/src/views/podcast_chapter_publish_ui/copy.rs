use crate::views::podcast_chapter_publish_ui::state::{
    ComplianceStatus, PublishPlatformChoice, VoiceMacroChoice,
};

pub const COPY_ACC_ROOT: &str = "播客章节编排与多平台发布清单工作台";
pub const COPY_ACC_CANVAS: &str = "播客章节列表、一键人声风格与合规发布面板画布";

pub const COPY_PANEL_TITLE: &str = "播客章节与发布";
pub const COPY_BTN_ADD_CHAPTER: &str = "新增章节";
pub const COPY_SECTION_CHAPTERS: &str = "章节编排";
pub const COPY_SECTION_VOICE_MACRO: &str = "一键人声风格";
pub const COPY_SECTION_COMPLIANCE: &str = "播客发布合规检查";
pub const COPY_BTN_EXPORT_PACKAGE: &str = "一键打包发布";
pub const COPY_BTN_EXPORT_BLOCKED: &str = "待修正合规项";

pub const COPY_CHAPTER_EMPTY: &str = "暂无章节，点击右上角新增章节";
pub const COPY_CHAPTER_TOC_ON: &str = "目录";
pub const COPY_CHAPTER_TOC_OFF: &str = "隐藏";
pub const COPY_BTN_MOVE_UP: &str = "上移";
pub const COPY_BTN_MOVE_DOWN: &str = "下移";
pub const COPY_BTN_DELETE: &str = "删除";

pub const COPY_MACRO_CLEAR_VOICE: &str = "清晰人声";
pub const COPY_MACRO_CLEAR_VOICE_DESC: &str = "突出语清晰度并轻度降噪";
pub const COPY_MACRO_RADIO_WARMTH: &str = "电台质感";
pub const COPY_MACRO_RADIO_WARMTH_DESC: &str = "厚实低频与柔和齿音控制";
pub const COPY_MACRO_ROUNDTABLE: &str = "多人圆桌平衡";
pub const COPY_MACRO_ROUNDTABLE_DESC: &str = "自动抑串音与多声道平衡";

pub const COPY_METER_LABELS: [&str; 4] = ["防喷低切", "底噪抑制", "齿音控制", "圆桌串音"];

pub const COPY_PLATFORM_APPLE_STEREO: &str = "苹果立体声";
pub const COPY_PLATFORM_APPLE_MONO: &str = "苹果单声道";
pub const COPY_PLATFORM_BROADCAST_STEREO: &str = "广播立体声";
pub const COPY_PLATFORM_BROADCAST_MONO: &str = "广播单声道";
pub const COPY_PLATFORM_SPOTIFY: &str = "声田播客";

pub const COPY_STATUS_PASS: &str = "通过";
pub const COPY_STATUS_WARNING: &str = "提示";
pub const COPY_STATUS_FAIL: &str = "未过";

pub const COPY_EXPORT_READY_HINT: &str = "所有核心合规项已就绪，可导出章节与发布包";
pub const COPY_EXPORT_PENDING_HINT: &str = "存在未通过的发布项，请调整响度或章节信息";

pub const COPY_NEW_CHAPTER_PREFIX: &str = "新章节";
pub const COPY_NEW_CHAPTER_SUMMARY: &str = "待补充本节内容提要";

pub const UI_COPY_CATALOG: [&str; 28] = [
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_BTN_ADD_CHAPTER,
    COPY_SECTION_CHAPTERS,
    COPY_SECTION_VOICE_MACRO,
    COPY_SECTION_COMPLIANCE,
    COPY_BTN_EXPORT_PACKAGE,
    COPY_BTN_EXPORT_BLOCKED,
    COPY_CHAPTER_EMPTY,
    COPY_CHAPTER_TOC_ON,
    COPY_CHAPTER_TOC_OFF,
    COPY_BTN_MOVE_UP,
    COPY_BTN_MOVE_DOWN,
    COPY_BTN_DELETE,
    COPY_MACRO_CLEAR_VOICE,
    COPY_MACRO_CLEAR_VOICE_DESC,
    COPY_MACRO_RADIO_WARMTH,
    COPY_MACRO_RADIO_WARMTH_DESC,
    COPY_MACRO_ROUNDTABLE,
    COPY_MACRO_ROUNDTABLE_DESC,
    COPY_PLATFORM_APPLE_STEREO,
    COPY_PLATFORM_APPLE_MONO,
    COPY_PLATFORM_BROADCAST_STEREO,
    COPY_PLATFORM_BROADCAST_MONO,
    COPY_PLATFORM_SPOTIFY,
    COPY_EXPORT_READY_HINT,
    COPY_EXPORT_PENDING_HINT,
];

#[must_use]
pub const fn macro_label_zh(preset: VoiceMacroChoice) -> &'static str {
    match preset {
        VoiceMacroChoice::ClearVoice => COPY_MACRO_CLEAR_VOICE,
        VoiceMacroChoice::RadioWarmth => COPY_MACRO_RADIO_WARMTH,
        VoiceMacroChoice::RoundtableBalance => COPY_MACRO_ROUNDTABLE,
    }
}

#[must_use]
pub const fn macro_desc_zh(preset: VoiceMacroChoice) -> &'static str {
    match preset {
        VoiceMacroChoice::ClearVoice => COPY_MACRO_CLEAR_VOICE_DESC,
        VoiceMacroChoice::RadioWarmth => COPY_MACRO_RADIO_WARMTH_DESC,
        VoiceMacroChoice::RoundtableBalance => COPY_MACRO_ROUNDTABLE_DESC,
    }
}

#[must_use]
pub const fn platform_label_zh(platform: PublishPlatformChoice) -> &'static str {
    match platform {
        PublishPlatformChoice::ApplePodcastsStereo => COPY_PLATFORM_APPLE_STEREO,
        PublishPlatformChoice::ApplePodcastsMono => COPY_PLATFORM_APPLE_MONO,
        PublishPlatformChoice::AesTd1008Stereo => COPY_PLATFORM_BROADCAST_STEREO,
        PublishPlatformChoice::AesTd1008Mono => COPY_PLATFORM_BROADCAST_MONO,
        PublishPlatformChoice::SpotifyPodcast => COPY_PLATFORM_SPOTIFY,
    }
}

#[must_use]
pub const fn compliance_status_zh(status: ComplianceStatus) -> &'static str {
    match status {
        ComplianceStatus::Pass => COPY_STATUS_PASS,
        ComplianceStatus::Warning => COPY_STATUS_WARNING,
        ComplianceStatus::Fail => COPY_STATUS_FAIL,
    }
}

#[must_use]
pub fn format_chapter_count_zh(count: usize) -> String {
    format!("共 {count} 节")
}

#[must_use]
pub fn format_timestamp_ms(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    format!("{minutes:02}:{seconds:02}")
}

#[must_use]
pub fn format_chapter_range(start_ms: u64, end_ms: u64) -> String {
    format!(
        "{} - {}",
        format_timestamp_ms(start_ms),
        format_timestamp_ms(end_ms)
    )
}

#[must_use]
pub fn format_cover_tag_zh(cover_index: Option<u16>) -> String {
    match cover_index {
        Some(idx) => format!("图{idx}"),
        None => String::from("无图"),
    }
}

#[must_use]
pub fn format_meter_attenuation_zh(db: f64) -> String {
    let clamped = if db.is_finite() {
        db.clamp(-24.0, 0.0)
    } else {
        0.0
    };
    format!("{clamped:.1} 分贝")
}

#[must_use]
pub fn format_compliance_detail_zh(measured: &str, target: &str) -> String {
    format!("实测 {measured} / 目标 {target}")
}
