use crate::views::delivery_qc_checklist_ui::state::{
    CertificateFormat, ChecksumStatus, ComplianceGrade, LoudnessStandardId,
};

pub const COPY_PANEL_TITLE: &str = "母带多平台合规质检清单";
pub const COPY_PANEL_SUBTITLE: &str =
    "广播与流媒体响度惩罚对比 · 砖墙限幅天花板控制 · 质检证书导出";
pub const COPY_ACC_ROOT: &str = "多平台母带合规质检清单与证书导出主面板";
pub const COPY_ACC_CANVAS: &str =
    "多平台目标规范选择器、响度惩罚对比柱状图、砖墙限幅控制与证书导出画布";

pub const COPY_SECTION_STANDARDS: &str = "目标平台与广电规范";
pub const COPY_SECTION_STANDARDS_HINT: &str =
    "覆盖 9 项广播与主流流媒体标准 · 选中后高亮目标响度与真峰值天花板";

pub const COPY_SECTION_PENALTY: &str = "响度惩罚对比与合规清单";
pub const COPY_SECTION_PENALTY_HINT: &str = "零刻度居中 · 左侧为平台衰减压低 · 右侧为增益补偿抬升";

pub const COPY_COL_PLATFORM: &str = "目标平台";
pub const COPY_COL_TARGET: &str = "目标 / 天花板";
pub const COPY_COL_PENALTY_BAR: &str = "平台响度惩罚分布（dB）";
pub const COPY_COL_GAIN_ADVICE: &str = "建议增益";
pub const COPY_COL_STATUS: &str = "合规状态";

pub const COPY_SECTION_LIMITER: &str = "砖墙限幅天花板控制";
pub const COPY_LABEL_CEILING: &str = "真峰值天花板";
pub const COPY_LABEL_LOOKAHEAD: &str = "前瞻时间";
pub const COPY_LABEL_GR_METER: &str = "实时增益衰减";
pub const COPY_LABEL_NORM_AB_OFF: &str = "归一化 A/B 试听：原电平";
pub const COPY_LABEL_NORM_AB_ON: &str = "归一化 A/B 试听：等响模拟";
pub const COPY_LABEL_BYPASS_OFF: &str = "限幅旁通对比";
pub const COPY_LABEL_BYPASS_ON: &str = "已旁通限幅器";

pub const COPY_SECTION_EXPORT: &str = "质检证书一键导出";
pub const COPY_LABEL_FORMAT: &str = "导出格式";
pub const COPY_FORMAT_JSON: &str = "JSON 结构化证书";
pub const COPY_FORMAT_CSV: &str = "CSV 表格报告";
pub const COPY_LABEL_CHECKSUM: &str = "FNV-1a 完整性校验";
pub const COPY_CHECKSUM_VERIFIED: &str = "校验一致";
pub const COPY_CHECKSUM_PENDING: &str = "待校验";
pub const COPY_CHECKSUM_MISMATCH: &str = "校验异常";
pub const COPY_BTN_EXPORT: &str = "一键导出质检证书";

pub const COPY_METRIC_INTEGRATED: &str = "集成响度";
pub const COPY_METRIC_TRUE_PEAK: &str = "真峰值";
pub const COPY_METRIC_LRA: &str = "响度范围";
pub const COPY_METRIC_PLR: &str = "动态余量";

pub const COPY_GRADE_PASS: &str = "通过";
pub const COPY_GRADE_WARN: &str = "警告";
pub const COPY_GRADE_FAIL: &str = "不合规";

pub const COPY_STD_EBU_R128: &str = "EBU R128 广电";
pub const COPY_STD_ATSC_A85: &str = "ATSC A/85 美标";
pub const COPY_STD_ARIB_TR_B32: &str = "ARIB TR-B32 日标";
pub const COPY_STD_SPOTIFY: &str = "Spotify 音乐";
pub const COPY_STD_APPLE_MUSIC: &str = "Apple Music 音乐";
pub const COPY_STD_YOUTUBE: &str = "YouTube 视频";
pub const COPY_STD_NETFLIX: &str = "Netflix 影视";
pub const COPY_STD_DOUYIN: &str = "抖音短视频";
pub const COPY_STD_BILIBILI: &str = "Bilibili 视频";

pub const COPY_BADGE_ACTIVE: &str = "当前目标";
pub const COPY_STATUS_READY: &str = "已完成 9 项平台规范实时评估，当前母带可导出质检证书";
pub const COPY_STATUS_NORM_ON: &str = "已开启平台归一化等响 A/B 试听，模拟真实播放响度";
pub const COPY_STATUS_NORM_OFF: &str = "已切回原始母带电平监听模式";
pub const COPY_STATUS_BYPASS_ON: &str = "已旁通真峰值砖墙限幅器，注意观察过冲预警";
pub const COPY_STATUS_BYPASS_OFF: &str = "已恢复真峰值砖墙限幅保护";
pub const COPY_STATUS_EXPORT_DONE: &str = "质检证书已生成并通过 FNV-1a 完整性校验";
pub const COPY_STATUS_CHECKSUM_OK: &str = "已重新计算 FNV-1a 校验码，内容完整无篡改";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_SECTION_STANDARDS,
    COPY_SECTION_STANDARDS_HINT,
    COPY_SECTION_PENALTY,
    COPY_SECTION_PENALTY_HINT,
    COPY_COL_PLATFORM,
    COPY_COL_TARGET,
    COPY_COL_PENALTY_BAR,
    COPY_COL_GAIN_ADVICE,
    COPY_COL_STATUS,
    COPY_SECTION_LIMITER,
    COPY_LABEL_CEILING,
    COPY_LABEL_LOOKAHEAD,
    COPY_LABEL_GR_METER,
    COPY_LABEL_NORM_AB_OFF,
    COPY_LABEL_NORM_AB_ON,
    COPY_LABEL_BYPASS_OFF,
    COPY_LABEL_BYPASS_ON,
    COPY_SECTION_EXPORT,
    COPY_LABEL_FORMAT,
    COPY_FORMAT_JSON,
    COPY_FORMAT_CSV,
    COPY_LABEL_CHECKSUM,
    COPY_CHECKSUM_VERIFIED,
    COPY_CHECKSUM_PENDING,
    COPY_CHECKSUM_MISMATCH,
    COPY_BTN_EXPORT,
    COPY_METRIC_INTEGRATED,
    COPY_METRIC_TRUE_PEAK,
    COPY_METRIC_LRA,
    COPY_METRIC_PLR,
    COPY_GRADE_PASS,
    COPY_GRADE_WARN,
    COPY_GRADE_FAIL,
    COPY_STD_EBU_R128,
    COPY_STD_ATSC_A85,
    COPY_STD_ARIB_TR_B32,
    COPY_STD_SPOTIFY,
    COPY_STD_APPLE_MUSIC,
    COPY_STD_YOUTUBE,
    COPY_STD_NETFLIX,
    COPY_STD_DOUYIN,
    COPY_STD_BILIBILI,
    COPY_BADGE_ACTIVE,
    COPY_STATUS_READY,
    COPY_STATUS_NORM_ON,
    COPY_STATUS_NORM_OFF,
    COPY_STATUS_BYPASS_ON,
    COPY_STATUS_BYPASS_OFF,
    COPY_STATUS_EXPORT_DONE,
    COPY_STATUS_CHECKSUM_OK,
];

#[must_use]
pub const fn standard_display_name(std_id: LoudnessStandardId) -> &'static str {
    match std_id {
        LoudnessStandardId::EbuR128 => COPY_STD_EBU_R128,
        LoudnessStandardId::AtscA85 => COPY_STD_ATSC_A85,
        LoudnessStandardId::AribTrB32 => COPY_STD_ARIB_TR_B32,
        LoudnessStandardId::Spotify => COPY_STD_SPOTIFY,
        LoudnessStandardId::AppleMusic => COPY_STD_APPLE_MUSIC,
        LoudnessStandardId::YouTube => COPY_STD_YOUTUBE,
        LoudnessStandardId::Netflix => COPY_STD_NETFLIX,
        LoudnessStandardId::Douyin => COPY_STD_DOUYIN,
        LoudnessStandardId::Bilibili => COPY_STD_BILIBILI,
    }
}

#[must_use]
pub const fn compliance_grade_label(grade: ComplianceGrade) -> &'static str {
    match grade {
        ComplianceGrade::Pass => COPY_GRADE_PASS,
        ComplianceGrade::Warning => COPY_GRADE_WARN,
        ComplianceGrade::Fail => COPY_GRADE_FAIL,
    }
}

#[must_use]
pub const fn certificate_format_label(format: CertificateFormat) -> &'static str {
    match format {
        CertificateFormat::Json => COPY_FORMAT_JSON,
        CertificateFormat::Csv => COPY_FORMAT_CSV,
    }
}

#[must_use]
pub const fn checksum_status_label(status: ChecksumStatus) -> &'static str {
    match status {
        ChecksumStatus::Verified => COPY_CHECKSUM_VERIFIED,
        ChecksumStatus::Pending => COPY_CHECKSUM_PENDING,
        ChecksumStatus::Mismatch => COPY_CHECKSUM_MISMATCH,
    }
}

#[must_use]
pub fn format_lufs(value: f32) -> String {
    let v = if value.is_finite() {
        value.clamp(-70.0, 6.0)
    } else {
        -14.0
    };
    format!("{v:.1} LUFS")
}

#[must_use]
pub fn format_target_pair(target_lufs: f32, ceiling_dbtp: f32, uses_lkfs: bool) -> String {
    let t = if target_lufs.is_finite() {
        target_lufs.clamp(-40.0, 0.0)
    } else {
        -14.0
    };
    let c = if ceiling_dbtp.is_finite() {
        ceiling_dbtp.clamp(-12.0, 3.0)
    } else {
        -1.0
    };
    if uses_lkfs {
        format!("{t:.0} LKFS / {c:.1} dBTP")
    } else {
        format!("{t:.0} LUFS / {c:.1} dBTP")
    }
}

#[must_use]
pub fn format_dbtp(value: f32) -> String {
    let v = if value.is_finite() {
        value.clamp(-60.0, 12.0)
    } else {
        -1.0
    };
    format!("{v:.2} dBTP")
}

#[must_use]
pub fn format_lu(value: f32) -> String {
    let v = if value.is_finite() {
        value.clamp(0.0, 40.0)
    } else {
        0.0
    };
    format!("{v:.1} LU")
}

#[must_use]
pub fn format_signed_db(value: f32) -> String {
    let v = if value.is_finite() {
        value.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    if v >= 0.05 {
        format!("+{v:.1} dB")
    } else if v <= -0.05 {
        format!("{v:.1} dB")
    } else {
        "0.0 dB".to_string()
    }
}

#[must_use]
pub fn format_gr_db(value: f32) -> String {
    let v = if value.is_finite() {
        value.clamp(0.0, 24.0)
    } else {
        0.0
    };
    if v <= 0.05 {
        "0.0 dB".to_string()
    } else {
        format!("-{v:.1} dB")
    }
}

#[must_use]
pub fn format_ms(value: f32) -> String {
    let v = if value.is_finite() {
        value.clamp(0.0, 50.0)
    } else {
        0.0
    };
    format!("{v:.1} ms")
}

#[must_use]
pub fn format_checksum_hex(checksum: u64) -> String {
    format!("{checksum:016X}")
}
