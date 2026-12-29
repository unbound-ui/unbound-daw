use crate::views::viewmodel::DEFAULT_PIXELS_PER_TICK;
use unbound_daw_core::timebase::PPQ;

pub const COPY_NAV_PANEL_TITLE: &str = "时间轴导航";
pub const COPY_NAV_ROOT_ACC: &str = "编曲时间轴导航栏";
pub const COPY_MINIMAP_ACCESSIBLE: &str = "工程全局鸟瞰缩略图";
pub const COPY_ZOOM_OUT: &str = "缩小";
pub const COPY_ZOOM_IN: &str = "放大";
pub const COPY_ZOOM_OUT_ACC: &str = "水平缩小时间轴";
pub const COPY_ZOOM_IN_ACC: &str = "水平放大时间轴";
pub const COPY_TRACK_ZOOM_OUT: &str = "缩窄音轨";
pub const COPY_TRACK_ZOOM_IN: &str = "加高音轨";
pub const COPY_TRACK_ZOOM_OUT_ACC: &str = "垂直缩小音轨高度";
pub const COPY_TRACK_ZOOM_IN_ACC: &str = "垂直放大音轨高度";
pub const COPY_FIT_PROJECT: &str = "适配全曲";
pub const COPY_FIT_PROJECT_ACC: &str = "缩放以适配整首工程";
pub const COPY_FIT_LOOP: &str = "适配循环";
pub const COPY_FIT_LOOP_ACC: &str = "缩放以适配当前循环区间";
pub const COPY_FOLLOW_SMOOTH: &str = "平滑滚动";
pub const COPY_FOLLOW_PAGE: &str = "翻页";
pub const COPY_FOLLOW_OFF: &str = "关闭";
pub const COPY_FOLLOW_GROUP_ACC: &str = "播放头跟随模式";
pub const COPY_RESUME_FOLLOW: &str = "恢复跟随";
pub const COPY_RESUME_FOLLOW_ACC: &str = "恢复播放头自动跟随";
pub const COPY_FOLLOW_PAUSED_HINT: &str = "已暂停跟随";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_STATUS_READY: &str = "导航就绪";
pub const COPY_STATUS_JUMPED: &str = "已跳转至目标位置";
pub const COPY_STATUS_FIT_PROJECT: &str = "已适配整首工程";
pub const COPY_STATUS_FIT_LOOP: &str = "已适配循环区间";
pub const COPY_STATUS_NO_LOOP: &str = "当前未设置循环区间";
pub const COPY_STATUS_FOLLOW_PAUSED: &str = "手动浏览中，已暂停跟随";
pub const COPY_STATUS_FOLLOW_RESUMED: &str = "已恢复播放头跟随";
pub const COPY_STATUS_ZOOM_UPDATED: &str = "已更新缩放比例";
pub const COPY_STATUS_MODE_SMOOTH: &str = "已切换为平滑滚动跟随";
pub const COPY_STATUS_MODE_PAGE: &str = "已切换为翻页跟随";
pub const COPY_STATUS_MODE_OFF: &str = "已关闭播放头跟随";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_NAV_PANEL_TITLE,
    COPY_NAV_ROOT_ACC,
    COPY_MINIMAP_ACCESSIBLE,
    COPY_ZOOM_OUT,
    COPY_ZOOM_IN,
    COPY_ZOOM_OUT_ACC,
    COPY_ZOOM_IN_ACC,
    COPY_TRACK_ZOOM_OUT,
    COPY_TRACK_ZOOM_IN,
    COPY_TRACK_ZOOM_OUT_ACC,
    COPY_TRACK_ZOOM_IN_ACC,
    COPY_FIT_PROJECT,
    COPY_FIT_PROJECT_ACC,
    COPY_FIT_LOOP,
    COPY_FIT_LOOP_ACC,
    COPY_FOLLOW_SMOOTH,
    COPY_FOLLOW_PAGE,
    COPY_FOLLOW_OFF,
    COPY_FOLLOW_GROUP_ACC,
    COPY_RESUME_FOLLOW,
    COPY_RESUME_FOLLOW_ACC,
    COPY_FOLLOW_PAUSED_HINT,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_STATUS_JUMPED,
    COPY_STATUS_FIT_PROJECT,
    COPY_STATUS_FIT_LOOP,
    COPY_STATUS_NO_LOOP,
    COPY_STATUS_FOLLOW_PAUSED,
    COPY_STATUS_FOLLOW_RESUMED,
    COPY_STATUS_ZOOM_UPDATED,
    COPY_STATUS_MODE_SMOOTH,
    COPY_STATUS_MODE_PAGE,
    COPY_STATUS_MODE_OFF,
];

pub fn format_zoom_readout(pixels_per_tick: f32, track_height_px: f32) -> String {
    let ratio = if pixels_per_tick.is_finite() && pixels_per_tick > 0.0 {
        ((pixels_per_tick / DEFAULT_PIXELS_PER_TICK) * 100.0).round() as u32
    } else {
        100
    };
    let track_h = if track_height_px.is_finite() && track_height_px > 0.0 {
        track_height_px.round() as u32
    } else {
        52
    };
    format!("缩放 {}% · 轨高 {}", ratio, track_h)
}

pub fn format_visible_bars_readout(
    start_tick: u64,
    end_tick: u64,
    time_sig_numerator: u8,
) -> String {
    let beats_per_bar = u64::from(time_sig_numerator.max(1));
    let ticks_per_bar = PPQ.saturating_mul(beats_per_bar).max(1);
    let start_bar = start_tick / ticks_per_bar + 1;
    let end_bar = (end_tick.saturating_sub(1) / ticks_per_bar + 1).max(start_bar);
    format!("第 {}–{} 小节", start_bar, end_bar)
}
