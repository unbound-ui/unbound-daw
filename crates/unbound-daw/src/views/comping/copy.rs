pub const COPY_PANEL_TITLE: &str = "多轨循环选轨";
pub const COPY_MASTER_LANE_LABEL: &str = "拼轨总览";
pub const COPY_BTN_EXPAND: &str = "展开选轨";
pub const COPY_BTN_COLLAPSE: &str = "收起选轨";
pub const COPY_BTN_FLATTEN: &str = "压平选轨";
pub const COPY_BTN_CLEANUP_UNUSED: &str = "清理未用录音";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_AUDITION_IDLE: &str = "试听";
pub const COPY_BTN_AUDITION_ACTIVE: &str = "试听中";
pub const COPY_BTN_FAVORITE_OFF: &str = "收藏";
pub const COPY_BTN_FAVORITE_ON: &str = "已收藏";
pub const COPY_EMPTY_GROUP_HINT: &str =
    "当前轨道尚未录制循环选轨，开启循环录音后将自动生成多条录音轨";
pub const COPY_SWIPE_GUIDE_HINT: &str =
    "横向拖拽划选区间可实时切换拼轨片段，接缝自动应用微交叉淡化";
pub const COPY_STATUS_READY: &str = "选轨视图已就绪";
pub const COPY_STATUS_SWIPED: &str = "已更新划选拼轨区间";
pub const COPY_STATUS_FLATTENED: &str = "已完成压平选轨并生成连续片段";
pub const COPY_STATUS_CLEANED: &str = "已清理未使用的录音轨";
pub const COPY_STATUS_AUDITION_ON: &str = "正在整轨试听当前选定录音";
pub const COPY_STATUS_AUDITION_OFF: &str = "已恢复拼轨合成试听";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步选轨操作";
pub const COPY_STATUS_REDONE: &str = "已重做选轨操作";
pub const COPY_ACC_ROOT: &str = "多轨循环录音选轨面板";
pub const COPY_ACC_CANVAS: &str = "划选拼轨画布";
pub const COPY_ACC_EXPAND: &str = "展开或收起录音选轨列表";
pub const COPY_ACC_FLATTEN: &str = "一键压平当前选轨结果";
pub const COPY_ACC_CLEANUP: &str = "清理未被拼轨选中的录音轨";
pub const COPY_ACC_CROSSFADE: &str = "切换接缝微交叉淡化时长";
pub const COPY_ACC_UNDO: &str = "撤销选轨操作";
pub const COPY_ACC_REDO: &str = "重做选轨操作";

pub fn format_take_lane_title(take_number: u32) -> String {
    format!("第 {take_number} 条录音")
}

pub fn format_audition_accessible_name(take_number: u32) -> String {
    format!("整轨试听第 {take_number} 条录音")
}

pub fn format_favorite_accessible_name(take_number: u32) -> String {
    format!("收藏或取消收藏第 {take_number} 条录音")
}

pub fn format_crossfade_badge(duration_ms: f64) -> String {
    format!("微淡化 {duration_ms:.0} 毫秒")
}

pub fn format_comp_summary_badge(
    take_count: usize,
    region_count: usize,
    seam_count: usize,
) -> String {
    format!("{take_count} 条录音 · {region_count} 段拼轨 · {seam_count} 处接缝")
}

pub fn format_flattened_badge(flattened: bool) -> &'static str {
    if flattened {
        "已压平"
    } else {
        "实时拼轨"
    }
}
