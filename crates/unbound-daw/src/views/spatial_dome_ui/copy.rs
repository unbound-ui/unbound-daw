use crate::views::spatial_dome_ui::projection::DomeViewMode;
use crate::views::spatial_dome_ui::state::{BedLayoutKind, SpatialNodeKind, TrajectoryInterpMode};

pub const COPY_ACC_ROOT: &str = "三维穹顶声像仪与空间轨迹画布面板";
pub const COPY_ACC_CANVAS: &str = "三维穹顶声像定位与轨迹自动化交互画布";
pub const COPY_VIEW_TITLE: &str = "三维穹顶声像仪与轨迹画布";
pub const COPY_VIEW_SUBTITLE: &str = "声像定位与空间自动化";

pub const COPY_MODE_TOP_DOWN: &str = "俯视";
pub const COPY_MODE_SIDE: &str = "侧视";
pub const COPY_MODE_ISOMETRIC: &str = "等轴测";

pub const COPY_LAYOUT_STEREO: &str = "2.0 立体声";
pub const COPY_LAYOUT_SURROUND: &str = "5.1 环绕声";
pub const COPY_LAYOUT_ATMOS: &str = "7.1.4 全景声";

pub const COPY_TOGGLE_TRAJECTORY: &str = "轨迹";
pub const COPY_TOGGLE_ANCHORS: &str = "锚点";

pub const COPY_CARDINAL_FRONT: &str = "前 0°";
pub const COPY_CARDINAL_BACK: &str = "后 ±180°";
pub const COPY_CARDINAL_LEFT: &str = "左 +90°";
pub const COPY_CARDINAL_RIGHT: &str = "右 -90°";
pub const COPY_CARDINAL_ZENITH: &str = "顶 +90°";
pub const COPY_CARDINAL_HORIZON: &str = "水平 0°";

pub const COPY_INSPECTOR_HEADING: &str = "当前选中声源";
pub const COPY_NO_SELECTION: &str = "未选中任何声源";
pub const COPY_LABEL_TYPE: &str = "类型";
pub const COPY_LABEL_AZIMUTH: &str = "方位角";
pub const COPY_LABEL_ELEVATION: &str = "仰角";
pub const COPY_LABEL_DISTANCE: &str = "距离";
pub const COPY_LABEL_SPREAD: &str = "发散范围";
pub const COPY_LABEL_INTERP: &str = "插值模式";
pub const COPY_LABEL_KEYFRAMES: &str = "轨迹关键帧";

pub const COPY_NODE_BED: &str = "声床";
pub const COPY_NODE_OBJECT: &str = "对象";

pub const COPY_INTERP_STEP: &str = "阶跃";
pub const COPY_INTERP_LINEAR: &str = "线性";
pub const COPY_INTERP_CATMULL: &str = "平滑曲线";

pub const COPY_BTN_MUTE: &str = "静音";
pub const COPY_BTN_ACTIVE: &str = "发声";
pub const COPY_BTN_ADD_KEYFRAME: &str = "添加关键帧";
pub const COPY_BTN_REMOVE_KEYFRAME: &str = "删除末帧";

pub const COPY_TIMELINE_HEADING: &str = "空间轨迹关键帧微时间轴";
pub const COPY_TIMELINE_HINT: &str = "点击时间轴定位播放指针并预览路径";
pub const COPY_LISTENER_LABEL: &str = "听音位";
pub const COPY_LEGEND_OBJECT: &str = "活跃对象";
pub const COPY_LEGEND_SELECTED: &str = "选中焦点";
pub const COPY_LEGEND_PATH: &str = "运动轨迹";
pub const COPY_LEGEND_ANCHOR: &str = "扬声器锚点";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_MODE_TOP_DOWN,
    COPY_MODE_SIDE,
    COPY_MODE_ISOMETRIC,
    COPY_LAYOUT_STEREO,
    COPY_LAYOUT_SURROUND,
    COPY_LAYOUT_ATMOS,
    COPY_TOGGLE_TRAJECTORY,
    COPY_TOGGLE_ANCHORS,
    COPY_CARDINAL_FRONT,
    COPY_CARDINAL_BACK,
    COPY_CARDINAL_LEFT,
    COPY_CARDINAL_RIGHT,
    COPY_CARDINAL_ZENITH,
    COPY_CARDINAL_HORIZON,
    COPY_INSPECTOR_HEADING,
    COPY_NO_SELECTION,
    COPY_LABEL_TYPE,
    COPY_LABEL_AZIMUTH,
    COPY_LABEL_ELEVATION,
    COPY_LABEL_DISTANCE,
    COPY_LABEL_SPREAD,
    COPY_LABEL_INTERP,
    COPY_LABEL_KEYFRAMES,
    COPY_NODE_BED,
    COPY_NODE_OBJECT,
    COPY_INTERP_STEP,
    COPY_INTERP_LINEAR,
    COPY_INTERP_CATMULL,
    COPY_BTN_MUTE,
    COPY_BTN_ACTIVE,
    COPY_BTN_ADD_KEYFRAME,
    COPY_BTN_REMOVE_KEYFRAME,
    COPY_TIMELINE_HEADING,
    COPY_TIMELINE_HINT,
    COPY_LISTENER_LABEL,
    COPY_LEGEND_OBJECT,
    COPY_LEGEND_SELECTED,
    COPY_LEGEND_PATH,
    COPY_LEGEND_ANCHOR,
];

#[must_use]
pub const fn view_mode_label(mode: DomeViewMode) -> &'static str {
    match mode {
        DomeViewMode::TopDown => COPY_MODE_TOP_DOWN,
        DomeViewMode::Side => COPY_MODE_SIDE,
        DomeViewMode::Isometric => COPY_MODE_ISOMETRIC,
    }
}

#[must_use]
pub const fn layout_kind_label(kind: BedLayoutKind) -> &'static str {
    match kind {
        BedLayoutKind::Stereo20 => COPY_LAYOUT_STEREO,
        BedLayoutKind::Surround51 => COPY_LAYOUT_SURROUND,
        BedLayoutKind::Atmos714 => COPY_LAYOUT_ATMOS,
    }
}

#[must_use]
pub const fn interp_mode_label(mode: TrajectoryInterpMode) -> &'static str {
    match mode {
        TrajectoryInterpMode::Step => COPY_INTERP_STEP,
        TrajectoryInterpMode::Linear => COPY_INTERP_LINEAR,
        TrajectoryInterpMode::CatmullRom => COPY_INTERP_CATMULL,
    }
}

#[must_use]
pub const fn node_kind_label(kind: SpatialNodeKind) -> &'static str {
    match kind {
        SpatialNodeKind::Bed => COPY_NODE_BED,
        SpatialNodeKind::DynamicObject => COPY_NODE_OBJECT,
    }
}

#[must_use]
pub fn format_azimuth_readout(deg: f64) -> String {
    let val = if deg.is_finite() {
        deg.clamp(-180.0, 180.0)
    } else {
        0.0
    };
    format!("方位 {val:+.1}°")
}

#[must_use]
pub fn format_elevation_readout(deg: f64) -> String {
    let val = if deg.is_finite() {
        deg.clamp(-90.0, 90.0)
    } else {
        0.0
    };
    format!("仰角 {val:+.1}°")
}

#[must_use]
pub fn format_distance_readout(distance_m: f64) -> String {
    let val = if distance_m.is_finite() {
        distance_m.clamp(0.25, 30.0)
    } else {
        1.0
    };
    format!("距离 {val:.1} m")
}

#[must_use]
pub fn format_spread_readout(spread: f32) -> String {
    let pct = if spread.is_finite() {
        (spread.clamp(0.0, 1.0) * 100.0).round() as u32
    } else {
        0
    };
    format!("发散 {pct}%")
}

#[must_use]
pub fn format_object_count_badge(count: usize, max: usize) -> String {
    format!("对象 {count}/{max}")
}

#[must_use]
pub fn format_playhead_readout(tick: u64) -> String {
    format!("指针 {tick} 刻")
}

#[must_use]
pub fn format_keyframe_count_badge(count: usize) -> String {
    format!("关键帧 {count} 个")
}

#[must_use]
pub fn format_bar_tick_label(index: usize, total: usize, end_tick: u64) -> String {
    if total == 0 {
        return "0".to_string();
    }
    let tick = (end_tick.saturating_mul(index as u64)) / (total as u64);
    format!("{tick}")
}
