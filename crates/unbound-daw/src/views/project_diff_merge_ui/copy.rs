pub const COPY_PANEL_TITLE: &str = "工程版本分支与语义差异合并";
pub const COPY_PANEL_SUBTITLE: &str = "多版本方案树、双栏语义差异对比与按轨选择性合并工作台";
pub const COPY_FOOTER_HINT: &str = "切换分支或原子回滚前自动保存保护点，所有冲突支持三策略无损消解";

pub const COPY_ACC_ROOT: &str = "工程版本分支树、语义差异对比与按轨合并工作台";
pub const COPY_ACC_BRANCH_TREE: &str = "工程版本分支树与快照回滚面板";
pub const COPY_ACC_DIFF_TABLE: &str = "双栏语义差异对比表与冲突解决面板";
pub const COPY_ACC_MERGE_BAR: &str = "按轨选择性导入与三路合并执行栏";

pub const COPY_BRANCH_SECTION_TITLE: &str = "工程版本分支";
pub const COPY_BTN_CREATE_SNAPSHOT: &str = "创建快照";
pub const COPY_BTN_CREATE_BRANCH: &str = "新建分支";
pub const COPY_BTN_ROLLBACK: &str = "原子回滚";
pub const COPY_BADGE_ACTIVE_BRANCH: &str = "当前";

pub const COPY_DIFF_SECTION_TITLE: &str = "语义差异对比";
pub const COPY_FILTER_ALL: &str = "全部";
pub const COPY_FILTER_TRACKS: &str = "轨道";
pub const COPY_FILTER_MIDI: &str = "音符";
pub const COPY_FILTER_AUTOMATION: &str = "自动化";
pub const COPY_FILTER_MIXER: &str = "混音台";

pub const COPY_COL_TRACK: &str = "轨道";
pub const COPY_COL_LEFT: &str = "当前版本";
pub const COPY_COL_RIGHT: &str = "对照版本";
pub const COPY_COL_STRATEGY: &str = "冲突策略";

pub const COPY_STRATEGY_KEEP: &str = "保留当前";
pub const COPY_STRATEGY_TAKE: &str = "采用远端";
pub const COPY_STRATEGY_COEXIST: &str = "并存新轨";
pub const COPY_CONFLICT_BADGE: &str = "待解决冲突";
pub const COPY_CLEAN_DIFF_BADGE: &str = "无冲突";

pub const COPY_MERGE_SECTION_TITLE: &str = "按轨选择性导入";
pub const COPY_MASK_MIDI: &str = "音符";
pub const COPY_MASK_AUDIO: &str = "音频";
pub const COPY_MASK_AUTO: &str = "自动化";
pub const COPY_MASK_MIXER: &str = "混音";
pub const COPY_MASK_PLUGINS: &str = "效果链";
pub const COPY_BTN_EXECUTE_MERGE: &str = "执行三路合并";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_BRANCH_TREE,
    COPY_ACC_DIFF_TABLE,
    COPY_ACC_MERGE_BAR,
    COPY_BRANCH_SECTION_TITLE,
    COPY_BTN_CREATE_SNAPSHOT,
    COPY_BTN_CREATE_BRANCH,
    COPY_BTN_ROLLBACK,
    COPY_BADGE_ACTIVE_BRANCH,
    COPY_DIFF_SECTION_TITLE,
    COPY_FILTER_ALL,
    COPY_FILTER_TRACKS,
    COPY_FILTER_MIDI,
    COPY_FILTER_AUTOMATION,
    COPY_FILTER_MIXER,
    COPY_COL_TRACK,
    COPY_COL_LEFT,
    COPY_COL_RIGHT,
    COPY_COL_STRATEGY,
    COPY_STRATEGY_KEEP,
    COPY_STRATEGY_TAKE,
    COPY_STRATEGY_COEXIST,
    COPY_CONFLICT_BADGE,
    COPY_CLEAN_DIFF_BADGE,
    COPY_MERGE_SECTION_TITLE,
    COPY_MASK_MIDI,
    COPY_MASK_AUDIO,
    COPY_MASK_AUTO,
    COPY_MASK_MIXER,
    COPY_MASK_PLUGINS,
    COPY_BTN_EXECUTE_MERGE,
];

#[must_use]
pub fn format_conflict_counter_zh(count: usize) -> String {
    if count == 0 {
        "全部冲突已解决".to_string()
    } else {
        format!("待解决冲突 {count} 项")
    }
}
