pub const COPY_TITLE: &str = "冰架崩解预警与融冰通量审计台账";
pub const COPY_SUBTITLE: &str = "淡水径流累计 · 分级预警确认 · FNV-1a 校验";
pub const COPY_COL_TIME: &str = "时间（s）";
pub const COPY_COL_CATEGORY: &str = "审计类别";
pub const COPY_COL_LEVEL: &str = "预警等级";
pub const COPY_COL_FLUX: &str = "融冰通量（kg/m²·s）";
pub const COPY_COL_ACK: &str = "确认状态";
pub const COPY_LEVEL_NORMAL: &str = "常态观测";
pub const COPY_LEVEL_ACCEL: &str = "裂隙加速";
pub const COPY_LEVEL_ADVISORY: &str = "崩解前兆注意";
pub const COPY_LEVEL_IMMINENT: &str = "临近崩解警报";
pub const COPY_ACK_YES: &str = "已确认";
pub const COPY_ACK_NO: &str = "待确认";
pub const COPY_SUMMARY_TOTAL: &str = "台账总条数";
pub const COPY_SUMMARY_UNACK: &str = "未确认警报";
pub const COPY_SUMMARY_RUNOFF: &str = "累计淡水径流（m³）";
pub const COPY_SUMMARY_MEAN_FLUX: &str = "平均融冰通量（kg/m²·s）";
pub const COPY_CHECKSUM_OK: &str = "校验一致";
pub const COPY_CHECKSUM_ERR: &str = "校验异常";
pub const COPY_EMPTY_LEDGER: &str = "暂无崩解预警或融冰审计记录";
pub const COPY_DEFAULT_SHELF: &str = "未命名冰架监测区";
pub const COPY_SECTION_TABLE: &str = "崩解预警与融冰审计明细";
pub const COPY_SECTION_FOOTER: &str = "台账完整性与预警处置汇总";
pub const COPY_UNIT_ENTRY: &str = "条";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("subtitle", COPY_SUBTITLE),
    ("col_time", COPY_COL_TIME),
    ("col_category", COPY_COL_CATEGORY),
    ("col_level", COPY_COL_LEVEL),
    ("col_flux", COPY_COL_FLUX),
    ("col_ack", COPY_COL_ACK),
    ("level_normal", COPY_LEVEL_NORMAL),
    ("level_accel", COPY_LEVEL_ACCEL),
    ("level_advisory", COPY_LEVEL_ADVISORY),
    ("level_imminent", COPY_LEVEL_IMMINENT),
    ("ack_yes", COPY_ACK_YES),
    ("ack_no", COPY_ACK_NO),
    ("summary_total", COPY_SUMMARY_TOTAL),
    ("summary_unack", COPY_SUMMARY_UNACK),
    ("summary_runoff", COPY_SUMMARY_RUNOFF),
    ("checksum_ok", COPY_CHECKSUM_OK),
    ("checksum_err", COPY_CHECKSUM_ERR),
    ("empty_ledger", COPY_EMPTY_LEDGER),
];

#[must_use]
pub fn copy_value(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
