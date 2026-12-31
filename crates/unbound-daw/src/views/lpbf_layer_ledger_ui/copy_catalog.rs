pub struct LpbfLedgerCopyCatalog {
    pub panel_title: &'static str,
    pub panel_subtitle: &'static str,
    pub section_build_summary: &'static str,
    pub section_density_trend: &'static str,
    pub section_incident_timeline: &'static str,
    pub section_chain_audit: &'static str,
    pub status_pass: &'static str,
    pub status_hold_ct: &'static str,
    pub status_paused_fault: &'static str,
    pub status_scrap: &'static str,
    pub category_keyhole: &'static str,
    pub category_lof: &'static str,
    pub category_spatter: &'static str,
    pub category_recoater: &'static str,
    pub category_argon: &'static str,
    pub audit_verified: &'static str,
    pub audit_broken: &'static str,
    pub label_mean_density: &'static str,
    pub label_min_density: &'static str,
    pub label_pass_layers: &'static str,
    pub label_hold_layers: &'static str,
    pub action_export_report: &'static str,
}

pub const UI_COPY_CATALOG: LpbfLedgerCopyCatalog = LpbfLedgerCopyCatalog {
    panel_title: "逐层成形质量审计台账",
    panel_subtitle: "致密度趋势、缺陷事件与防篡改链核验",
    section_build_summary: "整版放行摘要",
    section_density_trend: "逐层致密度分布",
    section_incident_timeline: "层间缺陷事件清单",
    section_chain_audit: "哈希链完整性状态",
    status_pass: "放行通过",
    status_hold_ct: "待断层复检",
    status_paused_fault: "刮刀异常暂停",
    status_scrap: "超限判废",
    category_keyhole: "匙孔气孔簇",
    category_lof: "未熔合区域",
    category_spatter: "过量飞溅羽流",
    category_recoater: "刮刀碰擦冲击",
    category_argon: "保护气压力跌落",
    audit_verified: "审计链完整有效",
    audit_broken: "检测到历史篡改",
    label_mean_density: "平均估计致密度",
    label_min_density: "最低单层致密度",
    label_pass_layers: "正常通过层数",
    label_hold_layers: "待复检层数",
    action_export_report: "导出审计摘要",
};

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_JOB_PREFIX: &str = "成形任务";
pub const COPY_JOB_EMPTY: &str = "未指定任务";
pub const COPY_UNIT_LAYER: &str = "层";
pub const COPY_UNIT_EVENT: &str = "次";
pub const COPY_RELEASE_APPROVED: &str = "允许整版放行";
pub const COPY_RELEASE_BLOCKED: &str = "暂停放行待复核";
pub const COPY_THRESHOLD_LABEL: &str = "合格阈值";
pub const COPY_SELECTED_LAYER: &str = "当前选中层";
pub const COPY_DIGEST_PREFIX: &str = "链头摘要";
pub const COPY_DIGEST_EMPTY: &str = "暂无链头摘要";
pub const COPY_EMPTY_LAYERS: &str = "暂无逐层致密度记录";
pub const COPY_EMPTY_INCIDENTS: &str = "当前无层间缺陷事件记录";

pub const COPY_COL_SEQ_LAYER: &str = "序号 / 层号";
pub const COPY_COL_CATEGORY: &str = "缺陷类别";
pub const COPY_COL_SEVERITY: &str = "严重度评分";
pub const COPY_COL_KEYHOLE_RATIO: &str = "匙孔频带比";
pub const COPY_COL_SPATTER: &str = "飞溅计数";

pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";
pub const COPY_FOOTER_BUDGET_OVER: &str = "图元预算超限";
pub const COPY_FOOTER_COMBINED: &str = "联合上限";
pub const COPY_FOOTER_HEADROOM: &str = "主机上限";
pub const COPY_AUDIT_HINT_OK: &str = "逐层记录按顺序链式校验通过，具备可追溯放行依据";
pub const COPY_AUDIT_HINT_ERR: &str = "存在历史层摘要偏差，建议立即冻结任务并开展断层复检";
pub const COPY_DIST_TITLE: &str = "逐层处置分布占比";
pub const COPY_PAUSED_OR_SCRAP: &str = "暂停或判废层数";
