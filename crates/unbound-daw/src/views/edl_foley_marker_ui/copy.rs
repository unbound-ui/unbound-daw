use crate::views::edl_foley_marker_ui::state::MarkerFilterKind;

pub const COPY_PANEL_TITLE: &str = "场记差异比对与拟音标记台";
pub const COPY_PANEL_SUBTITLE: &str = "锁画差异核对 · 源与录制时间码对齐 · 拟音层分类确认";
pub const COPY_FOOTER_HINT: &str = "切换筛选可聚焦待确认拟音层，全部对齐并确认后可执行导出预检";

pub const COPY_ACC_PANEL_ROOT: &str = "场记差异表与拟音标记面板";
pub const COPY_ACC_CONFORM_TABLE: &str = "锁画差异比对与时间码对齐表";
pub const COPY_ACC_MARKER_PANEL: &str = "拟音层标记条与确认列表";

pub const COPY_SECTION_CONFORM: &str = "场记差异与时间码对齐";
pub const COPY_SECTION_MARKERS: &str = "拟音层标记清单";
pub const COPY_SECTION_STRIP: &str = "拟音标记时间轴分布条";

pub const COPY_COL_EVENT_NO: &str = "事件号";
pub const COPY_COL_CLIP: &str = "片段名称";
pub const COPY_COL_SRC_TC: &str = "源时间码";
pub const COPY_COL_REC_TC: &str = "录制时间码";
pub const COPY_COL_CHANGE: &str = "变更状态";

pub const COPY_COL_TC: &str = "时间码";
pub const COPY_COL_LAYER: &str = "拟音层";
pub const COPY_COL_UCS: &str = "分类编码";
pub const COPY_COL_CONFIRM: &str = "确认状态";

pub const COPY_FILTER_ALL: &str = "全部标记";
pub const COPY_FILTER_FOOTSTEPS: &str = "脚步";
pub const COPY_FILTER_CLOTH: &str = "衣物";
pub const COPY_FILTER_PROPS: &str = "道具";
pub const COPY_FILTER_IMPACTS: &str = "撞击";
pub const COPY_FILTER_UNCONFIRMED: &str = "仅待确认";

pub const COPY_ALIGNED_BADGE: &str = "已对齐";
pub const COPY_UNALIGNED_BADGE: &str = "待对齐";

pub const COPY_BTN_CONFIRM: &str = "确认标记";
pub const COPY_BTN_CONFIRMED: &str = "已确认";
pub const COPY_BTN_DRY_RUN_EXPORT: &str = "执行导出预检";

pub const COPY_DRY_RUN_READY: &str = "预检就绪";
pub const COPY_DRY_RUN_BLOCKED: &str = "尚待核对";

pub const COPY_EMPTY_CONFORM: &str = "暂无场记差异记录，请先导入剪辑表或场记清单";
pub const COPY_EMPTY_MARKERS: &str = "当前筛选条件下暂无拟音层标记";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_CONFORM_TABLE,
    COPY_ACC_MARKER_PANEL,
    COPY_SECTION_CONFORM,
    COPY_SECTION_MARKERS,
    COPY_SECTION_STRIP,
    COPY_COL_EVENT_NO,
    COPY_COL_CLIP,
    COPY_COL_SRC_TC,
    COPY_COL_REC_TC,
    COPY_COL_CHANGE,
    COPY_COL_TC,
    COPY_COL_LAYER,
    COPY_COL_UCS,
    COPY_COL_CONFIRM,
    COPY_FILTER_ALL,
    COPY_FILTER_FOOTSTEPS,
    COPY_FILTER_CLOTH,
    COPY_FILTER_PROPS,
    COPY_FILTER_IMPACTS,
    COPY_FILTER_UNCONFIRMED,
    COPY_ALIGNED_BADGE,
    COPY_UNALIGNED_BADGE,
    COPY_BTN_CONFIRM,
    COPY_BTN_CONFIRMED,
    COPY_BTN_DRY_RUN_EXPORT,
    COPY_DRY_RUN_READY,
    COPY_DRY_RUN_BLOCKED,
    COPY_EMPTY_CONFORM,
    COPY_EMPTY_MARKERS,
];

#[must_use]
pub const fn marker_filter_label_zh(filter: MarkerFilterKind) -> &'static str {
    match filter {
        MarkerFilterKind::All => COPY_FILTER_ALL,
        MarkerFilterKind::Footsteps => COPY_FILTER_FOOTSTEPS,
        MarkerFilterKind::Cloth => COPY_FILTER_CLOTH,
        MarkerFilterKind::Props => COPY_FILTER_PROPS,
        MarkerFilterKind::Impacts => COPY_FILTER_IMPACTS,
        MarkerFilterKind::UnconfirmedOnly => COPY_FILTER_UNCONFIRMED,
    }
}

#[must_use]
pub fn format_alignment_summary_zh(aligned: usize, unaligned: usize) -> String {
    format!("对齐 {aligned} · 偏差 {unaligned}")
}

#[must_use]
pub fn format_marker_count_zh(visible: usize, total: usize) -> String {
    format!("显示 {visible} / 共 {total} 条")
}

#[must_use]
pub fn format_overflow_zh(shown: usize, total: usize) -> String {
    format!("已按视口裁剪显示 {shown} / {total} 条")
}
