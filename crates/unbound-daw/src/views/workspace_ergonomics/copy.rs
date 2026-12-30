pub const COPY_TITLE_WORKBENCH: &str = "工作区人体工学总控";
pub const COPY_BADGE_ADAPTIVE_GRID: &str = "自适应网格";
pub const COPY_BADGE_FIXED_GRID: &str = "固定网格";
pub const COPY_BTN_MODE_ADAPTIVE: &str = "自适应";
pub const COPY_BTN_MODE_FIXED: &str = "固定档";
pub const COPY_BTN_SNAP_ABSOLUTE: &str = "绝对吸附";
pub const COPY_BTN_SNAP_RELATIVE: &str = "相对吸附";
pub const COPY_BTN_SNAP_OFF: &str = "关闭吸附";
pub const COPY_BTN_TRIPLET: &str = "三连音";
pub const COPY_BTN_ZOOM_UNDO: &str = "上一缩放";
pub const COPY_BTN_ZOOM_REDO: &str = "下一缩放";
pub const COPY_BTN_ZOOM_SELECTION: &str = "缩放到选区";
pub const COPY_BTN_ZOOM_FIT_ALL: &str = "全工程适配";
pub const COPY_BTN_ZOOM_IN: &str = "放大";
pub const COPY_BTN_ZOOM_OUT: &str = "缩小";
pub const COPY_BTN_THEME_DARK: &str = "深色主题";
pub const COPY_BTN_THEME_LIGHT: &str = "浅色主题";
pub const COPY_SECTION_GRID_PREVIEW: &str = "时间轴自适应网格与吸附预览";
pub const COPY_SECTION_DOCK_REGISTRY: &str = "孤岛视图停靠与切换";
pub const COPY_SECTION_GESTURE_CHEATSHEET: &str = "鼠标手势速查";
pub const COPY_BTN_TOGGLE_SESSION: &str = "切换场景视图";
pub const COPY_BTN_RETURN_ARRANGEMENT: &str = "返回编曲时间轴";
pub const COPY_STATUS_MODIFIER_PREFIX: &str = "当前修饰键提示";
pub const COPY_STATUS_READY: &str = "已就绪，按住修饰键可实时预览手势动作";
pub const COPY_CLIP_MAIN_LEAD: &str = "主旋律片段";
pub const COPY_CLIP_DRUM_GROOVE: &str = "鼓组律动（相对偏移保持）";
pub const COPY_CLIP_BASS_LINE: &str = "贝斯声部";
pub const COPY_SELECTION_LABEL: &str = "选中区域";
pub const COPY_DOCK_STATE_OPEN: &str = "已展开";
pub const COPY_DOCK_STATE_CLOSED: &str = "已收起";
pub const COPY_DOCK_STATE_COMPACT: &str = "窄屏折叠";
pub const COPY_ACC_ROOT: &str = "工作区人体工学总控界面";
pub const COPY_ACC_TOP_TOOLBAR: &str = "自适应网格与缩放记忆工具条";
pub const COPY_ACC_GRID_CANVAS: &str = "自适应时间轴网格预览画布";
pub const COPY_ACC_DOCK_PANEL: &str = "孤岛视图停靠切换面板";
pub const COPY_ACC_GESTURE_PANEL: &str = "全站鼠标修饰符手势速查面板";
pub const COPY_ACC_STATUS_BAR: &str = "底部实时修饰符手势提示栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_TITLE_WORKBENCH,
    COPY_BADGE_ADAPTIVE_GRID,
    COPY_BADGE_FIXED_GRID,
    COPY_BTN_MODE_ADAPTIVE,
    COPY_BTN_MODE_FIXED,
    COPY_BTN_SNAP_ABSOLUTE,
    COPY_BTN_SNAP_RELATIVE,
    COPY_BTN_SNAP_OFF,
    COPY_BTN_TRIPLET,
    COPY_BTN_ZOOM_UNDO,
    COPY_BTN_ZOOM_REDO,
    COPY_BTN_ZOOM_SELECTION,
    COPY_BTN_ZOOM_FIT_ALL,
    COPY_BTN_ZOOM_IN,
    COPY_BTN_ZOOM_OUT,
    COPY_BTN_THEME_DARK,
    COPY_BTN_THEME_LIGHT,
    COPY_SECTION_GRID_PREVIEW,
    COPY_SECTION_DOCK_REGISTRY,
    COPY_SECTION_GESTURE_CHEATSHEET,
    COPY_BTN_TOGGLE_SESSION,
    COPY_BTN_RETURN_ARRANGEMENT,
    COPY_STATUS_MODIFIER_PREFIX,
    COPY_STATUS_READY,
    COPY_CLIP_MAIN_LEAD,
    COPY_CLIP_DRUM_GROOVE,
    COPY_CLIP_BASS_LINE,
    COPY_SELECTION_LABEL,
    COPY_DOCK_STATE_OPEN,
    COPY_DOCK_STATE_CLOSED,
    COPY_DOCK_STATE_COMPACT,
    COPY_ACC_ROOT,
    COPY_ACC_TOP_TOOLBAR,
    COPY_ACC_GRID_CANVAS,
    COPY_ACC_DOCK_PANEL,
    COPY_ACC_GESTURE_PANEL,
    COPY_ACC_STATUS_BAR,
];

pub fn format_grid_spacing_badge(division_label: &str, spacing_px: f64) -> String {
    format!("{division_label} · {:.0} 像素", spacing_px.round())
}

pub fn format_zoom_history_step(cursor_index: usize, total: usize) -> String {
    format!("缩放记录 {}/{}", cursor_index + 1, total.max(1))
}

pub fn format_zoom_scale_readout(pixels_per_beat: f64, track_height_px: f64) -> String {
    format!(
        "每拍 {:.0} 像素 · 轨高 {:.0} 像素",
        pixels_per_beat.round(),
        track_height_px.round()
    )
}

pub fn format_bar_label(bar: u64) -> String {
    format!("第 {bar} 小节")
}

pub fn format_relative_offset_tag(offset_ticks: i64) -> String {
    if offset_ticks >= 0 {
        format!("相对偏移 +{offset_ticks} 刻度")
    } else {
        format!("相对偏移 {offset_ticks} 刻度")
    }
}
