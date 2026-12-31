pub const COPY_PANEL_TITLE: &str = "固井井段质量评价与完井验收台账";
pub const COPY_FILTER_ALL: &str = "全部固井井段";
pub const COPY_FILTER_QUALIFIED: &str = "仅看合格及以上";
pub const COPY_FILTER_MICROANNULUS: &str = "微环隙与异常";
pub const COPY_FILTER_CHANNELING: &str = "仅看窜槽不合格";
pub const COPY_COL_ZONE: &str = "目的层段";
pub const COPY_COL_DEPTH_SPAN: &str = "井深区间";
pub const COPY_COL_BOND_INDEX: &str = "胶结指数";
pub const COPY_COL_VDL_FORMATION: &str = "地层波清晰度";
pub const COPY_COL_GRADE: &str = "固井评级";
pub const COPY_ACTION_ACCEPT: &str = "签认允许射孔";
pub const COPY_ACTION_SQUEEZE: &str = "下达挤水泥补救";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出固井验收表";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验摘要";
pub const COPY_EMPTY_ROWS: &str = "当前筛选条件下无固井井段验收记录";

pub const COPY_SUBTITLE_DEFAULT: &str = "双界面声波变密度胶结评级与完井射孔签认流转台账";
pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HC: &str = "高对比度";
pub const COPY_KPI_TOTAL_ZONES: &str = "纳管评价井段";
pub const COPY_KPI_QUALIFIED_RATE: &str = "双界面合格率";
pub const COPY_KPI_REMEDIATION: &str = "待挤水泥补救";
pub const COPY_KPI_MEAN_BI: &str = "平均胶结指数";
pub const COPY_KPI_UNIT_SEG: &str = "段";
pub const COPY_KPI_SUB_TOTAL: &str = "全井段声波变密度台账";
pub const COPY_KPI_SUB_QUALIFIED: &str = "一二界面均达封隔门限";
pub const COPY_KPI_SUB_REMEDIATION: &str = "微环隙或窜槽风险处置";
pub const COPY_KPI_SUB_MEAN_BI: &str = "套管第一界面衰减折算";
pub const COPY_COL_INTERFACES: &str = "双界面状态";
pub const COPY_COL_ACTION_STATUS: &str = "处置建议";
pub const COPY_IFACE_BOTH_OK: &str = "一优二优";
pub const COPY_IFACE_FIRST_OK: &str = "一良二弱";
pub const COPY_IFACE_MICRO: &str = "微环隙疑";
pub const COPY_IFACE_POOR: &str = "窜槽告警";
pub const COPY_STATUS_READY: &str = "可签认射孔";
pub const COPY_STATUS_RELOG: &str = "加压复测";
pub const COPY_STATUS_SQUEEZE: &str = "挤水泥补救";
pub const COPY_DETAIL_HEADING: &str = "当前选中井段完井签认详情";
pub const COPY_DETAIL_NONE: &str = "未选中具体井段，点击台账行查看双界面胶结与签认建议";
pub const COPY_FOOTER_BUDGET: &str = "图元预算：";
pub const COPY_FOOTER_VISIBLE: &str = "当前显示：";
pub const COPY_EMPTY_HINT: &str = "请切换上方固井评级筛选条件，或等待测井数据导入后重新评价";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("filter_all", COPY_FILTER_ALL),
    ("filter_qualified", COPY_FILTER_QUALIFIED),
    ("filter_microannulus", COPY_FILTER_MICROANNULUS),
    ("filter_channeling", COPY_FILTER_CHANNELING),
    ("col_zone", COPY_COL_ZONE),
    ("col_depth_span", COPY_COL_DEPTH_SPAN),
    ("col_bond_index", COPY_COL_BOND_INDEX),
    ("col_vdl_formation", COPY_COL_VDL_FORMATION),
    ("col_grade", COPY_COL_GRADE),
    ("action_accept", COPY_ACTION_ACCEPT),
    ("action_squeeze", COPY_ACTION_SQUEEZE),
    ("action_export_csv", COPY_ACTION_EXPORT_CSV),
    ("label_checksum", COPY_LABEL_CHECKSUM),
    ("empty_rows", COPY_EMPTY_ROWS),
];
