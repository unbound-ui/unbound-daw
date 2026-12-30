pub const COPY_MODE_STAFF_ONLY: &str = "纯五线谱";
pub const COPY_MODE_JIANPU_ONLY: &str = "纯简谱";
pub const COPY_MODE_DUAL_SYNC: &str = "五线谱与简谱对照";

pub const COPY_PLAYHEAD_FOLLOW_ON: &str = "播放头跟随";
pub const COPY_PLAYHEAD_FOLLOW_OFF: &str = "自由浏览";
pub const COPY_LOD_FULL: &str = "完整细节";
pub const COPY_LOD_COMPACT: &str = "精简显示";
pub const COPY_LOD_SAFE: &str = "高密度保护";

pub const COPY_DRAG_CHROMATIC: &str = "半音移高";
pub const COPY_DRAG_DIATONIC: &str = "调内移高";
pub const COPY_SELECTED_SUFFIX: &str = "音已选中";
pub const COPY_MEASURE_PREFIX: &str = "第";
pub const COPY_MEASURE_SUFFIX: &str = "小节";
pub const COPY_ZOOM_PREFIX: &str = "缩放";
pub const COPY_EMPTY_SCORE: &str = "当前乐谱暂无音符，点击谱面即可开始录入";
pub const COPY_TITLE_CANVAS: &str = "交互式乐谱画布";
pub const COPY_HINT_DRAG: &str = "上下拖动音符调整音高，按住上档键切换半音微调";

pub const SOLFEGE_DO: &str = "唱名 1";
pub const SOLFEGE_RE: &str = "唱名 2";
pub const SOLFEGE_MI: &str = "唱名 3";
pub const SOLFEGE_FA: &str = "唱名 4";
pub const SOLFEGE_SOL: &str = "唱名 5";
pub const SOLFEGE_LA: &str = "唱名 6";
pub const SOLFEGE_SI: &str = "唱名 7";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_MODE_STAFF_ONLY,
    COPY_MODE_JIANPU_ONLY,
    COPY_MODE_DUAL_SYNC,
    COPY_PLAYHEAD_FOLLOW_ON,
    COPY_PLAYHEAD_FOLLOW_OFF,
    COPY_LOD_FULL,
    COPY_LOD_COMPACT,
    COPY_LOD_SAFE,
    COPY_DRAG_CHROMATIC,
    COPY_DRAG_DIATONIC,
    COPY_SELECTED_SUFFIX,
    COPY_MEASURE_PREFIX,
    COPY_MEASURE_SUFFIX,
    COPY_ZOOM_PREFIX,
    COPY_EMPTY_SCORE,
    COPY_TITLE_CANVAS,
    COPY_HINT_DRAG,
    SOLFEGE_DO,
    SOLFEGE_RE,
    SOLFEGE_MI,
    SOLFEGE_FA,
    SOLFEGE_SOL,
    SOLFEGE_LA,
    SOLFEGE_SI,
];

#[must_use]
pub const fn solfege_label_for_degree(degree: u8) -> &'static str {
    match degree {
        1 => SOLFEGE_DO,
        2 => SOLFEGE_RE,
        3 => SOLFEGE_MI,
        4 => SOLFEGE_FA,
        5 => SOLFEGE_SOL,
        6 => SOLFEGE_LA,
        7 => SOLFEGE_SI,
        _ => SOLFEGE_DO,
    }
}
