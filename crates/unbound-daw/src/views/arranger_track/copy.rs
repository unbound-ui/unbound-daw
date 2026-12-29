use unbound_daw_core::arranger_track::ArrangerSectionKind;

pub const COPY_ARRANGER_TITLE: &str = "曲式编排轨";
pub const COPY_ARRANGER_EMPTY: &str = "尚未添加曲式段落，点击“新增段落”规划全曲结构";
pub const COPY_BTN_ADD_SECTION: &str = "新增段落";
pub const COPY_BTN_LOOP_SECTION: &str = "一键循环";
pub const COPY_BTN_DUPLICATE_SECTION: &str = "复制整段";
pub const COPY_BTN_CYCLE_KIND: &str = "切换类型";
pub const COPY_BTN_RENAME_SECTION: &str = "重命名";
pub const COPY_BTN_DELETE_SECTION: &str = "删除段落";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BADGE_LOOP_ACTIVE: &str = "循环中";

pub const COPY_STATUS_READY: &str = "曲式编排轨已就绪";
pub const COPY_STATUS_ADDED: &str = "已新增曲式段落";
pub const COPY_STATUS_RENAMED: &str = "已更新段落名称";
pub const COPY_STATUS_KIND_CHANGED: &str = "已切换段落类型色卡";
pub const COPY_STATUS_REORDERED: &str = "已原子重排整段多轨编曲";
pub const COPY_STATUS_DUPLICATED: &str = "已复制整段编曲并顺延后续段落";
pub const COPY_STATUS_LOOPED: &str = "已对齐并开启段落循环播放";
pub const COPY_STATUS_RESIZED: &str = "已调整曲式段落时长";
pub const COPY_STATUS_DELETED: &str = "已删除曲式段落";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步曲式编排";
pub const COPY_STATUS_REDONE: &str = "已重作曲式编排";
pub const COPY_STATUS_NOTHING_TO_UNDO: &str = "当前无可撤销的编排记录";
pub const COPY_STATUS_NOTHING_TO_REDO: &str = "当前无可重做的编排记录";
pub const COPY_STATUS_OVERLAP_REJECTED: &str = "段落区间存在重叠，操作已取消";
pub const COPY_STATUS_NO_SELECTION: &str = "请先选中一个曲式段落";

pub const COPY_ACC_ARRANGER_PANEL: &str = "曲式编排轨面板";
pub const COPY_ACC_ARRANGER_CANVAS: &str = "曲式段落时间轴与拖拽编排画布";
pub const COPY_ACC_CONTEXT_STRIP: &str = "段落快捷操作条";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ARRANGER_TITLE,
    COPY_ARRANGER_EMPTY,
    COPY_BTN_ADD_SECTION,
    COPY_BTN_LOOP_SECTION,
    COPY_BTN_DUPLICATE_SECTION,
    COPY_BTN_CYCLE_KIND,
    COPY_BTN_RENAME_SECTION,
    COPY_BTN_DELETE_SECTION,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_BADGE_LOOP_ACTIVE,
    COPY_STATUS_READY,
    COPY_STATUS_ADDED,
    COPY_STATUS_RENAMED,
    COPY_STATUS_KIND_CHANGED,
    COPY_STATUS_REORDERED,
    COPY_STATUS_DUPLICATED,
    COPY_STATUS_LOOPED,
    COPY_STATUS_RESIZED,
    COPY_STATUS_DELETED,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_NOTHING_TO_UNDO,
    COPY_STATUS_NOTHING_TO_REDO,
    COPY_STATUS_OVERLAP_REJECTED,
    COPY_STATUS_NO_SELECTION,
    COPY_ACC_ARRANGER_PANEL,
    COPY_ACC_ARRANGER_CANVAS,
    COPY_ACC_CONTEXT_STRIP,
];

pub const fn section_kind_label(kind: ArrangerSectionKind) -> &'static str {
    match kind {
        ArrangerSectionKind::Intro => "前奏",
        ArrangerSectionKind::Verse => "主歌",
        ArrangerSectionKind::PreChorus => "导歌",
        ArrangerSectionKind::Chorus => "副歌",
        ArrangerSectionKind::Bridge => "桥段",
        ArrangerSectionKind::Outro => "尾声",
        ArrangerSectionKind::Custom => "自定义",
    }
}

pub fn format_section_count_badge(count: usize) -> String {
    format!("共 {count} 段")
}

pub fn format_bar_length_label(duration_ticks: u64, ticks_per_bar: u64) -> String {
    let denom = ticks_per_bar.max(1);
    if duration_ticks.is_multiple_of(denom) {
        format!("{} 小节", duration_ticks / denom)
    } else {
        let bars = duration_ticks as f64 / denom as f64;
        format!("{bars:.1} 小节")
    }
}

pub fn format_section_block_label(name: &str, duration_ticks: u64, ticks_per_bar: u64) -> String {
    format!(
        "{name} · {}",
        format_bar_length_label(duration_ticks, ticks_per_bar)
    )
}
