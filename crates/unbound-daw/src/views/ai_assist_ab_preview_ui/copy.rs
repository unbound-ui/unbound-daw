pub const COPY_PANEL_TITLE: &str = "一键试听对比与回滚";
pub const COPY_PANEL_SUBTITLE: &str = "对比基准混音与微调预览，随时安全提交或一键还原历史快照";
pub const COPY_ACC_ROOT: &str = "混音试听对比与回滚面板";
pub const COPY_ACC_CANVAS: &str = "试听对比与回滚画布";

pub const COPY_SLOT_BASELINE_A: &str = "甲 基准状态";
pub const COPY_SLOT_TWEAKED_B: &str = "乙 预览状态";
pub const COPY_SLOT_ACTIVE_BADGE_A: &str = "当前试听：甲";
pub const COPY_SLOT_ACTIVE_BADGE_B: &str = "当前试听：乙";

pub const COPY_LOUDNESS_MATCH_LABEL: &str = "等响度匹配";
pub const COPY_LOUDNESS_MATCH_ON: &str = "已开启";
pub const COPY_LOUDNESS_MATCH_OFF: &str = "已关闭";

pub const COPY_SECTION_DIFF_TABLE: &str = "参数差异清单";
pub const COPY_COL_TRACK: &str = "轨道";
pub const COPY_COL_PARAM: &str = "参数";
pub const COPY_COL_BEFORE: &str = "调整前";
pub const COPY_COL_AFTER: &str = "调整后";
pub const COPY_COL_DELTA: &str = "变化量";
pub const COPY_DIFF_EMPTY: &str = "当前暂无待比较的参数差异";

pub const COPY_SECTION_TIMELINE: &str = "回滚快照时间线";
pub const COPY_TIMELINE_EMPTY: &str = "暂无历史快照记录";
pub const COPY_SNAPSHOT_CURRENT_BADGE: &str = "当前版本";
pub const COPY_SNAPSHOT_SELECTED_BADGE: &str = "已选中";

pub const COPY_BTN_COMMIT_DRAFT: &str = "提交微调草稿";
pub const COPY_BTN_RESTORE_SELECTED: &str = "一键还原所选快照";
pub const COPY_STATUS_READY: &str = "就绪：可切换甲乙试听或选择历史快照还原";
pub const COPY_STATUS_COMMIT_BLOCKED: &str = "暂无可提交的微调草稿";
pub const COPY_STATUS_RESTORE_BLOCKED: &str = "请先在时间线中选择一个快照";
pub const COPY_STATUS_SWITCHED_A: &str = "已切换至甲基准状态试听";
pub const COPY_STATUS_SWITCHED_B: &str = "已切换至乙微调预览试听";
pub const COPY_STATUS_LOUDNESS_ON: &str = "已开启等响度匹配补偿";
pub const COPY_STATUS_LOUDNESS_OFF: &str = "已关闭等响度匹配补偿";
pub const COPY_STATUS_COMMITTED: &str = "微调草稿已发起原子提交";
pub const COPY_STATUS_RESTORED: &str = "已发起还原至所选历史快照";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("panel_subtitle", COPY_PANEL_SUBTITLE),
    ("acc_root", COPY_ACC_ROOT),
    ("acc_canvas", COPY_ACC_CANVAS),
    ("slot_baseline_a", COPY_SLOT_BASELINE_A),
    ("slot_tweaked_b", COPY_SLOT_TWEAKED_B),
    ("slot_active_badge_a", COPY_SLOT_ACTIVE_BADGE_A),
    ("slot_active_badge_b", COPY_SLOT_ACTIVE_BADGE_B),
    ("loudness_match_label", COPY_LOUDNESS_MATCH_LABEL),
    ("loudness_match_on", COPY_LOUDNESS_MATCH_ON),
    ("loudness_match_off", COPY_LOUDNESS_MATCH_OFF),
    ("section_diff_table", COPY_SECTION_DIFF_TABLE),
    ("col_track", COPY_COL_TRACK),
    ("col_param", COPY_COL_PARAM),
    ("col_before", COPY_COL_BEFORE),
    ("col_after", COPY_COL_AFTER),
    ("col_delta", COPY_COL_DELTA),
    ("diff_empty", COPY_DIFF_EMPTY),
    ("section_timeline", COPY_SECTION_TIMELINE),
    ("timeline_empty", COPY_TIMELINE_EMPTY),
    ("snapshot_current_badge", COPY_SNAPSHOT_CURRENT_BADGE),
    ("snapshot_selected_badge", COPY_SNAPSHOT_SELECTED_BADGE),
    ("btn_commit_draft", COPY_BTN_COMMIT_DRAFT),
    ("btn_restore_selected", COPY_BTN_RESTORE_SELECTED),
    ("status_ready", COPY_STATUS_READY),
    ("status_commit_blocked", COPY_STATUS_COMMIT_BLOCKED),
    ("status_restore_blocked", COPY_STATUS_RESTORE_BLOCKED),
    ("status_switched_a", COPY_STATUS_SWITCHED_A),
    ("status_switched_b", COPY_STATUS_SWITCHED_B),
    ("status_loudness_on", COPY_STATUS_LOUDNESS_ON),
    ("status_loudness_off", COPY_STATUS_LOUDNESS_OFF),
    ("status_committed", COPY_STATUS_COMMITTED),
    ("status_restored", COPY_STATUS_RESTORED),
];

#[must_use]
pub fn format_trim_db(trim_db: f32) -> String {
    let safe = if trim_db.is_finite() { trim_db } else { 0.0 };
    if safe > 0.0 {
        format!("补偿 +{safe:.1} 分贝")
    } else if safe < 0.0 {
        format!("补偿 {safe:.1} 分贝")
    } else {
        String::from("补偿 0.0 分贝")
    }
}

#[must_use]
pub fn format_diff_count_badge(visible: usize, total: usize) -> String {
    if total > visible {
        format!("显示 {visible} 项，共 {total} 项")
    } else {
        format!("共 {total} 项变更")
    }
}

#[must_use]
pub fn format_diff_overflow(extra: usize) -> String {
    format!("另有 {extra} 项参数变更未展开")
}

#[must_use]
pub fn format_snapshot_sequence(sequence_no: u64) -> String {
    format!("第 {sequence_no} 版")
}

#[must_use]
pub fn format_snapshot_param_count(param_count: usize) -> String {
    format!("{param_count} 项参数")
}

#[must_use]
pub fn format_snapshot_count_badge(visible: usize, total: usize) -> String {
    if total > visible {
        format!("最近 {visible} 版，共 {total} 版")
    } else {
        format!("共 {total} 个快照")
    }
}
