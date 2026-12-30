use crate::views::master_delivery_console_ui::state::{
    MasterDeliveryFormat, MasterSignOffState, QcFilterMode, QcIssueSeverity,
};

pub const COPY_PANEL_TITLE: &str = "母带交付控制台";
pub const COPY_PANEL_SUBTITLE: &str = "多格式发行母带规格质检、响度真峰值校验与签核发布";

pub const COPY_SUMMARY_PREFIX_TOTAL: &str = "总计";
pub const COPY_SUMMARY_PREFIX_PASSED: &str = "通过";
pub const COPY_SUMMARY_PREFIX_WARNING: &str = "警告";
pub const COPY_SUMMARY_PREFIX_BLOCKER: &str = "阻断";
pub const COPY_SUMMARY_READY_BADGE: &str = "可签核发行";
pub const COPY_SUMMARY_BLOCKED_BADGE: &str = "存在阻断项";

pub const COPY_SIGN_OFF_DRAFT: &str = "草稿";
pub const COPY_SIGN_OFF_PENDING_QC: &str = "待质检";
pub const COPY_SIGN_OFF_CHANGES_REQUIRED: &str = "需整改";
pub const COPY_SIGN_OFF_APPROVED: &str = "已签核发行";
pub const COPY_SIGN_OFF_SUPERSEDED: &str = "已替代";

pub const COPY_SEVERITY_INFO: &str = "提示";
pub const COPY_SEVERITY_WARNING: &str = "警告";
pub const COPY_SEVERITY_BLOCKER: &str = "阻断";

pub const COPY_FILTER_ALL: &str = "全部轨道";
pub const COPY_FILTER_BLOCKERS: &str = "仅看阻断";
pub const COPY_FILTER_WARNINGS: &str = "仅看警告";
pub const COPY_FILTER_PASSED: &str = "仅看通过";

pub const COPY_FORMAT_WAV_PCM24: &str = "无损二十四位母带";
pub const COPY_FORMAT_WAV_FLOAT32: &str = "浮点三十二位母带";
pub const COPY_FORMAT_BWF_BROADCAST: &str = "广播时间戳母带";
pub const COPY_FORMAT_FLAC_LOSSLESS: &str = "无损压缩发行版";
pub const COPY_FORMAT_ADM_BWF_ATMOS: &str = "全景声对象母带";
pub const COPY_FORMAT_MP3_CBR320: &str = "高码率有损试听";
pub const COPY_FORMAT_AAC_LC256: &str = "流媒体分发转码";

pub const COPY_COL_INDEX: &str = "曲序";
pub const COPY_COL_TITLE: &str = "曲目与编码";
pub const COPY_COL_FORMAT: &str = "交付格式";
pub const COPY_COL_SPEC: &str = "采样规格";
pub const COPY_COL_LOUDNESS: &str = "响度与真峰值";
pub const COPY_COL_DYNAMICS: &str = "动态与直流";
pub const COPY_COL_SILENCE: &str = "首尾静音";
pub const COPY_COL_STATUS: &str = "质检状态";

pub const COPY_BTN_PREV_PAGE: &str = "上一页";
pub const COPY_BTN_NEXT_PAGE: &str = "下一页";
pub const COPY_BTN_RECHECK: &str = "重新校验";
pub const COPY_BTN_REQUEST_CHANGES: &str = "退回整改";
pub const COPY_BTN_APPROVE: &str = "签核发行";
pub const COPY_BTN_SUBMIT_QC: &str = "提交质检";
pub const COPY_BTN_TOGGLE_DETAILS: &str = "切换详情";
pub const COPY_BTN_THEME_CYCLE: &str = "切换主题";

pub const COPY_DETAIL_TITLE: &str = "问题详情与签核意见";
pub const COPY_DETAIL_EMPTY: &str = "当前筛选条件下暂无异常项，所有轨道均符合发行标准。";
pub const COPY_DETAIL_NO_ROW: &str = "未选中曲目，请从上方矩阵选择任意轨道查看详情。";
pub const COPY_TABLE_EMPTY: &str = "当前筛选条件下没有匹配的母带轨道。";
pub const COPY_ACTION_BLOCKED_HINT: &str = "尚有阻断项未解除，无法执行签核发行操作。";
pub const COPY_ACTION_APPROVED_HINT: &str = "全部检查项已通过，可执行一键签核发行。";
pub const COPY_CLIP_TAG: &str = "削波";
pub const COPY_PASSED_TAG: &str = "通过";
pub const COPY_THEME_DARK: &str = "深色专业";
pub const COPY_THEME_LIGHT: &str = "浅色明亮";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HC: &str = "高对比度";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("master_delivery.title", COPY_PANEL_TITLE),
    ("master_delivery.subtitle", COPY_PANEL_SUBTITLE),
    ("master_delivery.summary.total", COPY_SUMMARY_PREFIX_TOTAL),
    ("master_delivery.summary.passed", COPY_SUMMARY_PREFIX_PASSED),
    (
        "master_delivery.summary.warning",
        COPY_SUMMARY_PREFIX_WARNING,
    ),
    (
        "master_delivery.summary.blocker",
        COPY_SUMMARY_PREFIX_BLOCKER,
    ),
    ("master_delivery.summary.ready", COPY_SUMMARY_READY_BADGE),
    (
        "master_delivery.summary.blocked",
        COPY_SUMMARY_BLOCKED_BADGE,
    ),
    ("master_delivery.sign_off.draft", COPY_SIGN_OFF_DRAFT),
    ("master_delivery.sign_off.pending", COPY_SIGN_OFF_PENDING_QC),
    (
        "master_delivery.sign_off.changes_required",
        COPY_SIGN_OFF_CHANGES_REQUIRED,
    ),
    ("master_delivery.sign_off.approved", COPY_SIGN_OFF_APPROVED),
    (
        "master_delivery.sign_off.superseded",
        COPY_SIGN_OFF_SUPERSEDED,
    ),
    ("master_delivery.severity.info", COPY_SEVERITY_INFO),
    ("master_delivery.severity.warning", COPY_SEVERITY_WARNING),
    ("master_delivery.severity.blocker", COPY_SEVERITY_BLOCKER),
    ("master_delivery.filter.all", COPY_FILTER_ALL),
    ("master_delivery.filter.blockers", COPY_FILTER_BLOCKERS),
    ("master_delivery.filter.warnings", COPY_FILTER_WARNINGS),
    ("master_delivery.filter.passed", COPY_FILTER_PASSED),
    ("master_delivery.format.wav_pcm24", COPY_FORMAT_WAV_PCM24),
    (
        "master_delivery.format.wav_float32",
        COPY_FORMAT_WAV_FLOAT32,
    ),
    ("master_delivery.format.bwf", COPY_FORMAT_BWF_BROADCAST),
    ("master_delivery.format.flac", COPY_FORMAT_FLAC_LOSSLESS),
    ("master_delivery.format.adm_bwf", COPY_FORMAT_ADM_BWF_ATMOS),
    ("master_delivery.format.mp3_320", COPY_FORMAT_MP3_CBR320),
    ("master_delivery.format.aac_256", COPY_FORMAT_AAC_LC256),
    ("master_delivery.col.index", COPY_COL_INDEX),
    ("master_delivery.col.title", COPY_COL_TITLE),
    ("master_delivery.col.format", COPY_COL_FORMAT),
    ("master_delivery.col.spec", COPY_COL_SPEC),
    ("master_delivery.col.loudness", COPY_COL_LOUDNESS),
    ("master_delivery.col.dynamics", COPY_COL_DYNAMICS),
    ("master_delivery.col.silence", COPY_COL_SILENCE),
    ("master_delivery.col.status", COPY_COL_STATUS),
    ("master_delivery.btn.prev", COPY_BTN_PREV_PAGE),
    ("master_delivery.btn.next", COPY_BTN_NEXT_PAGE),
    ("master_delivery.btn.recheck", COPY_BTN_RECHECK),
    (
        "master_delivery.btn.request_changes",
        COPY_BTN_REQUEST_CHANGES,
    ),
    ("master_delivery.btn.approve", COPY_BTN_APPROVE),
    ("master_delivery.btn.submit_qc", COPY_BTN_SUBMIT_QC),
    (
        "master_delivery.btn.toggle_details",
        COPY_BTN_TOGGLE_DETAILS,
    ),
    ("master_delivery.btn.theme_cycle", COPY_BTN_THEME_CYCLE),
    ("master_delivery.detail.title", COPY_DETAIL_TITLE),
    ("master_delivery.detail.empty", COPY_DETAIL_EMPTY),
    ("master_delivery.detail.no_row", COPY_DETAIL_NO_ROW),
    ("master_delivery.table.empty", COPY_TABLE_EMPTY),
    ("master_delivery.hint.blocked", COPY_ACTION_BLOCKED_HINT),
    ("master_delivery.hint.approved", COPY_ACTION_APPROVED_HINT),
    ("master_delivery.tag.clip", COPY_CLIP_TAG),
    ("master_delivery.tag.passed", COPY_PASSED_TAG),
    ("master_delivery.theme.dark", COPY_THEME_DARK),
    ("master_delivery.theme.light", COPY_THEME_LIGHT),
    ("master_delivery.theme.warm", COPY_THEME_WARM),
    ("master_delivery.theme.hc", COPY_THEME_HC),
];

#[must_use]
pub const fn format_label_zh(format: MasterDeliveryFormat) -> &'static str {
    match format {
        MasterDeliveryFormat::WavPcm24 => COPY_FORMAT_WAV_PCM24,
        MasterDeliveryFormat::WavFloat32 => COPY_FORMAT_WAV_FLOAT32,
        MasterDeliveryFormat::BwfBroadcast => COPY_FORMAT_BWF_BROADCAST,
        MasterDeliveryFormat::FlacLossless => COPY_FORMAT_FLAC_LOSSLESS,
        MasterDeliveryFormat::AdmBwfAtmos => COPY_FORMAT_ADM_BWF_ATMOS,
        MasterDeliveryFormat::Mp3Cbr320 => COPY_FORMAT_MP3_CBR320,
        MasterDeliveryFormat::AacLc256 => COPY_FORMAT_AAC_LC256,
    }
}

#[must_use]
pub const fn sign_off_state_label_zh(state: MasterSignOffState) -> &'static str {
    match state {
        MasterSignOffState::Draft => COPY_SIGN_OFF_DRAFT,
        MasterSignOffState::PendingQc => COPY_SIGN_OFF_PENDING_QC,
        MasterSignOffState::ChangesRequired => COPY_SIGN_OFF_CHANGES_REQUIRED,
        MasterSignOffState::ApprovedForRelease => COPY_SIGN_OFF_APPROVED,
        MasterSignOffState::Superseded => COPY_SIGN_OFF_SUPERSEDED,
    }
}

#[must_use]
pub const fn severity_label_zh(severity: QcIssueSeverity) -> &'static str {
    match severity {
        QcIssueSeverity::Info => COPY_SEVERITY_INFO,
        QcIssueSeverity::Warning => COPY_SEVERITY_WARNING,
        QcIssueSeverity::Blocker => COPY_SEVERITY_BLOCKER,
    }
}

#[must_use]
pub const fn filter_label_zh(filter: QcFilterMode) -> &'static str {
    match filter {
        QcFilterMode::All => COPY_FILTER_ALL,
        QcFilterMode::BlockersOnly => COPY_FILTER_BLOCKERS,
        QcFilterMode::WarningsOnly => COPY_FILTER_WARNINGS,
        QcFilterMode::PassedOnly => COPY_FILTER_PASSED,
    }
}

#[must_use]
pub fn format_summary_counts_zh(passed: usize, warning: usize, blocker: usize) -> String {
    format!(
        "{COPY_SUMMARY_PREFIX_PASSED} {passed}  {COPY_SUMMARY_PREFIX_WARNING} {warning}  {COPY_SUMMARY_PREFIX_BLOCKER} {blocker}"
    )
}

#[must_use]
pub fn format_sample_spec_zh(sample_rate_hz: u32, bit_depth: u16, channels: u8) -> String {
    let khz = f64::from(sample_rate_hz) / 1000.0;
    format!("{khz:.1}千赫 / {bit_depth}位 / {channels}声道")
}

#[must_use]
pub fn format_lufs_dbtp_zh(integrated_lufs: f32, true_peak_dbtp: f32) -> String {
    format!("{integrated_lufs:+.1}响度 / {true_peak_dbtp:+.1}峰值")
}

#[must_use]
pub fn format_lra_zh(lra_lu: f32) -> String {
    format!("动态 {lra_lu:.1}")
}

#[must_use]
pub fn format_dc_offset_zh(dc_offset_abs: f32) -> String {
    format!("直流 {dc_offset_abs:.4}")
}

#[must_use]
pub fn format_silence_window_zh(head_ms: u32, tail_ms: u32) -> String {
    format!("头 {head_ms} / 尾 {tail_ms} 毫秒")
}

#[must_use]
pub fn format_page_indicator_zh(page_index: usize, total_pages: usize) -> String {
    let current = page_index.saturating_add(1).min(total_pages.max(1));
    format!("第 {current} / {} 页", total_pages.max(1))
}
