pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "冲击地压防冲卸压与处置台账"),
    ("filter_all", "全部处置记录"),
    ("filter_pending", "待派单处置"),
    ("filter_executing", "井下执行中"),
    ("filter_verified", "已复核闭环"),
    ("col_sector", "采掘区域"),
    ("col_measure", "防冲措施"),
    ("col_energy", "触发能量"),
    ("col_status", "处置状态"),
    ("col_chain_hash", "链式校验"),
    ("action_dispatch", "确认下发卸压单"),
    ("action_verify", "复核效果并闭环"),
    ("action_export_csv", "导出防冲台账"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无防冲处置记录"),
];

pub const COPY_PANEL_TITLE: &str = "冲击地压防冲卸压与处置台账";
pub const COPY_FILTER_ALL: &str = "全部处置记录";
pub const COPY_FILTER_PENDING: &str = "待派单处置";
pub const COPY_FILTER_EXECUTING: &str = "井下执行中";
pub const COPY_FILTER_VERIFIED: &str = "已复核闭环";
pub const COPY_COL_SECTOR: &str = "采掘区域";
pub const COPY_COL_MEASURE: &str = "防冲措施";
pub const COPY_COL_ENERGY: &str = "触发能量";
pub const COPY_COL_STATUS: &str = "处置状态";
pub const COPY_COL_CHAIN_HASH: &str = "链式校验";
pub const COPY_ACTION_DISPATCH: &str = "确认下发卸压单";
pub const COPY_ACTION_VERIFY: &str = "复核效果并闭环";
pub const COPY_ACTION_EXPORT_CSV: &str = "导出防冲台账";
pub const COPY_LABEL_CHECKSUM: &str = "台账校验摘要";
pub const COPY_EMPTY_ROWS: &str = "当前筛选条件下无防冲处置记录";

pub const COPY_KPI_TOTAL: &str = "处置总数";
pub const COPY_KPI_PENDING: &str = "待派单处置";
pub const COPY_KPI_EXECUTING: &str = "井下执行中";
pub const COPY_KPI_VERIFIED: &str = "已复核闭环";

pub const COPY_CHAIN_VALID: &str = "校验通过";
pub const COPY_CHAIN_BROKEN: &str = "校验异常";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";
pub const COPY_WORKFACE_PREFIX: &str = "工作面：";
pub const COPY_NO_SELECTION: &str = "未选中处置记录";
pub const COPY_SELECTED_PREFIX: &str = "已选记录编号：";
pub const COPY_CHECKSUM_PENDING: &str = "待校验";
pub const COPY_UNIT_JOULE: &str = "焦耳";
pub const COPY_UNIT_KILOJOULE: &str = "千焦";
pub const COPY_UNIT_MEGAJOULE: &str = "兆焦";
pub const COPY_UNIT_RECORD: &str = "条";
pub const COPY_FOOTER_SHOWN_PREFIX: &str = "显示 ";
pub const COPY_FOOTER_OF_PREFIX: &str = " / 共 ";
pub const COPY_FOOTER_BUDGET_PREFIX: &str = "图元预算：";
pub const COPY_EMPTY_HINT: &str = "可切换筛选条件或等待微震监测链路同步新处置记录";

pub const COPY_MEASURE_LARGE_DIAMETER: &str = "大直径钻孔卸压";
pub const COPY_MEASURE_BLAST_RELIEF: &str = "煤层深孔爆破卸压";
pub const COPY_MEASURE_WATER_INJECT: &str = "高压注水软化煤体";
pub const COPY_MEASURE_ROOF_PRESPLIT: &str = "顶板深孔预裂切顶";

pub fn lookup_copy(key: &str) -> &'static str {
    for (entry_key, entry_val) in UI_COPY_CATALOG {
        if *entry_key == key {
            return entry_val;
        }
    }
    COPY_PANEL_TITLE
}
