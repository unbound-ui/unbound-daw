pub const COPY_ACC_ROOT: &str = "参数映射桥接矩阵";
pub const COPY_ACC_CANVAS: &str = "参数映射桥接矩阵画布";
pub const COPY_WORKBENCH_TITLE: &str = "参数映射桥接矩阵";
pub const COPY_WORKBENCH_SUBTITLE: &str = "归一化与物理量映射曲线预览、源至目标路由与冲突限幅监控";

pub const COPY_FILTER_CONFLICTS_OFF: &str = "仅看冲突：关";
pub const COPY_FILTER_CONFLICTS_ON: &str = "仅看冲突：开";
pub const COPY_CURVE_PANEL_TITLE: &str = "映射曲线预览";
pub const COPY_CURVE_AXIS_INPUT: &str = "归一化输入";
pub const COPY_CURVE_AXIS_OUTPUT: &str = "归一化输出";
pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_LOG: &str = "对数";
pub const COPY_CURVE_EXP: &str = "指数";
pub const COPY_CURVE_STEPPED: &str = "阶梯";

pub const COPY_COL_SOURCE: &str = "映射源";
pub const COPY_COL_TARGET: &str = "映射目标";
pub const COPY_COL_CURVE: &str = "曲线";
pub const COPY_COL_VALUE: &str = "归一化值";
pub const COPY_COL_PHYSICAL: &str = "物理量";
pub const COPY_COL_STATUS: &str = "状态";
pub const COPY_COL_ACTIONS: &str = "操作";

pub const COPY_BADGE_NORMAL: &str = "正常";
pub const COPY_BADGE_CLAMPED: &str = "限幅";
pub const COPY_BADGE_CONFLICT: &str = "冲突";
pub const COPY_BADGE_LOCKED: &str = "锁定";
pub const COPY_BADGE_BYPASSED: &str = "旁路";

pub const COPY_BTN_LOCK: &str = "锁定";
pub const COPY_BTN_UNLOCK: &str = "解锁";
pub const COPY_BTN_BYPASS: &str = "旁路";
pub const COPY_BTN_ENABLE: &str = "启用";

pub const COPY_EMPTY_ROWS: &str = "暂无参数映射绑定记录";
pub const COPY_EMPTY_CONFLICTS: &str = "当前无冲突绑定项";
pub const COPY_FOOTER_PREFIX: &str = "绑定总览";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("acc_root", COPY_ACC_ROOT),
    ("acc_canvas", COPY_ACC_CANVAS),
    ("workbench_title", COPY_WORKBENCH_TITLE),
    ("workbench_subtitle", COPY_WORKBENCH_SUBTITLE),
    ("filter_conflicts_off", COPY_FILTER_CONFLICTS_OFF),
    ("filter_conflicts_on", COPY_FILTER_CONFLICTS_ON),
    ("curve_panel_title", COPY_CURVE_PANEL_TITLE),
    ("curve_axis_input", COPY_CURVE_AXIS_INPUT),
    ("curve_axis_output", COPY_CURVE_AXIS_OUTPUT),
    ("curve_linear", COPY_CURVE_LINEAR),
    ("curve_log", COPY_CURVE_LOG),
    ("curve_exp", COPY_CURVE_EXP),
    ("curve_stepped", COPY_CURVE_STEPPED),
    ("col_source", COPY_COL_SOURCE),
    ("col_target", COPY_COL_TARGET),
    ("col_curve", COPY_COL_CURVE),
    ("col_value", COPY_COL_VALUE),
    ("col_physical", COPY_COL_PHYSICAL),
    ("col_status", COPY_COL_STATUS),
    ("col_actions", COPY_COL_ACTIONS),
    ("badge_normal", COPY_BADGE_NORMAL),
    ("badge_clamped", COPY_BADGE_CLAMPED),
    ("badge_conflict", COPY_BADGE_CONFLICT),
    ("badge_locked", COPY_BADGE_LOCKED),
    ("badge_bypassed", COPY_BADGE_BYPASSED),
    ("btn_lock", COPY_BTN_LOCK),
    ("btn_unlock", COPY_BTN_UNLOCK),
    ("btn_bypass", COPY_BTN_BYPASS),
    ("btn_enable", COPY_BTN_ENABLE),
    ("empty_rows", COPY_EMPTY_ROWS),
    ("empty_conflicts", COPY_EMPTY_CONFLICTS),
    ("footer_prefix", COPY_FOOTER_PREFIX),
];

#[must_use]
pub fn format_row_summary_zh(total: usize, visible: usize, conflicts: usize) -> String {
    format!("{COPY_FOOTER_PREFIX}：共 {total} 项，当前显示 {visible} 项，冲突 {conflicts} 项")
}

#[must_use]
pub fn format_clamped_count_zh(clamped: usize) -> String {
    format!("限幅告警：{clamped} 项")
}

#[must_use]
pub fn format_selected_binding_zh(binding_id: Option<u32>) -> String {
    match binding_id {
        Some(id) => format!("当前选中绑定编号：{id}"),
        None => String::from("当前未选中绑定项"),
    }
}
