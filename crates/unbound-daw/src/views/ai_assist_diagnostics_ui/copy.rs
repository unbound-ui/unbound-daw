pub const COPY_PANEL_TITLE: &str = "白盒混音诊断控制台";
pub const COPY_PANEL_SUBTITLE: &str = "本地规则引擎实时分析 · 参数微调预览与一键暂存回滚";
pub const COPY_ACC_ROOT: &str = "白盒混音诊断面板";
pub const COPY_ACC_CANVAS: &str = "白盒混音诊断画布";
pub const COPY_RULESET_PREFIX: &str = "规则集";
pub const COPY_SUPPRESSED_PREFIX: &str = "已抑制";

pub const COPY_FILTER_CRITICAL: &str = "严重";
pub const COPY_FILTER_WARN: &str = "警告";
pub const COPY_FILTER_INFO: &str = "提示";

pub const COPY_SECTION_FINDINGS: &str = "诊断建议列表";
pub const COPY_SECTION_EVIDENCE: &str = "证据链与参数微调预览";
pub const COPY_SECTION_DELTAS: &str = "待应用参数变更";
pub const COPY_EMPTY_FINDINGS: &str = "当前筛选条件下暂无诊断建议";
pub const COPY_EMPTY_SELECTION: &str = "请选择一条诊断建议以查看证据链";
pub const COPY_EMPTY_EVIDENCE: &str = "暂无附加证据明细";
pub const COPY_EMPTY_DELTAS: &str = "暂无参数微调项";

pub const COPY_BADGE_STAGED: &str = "已暂存";
pub const COPY_BADGE_UNSTAGED: &str = "未暂存";
pub const COPY_CONFIDENCE_LABEL: &str = "置信度";
pub const COPY_DELTA_COUNT_PREFIX: &str = "微调项";
pub const COPY_EVIDENCE_EXPANDED: &str = "已展开证据";
pub const COPY_EVIDENCE_COLLAPSED: &str = "已折叠证据";
pub const COPY_HIDDEN_MORE_PREFIX: &str = "另有";
pub const COPY_HIDDEN_MORE_SUFFIX: &str = "条建议已折叠";

pub const COPY_FOOTER_STAGED_PREFIX: &str = "已暂存";
pub const COPY_FOOTER_VISIBLE_PREFIX: &str = "当前可见";
pub const COPY_FOOTER_UNIT: &str = "条";
pub const COPY_BTN_STAGE_ALL: &str = "暂存全部可见";
pub const COPY_BTN_CLEAR_STAGED: &str = "清空已暂存";
pub const COPY_BTN_ROLLBACK_READY: &str = "支持一键回滚";

pub const COPY_SEVERITY_CRITICAL: &str = "严重";
pub const COPY_SEVERITY_WARN: &str = "警告";
pub const COPY_SEVERITY_INFO: &str = "提示";

pub const COPY_TRACK_LABEL_DEFAULT: &str = "总线";
pub const COPY_DELTA_ARROW: &str = "→";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("panel_subtitle", COPY_PANEL_SUBTITLE),
    ("acc_root", COPY_ACC_ROOT),
    ("acc_canvas", COPY_ACC_CANVAS),
    ("ruleset_prefix", COPY_RULESET_PREFIX),
    ("suppressed_prefix", COPY_SUPPRESSED_PREFIX),
    ("filter_critical", COPY_FILTER_CRITICAL),
    ("filter_warn", COPY_FILTER_WARN),
    ("filter_info", COPY_FILTER_INFO),
    ("section_findings", COPY_SECTION_FINDINGS),
    ("section_evidence", COPY_SECTION_EVIDENCE),
    ("section_deltas", COPY_SECTION_DELTAS),
    ("empty_findings", COPY_EMPTY_FINDINGS),
    ("empty_selection", COPY_EMPTY_SELECTION),
    ("empty_evidence", COPY_EMPTY_EVIDENCE),
    ("empty_deltas", COPY_EMPTY_DELTAS),
    ("badge_staged", COPY_BADGE_STAGED),
    ("badge_unstaged", COPY_BADGE_UNSTAGED),
    ("confidence_label", COPY_CONFIDENCE_LABEL),
    ("delta_count_prefix", COPY_DELTA_COUNT_PREFIX),
    ("evidence_expanded", COPY_EVIDENCE_EXPANDED),
    ("evidence_collapsed", COPY_EVIDENCE_COLLAPSED),
    ("hidden_more_prefix", COPY_HIDDEN_MORE_PREFIX),
    ("hidden_more_suffix", COPY_HIDDEN_MORE_SUFFIX),
    ("footer_staged_prefix", COPY_FOOTER_STAGED_PREFIX),
    ("footer_visible_prefix", COPY_FOOTER_VISIBLE_PREFIX),
    ("footer_unit", COPY_FOOTER_UNIT),
    ("btn_stage_all", COPY_BTN_STAGE_ALL),
    ("btn_clear_staged", COPY_BTN_CLEAR_STAGED),
    ("btn_rollback_ready", COPY_BTN_ROLLBACK_READY),
    ("severity_critical", COPY_SEVERITY_CRITICAL),
    ("severity_warn", COPY_SEVERITY_WARN),
    ("severity_info", COPY_SEVERITY_INFO),
    ("track_label_default", COPY_TRACK_LABEL_DEFAULT),
];

#[must_use]
pub const fn severity_label(severity_rank: u8) -> &'static str {
    match severity_rank {
        2.. => COPY_SEVERITY_CRITICAL,
        1 => COPY_SEVERITY_WARN,
        _ => COPY_SEVERITY_INFO,
    }
}

#[must_use]
pub fn format_ruleset_badge(version: &str) -> String {
    format!("{COPY_RULESET_PREFIX} {version}")
}

#[must_use]
pub fn format_suppressed_badge(count: usize) -> String {
    format!("{COPY_SUPPRESSED_PREFIX} {count} {COPY_FOOTER_UNIT}")
}

#[must_use]
pub fn format_confidence_text(percent: u8) -> String {
    format!("{COPY_CONFIDENCE_LABEL} {percent}%")
}

#[must_use]
pub fn format_delta_count_text(count: usize) -> String {
    format!("{COPY_DELTA_COUNT_PREFIX} {count}")
}

#[must_use]
pub fn format_footer_summary(staged: usize, visible: usize, suppressed: usize) -> String {
    format!(
        "{COPY_FOOTER_STAGED_PREFIX} {staged} {COPY_FOOTER_UNIT} · {COPY_FOOTER_VISIBLE_PREFIX} {visible} {COPY_FOOTER_UNIT} · {COPY_SUPPRESSED_PREFIX} {suppressed} {COPY_FOOTER_UNIT} · {COPY_BTN_ROLLBACK_READY}"
    )
}

#[must_use]
pub fn format_hidden_more(count: usize) -> String {
    format!("{COPY_HIDDEN_MORE_PREFIX} {count} {COPY_HIDDEN_MORE_SUFFIX}")
}
