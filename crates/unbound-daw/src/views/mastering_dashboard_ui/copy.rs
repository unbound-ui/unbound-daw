pub const COPY_ACC_ROOT: &str = "多平台母带响度合规仪表盘与参考曲线对比工作台";
pub const COPY_ACC_CANVAS: &str = "母带频谱匹配与多平台合规画布";
pub const COPY_ACC_SPECTRUM_PANEL: &str = "三十段三分之一倍频程参考频谱与匹配均衡曲线区";
pub const COPY_ACC_COMPLIANCE_PANEL: &str = "五平台响度归一化仿真与质检问题定位区";

pub const COPY_TITLE_MAIN: &str = "母带响度合规与参考匹配仪表盘";
pub const COPY_SUBTITLE_MAIN: &str = "参考曲目频谱动态对比 · 五平台归一化仿真 · 编解码防削波预警";

pub const COPY_BTN_LOAD_REF: &str = "载入参考曲目";
pub const COPY_BTN_MATCH_ON: &str = "匹配均衡：已开启";
pub const COPY_BTN_MATCH_OFF: &str = "匹配均衡：已旁通";
pub const COPY_BTN_ONE_CLICK_MATCH: &str = "一键匹配曲线";
pub const COPY_BTN_CODEC_ON: &str = "有损防削波预览：开";
pub const COPY_BTN_CODEC_OFF: &str = "有损防削波预览：关";
pub const COPY_BTN_RUN_SCAN: &str = "执行专辑质检";
pub const COPY_BTN_EXPORT_REPORT: &str = "导出合规报告";

pub const COPY_REF_NONE: &str = "参考曲目：尚未载入";
pub const COPY_REF_PREFIX: &str = "参考曲目：";
pub const COPY_PASS_RATE_PREFIX: &str = "专辑通过率";

pub const COPY_SECTION_SPECTRUM: &str = "三分之一倍频程参考频谱与匹配曲线";
pub const COPY_SECTION_SPECTRUM_HINT: &str = "三十段能量对比 · 实时匹配强度调节";
pub const COPY_LEGEND_CURRENT: &str = "当前母带";
pub const COPY_LEGEND_REFERENCE: &str = "参考曲目";
pub const COPY_LEGEND_MATCH_CURVE: &str = "匹配补偿";
pub const COPY_MATCH_AMOUNT_LABEL: &str = "匹配强度";

pub const COPY_METRIC_WIDTH: &str = "立体声宽度";
pub const COPY_METRIC_CORRELATION: &str = "声道相关性";
pub const COPY_METRIC_PLR: &str = "峰值响度比";
pub const COPY_METRIC_LRA: &str = "响度动态范围";
pub const COPY_METRIC_CUR_SHORT: &str = "当前";
pub const COPY_METRIC_REF_SHORT: &str = "参考";

pub const COPY_SECTION_PLATFORMS: &str = "多平台响度归一化仿真";
pub const COPY_SECTION_PLATFORMS_HINT: &str = "点击切换试听目标并检视真峰值与有损压缩过冲";
pub const COPY_PLATFORM_SPOTIFY: &str = "Spotify 流媒体";
pub const COPY_PLATFORM_APPLE: &str = "Apple Music 声学均衡";
pub const COPY_PLATFORM_YOUTUBE: &str = "YouTube 响度归一化";
pub const COPY_PLATFORM_BROADCAST: &str = "EBU R128 广播电视";
pub const COPY_PLATFORM_CLUB_CD: &str = "舞池与实体 CD 母带";

pub const COPY_STATUS_PASS: &str = "合规通过";
pub const COPY_STATUS_WARN: &str = "余量偏紧";
pub const COPY_STATUS_FAIL: &str = "超标阻断";

pub const COPY_CODEC_SAFE: &str = "防削波安全";
pub const COPY_CODEC_TIGHT: &str = "防削波预警";
pub const COPY_CODEC_CLIP: &str = "有损削波风险";

pub const COPY_DETAIL_TARGET: &str = "目标响度";
pub const COPY_DETAIL_CEILING: &str = "真峰值上限";
pub const COPY_DETAIL_NORM_GAIN: &str = "平台增益";
pub const COPY_DETAIL_CODEC_TP: &str = "预测真峰值";
pub const COPY_DETAIL_HEADROOM: &str = "建议额外余量";

pub const COPY_SECTION_QC_ISSUES: &str = "质检超标时间点定位";
pub const COPY_SECTION_QC_EMPTY: &str = "当前专辑无超标异常，各项响度、直流偏移与相位指标均合格";
pub const COPY_QC_JUMP_BTN: &str = "定位跳转";

pub const COPY_ISSUE_TRUE_PEAK: &str = "真峰值超标";
pub const COPY_ISSUE_DC_OFFSET: &str = "直流偏移";
pub const COPY_ISSUE_PHASE_INVERSION: &str = "相位反相风险";
pub const COPY_ISSUE_EDGE_CLICK: &str = "首尾截断爆音";
pub const COPY_ISSUE_CODEC_CLIP: &str = "有损压缩防削波预警";

pub const COPY_SEVERITY_INFO: &str = "提示";
pub const COPY_SEVERITY_WARN: &str = "预警";
pub const COPY_SEVERITY_CRITICAL: &str = "超标";

pub const ALLOWED_AUDIO_UNITS: &[&str] = &["dB", "Hz", "kHz", "LU", "dBTP", "%"];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_ACC_SPECTRUM_PANEL,
    COPY_ACC_COMPLIANCE_PANEL,
    COPY_TITLE_MAIN,
    COPY_SUBTITLE_MAIN,
    COPY_BTN_LOAD_REF,
    COPY_BTN_MATCH_ON,
    COPY_BTN_MATCH_OFF,
    COPY_BTN_ONE_CLICK_MATCH,
    COPY_BTN_CODEC_ON,
    COPY_BTN_CODEC_OFF,
    COPY_BTN_RUN_SCAN,
    COPY_BTN_EXPORT_REPORT,
    COPY_REF_NONE,
    COPY_REF_PREFIX,
    COPY_PASS_RATE_PREFIX,
    COPY_SECTION_SPECTRUM,
    COPY_SECTION_SPECTRUM_HINT,
    COPY_LEGEND_CURRENT,
    COPY_LEGEND_REFERENCE,
    COPY_LEGEND_MATCH_CURVE,
    COPY_MATCH_AMOUNT_LABEL,
    COPY_METRIC_WIDTH,
    COPY_METRIC_CORRELATION,
    COPY_METRIC_PLR,
    COPY_METRIC_LRA,
    COPY_METRIC_CUR_SHORT,
    COPY_METRIC_REF_SHORT,
    COPY_SECTION_PLATFORMS,
    COPY_SECTION_PLATFORMS_HINT,
    COPY_PLATFORM_SPOTIFY,
    COPY_PLATFORM_APPLE,
    COPY_PLATFORM_YOUTUBE,
    COPY_PLATFORM_BROADCAST,
    COPY_PLATFORM_CLUB_CD,
    COPY_STATUS_PASS,
    COPY_STATUS_WARN,
    COPY_STATUS_FAIL,
    COPY_CODEC_SAFE,
    COPY_CODEC_TIGHT,
    COPY_CODEC_CLIP,
    COPY_DETAIL_TARGET,
    COPY_DETAIL_CEILING,
    COPY_DETAIL_NORM_GAIN,
    COPY_DETAIL_CODEC_TP,
    COPY_DETAIL_HEADROOM,
    COPY_SECTION_QC_ISSUES,
    COPY_SECTION_QC_EMPTY,
    COPY_QC_JUMP_BTN,
    COPY_ISSUE_TRUE_PEAK,
    COPY_ISSUE_DC_OFFSET,
    COPY_ISSUE_PHASE_INVERSION,
    COPY_ISSUE_EDGE_CLICK,
    COPY_ISSUE_CODEC_CLIP,
    COPY_SEVERITY_INFO,
    COPY_SEVERITY_WARN,
    COPY_SEVERITY_CRITICAL,
];

#[must_use]
pub fn format_db_value(db: f32) -> String {
    if db.is_finite() {
        format!("{db:+.1} dB")
    } else {
        String::from("0.0 dB")
    }
}

#[must_use]
pub fn format_loudness_target(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.1} LU")
    } else {
        String::from("-14.0 LU")
    }
}

#[must_use]
pub fn format_dbtp_value(value: f32) -> String {
    if value.is_finite() {
        format!("{value:+.1} dBTP")
    } else {
        String::from("-1.0 dBTP")
    }
}

#[must_use]
pub fn format_lu_value(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.1} LU")
    } else {
        String::from("0.0 LU")
    }
}

#[must_use]
pub fn format_percent(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{clamped:.0}%")
}

#[must_use]
pub fn format_width_percent(width: f32) -> String {
    let clamped = if width.is_finite() {
        (width.clamp(0.0, 1.0) * 100.0).round()
    } else {
        0.0
    };
    format!("{clamped:.0}%")
}

#[must_use]
pub fn format_correlation(corr: f32) -> String {
    let clamped = if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    format!("{clamped:+.2}")
}

#[must_use]
pub fn format_freq_tick(freq_hz: f32) -> String {
    if freq_hz >= 1000.0 {
        let khz = freq_hz / 1000.0;
        if (khz - khz.round()).abs() < 0.05 {
            format!("{:.0} kHz", khz.round())
        } else {
            format!("{khz:.1} kHz")
        }
    } else {
        format!("{freq_hz:.0} Hz")
    }
}

#[must_use]
pub fn format_pass_rate_badge(percent: f32) -> String {
    format!("{COPY_PASS_RATE_PREFIX} {}", format_percent(percent))
}

#[must_use]
pub fn format_reference_label(name: Option<&str>) -> String {
    match name {
        Some(raw) if !raw.trim().is_empty() => format!("{COPY_REF_PREFIX}{}", raw.trim()),
        _ => String::from(COPY_REF_NONE),
    }
}

#[must_use]
pub fn format_platform_targets(target_loudness: f32, ceiling_dbtp: f32) -> String {
    format!(
        "{} / {}",
        format_loudness_target(target_loudness),
        format_dbtp_value(ceiling_dbtp)
    )
}

#[must_use]
pub fn format_issue_count_header(count: usize) -> String {
    format!("{COPY_SECTION_QC_ISSUES}（{count} 项）")
}
