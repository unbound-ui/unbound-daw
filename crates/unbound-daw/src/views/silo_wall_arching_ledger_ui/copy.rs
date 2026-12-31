pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "粮仓仓壁结拱与流动失稳台账"),
    ("filter_all", "全部监测记录"),
    ("filter_cohesion", "结露关注及以上"),
    ("filter_warning", "结拱预警及以上"),
    ("filter_halt", "仅看停卸疏通"),
    ("col_zone", "仓体区域"),
    ("col_phase", "作业阶段"),
    ("col_stick_slip", "黏滑脉冲率"),
    ("col_asymmetry", "侧压不平衡比"),
    ("col_grade", "风险等级"),
    ("action_aeration", "启动通风调湿"),
    ("action_halt", "确认停卸疏通"),
    ("action_export_csv", "导出安全台账"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无仓壁微震告警记录"),
];

pub const COPY_PANEL_TITLE: &str = "粮仓仓壁结拱与流动失稳台账";
pub const COPY_FILTER_ALL: &str = "全部监测记录";
pub const COPY_FILTER_COHESION: &str = "结露关注及以上";
pub const COPY_FILTER_WARNING: &str = "结拱预警及以上";
pub const COPY_FILTER_HALT: &str = "仅看停卸疏通";
pub const COPY_COL_ZONE: &str = "仓体区域";
pub const COPY_COL_PHASE: &str = "作业阶段";
pub const COPY_COL_STICK_SLIP: &str = "黏滑脉冲率";
pub const COPY_COL_ASYMMETRY: &str = "侧压不平衡比";
pub const COPY_COL_GRADE: &str = "风险等级";
pub const COPY_ACTION_AERATION: &str = "启动通风调湿";
pub const COPY_ACTION_HALT: &str = "确认停卸疏通";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出安全台账";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验摘要";
pub const COPY_EMPTY_ROWS: &str = "当前筛选条件下无仓壁微震告警记录";

pub const COPY_KPI_TOTAL: &str = "监测总数";
pub const COPY_KPI_COHESION: &str = "结露关注";
pub const COPY_KPI_WARNING: &str = "结拱预警";
pub const COPY_KPI_HALT: &str = "停卸疏通";
pub const COPY_GRADE_NOMINAL: &str = "流动畅通";
pub const COPY_GRADE_COHESION: &str = "结露关注";
pub const COPY_GRADE_WARNING: &str = "结拱预警";
pub const COPY_GRADE_HALT: &str = "停卸疏通";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";
pub const COPY_NO_SELECTION: &str = "未选中记录";
pub const COPY_SELECTED_PREFIX: &str = "已选记录编号：";
pub const COPY_DEPOT_PREFIX: &str = "粮库编号：";
pub const COPY_CHECKSUM_PENDING: &str = "待校验";
pub const COPY_UNIT_PER_MIN: &str = "次/分";
pub const COPY_UNIT_RECORD: &str = "条";
pub const COPY_FOOTER_SHOWN_PREFIX: &str = "显示 ";
pub const COPY_FOOTER_OF_PREFIX: &str = " / 共 ";
pub const COPY_FOOTER_BUDGET_PREFIX: &str = "图元预算：";
pub const COPY_EMPTY_HINT: &str = "可切换筛选条件或等待仓壁微震传感器回传新记录";
pub const COPY_HALT_TAG: &str = "急停";
pub const COPY_PHASE_STATIC: &str = "静置储粮";
pub const COPY_PHASE_LOADING: &str = "入仓装粮";
pub const COPY_PHASE_FUNNEL: &str = "漏斗流卸料";
pub const COPY_PHASE_MASS: &str = "整体流卸料";

pub fn lookup_copy(key: &str) -> &'static str {
    for (entry_key, entry_val) in UI_COPY_CATALOG {
        if *entry_key == key {
            return entry_val;
        }
    }
    COPY_PANEL_TITLE
}
