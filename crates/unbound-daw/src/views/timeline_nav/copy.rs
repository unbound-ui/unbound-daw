pub const COPY_NAV_TITLE: &str = "时间轴导航";
pub const COPY_MINIMAP_LABEL: &str = "全曲鸟瞰缩略图";
pub const COPY_FOLLOW_SECTION_LABEL: &str = "播放头跟随";

pub const COPY_FOLLOW_SMOOTH: &str = "平滑滚动";
pub const COPY_FOLLOW_PAGE_TURN: &str = "翻页";
pub const COPY_FOLLOW_OFF: &str = "关闭";
pub const COPY_FOLLOW_PAUSED_BADGE: &str = "已暂停跟随";
pub const COPY_FOLLOW_RESUME_BTN: &str = "恢复跟随";

pub const COPY_ZOOM_IN_BTN: &str = "放大";
pub const COPY_ZOOM_OUT_BTN: &str = "缩小";
pub const COPY_FIT_PROJECT_BTN: &str = "适配全曲";
pub const COPY_FIT_LOOP_BTN: &str = "适配循环区";
pub const COPY_TRACK_HEIGHT_UP_BTN: &str = "增高轨高";
pub const COPY_TRACK_HEIGHT_DOWN_BTN: &str = "降低轨高";

pub const COPY_STATUS_READY: &str = "时间轴导航已就绪";
pub const COPY_STATUS_SEEKED: &str = "已定位至缩略图所选位置";
pub const COPY_STATUS_LENS_PANNED: &str = "已平移时间轴视口";
pub const COPY_STATUS_LENS_ZOOMED: &str = "已通过缩略图边界调整缩放";
pub const COPY_STATUS_ZOOM_UPDATED: &str = "已调整时间轴缩放比例";
pub const COPY_STATUS_TRACK_HEIGHT_UPDATED: &str = "已调整音轨纵向高度";
pub const COPY_STATUS_FIT_PROJECT: &str = "已适配全曲长度至当前视口";
pub const COPY_STATUS_FIT_LOOP: &str = "已适配循环区间至当前视口";
pub const COPY_STATUS_FOLLOW_MODE_UPDATED: &str = "已切换播放头跟随模式";
pub const COPY_STATUS_FOLLOW_PAUSED: &str = "检测到手动浏览，已暂时暂停播放头跟随";
pub const COPY_STATUS_FOLLOW_RESUMED: &str = "已恢复播放头自动跟随";
pub const COPY_STATUS_FOCUS_MOVED: &str = "已切换导航控件键盘焦点";

pub const COPY_ACC_NAV_ROOT: &str = "编曲时间轴全局导航与缩放控制条";
pub const COPY_ACC_MINIMAP_CANVAS: &str = "全曲鸟瞰缩略图画布，可点击定位、拖拽平移或拉动边界缩放";
pub const COPY_ACC_FOLLOW_SEGMENTED: &str = "播放头跟随模式切换：平滑滚动、翻页或关闭";
pub const COPY_ACC_RESUME_FOLLOW: &str = "立即恢复播放头自动跟随";
pub const COPY_ACC_ZOOM_IN: &str = "放大编曲时间轴横向视图";
pub const COPY_ACC_ZOOM_OUT: &str = "缩小编曲时间轴横向视图";
pub const COPY_ACC_FIT_PROJECT: &str = "一键缩放以完整显示全曲内容";
pub const COPY_ACC_FIT_LOOP: &str = "一键缩放以完整显示循环区间";
pub const COPY_ACC_TRACK_HEIGHT_UP: &str = "增大音轨纵向显示高度";
pub const COPY_ACC_TRACK_HEIGHT_DOWN: &str = "减小音轨纵向显示高度";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_NAV_TITLE,
    COPY_MINIMAP_LABEL,
    COPY_FOLLOW_SECTION_LABEL,
    COPY_FOLLOW_SMOOTH,
    COPY_FOLLOW_PAGE_TURN,
    COPY_FOLLOW_OFF,
    COPY_FOLLOW_PAUSED_BADGE,
    COPY_FOLLOW_RESUME_BTN,
    COPY_ZOOM_IN_BTN,
    COPY_ZOOM_OUT_BTN,
    COPY_FIT_PROJECT_BTN,
    COPY_FIT_LOOP_BTN,
    COPY_TRACK_HEIGHT_UP_BTN,
    COPY_TRACK_HEIGHT_DOWN_BTN,
    COPY_STATUS_READY,
    COPY_STATUS_SEEKED,
    COPY_STATUS_LENS_PANNED,
    COPY_STATUS_LENS_ZOOMED,
    COPY_STATUS_ZOOM_UPDATED,
    COPY_STATUS_TRACK_HEIGHT_UPDATED,
    COPY_STATUS_FIT_PROJECT,
    COPY_STATUS_FIT_LOOP,
    COPY_STATUS_FOLLOW_MODE_UPDATED,
    COPY_STATUS_FOLLOW_PAUSED,
    COPY_STATUS_FOLLOW_RESUMED,
    COPY_STATUS_FOCUS_MOVED,
    COPY_ACC_NAV_ROOT,
    COPY_ACC_MINIMAP_CANVAS,
    COPY_ACC_FOLLOW_SEGMENTED,
    COPY_ACC_RESUME_FOLLOW,
    COPY_ACC_ZOOM_IN,
    COPY_ACC_ZOOM_OUT,
    COPY_ACC_FIT_PROJECT,
    COPY_ACC_FIT_LOOP,
    COPY_ACC_TRACK_HEIGHT_UP,
    COPY_ACC_TRACK_HEIGHT_DOWN,
];

pub fn format_zoom_percent(pixels_per_tick: f32, default_pixels_per_tick: f32) -> String {
    let ratio = if default_pixels_per_tick > 0.0 && pixels_per_tick.is_finite() {
        (pixels_per_tick / default_pixels_per_tick) * 100.0
    } else {
        100.0
    };
    format!("缩放 {:.0}%", ratio.clamp(1.0, 9999.0))
}

pub fn format_track_height_badge(track_height_px: f32) -> String {
    let height = if track_height_px.is_finite() {
        track_height_px.round()
    } else {
        52.0
    };
    format!("轨高 {height:.0}")
}

pub fn format_focus_badge(index: usize, total: usize, label: &str) -> String {
    format!("焦点 {index}/{total}：{label}")
}
