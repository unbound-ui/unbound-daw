pub const COPY_PANEL_TITLE: &str = "多方案协同试听与变更审查";
pub const COPY_PANEL_SUBTITLE: &str = "对比多组编曲与混音提案，按轨细粒度勾选采纳或一键撤销";

pub const COPY_AUDITION_BAR_LABEL: &str = "快捷试听切换（快捷键 1 至 4）";
pub const COPY_SLOT_BASELINE: &str = "原版";
pub const COPY_SLOT_PROPOSAL_A: &str = "方案 A";
pub const COPY_SLOT_PROPOSAL_B: &str = "方案 B";
pub const COPY_SLOT_PROPOSAL_C: &str = "方案 C";
pub const COPY_SLOT_ACTIVE_BADGE: &str = "正在试听";
pub const COPY_SLOT_UNAVAILABLE_BADGE: &str = "暂无方案";

pub const COPY_CARD_CLICK_TO_AUDITION: &str = "点击试听";
pub const COPY_CARD_AUDITIONING: &str = "试听中";
pub const COPY_CARD_DIFF_SECTION_TITLE: &str = "逐轨变更明细";
pub const COPY_NOTE_CLIP_SUBSECTION: &str = "音符与片段变更";
pub const COPY_PARAM_SUBSECTION: &str = "音色与混音参数变更";

pub const COPY_CHANGE_ADDED: &str = "新增";
pub const COPY_CHANGE_MODIFIED: &str = "调整";
pub const COPY_CHANGE_REMOVED: &str = "移除";

pub const COPY_TRACK_EXPAND: &str = "展开明细";
pub const COPY_TRACK_COLLAPSE: &str = "收起明细";
pub const COPY_TRACK_SELECT_ALL: &str = "勾选整轨";
pub const COPY_TRACK_DESELECT_ALL: &str = "取消整轨";
pub const COPY_TRACK_PARTIAL_SELECTED: &str = "部分勾选";
pub const COPY_ITEM_SELECTED_MARK: &str = "已选";
pub const COPY_ITEM_UNSELECTED_MARK: &str = "未选";

pub const COPY_BTN_SELECT_ALL: &str = "全选变更";
pub const COPY_BTN_CLEAR_SELECTION: &str = "清空勾选";
pub const COPY_BTN_ACCEPT_ALL: &str = "采纳全部更改";
pub const COPY_BTN_ACCEPT_SELECTED: &str = "仅采纳已选项";
pub const COPY_BTN_ROLLBACK_ALL: &str = "一键撤销全部提案";

pub const COPY_EMPTY_TITLE: &str = "当前没有待审查的协同提案";
pub const COPY_EMPTY_HINT: &str = "收到新编曲或混音建议后，可在此并排对比试听并决定采纳范围";
pub const COPY_BASELINE_REVIEW_HINT: &str = "当前正在试听原版基线，切换至任一方案即可审查变更明细";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";

pub const COPY_STATUS_READY: &str = "提案审查已就绪，切换试听时将保持当前播放位置";
pub const COPY_STATUS_EMPTY: &str = "暂无可审查的提案";
pub const COPY_STATUS_AUDITION_SWITCHED_BASELINE: &str = "已切换至原版基线试听，播放位置保持连续";
pub const COPY_STATUS_AUDITION_SWITCHED_PROPOSAL: &str = "已切换试听方案，播放位置保持连续";
pub const COPY_STATUS_SLOT_EMPTY: &str = "所选试听槽位暂无提案内容";
pub const COPY_STATUS_TRACK_TOGGLED: &str = "已更新音轨变更展开状态";
pub const COPY_STATUS_SELECTION_UPDATED: &str = "已更新采纳勾选范围";
pub const COPY_STATUS_NO_SELECTION: &str = "请至少勾选一项变更后再执行部分采纳";
pub const COPY_STATUS_NO_ACTIVE_PROPOSAL: &str = "请先选择需要采纳的提案方案";
pub const COPY_STATUS_ACCEPTED_ALL: &str = "已提交采纳当前方案全部更改，可随时单步撤销";
pub const COPY_STATUS_ACCEPTED_SELECTED: &str = "已提交部分采纳所选变更，可随时单步撤销";
pub const COPY_STATUS_ROLLED_BACK: &str = "已一键撤销全部提案并恢复原版基线";

pub const COPY_ACC_ROOT_PANEL: &str = "多方案协同提案试听与变更审查面板";
pub const COPY_ACC_AUDITION_BAR: &str = "多方案快捷试听切换栏";
pub const COPY_ACC_PROPOSAL_CARDS: &str = "并排方案对比卡片区";
pub const COPY_ACC_DIFF_LIST: &str = "按轨分组变更审查列表";
pub const COPY_ACC_FOOTER_ACTIONS: &str = "提案采纳与一键撤销操作栏";
pub const COPY_ACC_GHOST_STRIP: &str = "变更类型色标指示条";
pub const COPY_ACC_PARAM_COMPARE: &str = "参数前后对比条";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_AUDITION_BAR_LABEL,
    COPY_SLOT_BASELINE,
    COPY_SLOT_PROPOSAL_A,
    COPY_SLOT_PROPOSAL_B,
    COPY_SLOT_PROPOSAL_C,
    COPY_SLOT_ACTIVE_BADGE,
    COPY_SLOT_UNAVAILABLE_BADGE,
    COPY_CARD_CLICK_TO_AUDITION,
    COPY_CARD_AUDITIONING,
    COPY_CARD_DIFF_SECTION_TITLE,
    COPY_NOTE_CLIP_SUBSECTION,
    COPY_PARAM_SUBSECTION,
    COPY_CHANGE_ADDED,
    COPY_CHANGE_MODIFIED,
    COPY_CHANGE_REMOVED,
    COPY_TRACK_EXPAND,
    COPY_TRACK_COLLAPSE,
    COPY_TRACK_SELECT_ALL,
    COPY_TRACK_DESELECT_ALL,
    COPY_TRACK_PARTIAL_SELECTED,
    COPY_ITEM_SELECTED_MARK,
    COPY_ITEM_UNSELECTED_MARK,
    COPY_BTN_SELECT_ALL,
    COPY_BTN_CLEAR_SELECTION,
    COPY_BTN_ACCEPT_ALL,
    COPY_BTN_ACCEPT_SELECTED,
    COPY_BTN_ROLLBACK_ALL,
    COPY_EMPTY_TITLE,
    COPY_EMPTY_HINT,
    COPY_BASELINE_REVIEW_HINT,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_STATUS_EMPTY,
    COPY_STATUS_AUDITION_SWITCHED_BASELINE,
    COPY_STATUS_AUDITION_SWITCHED_PROPOSAL,
    COPY_STATUS_SLOT_EMPTY,
    COPY_STATUS_TRACK_TOGGLED,
    COPY_STATUS_SELECTION_UPDATED,
    COPY_STATUS_NO_SELECTION,
    COPY_STATUS_NO_ACTIVE_PROPOSAL,
    COPY_STATUS_ACCEPTED_ALL,
    COPY_STATUS_ACCEPTED_SELECTED,
    COPY_STATUS_ROLLED_BACK,
    COPY_ACC_ROOT_PANEL,
    COPY_ACC_AUDITION_BAR,
    COPY_ACC_PROPOSAL_CARDS,
    COPY_ACC_DIFF_LIST,
    COPY_ACC_FOOTER_ACTIONS,
    COPY_ACC_GHOST_STRIP,
    COPY_ACC_PARAM_COMPARE,
];

pub fn format_playhead_position(playhead_tick: u64) -> String {
    let beat = playhead_tick / 480;
    let bar = beat / 4 + 1;
    let beat_in_bar = beat % 4 + 1;
    format!("当前播放位置：第 {bar} 小节第 {beat_in_bar} 拍")
}

pub fn format_proposal_track_and_clip_summary(
    affected_tracks: usize,
    added_clips: usize,
    edited_clips: usize,
    note_changes: usize,
    param_changes: usize,
) -> String {
    format!(
        "影响 {affected_tracks} 条音轨 · 新增 {added_clips} 片段 · 调整 {edited_clips} 片段 · 音符 {note_changes} 处 · 参数 {param_changes} 项"
    )
}

pub fn format_selected_count_summary(selected: usize, total: usize) -> String {
    format!("已勾选 {selected} / {total} 项变更")
}

pub fn format_track_change_counts(added: usize, modified: usize, removed: usize) -> String {
    format!("新增 {added} · 调整 {modified} · 移除 {removed}")
}

pub fn format_param_before_after(before_label: &str, after_label: &str) -> String {
    format!("变更前 {before_label} -> 变更后 {after_label}")
}
