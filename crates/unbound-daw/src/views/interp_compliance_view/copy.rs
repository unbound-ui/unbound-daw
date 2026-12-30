use crate::views::interp_compliance_view::state::ComplianceBadgeLevel;

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "ISO 20109 声暴露安全与合规质检看板"),
    ("exposure_section", "译员耳机 8 小时声暴露剂量"),
    ("shock_section", "防声震峰值保护与拦截统计"),
    ("latency_section", "中继链路端到端延迟预算"),
    ("crosstalk_section", "通道串扰与信噪比验收"),
    ("status_pass", "合规通过"),
    ("status_warn", "临近预警"),
    ("status_fail", "超出红线"),
    ("export_csv", "导出合规验收报表"),
    ("empty_telemetry", "暂无译员间声学遥测数据"),
    ("col_booth", "译员间"),
    ("col_exposure", "8h 声暴露剂量"),
    ("col_peak", "防声震峰值"),
    ("col_suppressed", "拦截次数"),
    ("col_latency", "中继延迟"),
    ("col_crosstalk", "串扰隔离"),
    ("col_status", "合规状态"),
    ("card_exposure_limit", "限值"),
    ("card_shock_limit", "峰值红线"),
    ("card_latency_budget", "延迟上限"),
    ("card_crosstalk_min", "隔离门限"),
    (
        "footer_standard",
        "依据 ISO 20109 / ISO 20108 / IEC 60914 实时审计",
    ),
];

#[must_use]
pub fn lookup_copy(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, v)| *v)
}

#[must_use]
pub const fn badge_level_label(level: ComplianceBadgeLevel) -> &'static str {
    match level {
        ComplianceBadgeLevel::Pass => "合规通过",
        ComplianceBadgeLevel::Warning => "临近预警",
        ComplianceBadgeLevel::Violation => "超出红线",
    }
}

#[must_use]
pub fn format_summary_counts(pass: usize, warn: usize, violation: usize) -> String {
    format!("通过 {pass} · 预警 {warn} · 超限 {violation}")
}

#[must_use]
pub fn format_exposure_value(leq_8h_dba: f32, dose_percent: f32) -> String {
    let leq = if leq_8h_dba.is_finite() {
        leq_8h_dba
    } else {
        0.0
    };
    let dose = if dose_percent.is_finite() {
        dose_percent.max(0.0)
    } else {
        0.0
    };
    format!("{leq:.1} dBA / {dose:.0}%")
}

#[must_use]
pub fn format_peak_dbspl(max_peak_dbspl: f32) -> String {
    let peak = if max_peak_dbspl.is_finite() {
        max_peak_dbspl
    } else {
        0.0
    };
    format!("{peak:.1} dBSPL")
}

#[must_use]
pub fn format_suppressed_count(count: u32) -> String {
    format!("{count} 次")
}

#[must_use]
pub fn format_latency_ms(latency_ms: f32) -> String {
    let latency = if latency_ms.is_finite() {
        latency_ms.max(0.0)
    } else {
        0.0
    };
    format!("{latency:.1} ms")
}

#[must_use]
pub fn format_crosstalk_db(isolation_db: f32) -> String {
    let isolation = if isolation_db.is_finite() {
        isolation_db.max(0.0)
    } else {
        0.0
    };
    format!("{isolation:.1} dB")
}

#[must_use]
pub fn format_limit_dba(limit_dba: f32) -> String {
    format!("限值 {:.1} dBA", limit_dba.max(0.0))
}

#[must_use]
pub fn format_limit_dbspl(limit_dbspl: f32) -> String {
    format!("峰值红线 {:.1} dBSPL", limit_dbspl.max(0.0))
}

#[must_use]
pub fn format_limit_latency(budget_ms: f32) -> String {
    format!("延迟上限 {:.1} ms", budget_ms.max(0.0))
}

#[must_use]
pub fn format_crosstalk_floor() -> String {
    "隔离门限 >= 70.0 dB".to_string()
}

#[must_use]
pub fn format_footer_budget(used: usize, max_budget: usize, theme_name: &str) -> String {
    format!("主题：{theme_name} · 图元 {used}/{max_budget}")
}
