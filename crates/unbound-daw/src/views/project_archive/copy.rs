use unbound_daw_core::project_archive::{
    ArchiveSourceFormat, MissingAssetReason, RelocationMatchKind,
};

pub const COPY_PANEL_TITLE: &str = "工程归档与素材管理";
pub const COPY_PANEL_SUBTITLE: &str = "收集全部音频素材并打包便携工程，或智能找回缺失文件";
pub const COPY_TAB_CONFIRM: &str = "打包归档";
pub const COPY_TAB_METADATA: &str = "工程信息与笔记";
pub const COPY_TAB_RELOCATOR: &str = "缺失素材重定位";

pub const COPY_CONFIRM_TITLE: &str = "收集全部并打包保存";
pub const COPY_CONFIRM_DESC: &str = "将外部音频与冻结素材去重归集到工程包内，确保跨设备无损迁移";
pub const COPY_CONFIRM_COMPAT_ON: &str = "兼容旧版工程包：已开启";
pub const COPY_CONFIRM_COMPAT_OFF: &str = "兼容旧版工程包：已关闭";
pub const COPY_CONFIRM_BTN_SAVE: &str = "开始打包归档";
pub const COPY_CONFIRM_SAVING: &str = "正在打包归档...";
pub const COPY_CONFIRM_DEDUP_BAR_LABEL: &str = "素材去重与空间节省比例";

pub const COPY_META_TITLE: &str = "商业工程信息与制作笔记";
pub const COPY_META_FIELD_TITLE: &str = "作品名称";
pub const COPY_META_FIELD_AUTHOR: &str = "词曲作者";
pub const COPY_META_FIELD_PRODUCER: &str = "制作人";
pub const COPY_META_FIELD_KEY: &str = "调性";
pub const COPY_META_FIELD_BPM: &str = "速度";
pub const COPY_META_FIELD_COPYRIGHT: &str = "版权声明";
pub const COPY_META_FIELD_ISRC: &str = "标准录制编码";
pub const COPY_META_FIELD_TAGS: &str = "自定义标签";
pub const COPY_META_FIELD_NOTES: &str = "制作笔记";
pub const COPY_META_EMPTY_VALUE: &str = "未填写";
pub const COPY_META_BTN_SAVE: &str = "保存工程信息";
pub const COPY_META_SAVED_STATUS: &str = "工程信息与制作笔记已更新";
pub const COPY_META_DIRTY_BADGE: &str = "有未保存修改";
pub const COPY_META_CLEAN_BADGE: &str = "已同步";

pub const COPY_RELOC_TITLE: &str = "缺失素材智能重定位";
pub const COPY_RELOC_EMPTY: &str = "当前工程所有音频素材完整，无需重定位";
pub const COPY_RELOC_BTN_SCAN: &str = "扫描目录查找素材";
pub const COPY_RELOC_BTN_BATCH_APPLY: &str = "一键批量重定位";
pub const COPY_RELOC_BTN_PLACEHOLDER_ALL: &str = "全部静音占位打开";
pub const COPY_RELOC_BTN_USE_CANDIDATE: &str = "选用此候选";
pub const COPY_RELOC_BTN_MANUAL_REPLACE: &str = "手动替换";
pub const COPY_RELOC_BTN_SILENT: &str = "静音占位";
pub const COPY_RELOC_CONFLICT_BADGE: &str = "存在多候选冲突";
pub const COPY_RELOC_NO_CANDIDATE: &str = "暂未找到候选文件，可手动替换或静音占位打开";
pub const COPY_RELOC_DECISION_AUTO: &str = "待自动匹配";
pub const COPY_RELOC_DECISION_SELECTED: &str = "已选定候选";
pub const COPY_RELOC_DECISION_MANUAL: &str = "已指定手动替换";
pub const COPY_RELOC_DECISION_SILENT: &str = "已设为静音占位";

pub const COPY_REASON_NOT_FOUND: &str = "文件缺失";
pub const COPY_REASON_CHECKSUM_MISMATCH: &str = "内容校验不一致";
pub const COPY_REASON_MANIFEST_MISSING: &str = "清单记录缺失";

pub const COPY_MATCH_EXACT: &str = "精确校验匹配";
pub const COPY_MATCH_FILENAME_AUDIO: &str = "文件名与音频特征匹配";
pub const COPY_MATCH_AUDIO_ONLY: &str = "音频时长与采样率匹配";
pub const COPY_MATCH_MANUAL: &str = "手动指定文件";

pub const COPY_FORMAT_ARCHIVE_V2: &str = "标准便携归档工程";
pub const COPY_FORMAT_LEGACY_V1: &str = "旧版工程包";
pub const COPY_FORMAT_SINGLE_FILE: &str = "单文件工程";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";
pub const COPY_STATUS_READY: &str = "工程归档面板已就绪";

pub const COPY_ACC_ROOT_PANEL: &str = "工程归档与缺失素材重定位面板";
pub const COPY_ACC_DEDUP_CANVAS: &str = "素材去重空间节省柱状图";
pub const COPY_ACC_RELOC_DIALOG: &str = "缺失素材智能重定位对话框";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_TAB_CONFIRM,
    COPY_TAB_METADATA,
    COPY_TAB_RELOCATOR,
    COPY_CONFIRM_TITLE,
    COPY_CONFIRM_DESC,
    COPY_CONFIRM_COMPAT_ON,
    COPY_CONFIRM_COMPAT_OFF,
    COPY_CONFIRM_BTN_SAVE,
    COPY_CONFIRM_SAVING,
    COPY_CONFIRM_DEDUP_BAR_LABEL,
    COPY_META_TITLE,
    COPY_META_FIELD_TITLE,
    COPY_META_FIELD_AUTHOR,
    COPY_META_FIELD_PRODUCER,
    COPY_META_FIELD_KEY,
    COPY_META_FIELD_BPM,
    COPY_META_FIELD_COPYRIGHT,
    COPY_META_FIELD_ISRC,
    COPY_META_FIELD_TAGS,
    COPY_META_FIELD_NOTES,
    COPY_META_EMPTY_VALUE,
    COPY_META_BTN_SAVE,
    COPY_META_SAVED_STATUS,
    COPY_META_DIRTY_BADGE,
    COPY_META_CLEAN_BADGE,
    COPY_RELOC_TITLE,
    COPY_RELOC_EMPTY,
    COPY_RELOC_BTN_SCAN,
    COPY_RELOC_BTN_BATCH_APPLY,
    COPY_RELOC_BTN_PLACEHOLDER_ALL,
    COPY_RELOC_BTN_USE_CANDIDATE,
    COPY_RELOC_BTN_MANUAL_REPLACE,
    COPY_RELOC_BTN_SILENT,
    COPY_RELOC_CONFLICT_BADGE,
    COPY_RELOC_NO_CANDIDATE,
    COPY_RELOC_DECISION_AUTO,
    COPY_RELOC_DECISION_SELECTED,
    COPY_RELOC_DECISION_MANUAL,
    COPY_RELOC_DECISION_SILENT,
    COPY_REASON_NOT_FOUND,
    COPY_REASON_CHECKSUM_MISMATCH,
    COPY_REASON_MANIFEST_MISSING,
    COPY_MATCH_EXACT,
    COPY_MATCH_FILENAME_AUDIO,
    COPY_MATCH_AUDIO_ONLY,
    COPY_MATCH_MANUAL,
    COPY_FORMAT_ARCHIVE_V2,
    COPY_FORMAT_LEGACY_V1,
    COPY_FORMAT_SINGLE_FILE,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_ACC_ROOT_PANEL,
    COPY_ACC_DEDUP_CANVAS,
    COPY_ACC_RELOC_DIALOG,
];

pub fn format_bytes_human(bytes: u64) -> String {
    const KB: u64 = 1_024;
    const MB: u64 = 1_024 * 1_024;
    const GB: u64 = 1_024 * 1_024 * 1_024;
    if bytes >= GB {
        format!("{:.2} 吉字节", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} 兆字节", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} 千字节", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} 字节")
    }
}

pub fn format_duration_ms(duration_ms: u64) -> String {
    let secs = duration_ms as f64 / 1_000.0;
    format!("{secs:.2} 秒")
}

pub fn format_dedup_summary(total_refs: usize, unique_blocks: usize, saved_bytes: u64) -> String {
    format!(
        "共引用 {total_refs} 处素材，去重后保留 {unique_blocks} 份内容，节省 {}",
        format_bytes_human(saved_bytes)
    )
}

pub fn format_missing_count(missing_count: usize, scanned_files: usize) -> String {
    if scanned_files == 0 {
        format!("检测到 {missing_count} 项缺失素材")
    } else {
        format!("检测到 {missing_count} 项缺失素材（已扫描 {scanned_files} 个音频文件）")
    }
}

pub fn format_missing_reason(reason: &MissingAssetReason) -> &'static str {
    match reason {
        MissingAssetReason::NotFound => COPY_REASON_NOT_FOUND,
        MissingAssetReason::ChecksumMismatch { .. } => COPY_REASON_CHECKSUM_MISMATCH,
        MissingAssetReason::ManifestEntryMissing => COPY_REASON_MANIFEST_MISSING,
    }
}

pub fn format_match_kind(kind: RelocationMatchKind) -> &'static str {
    match kind {
        RelocationMatchKind::ExactSha256 => COPY_MATCH_EXACT,
        RelocationMatchKind::HeuristicFilenameAndAudio => COPY_MATCH_FILENAME_AUDIO,
        RelocationMatchKind::HeuristicAudioOnly => COPY_MATCH_AUDIO_ONLY,
        RelocationMatchKind::ManualPath => COPY_MATCH_MANUAL,
    }
}

pub fn format_source_format(format: ArchiveSourceFormat) -> &'static str {
    match format {
        ArchiveSourceFormat::ArchiveV2 => COPY_FORMAT_ARCHIVE_V2,
        ArchiveSourceFormat::LegacyBundleV1 => COPY_FORMAT_LEGACY_V1,
        ArchiveSourceFormat::SingleProjectJson => COPY_FORMAT_SINGLE_FILE,
    }
}
