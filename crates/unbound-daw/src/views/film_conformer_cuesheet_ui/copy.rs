use unbound_daw_core::film_hitpoint_solver::CueUsageKind;

pub const COPY_PANEL_TITLE: &str = "影视配乐自动配速对比台与曲目导出管理";
pub const COPY_PANEL_SUBTITLE: &str =
    "前五名智能速度方案比对 · 影视曲目清单 · 剪辑表与版权合规校验";
pub const COPY_FOOTER_HINT: &str =
    "点击候选行可预览细节，点击采纳按钮可即时同步至当前曲目并刷新导出预览";

pub const COPY_ACC_PANEL_ROOT: &str = "影视配乐自动配速与曲目导出面板";
pub const COPY_ACC_CONFORMER_TABLE: &str = "自动配速前五名候选方案对比表";
pub const COPY_ACC_CUESHEET_PANEL: &str = "影视曲目清单与合规导出预览区";

pub const COPY_SECTION_CONFORMER: &str = "自动配速候选方案对比（前五名）";
pub const COPY_SECTION_CUESHEET: &str = "影视曲目清单与版权核验";
pub const COPY_SECTION_EXPORT_PREVIEW: &str = "导出格式与实时合规预览";

pub const COPY_COL_RANK: &str = "排名";
pub const COPY_COL_BPM: &str = "速度 (BPM)";
pub const COPY_COL_METER: &str = "拍号";
pub const COPY_COL_MAX_ERR: &str = "最大偏差";
pub const COPY_COL_MEAN_ERR: &str = "平均偏差";
pub const COPY_COL_DOWNBEAT: &str = "重拍命中";
pub const COPY_COL_SCORE: &str = "匹配度";
pub const COPY_COL_ACTION: &str = "采纳操作";

pub const COPY_BTN_ADOPT: &str = "一键采纳";
pub const COPY_BTN_ADOPTED: &str = "已采纳";
pub const COPY_BTN_REFRESH_EXPORT: &str = "刷新导出预览";
pub const COPY_EMPTY_CONFORMER: &str = "暂无自动配速候选方案，请先添加画音同步定位点";
pub const COPY_EMPTY_CUESHEET: &str = "当前场次暂无曲目记录，请添加配乐段落后导出";

pub const COPY_CUE_COL_NUM: &str = "编号";
pub const COPY_CUE_COL_TITLE: &str = "曲目标题";
pub const COPY_CUE_COL_START: &str = "起始时间码";
pub const COPY_CUE_COL_END: &str = "结束时间码";
pub const COPY_CUE_COL_DUR: &str = "时长";
pub const COPY_CUE_COL_TEMPO: &str = "速度/拍号";
pub const COPY_CUE_COL_USAGE: &str = "用途";
pub const COPY_CUE_COL_RIGHTS: &str = "版权占比";

pub const COPY_FMT_EDL: &str = "CMX3600 剪辑表 (EDL)";
pub const COPY_FMT_CSV: &str = "曲目表格 (CSV)";
pub const COPY_FMT_MD: &str = "审阅清单 (Markdown)";

pub const COPY_TC_MODE_NDF: &str = "非丢帧 (NDF)";
pub const COPY_TC_MODE_DF: &str = "丢帧 (DF)";

pub const COPY_COMPLIANCE_PASS: &str = "合规通过";
pub const COPY_COMPLIANCE_WARN: &str = "建议复核";
pub const COPY_COMPLIANCE_FAIL: &str = "存在异常";

pub const COPY_CHECK_SCHEMA: &str = "清单结构";
pub const COPY_CHECK_RIGHTS: &str = "版权分成";
pub const COPY_CHECK_TIMECODE: &str = "时间码序";
pub const COPY_CHECK_EXPORT: &str = "导出编码";

pub const COPY_LABEL_TOTAL_DURATION: &str = "配乐总时长";
pub const COPY_LABEL_ADOPTED_SUMMARY: &str = "当前采纳方案";
pub const COPY_LABEL_UNADOPTED_HINT: &str = "尚未采纳配速方案";
pub const COPY_LABEL_PREVIEW_LINES: &str = "标准输出预览";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_CONFORMER_TABLE,
    COPY_ACC_CUESHEET_PANEL,
    COPY_SECTION_CONFORMER,
    COPY_SECTION_CUESHEET,
    COPY_SECTION_EXPORT_PREVIEW,
    COPY_COL_RANK,
    COPY_COL_BPM,
    COPY_COL_METER,
    COPY_COL_MAX_ERR,
    COPY_COL_MEAN_ERR,
    COPY_COL_DOWNBEAT,
    COPY_COL_SCORE,
    COPY_COL_ACTION,
    COPY_BTN_ADOPT,
    COPY_BTN_ADOPTED,
    COPY_BTN_REFRESH_EXPORT,
    COPY_EMPTY_CONFORMER,
    COPY_EMPTY_CUESHEET,
    COPY_CUE_COL_NUM,
    COPY_CUE_COL_TITLE,
    COPY_CUE_COL_START,
    COPY_CUE_COL_END,
    COPY_CUE_COL_DUR,
    COPY_CUE_COL_TEMPO,
    COPY_CUE_COL_USAGE,
    COPY_CUE_COL_RIGHTS,
    COPY_FMT_EDL,
    COPY_FMT_CSV,
    COPY_FMT_MD,
    COPY_TC_MODE_NDF,
    COPY_TC_MODE_DF,
    COPY_COMPLIANCE_PASS,
    COPY_COMPLIANCE_WARN,
    COPY_COMPLIANCE_FAIL,
    COPY_CHECK_SCHEMA,
    COPY_CHECK_RIGHTS,
    COPY_CHECK_TIMECODE,
    COPY_CHECK_EXPORT,
    COPY_LABEL_TOTAL_DURATION,
    COPY_LABEL_ADOPTED_SUMMARY,
    COPY_LABEL_UNADOPTED_HINT,
    COPY_LABEL_PREVIEW_LINES,
];

#[must_use]
pub fn format_bpm_readout(bpm: f64) -> String {
    if !bpm.is_finite() || bpm <= 0.0 {
        return "--.-".to_owned();
    }
    format!("{bpm:.2}")
}

#[must_use]
pub fn format_deviation_ms(ms: f64) -> String {
    if !ms.is_finite() {
        return "-- ms".to_owned();
    }
    format!("{:.1} ms", ms.abs())
}

#[must_use]
pub fn format_downbeat_ratio(hits: usize, total: usize) -> String {
    format!("{hits}/{total}")
}

#[must_use]
pub fn format_score_percent(score_norm: f32) -> String {
    if !score_norm.is_finite() {
        return "0%".to_owned();
    }
    let pct = (score_norm.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("{pct}%")
}

#[must_use]
pub fn format_frame_rate_badge(frame_rate: f64, drop_frame: bool) -> String {
    let mode = if drop_frame { "丢帧" } else { "非丢帧" };
    if !frame_rate.is_finite() || frame_rate <= 0.0 {
        return format!("-- fps · {mode}");
    }
    format!("{frame_rate:.3} fps · {mode}")
}

#[must_use]
pub const fn usage_label_zh(usage: CueUsageKind) -> &'static str {
    match usage {
        CueUsageKind::BackgroundInstrumental => "背景器乐 (BI)",
        CueUsageKind::BackgroundVocal => "背景人声 (BV)",
        CueUsageKind::VisualInstrumental => "画面器乐 (VI)",
        CueUsageKind::VisualVocal => "画面人声 (VV)",
        CueUsageKind::MainTitle => "片头主题 (MT)",
        CueUsageKind::EndTitle => "片尾主题 (ET)",
        CueUsageKind::Logo => "厂标音乐 (LG)",
    }
}

#[must_use]
pub const fn compliance_status_label_zh(code: u8) -> &'static str {
    match code {
        0 => COPY_COMPLIANCE_PASS,
        1 => COPY_COMPLIANCE_WARN,
        _ => COPY_COMPLIANCE_FAIL,
    }
}
